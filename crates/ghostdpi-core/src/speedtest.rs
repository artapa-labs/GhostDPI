use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const FAST_DISCOVERY_HOST: &str = "api.fast.com";
const FAST_DISCOVERY_PATH: &str =
    "/netflix/speedtest/v2?https=true&token=YXNkZmFzZGxmbnNkYWZoYXNkZmhrYWxm&urlCount=4";
const CF_HOST: &str = "speed.cloudflare.com";
const CF_PING_PATH: &str = "/__down?bytes=0";
const CF_DOWN_PATH: &str = "/__down?bytes=15000000";
const CF_UP_PATH: &str = "/__up";

const DOWNLOAD_STREAMS: usize = 4;
const UPLOAD_STREAMS: usize = 3;
const DOWNLOAD_DURATION: Duration = Duration::from_millis(6500);
const UPLOAD_DURATION: Duration = Duration::from_millis(5000);
const RAMP_DISCARD: Duration = Duration::from_millis(700);
const TICK_INTERVAL: Duration = Duration::from_millis(120);
const FAST_DOWNLOAD_RANGE_END: u64 = 8 * 1024 * 1024 - 1; // 8 MB chunks per GET
const UPLOAD_CHUNK_TOTAL: usize = 1024 * 1024; // 1 MB per POST for steady multi-cycle upload
const IO_SLICE_BYTES: usize = 64 * 1024; // 64 KB streaming chunks

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHttpsUrl {
    pub host: String,
    pub port: u16,
    pub path_and_query: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FastDiscovery {
    pub urls: Vec<String>,
    pub server_city: String,
    pub server_country: String,
    pub client_isp: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedTestPhase {
    Idle,
    Discovering,
    Ping,
    Download,
    Upload,
    Done,
    Cancelled,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedTestUpdate {
    pub phase: SpeedTestPhase,
    pub progress: f32,
    pub live_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub server_label: String,
    pub isp_label: String,
    pub provider: String,
    pub via_ghostdpi: bool,
    pub error: String,
}

impl Default for SpeedTestUpdate {
    fn default() -> Self {
        Self {
            phase: SpeedTestPhase::Idle,
            progress: 0.0,
            live_mbps: 0.0,
            ping_ms: 0.0,
            jitter_ms: 0.0,
            download_mbps: 0.0,
            upload_mbps: 0.0,
            server_label: String::new(),
            isp_label: String::new(),
            provider: String::new(),
            via_ghostdpi: false,
            error: String::new(),
        }
    }
}

fn is_trusted_speed_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == CF_HOST || h.ends_with(".oca.nflxvideo.net") || h.ends_with(".nflxvideo.net")
}

pub fn parse_trusted_speed_url(url: &str) -> Option<ParsedHttpsUrl> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed.bytes().any(|b| b <= 0x20 || b == 0x7F)
    {
        return None;
    }
    let rest = trimmed.strip_prefix("https://")?;
    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() => {
            let parsed_port = p.parse::<u16>().ok()?;
            if parsed_port == 0 {
                return None;
            }
            (h, parsed_port)
        }
        _ => (authority, 443),
    };
    if !is_trusted_speed_host(host) {
        return None;
    }
    Some(ParsedHttpsUrl {
        host: host.to_string(),
        port,
        path_and_query: path_and_query.to_string(),
    })
}

pub fn build_fast_range_url(base_url: &str, start: u64, end: u64) -> Option<String> {
    let parsed = parse_trusted_speed_url(base_url)?;
    let (path, query) = match parsed.path_and_query.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (parsed.path_and_query.as_str(), None),
    };
    let clean_path = if let Some(idx) = path.find("/range/") {
        &path[..idx]
    } else {
        path.trim_end_matches('/')
    };
    let new_path = format!("{clean_path}/range/{start}-{end}");
    let port_part = if parsed.port == 443 {
        String::new()
    } else {
        format!(":{}", parsed.port)
    };
    let full = match query {
        Some(q) => format!("https://{}{port_part}{new_path}?{q}", parsed.host),
        None => format!("https://{}{port_part}{new_path}", parsed.host),
    };
    Some(full)
}

#[derive(Deserialize)]
struct RawFastDiscovery {
    client: Option<RawFastClient>,
    targets: Option<Vec<RawFastTarget>>,
}

#[derive(Deserialize)]
struct RawFastClient {
    isp: Option<String>,
}

#[derive(Deserialize)]
struct RawFastTarget {
    url: Option<String>,
    location: Option<RawFastLocation>,
}

#[derive(Deserialize)]
struct RawFastLocation {
    city: Option<String>,
    country: Option<String>,
}

fn fast_target_isp_bucket(url: &str) -> Option<String> {
    let parsed = parse_trusted_speed_url(url)?;
    let first_label = parsed.host.split('.').next()?.to_ascii_lowercase();
    let mut parts = first_label.splitn(3, '-');
    let _ip_ver = parts.next()?;
    let _cache = parts.next()?;
    let tail = parts.next()?;
    tail.split_once('-')
        .map(|(_, isp)| isp.to_string())
        .or_else(|| Some(tail.to_string()))
}

pub fn parse_fast_discovery_json(body: &str) -> Option<FastDiscovery> {
    let raw: RawFastDiscovery = serde_json::from_str(body).ok()?;
    let client_isp = raw
        .client
        .and_then(|c| c.isp)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let mut urls = Vec::new();
    let mut primary_isp: Option<String> = None;
    let mut server_city = String::new();
    let mut server_country = String::new();

    for target in raw.targets.unwrap_or_default() {
        let Some(url) = target.url else { continue };
        if parse_trusted_speed_url(&url).is_none() {
            continue;
        }
        let bucket = fast_target_isp_bucket(&url);
        if urls.is_empty() {
            primary_isp = bucket;
            if let Some(loc) = target.location {
                server_city = loc.city.unwrap_or_default().trim().to_string();
                server_country = loc.country.unwrap_or_default().trim().to_string();
            }
            urls.push(url);
        } else if primary_isp.is_none() || bucket == primary_isp {
            // Keep only additional nodes on the same on-net ISP so off-net peering nodes cannot throttle streams.
            urls.push(url);
        }
    }

    if urls.is_empty() {
        return None;
    }

    Some(FastDiscovery {
        urls,
        server_city,
        server_country,
        client_isp,
    })
}

pub fn extract_cf_ray_colo(header_val: &str) -> Option<String> {
    let (_, colo) = header_val.trim().rsplit_once('-')?;
    let clean = colo.trim().to_ascii_uppercase();
    if clean.len() == 3 && clean.bytes().all(|b| b.is_ascii_uppercase()) {
        Some(clean)
    } else {
        None
    }
}

pub fn compute_ping_and_jitter(samples_ms: &[f64]) -> (f64, f64) {
    let valid: Vec<f64> = samples_ms
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    if valid.is_empty() {
        return (0.0, 0.0);
    }
    let min_ms = valid.iter().copied().fold(f64::INFINITY, f64::min);
    if valid.len() < 2 {
        return (min_ms, 0.0);
    }
    let diff_sum: f64 = valid.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
    let jitter = diff_sum / ((valid.len() - 1) as f64);
    (min_ms, jitter)
}

pub fn compute_mbps(bytes: u64, elapsed_secs: f64) -> f64 {
    if bytes == 0 || !elapsed_secs.is_finite() || elapsed_secs <= 0.05 {
        return 0.0;
    }
    (bytes as f64 * 8.0) / (elapsed_secs * 1_000_000.0)
}

fn format_fast_server_label(city: &str, country: &str) -> String {
    match (city.is_empty(), country.is_empty()) {
        (false, false) => format!("{city}, {country} · Fast.com"),
        (false, true) => format!("{city} · Fast.com"),
        (true, false) => format!("{country} · Fast.com"),
        (true, true) => "Fast.com".to_string(),
    }
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use crate::probe::wide;
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL,
        WINHTTP_PROTOCOL_FLAG_HTTP2, WINHTTP_QUERY_CUSTOM, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WinHttpWriteData,
    };

    struct WinHttpHandle(*mut core::ffi::c_void);
    impl Drop for WinHttpHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn open_session(timeout_ms: i32) -> Option<WinHttpHandle> {
        let ua = wide("GhostDPI/2.1 SpeedTest");
        unsafe {
            let h = WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
            if h.is_null() {
                return None;
            }
            WinHttpSetTimeouts(h, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
            let http2: u32 = WINHTTP_PROTOCOL_FLAG_HTTP2;
            WinHttpSetOption(
                h,
                WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL,
                (&http2 as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            Some(WinHttpHandle(h))
        }
    }

    fn connect_host(session: &WinHttpHandle, host: &str, port: u16) -> Option<WinHttpHandle> {
        let host_w = wide(host);
        unsafe {
            let c = WinHttpConnect(session.0, host_w.as_ptr(), port, 0);
            if c.is_null() {
                None
            } else {
                Some(WinHttpHandle(c))
            }
        }
    }

    fn query_status(req: &WinHttpHandle) -> Option<u32> {
        let mut status: u32 = 0;
        let mut sz: u32 = std::mem::size_of::<u32>() as u32;
        unsafe {
            if WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                (&mut status as *mut u32).cast(),
                &mut sz,
                std::ptr::null_mut(),
            ) != 0
            {
                Some(status)
            } else {
                None
            }
        }
    }

    fn query_custom_header(req: &WinHttpHandle, name: &str) -> Option<String> {
        let name_w = wide(name);
        let mut buf = vec![0u16; 128];
        let mut sz = (buf.len() * 2) as u32;
        unsafe {
            if WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_CUSTOM,
                name_w.as_ptr(),
                buf.as_mut_ptr().cast(),
                &mut sz,
                std::ptr::null_mut(),
            ) != 0
            {
                let chars = (sz as usize) / 2;
                return Some(String::from_utf16_lossy(&buf[..chars.min(buf.len())]));
            }
        }
        None
    }

    fn winhttp_get_text(host: &str, port: u16, path: &str, max_bytes: usize) -> Option<String> {
        let session = open_session(4500)?;
        let conn = connect_host(&session, host, port)?;
        let verb = wide("GET");
        let path_w = wide(path);
        let headers = wide("Accept: application/json\r\nCache-Control: no-store\r\n");

        unsafe {
            let req_ptr = WinHttpOpenRequest(
                conn.0,
                verb.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                WINHTTP_FLAG_SECURE,
            );
            if req_ptr.is_null() {
                return None;
            }
            let req = WinHttpHandle(req_ptr);
            let ok = WinHttpSendRequest(
                req.0,
                headers.as_ptr(),
                u32::MAX,
                std::ptr::null_mut(),
                0,
                0,
                0,
            ) != 0
                && WinHttpReceiveResponse(req.0, std::ptr::null_mut()) != 0;
            if !ok || query_status(&req) != Some(200) {
                return None;
            }

            let mut out = Vec::with_capacity(2048);
            let mut chunk = [0u8; 4096];
            loop {
                let mut got: u32 = 0;
                if WinHttpReadData(req.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut got)
                    == 0
                    || got == 0
                {
                    break;
                }
                if out.len().saturating_add(got as usize) > max_bytes {
                    break;
                }
                out.extend_from_slice(&chunk[..got as usize]);
            }
            String::from_utf8(out).ok()
        }
    }

    fn measure_ping_winhttp(
        target: &ParsedHttpsUrl,
        cancel: &AtomicBool,
        on_sample: &mut dyn FnMut(usize, usize, f64),
    ) -> Option<(f64, f64, Option<String>)> {
        let session = open_session(4500)?;
        let conn = connect_host(&session, &target.host, target.port)?;
        let verb = wide("GET");
        let path_w = wide(&target.path_and_query);
        let headers = wide("Cache-Control: no-store\r\n");

        let mut samples = Vec::with_capacity(8);
        let mut cf_colo: Option<String> = None;
        let total_measured = 8usize;

        // Attempt 0 warms TCP + TLS + HTTP/2; attempts 1..=8 time warm RTT.
        for attempt in 0..=total_measured {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let t0 = Instant::now();
            let ok = unsafe {
                let req_ptr = WinHttpOpenRequest(
                    conn.0,
                    verb.as_ptr(),
                    path_w.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    WINHTTP_FLAG_SECURE,
                );
                if req_ptr.is_null() {
                    return None;
                }
                let req = WinHttpHandle(req_ptr);
                let sent = WinHttpSendRequest(
                    req.0,
                    headers.as_ptr(),
                    u32::MAX,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                ) != 0
                    && WinHttpReceiveResponse(req.0, std::ptr::null_mut()) != 0;
                if !sent {
                    false
                } else {
                    let status = query_status(&req).unwrap_or(0);
                    if cf_colo.is_none() {
                        if let Some(ray) = query_custom_header(&req, "cf-ray") {
                            cf_colo = extract_cf_ray_colo(&ray);
                        }
                    }
                    let mut drain = [0u8; 512];
                    loop {
                        let mut got: u32 = 0;
                        if WinHttpReadData(
                            req.0,
                            drain.as_mut_ptr().cast(),
                            drain.len() as u32,
                            &mut got,
                        ) == 0
                            || got == 0
                        {
                            break;
                        }
                    }
                    status == 200 || status == 206
                }
            };

            if !ok {
                if attempt == 0 {
                    return None;
                }
                continue;
            }
            if attempt > 0 {
                let ms = (t0.elapsed().as_secs_f64() * 1000.0).max(0.5);
                samples.push(ms);
                let (cur_ping, _) = compute_ping_and_jitter(&samples);
                on_sample(attempt, total_measured, cur_ping);
            }
        }

        if samples.is_empty() {
            return None;
        }
        let (ping, jitter) = compute_ping_and_jitter(&samples);
        Some((ping, jitter, cf_colo))
    }

    fn run_download_phase(
        targets: &[ParsedHttpsUrl],
        cancel: &Arc<AtomicBool>,
        on_tick: &mut dyn FnMut(f32, f64),
    ) -> f64 {
        let bytes_total = Arc::new(AtomicU64::new(0));
        let phase_done = Arc::new(AtomicBool::new(false));
        let start = Instant::now();
        let deadline = start + DOWNLOAD_DURATION;

        std::thread::scope(|s| {
            for idx in 0..DOWNLOAD_STREAMS {
                let target = targets[idx % targets.len()].clone();
                let bytes = bytes_total.clone();
                let stop = phase_done.clone();
                let cancel_ref = cancel.clone();
                s.spawn(move || {
                    let Some(session) = open_session(6000) else {
                        return;
                    };
                    let Some(conn) = connect_host(&session, &target.host, target.port) else {
                        return;
                    };
                    let verb = wide("GET");
                    let path_w = wide(&target.path_and_query);
                    let headers = wide("Cache-Control: no-store\r\n");
                    let mut buf = vec![0u8; IO_SLICE_BYTES];

                    while Instant::now() < deadline
                        && !stop.load(Ordering::Relaxed)
                        && !cancel_ref.load(Ordering::Relaxed)
                    {
                        let req_ptr = unsafe {
                            WinHttpOpenRequest(
                                conn.0,
                                verb.as_ptr(),
                                path_w.as_ptr(),
                                std::ptr::null(),
                                std::ptr::null(),
                                std::ptr::null_mut(),
                                WINHTTP_FLAG_SECURE,
                            )
                        };
                        if req_ptr.is_null() {
                            break;
                        }
                        let req = WinHttpHandle(req_ptr);
                        let ok = unsafe {
                            WinHttpSendRequest(
                                req.0,
                                headers.as_ptr(),
                                u32::MAX,
                                std::ptr::null_mut(),
                                0,
                                0,
                                0,
                            ) != 0
                                && WinHttpReceiveResponse(req.0, std::ptr::null_mut()) != 0
                        };
                        if !ok {
                            std::thread::sleep(Duration::from_millis(40));
                            continue;
                        }
                        let status = query_status(&req).unwrap_or(0);
                        if status != 200 && status != 206 {
                            break;
                        }
                        loop {
                            if Instant::now() >= deadline
                                || stop.load(Ordering::Relaxed)
                                || cancel_ref.load(Ordering::Relaxed)
                            {
                                break;
                            }
                            let mut got: u32 = 0;
                            let read_ok = unsafe {
                                WinHttpReadData(
                                    req.0,
                                    buf.as_mut_ptr().cast(),
                                    buf.len() as u32,
                                    &mut got,
                                ) != 0
                            };
                            if !read_ok || got == 0 {
                                break;
                            }
                            bytes.fetch_add(got as u64, Ordering::Relaxed);
                        }
                    }
                });
            }

            let mut baseline: Option<(Instant, u64)> = None;
            let mut last_mbps = 0.0;
            while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(TICK_INTERVAL);
                let now = Instant::now();
                let total = bytes_total.load(Ordering::Relaxed);
                if baseline.is_none() && now.duration_since(start) >= RAMP_DISCARD {
                    baseline = Some((now, total));
                }
                let mbps = match baseline {
                    Some((b_t, b_bytes)) => compute_mbps(
                        total.saturating_sub(b_bytes),
                        now.duration_since(b_t).as_secs_f64(),
                    ),
                    None => compute_mbps(total, now.duration_since(start).as_secs_f64()),
                };
                if mbps > 0.0 {
                    last_mbps = mbps;
                }
                let frac = (now.duration_since(start).as_secs_f32()
                    / DOWNLOAD_DURATION.as_secs_f32())
                .clamp(0.0, 1.0);
                on_tick(frac, last_mbps);
            }
            phase_done.store(true, Ordering::Relaxed);

            let now = Instant::now();
            let total = bytes_total.load(Ordering::Relaxed);
            match baseline {
                Some((b_t, b_bytes)) => {
                    let trimmed = compute_mbps(
                        total.saturating_sub(b_bytes),
                        now.duration_since(b_t).as_secs_f64(),
                    );
                    if trimmed > 0.0 {
                        trimmed
                    } else {
                        compute_mbps(total, now.duration_since(start).as_secs_f64())
                    }
                }
                None => compute_mbps(total, now.duration_since(start).as_secs_f64()),
            }
        })
    }

    fn run_upload_phase(
        targets: &[ParsedHttpsUrl],
        cancel: &Arc<AtomicBool>,
        on_tick: &mut dyn FnMut(f32, f64),
    ) -> f64 {
        let bytes_total = Arc::new(AtomicU64::new(0));
        let phase_done = Arc::new(AtomicBool::new(false));
        let start = Instant::now();
        let deadline = start + UPLOAD_DURATION;
        let payload_slice = vec![0x5Au8; IO_SLICE_BYTES];

        std::thread::scope(|s| {
            for idx in 0..UPLOAD_STREAMS {
                let target = targets[idx % targets.len()].clone();
                let bytes = bytes_total.clone();
                let stop = phase_done.clone();
                let cancel_ref = cancel.clone();
                let slice_ref = &payload_slice;
                s.spawn(move || {
                    let Some(session) = open_session(6000) else {
                        return;
                    };
                    let Some(conn) = connect_host(&session, &target.host, target.port) else {
                        return;
                    };
                    let verb = wide("POST");
                    let path_w = wide(&target.path_and_query);
                    let headers =
                        wide("Content-Type: application/octet-stream\r\nCache-Control: no-store\r\n");

                    while Instant::now() < deadline
                        && !stop.load(Ordering::Relaxed)
                        && !cancel_ref.load(Ordering::Relaxed)
                    {
                        let req_ptr = unsafe {
                            WinHttpOpenRequest(
                                conn.0,
                                verb.as_ptr(),
                                path_w.as_ptr(),
                                std::ptr::null(),
                                std::ptr::null(),
                                std::ptr::null_mut(),
                                WINHTTP_FLAG_SECURE,
                            )
                        };
                        if req_ptr.is_null() {
                            break;
                        }
                        let req = WinHttpHandle(req_ptr);
                        let sent_head = unsafe {
                            WinHttpSendRequest(
                                req.0,
                                headers.as_ptr(),
                                u32::MAX,
                                std::ptr::null_mut(),
                                0,
                                UPLOAD_CHUNK_TOTAL as u32,
                                0,
                            ) != 0
                        };
                        if !sent_head {
                            std::thread::sleep(Duration::from_millis(40));
                            continue;
                        }

                        let mut remaining = UPLOAD_CHUNK_TOTAL;
                        let mut aborted = false;
                        while remaining > 0 {
                            if Instant::now() >= deadline
                                || stop.load(Ordering::Relaxed)
                                || cancel_ref.load(Ordering::Relaxed)
                            {
                                aborted = true;
                                break;
                            }
                            let to_write = remaining.min(slice_ref.len()) as u32;
                            let mut written: u32 = 0;
                            let ok = unsafe {
                                WinHttpWriteData(
                                    req.0,
                                    slice_ref.as_ptr().cast(),
                                    to_write,
                                    &mut written,
                                ) != 0
                            };
                            if !ok || written == 0 {
                                aborted = true;
                                break;
                            }
                            remaining = remaining.saturating_sub(written as usize);
                            bytes.fetch_add(written as u64, Ordering::Relaxed);
                        }

                        if !aborted {
                            let ok = unsafe {
                                WinHttpReceiveResponse(req.0, std::ptr::null_mut()) != 0
                            };
                            if ok {
                                let mut drain = [0u8; 512];
                                let mut got: u32 = 0;
                                unsafe {
                                    let _ = WinHttpReadData(
                                        req.0,
                                        drain.as_mut_ptr().cast(),
                                        drain.len() as u32,
                                        &mut got,
                                    );
                                }
                            }
                        }
                    }
                });
            }

            let mut baseline: Option<(Instant, u64)> = None;
            let mut last_mbps = 0.0;
            while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(TICK_INTERVAL);
                let now = Instant::now();
                let total = bytes_total.load(Ordering::Relaxed);
                if baseline.is_none() && now.duration_since(start) >= RAMP_DISCARD {
                    baseline = Some((now, total));
                }
                let mbps = match baseline {
                    Some((b_t, b_bytes)) => compute_mbps(
                        total.saturating_sub(b_bytes),
                        now.duration_since(b_t).as_secs_f64(),
                    ),
                    None => compute_mbps(total, now.duration_since(start).as_secs_f64()),
                };
                if mbps > 0.0 {
                    last_mbps = mbps;
                }
                let frac = (now.duration_since(start).as_secs_f32()
                    / UPLOAD_DURATION.as_secs_f32())
                .clamp(0.0, 1.0);
                on_tick(frac, last_mbps);
            }
            phase_done.store(true, Ordering::Relaxed);

            let now = Instant::now();
            let total = bytes_total.load(Ordering::Relaxed);
            match baseline {
                Some((b_t, b_bytes)) => {
                    let trimmed = compute_mbps(
                        total.saturating_sub(b_bytes),
                        now.duration_since(b_t).as_secs_f64(),
                    );
                    if trimmed > 0.0 {
                        trimmed
                    } else {
                        compute_mbps(total, now.duration_since(start).as_secs_f64())
                    }
                }
                None => compute_mbps(total, now.duration_since(start).as_secs_f64()),
            }
        })
    }

    pub fn run_speed_test_win<F>(
        via_ghostdpi: bool,
        cancel: Arc<AtomicBool>,
        mut on_update: F,
    ) -> SpeedTestUpdate
    where
        F: FnMut(SpeedTestUpdate),
    {
        let mut state = SpeedTestUpdate {
            phase: SpeedTestPhase::Discovering,
            progress: 0.04,
            via_ghostdpi,
            ..Default::default()
        };
        on_update(state.clone());

        if cancel.load(Ordering::Relaxed) {
            state.phase = SpeedTestPhase::Cancelled;
            on_update(state.clone());
            return state;
        }

        // 1. Try Fast.com / Netflix Open Connect v2 for closest local ISP edge server.
        let fast = winhttp_get_text(FAST_DISCOVERY_HOST, 443, FAST_DISCOVERY_PATH, 32 * 1024)
            .and_then(|body| parse_fast_discovery_json(&body));

        let mut use_fast = false;
        let mut ping_target: Option<ParsedHttpsUrl> = None;
        let mut dl_targets: Vec<ParsedHttpsUrl> = Vec::new();
        let mut ul_targets: Vec<ParsedHttpsUrl> = Vec::new();

        if let Some(ref disc) = fast {
            let p_url = disc
                .urls
                .first()
                .and_then(|u| build_fast_range_url(u, 0, 0))
                .and_then(|u| parse_trusted_speed_url(&u));
            let dls: Vec<ParsedHttpsUrl> = disc
                .urls
                .iter()
                .filter_map(|u| build_fast_range_url(u, 0, FAST_DOWNLOAD_RANGE_END))
                .filter_map(|u| parse_trusted_speed_url(&u))
                .collect();
            let uls: Vec<ParsedHttpsUrl> = disc
                .urls
                .iter()
                .filter_map(|u| build_fast_range_url(u, 0, 0))
                .filter_map(|u| parse_trusted_speed_url(&u))
                .collect();
            if p_url.is_some() && !dls.is_empty() && !uls.is_empty() {
                use_fast = true;
                ping_target = p_url;
                dl_targets = dls;
                ul_targets = uls;
                state.provider = "fast".into();
                state.server_label =
                    format_fast_server_label(&disc.server_city, &disc.server_country);
                state.isp_label = disc.client_isp.clone();
            }
        }

        let cf_ping = ParsedHttpsUrl {
            host: CF_HOST.into(),
            port: 443,
            path_and_query: CF_PING_PATH.into(),
        };
        let cf_dl = ParsedHttpsUrl {
            host: CF_HOST.into(),
            port: 443,
            path_and_query: CF_DOWN_PATH.into(),
        };
        let cf_ul = ParsedHttpsUrl {
            host: CF_HOST.into(),
            port: 443,
            path_and_query: CF_UP_PATH.into(),
        };

        if !use_fast {
            ping_target = Some(cf_ping.clone());
            dl_targets = vec![cf_dl.clone()];
            ul_targets = vec![cf_ul.clone()];
            state.provider = "cloudflare".into();
            state.server_label = "Cloudflare".into();
        }

        // 2. Ping & Jitter phase
        state.phase = SpeedTestPhase::Ping;
        state.progress = 0.08;
        on_update(state.clone());

        let mut ping_res = measure_ping_winhttp(
            ping_target.as_ref().unwrap(),
            &cancel,
            &mut |idx, total, cur_ping| {
                state.ping_ms = cur_ping;
                state.progress = 0.08 + 0.12 * (idx as f32 / total as f32);
                on_update(state.clone());
            },
        );

        // Automatic fallback to Cloudflare if Fast.com edge ping failed.
        if ping_res.is_none() && use_fast && !cancel.load(Ordering::Relaxed) {
            use_fast = false;
            dl_targets = vec![cf_dl.clone()];
            ul_targets = vec![cf_ul.clone()];
            state.provider = "cloudflare".into();
            state.server_label = "Cloudflare".into();
            ping_res = measure_ping_winhttp(&cf_ping, &cancel, &mut |idx, total, cur_ping| {
                state.ping_ms = cur_ping;
                state.progress = 0.08 + 0.12 * (idx as f32 / total as f32);
                on_update(state.clone());
            });
        }

        if cancel.load(Ordering::Relaxed) {
            state.phase = SpeedTestPhase::Cancelled;
            on_update(state.clone());
            return state;
        }

        let Some((ping_ms, jitter_ms, cf_colo)) = ping_res else {
            state.phase = SpeedTestPhase::Error;
            state.error = "Speed test servers unreachable.".into();
            on_update(state.clone());
            return state;
        };

        state.ping_ms = ping_ms;
        state.jitter_ms = jitter_ms;
        if !use_fast {
            if let Some(colo) = cf_colo {
                state.server_label = format!("Cloudflare ({colo})");
            }
        }
        state.progress = 0.20;
        on_update(state.clone());

        // 3. Download phase
        state.phase = SpeedTestPhase::Download;
        let mut dl_mbps = run_download_phase(&dl_targets, &cancel, &mut |frac, mbps| {
            state.live_mbps = mbps;
            state.download_mbps = mbps;
            state.progress = 0.20 + 0.42 * frac;
            on_update(state.clone());
        });

        // If Fast.com download stalled, transparently try Cloudflare before failing.
        if dl_mbps <= 0.05 && use_fast && !cancel.load(Ordering::Relaxed) {
            use_fast = false;
            ul_targets = vec![cf_ul.clone()];
            state.provider = "cloudflare".into();
            state.server_label = "Cloudflare".into();
            dl_mbps = run_download_phase(&[cf_dl], &cancel, &mut |frac, mbps| {
                state.live_mbps = mbps;
                state.download_mbps = mbps;
                state.progress = 0.20 + 0.42 * frac;
                on_update(state.clone());
            });
        }

        if cancel.load(Ordering::Relaxed) {
            state.phase = SpeedTestPhase::Cancelled;
            on_update(state.clone());
            return state;
        }

        state.download_mbps = dl_mbps;
        state.live_mbps = dl_mbps;
        state.progress = 0.62;
        on_update(state.clone());

        // 4. Upload phase
        state.phase = SpeedTestPhase::Upload;
        let mut ul_mbps = run_upload_phase(&ul_targets, &cancel, &mut |frac, mbps| {
            state.live_mbps = mbps;
            state.upload_mbps = mbps;
            state.progress = 0.62 + 0.36 * frac;
            on_update(state.clone());
        });

        if ul_mbps <= 0.05 && use_fast && !cancel.load(Ordering::Relaxed) {
            ul_mbps = run_upload_phase(&[cf_ul], &cancel, &mut |frac, mbps| {
                state.live_mbps = mbps;
                state.upload_mbps = mbps;
                state.progress = 0.62 + 0.36 * frac;
                on_update(state.clone());
            });
        }

        if cancel.load(Ordering::Relaxed) {
            state.phase = SpeedTestPhase::Cancelled;
            on_update(state.clone());
            return state;
        }

        state.upload_mbps = ul_mbps;
        state.live_mbps = state.download_mbps;
        state.progress = 1.0;
        if state.download_mbps <= 0.05 && state.upload_mbps <= 0.05 {
            state.phase = SpeedTestPhase::Error;
            state.error = "No data transferred.".into();
        } else {
            state.phase = SpeedTestPhase::Done;
        }
        on_update(state.clone());
        state
    }
}

#[cfg(windows)]
pub fn run_speed_test<F>(
    via_ghostdpi: bool,
    cancel: Arc<AtomicBool>,
    on_update: F,
) -> SpeedTestUpdate
where
    F: FnMut(SpeedTestUpdate),
{
    win_impl::run_speed_test_win(via_ghostdpi, cancel, on_update)
}

#[cfg(not(windows))]
pub fn run_speed_test<F>(
    via_ghostdpi: bool,
    _cancel: Arc<AtomicBool>,
    mut on_update: F,
) -> SpeedTestUpdate
where
    F: FnMut(SpeedTestUpdate),
{
    let res = SpeedTestUpdate {
        phase: SpeedTestPhase::Error,
        via_ghostdpi,
        error: "Unsupported platform".into(),
        ..Default::default()
    };
    on_update(res.clone());
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_trusted_speed_urls_and_rejects_untrusted_or_crlf() {
        let fast = parse_trusted_speed_url(
            "https://ipv4-c001-ist002-dsmart-isp.1.oca.nflxvideo.net/speedtest?c=tr&n=123",
        )
        .expect("fast.com OCA target must be trusted");
        assert_eq!(fast.host, "ipv4-c001-ist002-dsmart-isp.1.oca.nflxvideo.net");
        assert_eq!(fast.port, 443);
        assert_eq!(fast.path_and_query, "/speedtest?c=tr&n=123");

        let cf = parse_trusted_speed_url("https://speed.cloudflare.com/__down?bytes=15000000")
            .expect("cloudflare fallback must be trusted");
        assert_eq!(cf.host, "speed.cloudflare.com");
        assert_eq!(cf.path_and_query, "/__down?bytes=15000000");

        assert!(parse_trusted_speed_url("http://speed.cloudflare.com/__down?bytes=0").is_none());
        assert!(parse_trusted_speed_url("https://evil.example.com/speedtest").is_none());
        assert!(
            parse_trusted_speed_url("https://speed.cloudflare.com/__down\r\nX-Evil: 1").is_none()
        );
    }

    #[test]
    fn builds_fast_range_urls_with_and_without_query_string() {
        let base = "https://ipv4-c001-ist002.1.oca.nflxvideo.net/speedtest?c=tr&n=42";
        assert_eq!(
            build_fast_range_url(base, 0, 0).as_deref(),
            Some("https://ipv4-c001-ist002.1.oca.nflxvideo.net/speedtest/range/0-0?c=tr&n=42")
        );
        assert_eq!(
            build_fast_range_url(base, 0, 16_777_215).as_deref(),
            Some("https://ipv4-c001-ist002.1.oca.nflxvideo.net/speedtest/range/0-16777215?c=tr&n=42")
        );

        let no_q = "https://ipv4-c001-ist002.1.oca.nflxvideo.net/speedtest";
        assert_eq!(
            build_fast_range_url(no_q, 0, 0).as_deref(),
            Some("https://ipv4-c001-ist002.1.oca.nflxvideo.net/speedtest/range/0-0")
        );
    }

    #[test]
    fn parses_fast_v2_discovery_json_and_filters_untrusted_targets() {
        let payload = r#"{
            "client": {
                "ip": "1.2.3.4",
                "isp": "D-Smart",
                "location": { "city": "Fethiye", "country": "TR" }
            },
            "targets": [
                {
                    "url": "https://evil.example.net/speedtest?c=tr",
                    "location": { "city": "Nowhere", "country": "XX" }
                },
                {
                    "url": "https://ipv4-c001-ist002-dsmart-isp.1.oca.nflxvideo.net/speedtest?c=tr",
                    "location": { "city": "Istanbul", "country": "TR" }
                },
                {
                    "url": "https://ipv4-c002-ist002-dsmart-isp.1.oca.nflxvideo.net/speedtest?c=tr",
                    "location": { "city": "Istanbul", "country": "TR" }
                },
                {
                    "url": "https://ipv4-c003-adb001-turkcell-isp.1.oca.nflxvideo.net/speedtest?c=tr",
                    "location": { "city": "Izmir", "country": "TR" }
                }
            ]
        }"#;

        let disc = parse_fast_discovery_json(payload).expect("valid discovery");
        assert_eq!(disc.urls.len(), 2);
        assert!(disc.urls.iter().all(|u| u.contains("dsmart-isp")));
        assert_eq!(disc.server_city, "Istanbul");
        assert_eq!(disc.server_country, "TR");
        assert_eq!(disc.client_isp, "D-Smart");
    }

    #[test]
    fn extracts_cloudflare_ray_colo_code() {
        assert_eq!(extract_cf_ray_colo("91a2b3c4d5e6f789-IST").as_deref(), Some("IST"));
        assert_eq!(extract_cf_ray_colo("91a2b3c4-fra ").as_deref(), Some("FRA"));
        assert_eq!(extract_cf_ray_colo("malformed"), None);
    }

    #[test]
    fn computes_ping_jitter_and_mbps_accurately() {
        let (ping, jitter) = compute_ping_and_jitter(&[14.0, 10.0, 12.0, 11.0, 15.0]);
        assert!((ping - 10.0).abs() < 0.01);
        // diffs: |10-14|=4, |12-10|=2, |11-12|=1, |15-11|=4 -> mean = 11/4 = 2.75
        assert!((jitter - 2.75).abs() < 0.01);

        assert_eq!(compute_ping_and_jitter(&[]), (0.0, 0.0));
        assert_eq!(compute_ping_and_jitter(&[18.5]), (18.5, 0.0));

        // 12,500,000 bytes in 1.0s = 100.0 Mbps
        let mbps = compute_mbps(12_500_000, 1.0);
        assert!((mbps - 100.0).abs() < 0.01);
        assert_eq!(compute_mbps(1000, 0.01), 0.0);
    }

    #[test]
    #[ignore = "live network speed test"]
    fn live_speed_test_smoke() {
        let cancel = Arc::new(AtomicBool::new(false));
        let res = run_speed_test(false, cancel, |_| {});
        println!(
            "LIVE DESKTOP SPEEDTEST: phase={:?} server={} isp={} ping={:.1}ms jitter={:.1}ms dl={:.1}Mbps ul={:.1}Mbps err={}",
            res.phase,
            res.server_label,
            res.isp_label,
            res.ping_ms,
            res.jitter_ms,
            res.download_mbps,
            res.upload_mbps,
            res.error
        );
        assert_eq!(res.phase, SpeedTestPhase::Done);
        assert!(res.ping_ms > 0.0 && res.ping_ms < 250.0);
        assert!(res.download_mbps > 1.0);
        assert!(res.upload_mbps > 0.5);
    }
}
