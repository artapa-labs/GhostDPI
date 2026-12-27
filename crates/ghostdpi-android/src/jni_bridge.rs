use crate::config::AndroidConfig;
use crate::dns_catalog::DNS_CATALOG;
use crate::doh::{ProtectFn, benchmark_provider_id};
use crate::probe::{auto_tune, probe_site};
use crate::socks5::{EngineStats, Socks5ServerHandle, start_socks5_server};
use crate::speedtest::{LocalSocksProxy, SpeedTestPhase, SpeedTestUpdate, run_speed_test};
use jni::JNIEnv;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jint, jstring};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
static ENGINE: OnceLock<Mutex<Option<Socks5ServerHandle>>> = OnceLock::new();
static SPEEDTEST_STATE: OnceLock<Mutex<SpeedTestUpdate>> = OnceLock::new();
static SPEEDTEST_CANCEL: OnceLock<Mutex<Option<Arc<AtomicBool>>>> = OnceLock::new();

fn speedtest_state() -> &'static Mutex<SpeedTestUpdate> {
    SPEEDTEST_STATE.get_or_init(|| Mutex::new(SpeedTestUpdate::default()))
}

fn speedtest_cancel_slot() -> &'static Mutex<Option<Arc<AtomicBool>>> {
    SPEEDTEST_CANCEL.get_or_init(|| Mutex::new(None))
}

fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

fn engine_slot() -> &'static Mutex<Option<Socks5ServerHandle>> {
    ENGINE.get_or_init(|| Mutex::new(None))
}

fn make_protect_fn(env: &JNIEnv<'_>, protector: JObject<'_>) -> Option<ProtectFn> {
    if protector.is_null() {
        return None;
    }
    let vm = env.get_java_vm().ok()?;
    let global: GlobalRef = env.new_global_ref(protector).ok()?;
    Some(Arc::new(move |fd: i32| -> bool {
        let Ok(mut attach) = vm.attach_current_thread() else {
            return false;
        };
        attach
            .call_method(&global, "protect", "(I)Z", &[JValue::Int(fd)])
            .and_then(|v| v.z())
            .unwrap_or(false)
    }))
}

fn read_jstring(env: &mut JNIEnv<'_>, s: JString<'_>) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(&s)
        .map(|js| js.into())
        .unwrap_or_default()
}

fn to_jstring(env: &JNIEnv<'_>, text: &str) -> jstring {
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_startEngine(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    config_json: JString<'_>,
    protector: JObject<'_>,
) -> jint {
    let raw_cfg = read_jstring(&mut env, config_json);
    let cfg = AndroidConfig::from_json_sanitized(&raw_cfg);
    let protect = make_protect_fn(&env, protector);

    if let Ok(mut guard) = engine_slot().lock() {
        if let Some(prev) = guard.take() {
            prev.stop();
        }
    }

    match runtime().block_on(start_socks5_server(cfg, protect)) {
        Ok(handle) => {
            let port = handle.port as jint;
            if let Ok(mut guard) = engine_slot().lock() {
                *guard = Some(handle);
            }
            port
        }
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_stopEngine(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) {
    if let Ok(mut guard) = engine_slot().lock() {
        if let Some(prev) = guard.take() {
            prev.stop();
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_getStatsJson(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    let stats = engine_slot()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|h| h.stats()))
        .unwrap_or_else(EngineStats::default);
    let json = serde_json::to_string(&stats).unwrap_or_else(|_| "{}".into());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_getLogsJson(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    let logs = engine_slot()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|h| h.logs()))
        .unwrap_or_default();
    let json = serde_json::to_string(&logs).unwrap_or_else(|_| "[]".into());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_getCatalogJson(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    let json = serde_json::to_string(DNS_CATALOG).unwrap_or_else(|_| "[]".into());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_benchmarkDnsJson(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    ids_json: JString<'_>,
    protector: JObject<'_>,
) -> jstring {
    let raw_ids = read_jstring(&mut env, ids_json);
    let ids: Vec<String> = serde_json::from_str(&raw_ids).unwrap_or_else(|_| {
        DNS_CATALOG.iter().map(|p| p.id.to_string()).collect()
    });
    let protect = make_protect_fn(&env, protector);

    let results = runtime().block_on(async move {
        let sem = Arc::new(tokio::sync::Semaphore::new(4));
        let mut tasks = Vec::with_capacity(ids.len());
        for id in ids {
            let permit_sem = sem.clone();
            let p = protect.clone();
            tasks.push(tokio::spawn(async move {
                let _permit = permit_sem.acquire_owned().await;
                benchmark_provider_id(&id, p).await
            }));
        }
        let mut out = Vec::with_capacity(tasks.len());
        for t in tasks {
            if let Ok(item) = t.await {
                out.push(item);
            }
        }
        out
    });

    let json = serde_json::to_string(&results).unwrap_or_else(|_| "[]".into());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_probeSiteJson(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    host: JString<'_>,
    config_json: JString<'_>,
    protector: JObject<'_>,
) -> jstring {
    let raw_host = read_jstring(&mut env, host);
    let raw_cfg = read_jstring(&mut env, config_json);
    let cfg = AndroidConfig::from_json_sanitized(&raw_cfg);
    let protect = make_protect_fn(&env, protector);
    let res = runtime().block_on(probe_site(&raw_host, &cfg, protect));
    let json = serde_json::to_string(&res).unwrap_or_else(|_| "{}".into());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_autoTuneJson(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    config_json: JString<'_>,
    protector: JObject<'_>,
) -> jstring {
    let raw_cfg = read_jstring(&mut env, config_json);
    let cfg = AndroidConfig::from_json_sanitized(&raw_cfg);
    let protect = make_protect_fn(&env, protector);
    let res = runtime().block_on(auto_tune(&cfg, protect));
    let json = serde_json::to_string(&res).unwrap_or_else(|_| "{}".into());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_startSpeedTest(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    proxy_port: jint,
    auth_token: JString<'_>,
    protector: JObject<'_>,
) {
    let token = read_jstring(&mut env, auth_token);
    let protect = make_protect_fn(&env, protector);
    let proxy = if proxy_port > 0 && proxy_port <= u16::MAX as i32 {
        Some(LocalSocksProxy {
            port: proxy_port as u16,
            auth_token: token,
        })
    } else {
        None
    };

    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = speedtest_cancel_slot().lock() {
        if let Some(prev) = guard.replace(cancel.clone()) {
            prev.store(true, Ordering::SeqCst);
        }
    }

    if let Ok(mut st) = speedtest_state().lock() {
        *st = SpeedTestUpdate {
            phase: SpeedTestPhase::Discovering,
            progress: 0.02,
            via_ghostdpi: proxy.is_some(),
            ..Default::default()
        };
    }

    runtime().spawn(async move {
        let _ = run_speed_test(proxy, protect, cancel.clone(), |upd| {
            // Only overwrite if this run is still the active speed test.
            let is_current = speedtest_cancel_slot()
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|cur| Arc::ptr_eq(cur, &cancel)))
                .unwrap_or(false);
            if is_current {
                if let Ok(mut st) = speedtest_state().lock() {
                    *st = upd;
                }
            }
        })
        .await;
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_cancelSpeedTest(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) {
    if let Ok(guard) = speedtest_cancel_slot().lock() {
        if let Some(flag) = guard.as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_artapa_ghostdpi_vpn_NativeBridge_getSpeedTestJson(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    let snap = speedtest_state()
        .lock()
        .ok()
        .map(|g| g.clone())
        .unwrap_or_default();
    let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{}".into());
    to_jstring(&env, &json)
}
