#![windows_subsystem = "windows"]

mod tray;
mod win_native;
mod world_map;

use ghostdpi_core::config::{
    State, TURKISH_BANKING_EDEVLET_PACK, is_valid_fake_sni, normalize_hostname,
};
use ghostdpi_core::diagnostics::{
    DiagSeverity, RepairAction, open_hosts_in_notepad, repair_rss, repair_tcp_autotuning,
    repair_windows_doh_bypass, run_full_diagnostics, stop_conflicting_dpi_tools,
};
use ghostdpi_core::dns_catalog::{
    DnsSortMode, WizardDnsGoal, filter_and_sort_providers, find_provider, validate_custom_doh_url,
    validate_ipv4,
};
use ghostdpi_core::i18n::Lang;
use ghostdpi_core::presets::{STRATEGIES, quic_active};
use ghostdpi_core::probe::{
    DnsBenchResult, SiteDiagnosis, benchmark_all_dns, benchmark_fast_dns, select_best_dns,
    test_single_site,
};
use ghostdpi_core::service::{
    ManualEngineHandle, ServiceState, active_state_file, apply_active_config, get_engine_telemetry,
    is_elevated, is_service_installed, read_service_log, relaunch_elevated, remove_installation,
    run_install_or_repair, toggle_service,
};
use ghostdpi_core::speedtest::{SpeedTestPhase, SpeedTestUpdate, run_speed_test};
use ghostdpi_core::updater::{
    UpdateInfo, check_for_update, download_and_install_update, uninstall_via_inno_if_present,
};
use slint::{ComponentHandle, Model, SharedString, VecModel};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

slint::include_modules!();

struct SharedAppState {
    state: State,
    lang: Lang,
    category: String,
    sort_mode: DnsSortMode,
    dns_search: String,
    bench_map: HashMap<String, DnsBenchResult>,
    last_repairs: Vec<RepairAction>,
    last_diag_clipboard: String,
    last_update: Option<UpdateInfo>,
    manual_handle: Option<ManualEngineHandle>,
    manual_log_buf: String,
    speed_cancel: Option<Arc<AtomicBool>>,
}

fn current_dns_label(state: &State, lang: Lang) -> String {
    if !state.dns {
        return if lang.is_tr() { "Kapalı" } else { "Off" }.into();
    }
    if !state.dns_url.is_empty() {
        return if lang.is_tr() {
            "Özel Şifreli DNS"
        } else {
            "Custom Encrypted DNS"
        }
        .into();
    }
    find_provider(&state.dns_profile)
        .map(|p| p.name.to_string())
        .unwrap_or_else(|| "Cloudflare (1.1.1.1)".into())
}

fn current_strategy_label(state: &State, lang: Lang) -> String {
    let base = STRATEGIES
        .get(state.strategy)
        .map(|s| s.name(lang))
        .unwrap_or("Dengeli");
    if state.ttl > 0 {
        format!("{base} (TTL {})", state.ttl)
    } else if state.manual_strategy {
        if lang.is_tr() {
            format!("{base} (Elle)")
        } else {
            format!("{base} (Manual)")
        }
    } else {
        base.to_string()
    }
}

fn build_dns_items(shared: &SharedAppState) -> Vec<DnsItemData> {
    let ordered = filter_and_sort_providers(
        &shared.category,
        &shared.dns_search,
        shared.sort_mode,
        shared.lang,
        |id| {
            shared
                .bench_map
                .get(id)
                .map(|b| (b.ok, b.doh_ms, b.cdn_tcp_ms))
        },
    );

    ordered
        .into_iter()
        .map(|p| {
            let bench = shared.bench_map.get(p.id);
            DnsItemData {
                id: p.id.into(),
                name: p.name.into(),
                category: p.category.id().into(),
                category_label: p.category.label(shared.lang).into(),
                desc: p.desc(shared.lang).into(),
                host: p.host.into(),
                is_ip_san: p.is_ip_san(),
                active: shared.state.dns_profile == p.id,
                bench_ms: bench.map(|b| b.doh_ms as i32).unwrap_or(0),
                cdn_ms: bench.map(|b| b.cdn_tcp_ms as i32).unwrap_or(0),
                bench_ok: bench.is_some_and(|b| b.ok),
                bench_ran: bench.is_some(),
            }
        })
        .collect()
}

/// Updates existing `VecModel` rows in place when provider ordering is unchanged,
/// preserving live Slint card instances so emerald border & badge animations play smoothly.
fn sync_dns_model(ui: &AppWindow, shared: &SharedAppState) {
    let next = build_dns_items(shared);
    let current = ui.get_dns_providers();
    if let Some(vec_model) = current.as_any().downcast_ref::<VecModel<DnsItemData>>() {
        if vec_model.row_count() == next.len()
            && (0..next.len()).all(|i| {
                vec_model
                    .row_data(i)
                    .is_some_and(|cur| cur.id == next[i].id)
            })
        {
            for (i, item) in next.into_iter().enumerate() {
                if vec_model.row_data(i).as_ref() != Some(&item) {
                    vec_model.set_row_data(i, item);
                }
            }
            return;
        }
    }
    ui.set_dns_providers(Rc::new(VecModel::from(next)).into());
}

fn sync_strategy_model(ui: &AppWindow, state: &State, lang: Lang) {
    let next: Vec<StrategyItemData> = STRATEGIES
        .iter()
        .map(|s| StrategyItemData {
            index: s.index as i32,
            name: s.name(lang).into(),
            desc: s.desc(lang).into(),
            active: state.strategy == s.index,
        })
        .collect();
    let current = ui.get_strategies();
    if let Some(vec_model) = current.as_any().downcast_ref::<VecModel<StrategyItemData>>() {
        if vec_model.row_count() == next.len() {
            for (i, item) in next.into_iter().enumerate() {
                if vec_model.row_data(i).as_ref() != Some(&item) {
                    vec_model.set_row_data(i, item);
                }
            }
            return;
        }
    }
    ui.set_strategies(Rc::new(VecModel::from(next)).into());
}

fn build_domain_model(state: &State) -> Rc<VecModel<SharedString>> {
    let list = if state.list_mode == "include" {
        &state.include
    } else {
        &state.exclude
    };
    let items: Vec<SharedString> = list.iter().map(|s| SharedString::from(s.as_str())).collect();
    Rc::new(VecModel::from(items))
}

fn format_engine_ram_label(tel: &ghostdpi_core::service::EngineTelemetry, manual_local: bool, lang: Lang) -> String {
    if tel.working_set_mb > 0.1 {
        format!("{:.1} MB · {:.1}% CPU", tel.private_mb, tel.cpu_percent)
    } else if tel.service_state == ServiceState::Running || tel.manual_running || manual_local {
        if lang.is_tr() {
            "Aktif (Hizmet)".into()
        } else {
            "Active (Service)".into()
        }
    } else if lang.is_tr() {
        "Çalışmıyor".into()
    } else {
        "Idle".into()
    }
}

fn filter_log_text(raw: &str, query: &str) -> String {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return raw.to_string();
    }
    raw.lines()
        .filter(|line| line.to_ascii_lowercase().contains(&q))
        .collect::<Vec<_>>()
        .join("\n")
}

fn sync_ui_from_state(ui: &AppWindow, shared: &SharedAppState) {
    let st = &shared.state;
    let lang = shared.lang;
    let tel = get_engine_telemetry();

    ui.set_is_tr(lang.is_tr());
    ui.set_service_installed(tel.service_state != ServiceState::NotInstalled);
    ui.set_service_running(tel.service_state == ServiceState::Running);
    ui.set_manual_running(tel.manual_running || shared.manual_handle.is_some());
    ui.set_files_verified(
        tel.files_verified || tel.service_state == ServiceState::NotInstalled,
    );
    ui.set_active_strategy_label(current_strategy_label(st, lang).into());
    ui.set_active_dns_label(current_dns_label(st, lang).into());
    ui.set_quic_label(
        if quic_active(st, st.strategy) {
            if lang.is_tr() { "QUIC Engelli" } else { "QUIC Blocked" }
        } else if lang.is_tr() {
            "QUIC Serbest"
        } else {
            "QUIC Allowed"
        }
        .into(),
    );
    ui.set_engine_ram_label(
        format_engine_ram_label(&tel, shared.manual_handle.is_some(), lang).into(),
    );

    ui.set_dns_enabled(st.dns);
    ui.set_dns_category(shared.category.clone().into());
    ui.set_dns_sort(shared.sort_mode.id().into());
    sync_dns_model(ui, shared);
    ui.set_custom_dns_active(!st.dns_url.is_empty());
    if ui.get_custom_dns_url().is_empty() && !st.dns_url.is_empty() {
        ui.set_custom_dns_url(st.dns_url.clone().into());
    }
    if ui.get_custom_dns_bootstrap().is_empty() && !st.dns_bootstrap.is_empty() {
        ui.set_custom_dns_bootstrap(st.dns_bootstrap.clone().into());
    }

    ui.set_list_mode(st.list_mode.clone().into());
    ui.set_active_domains(build_domain_model(st).into());

    sync_strategy_model(ui, st, lang);
    ui.set_manual_strategy(st.manual_strategy);
    ui.set_quic_enabled(st.quic);
    ui.set_fake_md5sig(st.fake_md5sig);
    ui.set_split_multi(st.split_multi);
    ui.set_http_hostcase(st.http_hostcase);
    ui.set_lang_pref(st.lang.clone().into());
}

fn format_site_report(
    rep: &ghostdpi_core::probe::SiteTestReport,
    lang: Lang,
) -> (String, String, String, i32) {
    let tr = lang.is_tr();
    let pin_note = rep
        .hosts_pin
        .as_ref()
        .map(|p| {
            if tr {
                format!(" [Hosts sabitlemesi: {}]", p.ip)
            } else {
                format!(" [Hosts pin: {}]", p.ip)
            }
        })
        .unwrap_or_default();
    let meta = format!(
        "Host: {} | Sistem DNS: {} | DoH: {} | TCP: {} ms | TLS: {} ms{}",
        rep.host,
        if rep.system_ip.is_empty() { "-" } else { &rep.system_ip },
        if rep.doh_ip.is_empty() { "-" } else { &rep.doh_ip },
        rep.tcp_ms,
        rep.tls_ms,
        pin_note
    );

    match rep.diagnosis {
        SiteDiagnosis::InvalidHost => (
            if tr { "Geçersiz alan adı." } else { "Invalid domain name." }.into(),
            if tr {
                "Lütfen geçerli bir alan adı yaz (ör. example.org)."
            } else {
                "Please enter a valid domain name (e.g. example.org)."
            }
            .into(),
            String::new(),
            1,
        ),
        SiteDiagnosis::Clean => (
            if tr {
                format!("{} sorunsuz açılıyor.", rep.host)
            } else {
                format!("{} opens cleanly.", rep.host)
            },
            if tr {
                format!(
                    "Hem DNS çözümlemesi hem TLS bağlantısı başarılı (TCP {} ms, TLS {} ms).",
                    rep.tcp_ms, rep.tls_ms
                )
            } else {
                format!(
                    "Both DNS resolution and verified TLS handshake succeeded (TCP {} ms, TLS {} ms).",
                    rep.tcp_ms, rep.tls_ms
                )
            },
            meta,
            0,
        ),
        SiteDiagnosis::NxDomain => (
            if tr { "Alan adı bulunamadı (NXDOMAIN)." } else { "Domain does not exist (NXDOMAIN)." }.into(),
            if tr {
                "Bu alan adı internet DNS kayıtlarında mevcut değil; yazımını kontrol et."
            } else {
                "This domain does not exist in public DNS records; check the spelling."
            }
            .into(),
            meta,
            1,
        ),
        SiteDiagnosis::DnsBlock | SiteDiagnosis::DohOnly => (
            if tr { "DNS Engeli Tespit Edildi" } else { "DNS Block Detected" }.into(),
            if tr {
                "İnternet sağlayıcın bu alan adını DNS seviyesinde engelliyor; şifreli DNS (DoH) üzerinden doğrudan açılıyor. DNS Merkezi'nden şifreli DNS'in açık olduğundan emin ol."
            } else {
                "Your ISP blocks this domain at the DNS layer; it opens cleanly via Encrypted DNS (DoH). Ensure Encrypted DNS is enabled."
            }
            .into(),
            meta,
            1,
        ),
        SiteDiagnosis::DpiBlock => (
            if tr { "DPI / SNI Engeli Tespit Edildi" } else { "DPI / SNI Block Detected" }.into(),
            if tr {
                "Bağlantı TLS aşamasında ISS filtresi tarafından sıfırlandı. 'Kur / Onar Sihirbazı' ile hattına uygun yöntemi ölç veya Gelişmiş'ten 'MD5 Sahte + 3 Parça (v2.0)' dene."
            } else {
                "The TLS handshake was reset by an ISP DPI filter. Run Setup / Repair Wizard or try 'MD5 Decoy + 3-Way Split (v2.0)' under Advanced."
            }
            .into(),
            meta,
            2,
        ),
        SiteDiagnosis::TlsTimeout => (
            if tr { "TLS Zaman Aşımı" } else { "TLS Handshake Timed Out" }.into(),
            if tr {
                "TCP bağlantısı kuruldu fakat sunucudan TLS yanıtı gelmedi (sessiz DPI düşürmesi veya Windows DoH çakışması olabilir)."
            } else {
                "TCP connected but TLS timed out (silent DPI drop or Windows DoH bypass)."
            }
            .into(),
            meta,
            2,
        ),
        SiteDiagnosis::TlsCert => (
            if tr { "Sertifika Doğrulama Hatası" } else { "TLS Certificate Error" }.into(),
            if tr {
                "Site geçersiz sertifika sundu; sistem saatini veya antivirüs TLS taramasını kontrol et."
            } else {
                "The site presented an invalid certificate; check your system clock or antivirus HTTPS scanning."
            }
            .into(),
            meta,
            2,
        ),
        SiteDiagnosis::IpBlock => (
            if tr { "IP Engeli veya Sunucu Erişilemiyor" } else { "IP Block or Host Unreachable" }.into(),
            if tr {
                "TCP 443 bağlantısı hiç kurulamadı. Bu bir IP engeli veya ölü hosts sabitlemesi olabilir; DPI araçları IP engellerini tek başına aşamaz."
            } else {
                "Could not establish a TCP 443 connection. This may be an IP-level block or stale hosts entry."
            }
            .into(),
            meta,
            2,
        ),
        SiteDiagnosis::DnsFail => (
            if tr { "DNS Çözümlenemedi" } else { "DNS Resolution Failed" }.into(),
            if tr {
                "Ne sistem DNS'i ne de şifreli DoH bu adres için yanıt verebildi."
            } else {
                "Neither system DNS nor encrypted DoH returned an address for this host."
            }
            .into(),
            meta,
            2,
        ),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start_t = Instant::now();
    win_native::set_app_user_model_id();
    let args: Vec<String> = std::env::args().collect();

    // 1. Unelevated native Win32 system tray (zero Slint window, zero PowerShell)
    if args.iter().any(|a| a == "--tray") {
        tray::run_tray();
        return Ok(());
    }

    // 2. Headless Inno Setup / service-control commands
    let cmd_apply_update = args.iter().any(|a| a == "--apply-update");
    let cmd_uninstall = args.iter().any(|a| a == "--uninstall");
    let cmd_toggle = args.iter().any(|a| a == "--toggle-service");

    if cmd_apply_update || cmd_uninstall || cmd_toggle {
        if !is_elevated() {
            let pass: Vec<String> = args[1..].to_vec();
            let _ = relaunch_elevated(&pass);
            return Ok(());
        }
        if cmd_uninstall {
            remove_installation();
            return Ok(());
        }
        if cmd_apply_update {
            if is_service_installed() {
                let st = State::load(&active_state_file());
                let lang = Lang::resolve(&st.lang);
                let _ = apply_active_config(&st, lang);
            }
            return Ok(());
        }
        if cmd_toggle {
            let _ = toggle_service();
            return Ok(());
        }
    }

    // 3. GUI flags & optional elevation
    let no_elevate = args.iter().any(|a| a == "--no-elevate")
        || args.iter().any(|a| a == "--screenshot")
        || args.iter().any(|a| a == "--report");
    let start_install = args.iter().any(|a| a == "--install");
    let start_diag = args.iter().any(|a| a == "--diagnostics");
    let start_manual = args.iter().any(|a| a == "--manual");
    let lang_override = args
        .windows(2)
        .find(|w| w[0] == "--lang")
        .map(|w| w[1].clone());
    let screenshot_path = args
        .windows(2)
        .find(|w| w[0] == "--screenshot")
        .map(|w| w[1].clone());
    let report_path = args
        .windows(2)
        .find(|w| w[0] == "--report")
        .map(|w| w[1].clone());
    let start_tab_arg: Option<i32> = args
        .windows(2)
        .find(|w| w[0] == "--tab")
        .and_then(|w| w[1].parse().ok());
    let start_wiz_step: Option<i32> = args
        .windows(2)
        .find(|w| w[0] == "--wizard-step")
        .and_then(|w| w[1].parse().ok());
    let start_diag_sub: Option<i32> = args
        .windows(2)
        .find(|w| w[0] == "--diag-sub")
        .and_then(|w| w[1].parse().ok());

    // Normal interactive launch elevates cleanly once so all actions work without repeat UAC.
    // If user declines UAC, we still open in view-only mode with a one-click Relaunch As Admin banner.
    if !no_elevate && !is_elevated() {
        let pass: Vec<String> = args[1..].to_vec();
        if relaunch_elevated(&pass).is_ok() {
            return Ok(());
        }
    }

    // Pure CPU software renderer: zero GPU/driver/WARP/WebView2 dependencies (~6 MB RAM, ~39 ms open).
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;

    let mut initial_state = State::load(&active_state_file());
    let initial_lang = match lang_override.as_deref() {
        Some(l) => Lang::resolve(l),
        None => Lang::resolve(&initial_state.lang),
    };
    initial_state.normalize();

    let shared = Arc::new(Mutex::new(SharedAppState {
        state: initial_state,
        lang: initial_lang,
        category: "all".to_string(),
        sort_mode: DnsSortMode::Default,
        dns_search: String::new(),
        bench_map: HashMap::new(),
        last_repairs: Vec::new(),
        last_diag_clipboard: String::new(),
        last_update: None,
        manual_handle: None,
        manual_log_buf: String::new(),
        speed_cancel: None,
    }));

    let ui = AppWindow::new()?;
    ui.set_is_admin(is_elevated());
    {
        let guard = shared.lock().unwrap();
        sync_ui_from_state(&ui, &guard);
        ui.set_ttl_text(guard.state.ttl.to_string().into());
        ui.set_fake_sni(guard.state.fake_sni.clone().into());
        ui.set_log_content(read_service_log().into());
    }

    if let Some(tab) = start_tab_arg {
        ui.set_active_tab(tab);
    } else if start_install {
        ui.set_active_tab(1);
    } else if start_diag {
        ui.set_active_tab(4);
        ui.set_diag_sub_tab(0);
    } else if start_manual {
        ui.set_active_tab(4);
        ui.set_diag_sub_tab(2);
    }
    if let Some(step) = start_wiz_step {
        ui.set_wizard_step(step);
    }
    if let Some(sub) = start_diag_sub {
        ui.set_diag_sub_tab(sub);
    }

    // Track last physical stage dimensions + active/tab state so the dithered atmospheric backdrop
    // and halftone world map always render 1:1 at exact physical pixels with zero color banding.
    let last_map_dims = Arc::new(Mutex::new((0u32, 0u32, 0u32, false, false, false)));
    fn sync_world_map(app: &AppWindow, cache: &Arc<Mutex<(u32, u32, u32, bool, bool, bool)>>) {
        let scale = app.window().scale_factor().clamp(1.0, 3.0);
        let sw = app.get_stage_width();
        let sh = app.get_stage_height();
        let (pw, ph) = if sw > 32.0 && sh > 32.0 {
            ((sw * scale).round() as u32, (sh * scale).round() as u32)
        } else {
            ((837.0 * scale).round() as u32, (700.0 * scale).round() as u32)
        };
        let protection_on = app.get_service_running() || app.get_manual_running();
        let is_overview = app.get_active_tab() == 0 || app.get_active_tab() == 5;
        let is_admin = app.get_is_admin();
        let key = (pw, ph, (scale * 100.0).round() as u32, protection_on, is_overview, is_admin);
        let mut guard = cache.lock().unwrap();
        if *guard != key {
            *guard = key;
            drop(guard);
            app.set_world_map_image(world_map::render_stage_backdrop(
                pw,
                ph,
                scale,
                protection_on,
                is_overview,
                is_admin,
            ));
        }
    }
    sync_world_map(&ui, &last_map_dims);

    // ---- Callbacks ----

    // Open Wizard
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_open_wizard(move || {
            if let Some(app) = weak.upgrade() {
                let guard = sh.lock().unwrap();
                let next_step = if guard.state.has_consent(true) { 2 } else { 1 };
                app.set_wizard_step(next_step);
                app.set_wizard_result_error("".into());
                app.set_active_tab(1);
            }
        });
    }

    // Relaunch elevated
    {
        let weak = ui.as_weak();
        ui.on_elevate_now(move || {
            if relaunch_elevated(&[]).is_ok() {
                if let Some(app) = weak.upgrade() {
                    let _ = app.hide();
                }
                let _ = slint::quit_event_loop();
            }
        });
    }

    // Open GhostDPI website when clicking the top-left brand lockup
    ui.on_open_brand_site(move || {
        win_native::open_url("https://ghostdpi.artapa.com");
    });

    // Open Mobile Guide
    ui.on_open_mobile_guide(move || {
        win_native::open_url("https://ghostdpi.artapa.com");
    });

    // Open Hosts file
    ui.on_open_hosts(move || {
        open_hosts_in_notepad();
    });

    // Toggle Service (background thread)
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_toggle_service(move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_busy(true);
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = toggle_service();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let guard = sh_bg.lock().unwrap();
                        let tr = guard.lang.is_tr();
                        match res {
                            Ok(true) => app.set_status_banner(
                                if tr { "GhostDPI hizmeti başlatıldı." } else { "GhostDPI service started." }.into(),
                            ),
                            Ok(false) => app.set_status_banner(
                                if tr { "GhostDPI hizmeti durduruldu." } else { "GhostDPI service stopped." }.into(),
                            ),
                            Err(e) => app.set_status_banner(e.into()),
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    // Wizard Step 1 -> Step 2 (Consent D2)
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_wizard_accept_consent(move || {
            if let Some(app) = weak.upgrade() {
                let mut guard = sh.lock().unwrap();
                guard.state.consent = "install".into();
                app.set_wizard_step(2);
            }
        });
    }

    // Wizard Step 2 -> Step 3 -> Step 4 (Guided Auto-Measure + Install)
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_wizard_start_install(move |goal_idx| {
            let Some(app) = weak.upgrade() else { return };
            app.set_busy(true);
            app.set_wizard_step(3);
            app.set_wizard_progress(0.05);
            app.set_wizard_result_error("".into());
            app.set_wizard_has_hosts_warn(false);

            let goal = match goal_idx {
                1 => WizardDnsGoal::Adblock,
                2 => WizardDnsGoal::Privacy,
                3 => WizardDnsGoal::Family,
                4 => WizardDnsGoal::Off,
                _ => WizardDnsGoal::FastestAuto,
            };

            let (mut st_clone, lang) = {
                let guard = sh.lock().unwrap();
                (guard.state.clone(), guard.lang)
            };
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();

            std::thread::spawn(move || {
                let push_prog = |p: f32, msg: &str| {
                    let text = msg.to_string();
                    let w = weak_bg.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = w.upgrade() {
                            app.set_wizard_progress(p);
                            app.set_wizard_progress_text(text.into());
                        }
                    });
                };

                // Optional fast DNS race for Goal 0
                let fastest = if goal == WizardDnsGoal::FastestAuto {
                    push_prog(
                        0.06,
                        if lang.is_tr() {
                            "En hızlı şifreli DNS ölçülüyor..."
                        } else {
                            "Measuring fastest encrypted DNS..."
                        },
                    );
                    let bench = benchmark_fast_dns(2500);
                    select_best_dns(&bench).map(|b| b.profile.clone())
                } else {
                    None
                };

                let (dns_on, dns_prof) = goal.resolve_profile(fastest.as_deref());
                st_clone.dns = dns_on;
                st_clone.dns_profile = dns_prof;
                st_clone.dns_url.clear();
                st_clone.dns_bootstrap.clear();

                let outcome = run_install_or_repair(&mut st_clone, lang, |p, msg| {
                    push_prog(p, msg);
                });

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        let tr = guard.lang.is_tr();
                        match outcome {
                            Ok(rep) => {
                                guard.state = st_clone;
                                let strat = current_strategy_label(&guard.state, guard.lang);
                                let dns = current_dns_label(&guard.state, guard.lang);
                                let ok_probes = rep.probe_results.iter().filter(|r| r.tls).count();
                                let total_probes = rep.probe_results.len();
                                app.set_wizard_result_headline(
                                    if tr {
                                        format!("Hazırsın! GhostDPI {:.1} sn içinde kuruldu.", rep.elapsed_secs)
                                    } else {
                                        format!("All set! GhostDPI installed in {:.1} s.", rep.elapsed_secs)
                                    }
                                    .into(),
                                );
                                app.set_wizard_result_summary(
                                    if tr {
                                        format!(
                                            "Yöntem: {strat} · Şifreli DNS: {dns} · Son erişim kontrolü: {ok_probes}/{total_probes} başarılı."
                                        )
                                    } else {
                                        format!(
                                            "Strategy: {strat} · Encrypted DNS: {dns} · Final check: {ok_probes}/{total_probes} passed."
                                        )
                                    }
                                    .into(),
                                );
                                if !rep.hosts_pins.is_empty() {
                                    let pins_s: Vec<String> = rep
                                        .hosts_pins
                                        .iter()
                                        .map(|p| format!("{} -> {}", p.name, p.ip))
                                        .collect();
                                    app.set_wizard_has_hosts_warn(true);
                                    app.set_wizard_hosts_warn_text(
                                        if tr {
                                            format!(
                                                "Hosts dosyasında sabitlenmiş adres tespit edildi ({}). Bazı siteler açılmazsa bu satırı kontrol et.",
                                                pins_s.join(", ")
                                            )
                                        } else {
                                            format!(
                                                "Pinned hosts-file entries detected ({}). Check your hosts file if those domains fail.",
                                                pins_s.join(", ")
                                            )
                                        }
                                        .into(),
                                    );
                                }
                                sync_ui_from_state(&app, &guard);
                            }
                            Err(e) => {
                                app.set_wizard_result_error(e.into());
                            }
                        }
                        app.set_wizard_step(4);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    // DNS Category filter
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_dns_select_category(move |cat| {
            if let Some(app) = weak.upgrade() {
                let mut guard = sh.lock().unwrap();
                guard.category = cat.to_string();
                app.set_dns_category(cat);
                sync_dns_model(&app, &guard);
            }
        });
    }

    // DNS Sort mode (Fastest / Default / A-Z) — auto-starts speed race if Fastest chosen before first race
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_dns_select_sort(move |mode| {
            if let Some(app) = weak.upgrade() {
                let sort = DnsSortMode::from_id(mode.as_str());
                let needs_race = {
                    let mut guard = sh.lock().unwrap();
                    guard.sort_mode = sort;
                    app.set_dns_sort(sort.id().into());
                    sync_dns_model(&app, &guard);
                    sort == DnsSortMode::Fastest && guard.bench_map.is_empty()
                };
                if needs_race && !app.get_dns_racing() {
                    app.invoke_dns_run_race();
                }
            }
        });
    }

    // DNS Live Search filter
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_dns_filter_search(move |q| {
            if let Some(app) = weak.upgrade() {
                let mut guard = sh.lock().unwrap();
                guard.dns_search = q.to_string();
                sync_dns_model(&app, &guard);
            }
        });
    }

    // DNS Toggle (optimistic instant animation + rollback on error)
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_dns_toggle(move || {
            let Some(app) = weak.upgrade() else { return };
            let (prev, mut st, lang) = {
                let mut guard = sh.lock().unwrap();
                let prev = guard.state.clone();
                guard.state.dns = !guard.state.dns;
                app.set_dns_enabled(guard.state.dns);
                app.set_active_dns_label(current_dns_label(&guard.state, guard.lang).into());
                (prev, guard.state.clone(), guard.lang)
            };
            app.set_busy(true);
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                st.normalize();
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        if res.is_ok() {
                            guard.state = st;
                        } else {
                            guard.state = prev;
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    // DNS Select Built-in Provider (optimistic in-place card transition + rollback on error)
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_dns_select_provider(move |prof_id| {
            let Some(app) = weak.upgrade() else { return };
            let (prev, st, lang) = {
                let mut guard = sh.lock().unwrap();
                let prev = guard.state.clone();
                guard.state.dns = true;
                guard.state.dns_profile = prof_id.to_string();
                guard.state.dns_url.clear();
                guard.state.dns_bootstrap.clear();
                guard.state.normalize();
                app.set_dns_enabled(true);
                app.set_custom_dns_active(false);
                app.set_active_dns_label(current_dns_label(&guard.state, guard.lang).into());
                sync_dns_model(&app, &guard);
                (prev, guard.state.clone(), guard.lang)
            };
            app.set_busy(true);
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        match res {
                            Ok(()) => {
                                guard.state = st;
                                app.set_custom_dns_feedback("".into());
                                app.set_status_banner(
                                    if guard.lang.is_tr() {
                                        format!("Aktif DNS güncellendi: {}.", current_dns_label(&guard.state, guard.lang))
                                    } else {
                                        format!("Active DNS updated: {}.", current_dns_label(&guard.state, guard.lang))
                                    }
                                    .into(),
                                );
                            }
                            Err(e) => {
                                guard.state = prev;
                                app.set_custom_dns_feedback(e.into());
                            }
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    // DNS Live 23-Provider Speed Race
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_dns_run_race(move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_dns_racing(true);
            app.set_dns_race_summary("".into());
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let results = benchmark_all_dns(2500);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        guard.bench_map.clear();
                        let ok_cnt = results.iter().filter(|r| r.ok).count();
                        let best = select_best_dns(&results).cloned();
                        for r in results {
                            guard.bench_map.insert(r.profile.clone(), r);
                        }
                        guard.sort_mode = DnsSortMode::Fastest;
                        app.set_dns_sort("fastest".into());
                        if let Some(b) = best {
                            let pname = find_provider(&b.profile)
                                .map(|p| p.name)
                                .unwrap_or(&b.profile);
                            app.set_dns_race_summary(
                                if guard.lang.is_tr() {
                                    format!(
                                        "{ok_cnt}/23 sunucu yanıt verdi · En hızlı: {pname} ({} ms DoH, {} ms CDN).",
                                        b.doh_ms, b.cdn_tcp_ms
                                    )
                                } else {
                                    format!(
                                        "{ok_cnt}/23 servers answered · Fastest: {pname} ({} ms DoH, {} ms CDN).",
                                        b.doh_ms, b.cdn_tcp_ms
                                    )
                                }
                                .into(),
                            );
                        }
                        sync_dns_model(&app, &guard);
                        app.set_dns_racing(false);
                    }
                });
            });
        });
    }

    // DNS Custom URL Apply & Clear
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_dns_apply_custom(move |url, boot| {
            let Some(app) = weak.upgrade() else { return };
            let url_s = url.trim().to_string();
            let boot_s = boot.trim().to_string();
            let (mut st, lang) = {
                let guard = sh.lock().unwrap();
                (guard.state.clone(), guard.lang)
            };
            if validate_custom_doh_url(&url_s).is_none() {
                app.set_custom_dns_feedback(
                    if lang.is_tr() {
                        "Geçersiz URL. 'https://' ile başlayan geçerli bir DoH adresi gir."
                    } else {
                        "Invalid URL. Enter a valid HTTPS DoH address starting with 'https://'."
                    }
                    .into(),
                );
                return;
            }
            if !boot_s.is_empty() && !validate_ipv4(&boot_s) {
                app.set_custom_dns_feedback(
                    if lang.is_tr() {
                        "Geçersiz Bootstrap IPv4 adresi (ör. 45.90.28.0)."
                    } else {
                        "Invalid Bootstrap IPv4 address (e.g. 45.90.28.0)."
                    }
                    .into(),
                );
                return;
            }
            app.set_busy(true);
            st.dns = true;
            st.dns_url = url_s;
            st.dns_bootstrap = boot_s;
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        match res {
                            Ok(()) => {
                                guard.state = st;
                                app.set_custom_dns_feedback(
                                    if guard.lang.is_tr() {
                                        "Özel şifreli DNS kaydedildi ve uygulandı."
                                    } else {
                                        "Custom encrypted DNS saved and applied."
                                    }
                                    .into(),
                                );
                            }
                            Err(e) => app.set_custom_dns_feedback(e.into()),
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_dns_clear_custom(move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_busy(true);
            let (mut st, lang) = {
                let guard = sh.lock().unwrap();
                (guard.state.clone(), guard.lang)
            };
            st.dns_url.clear();
            st.dns_bootstrap.clear();
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        if res.is_ok() {
                            guard.state = st;
                            app.set_custom_dns_url("".into());
                            app.set_custom_dns_bootstrap("".into());
                            app.set_custom_dns_feedback("".into());
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    // Instant Site Test
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_run_site_test(move |raw| {
            let Some(app) = weak.upgrade() else { return };
            app.set_site_testing(true);
            let input = raw.to_string();
            let lang = sh.lock().unwrap().lang;
            let weak_bg = weak.clone();
            std::thread::spawn(move || {
                let rep = test_single_site(&input);
                let (title, detail, meta, tone) = format_site_report(&rep, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        app.set_site_has_result(true);
                        app.set_site_result_title(title.into());
                        app.set_site_result_detail(detail.into());
                        app.set_site_result_meta(meta.into());
                        app.set_site_result_tone(tone);
                        app.set_site_testing(false);
                    }
                });
            });
        });
    }

    // Site Lists: Set mode, Add, Remove, Bank Pack
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_list_set_mode(move |mode| {
            let Some(app) = weak.upgrade() else { return };
            app.set_busy(true);
            let (mut st, lang) = {
                let guard = sh.lock().unwrap();
                (guard.state.clone(), guard.lang)
            };
            st.list_mode = mode.to_string();
            st.normalize();
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        if res.is_ok() {
                            guard.state = st;
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_list_add_domain(move |raw| {
            let Some(app) = weak.upgrade() else { return };
            let lang = sh.lock().unwrap().lang;
            let Some(host) = normalize_hostname(&raw) else {
                app.set_list_feedback(
                    if lang.is_tr() { "Geçersiz alan adı." } else { "Invalid domain name." }.into(),
                );
                return;
            };
            app.set_busy(true);
            let mut st = sh.lock().unwrap().state.clone();
            if st.list_mode == "all" {
                st.list_mode = "exclude".into();
            }
            if st.list_mode == "include" {
                st.include.push(host.clone());
            } else {
                st.exclude.push(host.clone());
            }
            st.normalize();
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        if res.is_ok() {
                            guard.state = st;
                            app.set_list_feedback(
                                if guard.lang.is_tr() {
                                    format!("{host} listeye eklendi.")
                                } else {
                                    format!("Added {host}.")
                                }
                                .into(),
                            );
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_list_remove_domain(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            app.set_busy(true);
            let (mut st, lang) = {
                let guard = sh.lock().unwrap();
                (guard.state.clone(), guard.lang)
            };
            let i = idx as usize;
            if st.list_mode == "include" {
                if i < st.include.len() {
                    st.include.remove(i);
                }
            } else if i < st.exclude.len() {
                st.exclude.remove(i);
            }
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        if res.is_ok() {
                            guard.state = st;
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_list_add_bank_pack(move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_busy(true);
            let (mut st, lang) = {
                let guard = sh.lock().unwrap();
                (guard.state.clone(), guard.lang)
            };
            st.list_mode = "exclude".into();
            for &d in TURKISH_BANKING_EDEVLET_PACK {
                st.exclude.push(d.to_string());
            }
            st.normalize();
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        if res.is_ok() {
                            guard.state = st;
                            app.set_list_feedback(
                                if guard.lang.is_tr() {
                                    "Türk bankaları ve e-Devlet hariç tutma listesine eklendi."
                                } else {
                                    "Turkish banking & e-Devlet domains added to exclusions."
                                }
                                .into(),
                            );
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    // Diagnostics & Repairs
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_run_diagnostics(move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_running_diag(true);
            app.set_diag_feedback("".into());
            let (st, lang) = {
                let guard = sh.lock().unwrap();
                (guard.state.clone(), guard.lang)
            };
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let rep = run_full_diagnostics(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        guard.last_diag_clipboard = rep.clipboard_text;
                        guard.last_repairs = rep.items.iter().map(|i| i.repair.clone()).collect();
                        let cards: Vec<DiagCardData> = rep
                            .items
                            .iter()
                            .enumerate()
                            .map(|(idx, it)| DiagCardData {
                                title: it.title.clone().into(),
                                detail: it.detail.clone().into(),
                                severity: match it.severity {
                                    DiagSeverity::Ok => 0,
                                    DiagSeverity::Warn => 1,
                                    DiagSeverity::Error => 2,
                                    DiagSeverity::Info => 3,
                                },
                                has_repair: it.repair != RepairAction::None,
                                repair_label: it.repair_label.clone().into(),
                                repair_idx: idx as i32,
                            })
                            .collect();
                        app.set_diag_items(Rc::new(VecModel::from(cards)).into());
                        app.set_running_diag(false);
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_copy_diag_report(move || {
            if let Some(app) = weak.upgrade() {
                let guard = sh.lock().unwrap();
                if win_native::copy_to_clipboard(&guard.last_diag_clipboard) {
                    app.set_diag_feedback(
                        if guard.lang.is_tr() {
                            "Anonim tanılama raporu panoya kopyalandı."
                        } else {
                            "Anonymized diagnostics report copied to clipboard."
                        }
                        .into(),
                    );
                }
            }
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_run_repair(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            let (action, lang) = {
                let guard = sh.lock().unwrap();
                (
                    guard.last_repairs.get(idx as usize).cloned().unwrap_or(RepairAction::None),
                    guard.lang,
                )
            };
            if action == RepairAction::OpenHostsFile {
                open_hosts_in_notepad();
                return;
            }
            app.set_busy(true);
            let weak_bg = weak.clone();
            std::thread::spawn(move || {
                let res = match action {
                    RepairAction::FixWindowsDoh(ips) => repair_windows_doh_bypass(&ips),
                    RepairAction::StopConflictingDpi(names) => stop_conflicting_dpi_tools(&names),
                    RepairAction::FixTcpAutoTuning => repair_tcp_autotuning(),
                    RepairAction::FixRss => repair_rss(),
                    _ => Ok(()),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        match res {
                            Ok(()) => app.set_diag_feedback(
                                if lang.is_tr() {
                                    "Onarım uygulandı. Doğrulamak için tanılamayı tekrar çalıştırabilirsin."
                                } else {
                                    "Repair applied. Run diagnostics again to confirm."
                                }
                                .into(),
                            ),
                            Err(e) => app.set_diag_feedback(e.into()),
                        }
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    // Advanced Strategy & v2.0 Toggles
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_select_strategy(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            let (prev, st, lang) = {
                let mut guard = sh.lock().unwrap();
                let prev = guard.state.clone();
                guard.state.strategy = idx as usize;
                guard.state.ttl = 0;
                guard.state.manual_strategy = true;
                guard.state.normalize();
                sync_strategy_model(&app, &guard.state, guard.lang);
                app.set_manual_strategy(true);
                (prev, guard.state.clone(), guard.lang)
            };
            app.set_busy(true);
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        match res {
                            Ok(()) => {
                                guard.state = st;
                                app.set_ttl_text("0".into());
                                app.set_adv_feedback(
                                    if guard.lang.is_tr() { "Yöntem uygulandı." } else { "Strategy applied." }.into(),
                                );
                            }
                            Err(e) => {
                                guard.state = prev;
                                app.set_adv_feedback(e.into());
                            }
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_reset_auto_strategy(move || {
            if let Some(app) = weak.upgrade() {
                let mut guard = sh.lock().unwrap();
                guard.state.manual_strategy = false;
                let _ = guard.state.save(&active_state_file());
                sync_ui_from_state(&app, &guard);
                app.set_adv_feedback(
                    if guard.lang.is_tr() {
                        "Otomatik ölçüm moduna dönüldü."
                    } else {
                        "Returned to automatic strategy selection."
                    }
                    .into(),
                );
            }
        });
    }

    macro_rules! wire_bool_toggle {
        ($method:ident, $setter:ident, $field:ident) => {{
            let weak = ui.as_weak();
            let sh = shared.clone();
            ui.$method(move || {
                let Some(app) = weak.upgrade() else { return };
                let (prev, st, lang) = {
                    let mut guard = sh.lock().unwrap();
                    let prev = guard.state.clone();
                    guard.state.$field = !guard.state.$field;
                    app.$setter(guard.state.$field);
                    (prev, guard.state.clone(), guard.lang)
                };
                app.set_busy(true);
                let weak_bg = weak.clone();
                let sh_bg = sh.clone();
                std::thread::spawn(move || {
                    let res = apply_active_config(&st, lang);
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak_bg.upgrade() {
                            let mut guard = sh_bg.lock().unwrap();
                            if res.is_ok() {
                                guard.state = st;
                            } else {
                                guard.state = prev;
                            }
                            sync_ui_from_state(&app, &guard);
                            app.set_busy(false);
                        }
                    });
                });
            });
        }};
    }
    wire_bool_toggle!(on_toggle_quic, set_quic_enabled, quic);
    wire_bool_toggle!(on_toggle_md5sig, set_fake_md5sig, fake_md5sig);
    wire_bool_toggle!(on_toggle_split_multi, set_split_multi, split_multi);
    wire_bool_toggle!(on_toggle_http_hostcase, set_http_hostcase, http_hostcase);

    // Apply custom fake_sni & TTL
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_apply_advanced_extras(move |sni, ttl_str| {
            let Some(app) = weak.upgrade() else { return };
            let sni_s = sni.trim().to_string();
            let (mut st, lang) = {
                let guard = sh.lock().unwrap();
                (guard.state.clone(), guard.lang)
            };
            if !sni_s.is_empty() && !is_valid_fake_sni(&sni_s) {
                app.set_adv_feedback(
                    if lang.is_tr() {
                        "Geçersiz sahte SNI alan adı (ör. www.cloudflare.com)."
                    } else {
                        "Invalid decoy SNI hostname (e.g. www.cloudflare.com)."
                    }
                    .into(),
                );
                return;
            }
            let ttl_val: u8 = match ttl_str.trim().parse::<u8>() {
                Ok(v) if v <= 64 => v,
                _ => {
                    app.set_adv_feedback(
                        if lang.is_tr() { "TTL 0 ile 64 arasında olmalıdır." } else { "TTL must be between 0 and 64." }.into(),
                    );
                    return;
                }
            };
            app.set_busy(true);
            st.fake_sni = sni_s;
            st.ttl = ttl_val;
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = apply_active_config(&st, lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        match res {
                            Ok(()) => {
                                guard.state = st;
                                app.set_adv_feedback(
                                    if guard.lang.is_tr() { "Gelişmiş ayarlar uygulandı." } else { "Advanced settings applied." }.into(),
                                );
                            }
                            Err(e) => app.set_adv_feedback(e.into()),
                        }
                        sync_ui_from_state(&app, &guard);
                        app.set_busy(false);
                    }
                });
            });
        });
    }

    // Embedded Temporary Manual Mode
    {
        let weak = ui.as_weak();
        ui.on_toggle_manual_verbose(move || {
            if let Some(app) = weak.upgrade() {
                app.set_manual_verbose(!app.get_manual_verbose());
            }
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_toggle_manual_mode(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut guard = sh.lock().unwrap();
            if let Some(mut handle) = guard.manual_handle.take() {
                handle.stop();
                app.set_manual_running(false);
                sync_ui_from_state(&app, &guard);
                return;
            }
            let verbose = app.get_manual_verbose();
            let st_clone = guard.state.clone();
            guard.manual_log_buf.clear();
            let weak_log = weak.clone();
            let sh_log = sh.clone();
            match ManualEngineHandle::start(&st_clone, verbose, move |line| {
                let mut g = sh_log.lock().unwrap();
                if g.manual_log_buf.len() > 28 * 1024 {
                    let cut = g.manual_log_buf.len() / 2;
                    g.manual_log_buf.drain(..cut);
                }
                g.manual_log_buf.push_str(&line);
                g.manual_log_buf.push('\n');
                let snapshot = g.manual_log_buf.clone();
                drop(g);
                let w = weak_log.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = w.upgrade() {
                        app.set_log_content(snapshot.into());
                    }
                });
            }) {
                Ok(handle) => {
                    guard.manual_handle = Some(handle);
                    app.set_manual_running(true);
                    sync_ui_from_state(&app, &guard);
                }
                Err(e) => {
                    app.set_copy_feedback(e.into());
                }
            }
        });
    }

    // Service Log Filter, Refresh & Copy
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_filter_logs(move |q| {
            if let Some(app) = weak.upgrade() {
                let guard = sh.lock().unwrap();
                let raw = if guard.manual_handle.is_some() {
                    guard.manual_log_buf.clone()
                } else {
                    read_service_log()
                };
                app.set_log_content(filter_log_text(&raw, q.as_str()).into());
            }
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_refresh_logs(move || {
            if let Some(app) = weak.upgrade() {
                let guard = sh.lock().unwrap();
                if guard.manual_handle.is_none() {
                    let q = app.get_log_search();
                    app.set_log_content(filter_log_text(&read_service_log(), q.as_str()).into());
                }
            }
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_copy_logs(move || {
            if let Some(app) = weak.upgrade() {
                let text = app.get_log_content();
                let tr = sh.lock().unwrap().lang.is_tr();
                let ok = win_native::copy_to_clipboard(text.as_str());
                app.set_copy_feedback(
                    if ok {
                        if tr { "Günlük panoya kopyalandı." } else { "Log copied to clipboard." }
                    } else if tr {
                        "Pano erişimi başarısız oldu."
                    } else {
                        "Clipboard access failed."
                    }
                    .into(),
                );
            }
        });
    }

    // Language switch
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_set_lang_pref(move |pref| {
            if let Some(app) = weak.upgrade() {
                let mut guard = sh.lock().unwrap();
                guard.state.lang = pref.to_string();
                guard.state.normalize();
                guard.lang = Lang::resolve(&guard.state.lang);
                let _ = guard.state.save(&active_state_file());
                sync_ui_from_state(&app, &guard);
            }
        });
    }

    // Launch optional unelevated Win32 Tray
    ui.on_launch_tray(move || {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg("--tray").spawn();
        }
    });

    // Check & Install Updates (dedicated update_checking flag so other controls stay responsive)
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_check_updates(move || {
            let Some(app) = weak.upgrade() else { return };
            let lang = sh.lock().unwrap().lang;
            app.set_update_checking(true);
            app.set_update_status(
                if lang.is_tr() { "Güncellemeler denetleniyor..." } else { "Checking for updates..." }.into(),
            );
            let weak_bg = weak.clone();
            let sh_bg = sh.clone();
            std::thread::spawn(move || {
                let res = check_for_update();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        let mut guard = sh_bg.lock().unwrap();
                        let tr = guard.lang.is_tr();
                        match res {
                            Ok(info) if info.is_newer => {
                                app.set_update_available(info.setup_url.is_some());
                                app.set_update_status(
                                    if tr {
                                        format!("Yeni sürüm hazır: v{} (mevcut: v{}).", info.latest_version, info.current_version)
                                    } else {
                                        format!("New version available: v{} (current: v{}).", info.latest_version, info.current_version)
                                    }
                                    .into(),
                                );
                                guard.last_update = Some(info);
                            }
                            Ok(info) => {
                                app.set_update_available(false);
                                app.set_update_status(
                                    if tr {
                                        format!("Güncelsin (v{}).", info.current_version)
                                    } else {
                                        format!("You are up to date (v{}).", info.current_version)
                                    }
                                    .into(),
                                );
                            }
                            Err(e) => {
                                app.set_update_available(false);
                                app.set_update_status(e.into());
                            }
                        }
                        app.set_update_checking(false);
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_install_update(move || {
            let Some(app) = weak.upgrade() else { return };
            let info = sh.lock().unwrap().last_update.clone();
            let Some(info) = info else { return };
            let lang = sh.lock().unwrap().lang;
            app.set_busy(true);
            app.set_update_status(
                if lang.is_tr() {
                    "Güncelleme indiriliyor ve SHA-256 doğrulanıyor..."
                } else {
                    "Downloading update and verifying SHA-256..."
                }
                .into(),
            );
            let weak_bg = weak.clone();
            std::thread::spawn(move || {
                let res = download_and_install_update(&info);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_bg.upgrade() {
                        match res {
                            Ok(()) => {
                                let _ = app.hide();
                                let _ = slint::quit_event_loop();
                            }
                            Err(e) => {
                                app.set_update_status(e.into());
                                app.set_busy(false);
                            }
                        }
                    }
                });
            });
        });
    }

    // Speed Test callbacks
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_start_speed_test(move || {
            let Some(app) = weak.upgrade() else { return };
            if app.get_speed_running() {
                return;
            }
            let via_ghostdpi = app.get_service_running() || app.get_manual_running();
            let cancel = Arc::new(AtomicBool::new(false));
            {
                let mut guard = sh.lock().unwrap();
                if let Some(prev) = guard.speed_cancel.replace(cancel.clone()) {
                    prev.store(true, Ordering::SeqCst);
                }
            }

            app.set_speed_running(true);
            app.set_speed_phase("discovering".into());
            app.set_speed_progress(0.03);
            app.set_speed_live_value("...".into());
            app.set_speed_live_unit("Mbps".into());
            app.set_speed_ping_text("—".into());
            app.set_speed_jitter_text("—".into());
            app.set_speed_download_text("—".into());
            app.set_speed_upload_text("—".into());
            app.set_speed_server_label("".into());
            app.set_speed_isp_label("".into());
            app.set_speed_via_ghostdpi(via_ghostdpi);
            app.set_speed_error("".into());

            let weak_bg = weak.clone();
            std::thread::spawn(move || {
                let apply_update = |app: &AppWindow, upd: &SpeedTestUpdate| {
                    let phase_str = match upd.phase {
                        SpeedTestPhase::Idle => "idle",
                        SpeedTestPhase::Discovering => "discovering",
                        SpeedTestPhase::Ping => "ping",
                        SpeedTestPhase::Download => "download",
                        SpeedTestPhase::Upload => "upload",
                        SpeedTestPhase::Done => "done",
                        SpeedTestPhase::Cancelled => "cancelled",
                        SpeedTestPhase::Error => "error",
                    };
                    let running = matches!(
                        upd.phase,
                        SpeedTestPhase::Discovering
                            | SpeedTestPhase::Ping
                            | SpeedTestPhase::Download
                            | SpeedTestPhase::Upload
                    );
                    app.set_speed_running(running);
                    app.set_speed_phase(phase_str.into());
                    app.set_speed_progress(upd.progress);
                    app.set_speed_via_ghostdpi(upd.via_ghostdpi);
                    if !upd.server_label.is_empty() {
                        app.set_speed_server_label(upd.server_label.clone().into());
                    }
                    if !upd.isp_label.is_empty() {
                        app.set_speed_isp_label(upd.isp_label.clone().into());
                    }
                    if upd.ping_ms > 0.0 {
                        app.set_speed_ping_text(format!("{:.1}", upd.ping_ms).into());
                    }
                    if upd.jitter_ms > 0.0 {
                        app.set_speed_jitter_text(format!("{:.1}", upd.jitter_ms).into());
                    } else if upd.ping_ms > 0.0 && !matches!(upd.phase, SpeedTestPhase::Ping) {
                        app.set_speed_jitter_text("0.0".into());
                    }
                    if upd.download_mbps > 0.0 {
                        app.set_speed_download_text(format!("{:.1}", upd.download_mbps).into());
                    }
                    if upd.upload_mbps > 0.0 {
                        app.set_speed_upload_text(format!("{:.1}", upd.upload_mbps).into());
                    }
                    match upd.phase {
                        SpeedTestPhase::Ping => {
                            if upd.ping_ms > 0.0 {
                                app.set_speed_live_value(format!("{:.1}", upd.ping_ms).into());
                            } else {
                                app.set_speed_live_value("...".into());
                            }
                            app.set_speed_live_unit("ms".into());
                        }
                        SpeedTestPhase::Download | SpeedTestPhase::Upload => {
                            if upd.live_mbps > 0.0 {
                                app.set_speed_live_value(format!("{:.1}", upd.live_mbps).into());
                            } else {
                                app.set_speed_live_value("0.0".into());
                            }
                            app.set_speed_live_unit("Mbps".into());
                        }
                        SpeedTestPhase::Done => {
                            app.set_speed_live_value(format!("{:.1}", upd.download_mbps).into());
                            app.set_speed_live_unit("Mbps".into());
                        }
                        SpeedTestPhase::Cancelled | SpeedTestPhase::Error => {
                            if upd.download_mbps > 0.0 {
                                app.set_speed_live_value(format!("{:.1}", upd.download_mbps).into());
                            } else {
                                app.set_speed_live_value("—".into());
                            }
                            app.set_speed_live_unit("Mbps".into());
                        }
                        _ => {}
                    }
                    app.set_speed_error(upd.error.clone().into());
                };

                let _ = run_speed_test(via_ghostdpi, cancel, move |upd| {
                    let w = weak_bg.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = w.upgrade() {
                            apply_update(&app, &upd);
                        }
                    });
                });
            });
        });
    }

    {
        let sh = shared.clone();
        ui.on_cancel_speed_test(move || {
            if let Some(flag) = sh.lock().unwrap().speed_cancel.as_ref() {
                flag.store(true, Ordering::SeqCst);
            }
        });
    }

    // Uninstall
    {
        let weak = ui.as_weak();
        let sh = shared.clone();
        ui.on_uninstall_app(move || {
            if uninstall_via_inno_if_present() {
                if let Some(app) = weak.upgrade() {
                    let _ = app.hide();
                }
                let _ = slint::quit_event_loop();
                return;
            }
            remove_installation();
            if let Some(app) = weak.upgrade() {
                let guard = sh.lock().unwrap();
                sync_ui_from_state(&app, &guard);
                app.set_status_banner(
                    if guard.lang.is_tr() {
                        "GhostDPI hizmeti kaldırıldı."
                    } else {
                        "GhostDPI service removed."
                    }
                    .into(),
                );
            }
        });
    }

    // Apply #060606 dark titlebar + crisp embedded multi-res .ico immediately on first paint
    let chrome_timer = slint::Timer::default();
    let weak_chrome = ui.as_weak();
    let map_dims_chrome = last_map_dims.clone();
    chrome_timer.start(
        slint::TimerMode::SingleShot,
        std::time::Duration::from_millis(4),
        move || {
            win_native::apply_dark_titlebar();
            if let Some(app) = weak_chrome.upgrade() {
                sync_world_map(&app, &map_dims_chrome);
            }
        },
    );

    // First-paint timer: capture optional headless screenshot/report after exact 1:1 map & layout settle
    let init_timer = slint::Timer::default();
    let weak_init = ui.as_weak();
    let map_dims_init = last_map_dims.clone();
    let shot_clone = screenshot_path.clone();
    let rpt_clone = report_path.clone();
    init_timer.start(
        slint::TimerMode::SingleShot,
        std::time::Duration::from_millis(40),
        move || {
            win_native::apply_dark_titlebar();
            let cold_ms = start_t.elapsed().as_millis();
            let (priv_mb, ws_mb) = win_native::memory_mb();
            if let Some(app) = weak_init.upgrade() {
                sync_world_map(&app, &map_dims_init);
                app.set_ui_ram_label(
                    format!("UI {:.1} MB · {} ms", priv_mb, cold_ms).into(),
                );
                if let Some(ref shot) = shot_clone {
                    if let Ok(buf) = app.window().take_snapshot() {
                        let _ = win_native::write_rgba_png(
                            shot,
                            buf.width(),
                            buf.height(),
                            buf.as_bytes(),
                        );
                    }
                }
                if let Some(ref rpt) = rpt_clone {
                    let body = format!(
                        "cold_start_ms={cold_ms}\nprivate_mb={priv_mb:.2}\nworking_set_mb={ws_mb:.2}\n"
                    );
                    let _ = std::fs::write(rpt, body);
                    let _ = app.hide();
                    let _ = slint::quit_event_loop();
                } else if shot_clone.is_some() {
                    let _ = app.hide();
                    let _ = slint::quit_event_loop();
                }
            }
        },
    );

    // Lightweight 2.5s telemetry refresh while window stays open (0 MB once closed!)
    let poll_timer = slint::Timer::default();
    let weak_poll = ui.as_weak();
    let sh_poll = shared.clone();
    poll_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(2500),
        move || {
            if let Some(app) = weak_poll.upgrade() {
                if !app.get_busy() {
                    let guard = sh_poll.lock().unwrap();
                    let tel = get_engine_telemetry();
                    app.set_service_installed(tel.service_state != ServiceState::NotInstalled);
                    app.set_service_running(tel.service_state == ServiceState::Running);
                    app.set_manual_running(tel.manual_running || guard.manual_handle.is_some());
                    app.set_engine_ram_label(
                        format_engine_ram_label(&tel, guard.manual_handle.is_some(), guard.lang)
                            .into(),
                    );
                    let (priv_mb, _) = win_native::memory_mb();
                    app.set_ui_ram_label(format!("UI {:.1} MB · Zero WebView2", priv_mb).into());
                }
            }
        },
    );

    // Paced 30 FPS animation clock for orbiting Artapa emerald rims & pulsing status LEDs,
    // plus cheap dimension check so resizing keeps the halftone world map 1:1 razor-sharp.
    let anim_timer = slint::Timer::default();
    if screenshot_path.is_none() && report_path.is_none() {
        let weak_anim = ui.as_weak();
        let map_dims_anim = last_map_dims.clone();
        let anim_t0 = Instant::now();
        let mut tick_count: u32 = 0;
        anim_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(33),
            move || {
                if let Some(app) = weak_anim.upgrade() {
                    if app.window().is_visible() && !app.window().is_minimized() {
                        let secs = anim_t0.elapsed().as_secs_f32();
                        let orbit = (secs * 75.0) % 360.0;
                        let pulse = 0.5 + 0.5 * (secs * (std::f32::consts::TAU / 2.4)).sin();
                        let theme = app.global::<Theme>();
                        theme.set_orbit_deg(orbit);
                        theme.set_pulse_phase(pulse);
                        tick_count = tick_count.wrapping_add(1);
                        if tick_count % 3 == 0 {
                            sync_world_map(&app, &map_dims_anim);
                        }
                    }
                }
            },
        );
    }

    if start_diag {
        ui.invoke_run_diagnostics();
    }

    ui.run()?;
    // Cleanly stop active speed test & embedded manual engine on window exit.
    if let Some(flag) = shared.lock().unwrap().speed_cancel.take() {
        flag.store(true, Ordering::SeqCst);
    }
    if let Some(mut handle) = shared.lock().unwrap().manual_handle.take() {
        handle.stop();
    }
    Ok(())
}
