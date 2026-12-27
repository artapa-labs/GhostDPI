use crate::doh::{ProtectFn, build_tls_connector, connect_protected_tcp, read_http_response};
use rustls::pki_types::ServerName;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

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
const MAX_HEADER_BYTES: usize = 8192;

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

#[derive(Debug, Clone)]
pub struct LocalSocksProxy {
    pub port: u16,
    pub auth_token: String,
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

async fn connect_via_local_socks5(
    proxy: &LocalSocksProxy,
    host: &str,
    port: u16,
    timeout: Duration,
) -> Option<TcpStream> {
    if host.len() > 255 {
        return None;
    }
    tokio::time::timeout(timeout, async {
        let mut sock = TcpStream::connect(("127.0.0.1", proxy.port)).await.ok()?;
        let _ = sock.set_nodelay(true);

        // Pipelined SOCKS5 handshake matching our local GhostDPI server.
        let mut req = Vec::with_capacity(64 + host.len());
        if proxy.auth_token.is_empty() {
            req.extend_from_slice(&[5, 1, 0]);
        } else {
            let tok = proxy.auth_token.as_bytes();
            if tok.len() > 255 {
                return None;
            }
            req.extend_from_slice(&[5, 1, 2]);
            req.extend_from_slice(&[1, 8]);
            req.extend_from_slice(b"ghostdpi");
            req.push(tok.len() as u8);
            req.extend_from_slice(tok);
        }
        req.extend_from_slice(&[5, 1, 0, 3, host.len() as u8]);
        req.extend_from_slice(host.as_bytes());
        req.extend_from_slice(&port.to_be_bytes());
        sock.write_all(&req).await.ok()?;

        let mut method_rep = [0u8; 2];
        sock.read_exact(&mut method_rep).await.ok()?;
        if proxy.auth_token.is_empty() {
            if method_rep != [5, 0] {
                return None;
            }
        } else {
            if method_rep != [5, 2] {
                return None;
            }
            let mut auth_rep = [0u8; 2];
            sock.read_exact(&mut auth_rep).await.ok()?;
            if auth_rep != [1, 0] {
                return None;
            }
        }

        let mut head = [0u8; 4];
        sock.read_exact(&mut head).await.ok()?;
        if head[0] != 5 || head[1] != 0 {
            return None;
        }
        match head[3] {
            1 => {
                let mut skip = [0u8; 6];
                sock.read_exact(&mut skip).await.ok()?;
            }
            3 => {
                let mut len = [0u8; 1];
                sock.read_exact(&mut len).await.ok()?;
                let mut skip = vec![0u8; len[0] as usize + 2];
                sock.read_exact(&mut skip).await.ok()?;
            }
            4 => {
                let mut skip = [0u8; 18];
                sock.read_exact(&mut skip).await.ok()?;
            }
            _ => return None,
        }
        Some(sock)
    })
    .await
    .ok()
    .flatten()
}

async fn resolve_ipv4_first(host: &str, port: u16, timeout: Duration) -> Option<SocketAddr> {
    let addrs: Vec<SocketAddr> = tokio::time::timeout(timeout, tokio::net::lookup_host((host, port)))
        .await
        .ok()?
        .ok()?
        .collect();
    addrs
        .iter()
        .copied()
        .find(|a| a.is_ipv4())
        .or_else(|| addrs.first().copied())
}

async fn connect_speed_tls(
    host: &str,
    port: u16,
    proxy: Option<&LocalSocksProxy>,
    connector: &TlsConnector,
    protect: Option<&ProtectFn>,
    timeout: Duration,
) -> Option<TlsStream<TcpStream>> {
    let tcp = if let Some(p) = proxy {
        connect_via_local_socks5(p, host, port, timeout).await?
    } else {
        let addr = resolve_ipv4_first(host, port, timeout).await?;
        connect_protected_tcp(addr, timeout, protect).await.ok()?
    };
    let _ = tcp.set_nodelay(true);
    let server_name = ServerName::try_from(host.to_string()).ok()?;
    tokio::time::timeout(timeout, connector.connect(server_name, tcp))
        .await
        .ok()?
        .ok()
}

struct ParsedHead {
    status: u16,
    content_length: Option<u64>,
    is_chunked: bool,
    keep_alive: bool,
    cf_ray: Option<String>,
    leftover: Vec<u8>,
}

async fn read_http_head<R: AsyncRead + Unpin>(
    stream: &mut R,
    timeout: Duration,
) -> Option<ParsedHead> {
    tokio::time::timeout(timeout, async {
        let mut buf = Vec::with_capacity(1024);
        let mut tmp = [0u8; 1024];
        let sep = loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos;
            }
            if buf.len() >= MAX_HEADER_BYTES {
                return None;
            }
            let n = stream.read(&mut tmp).await.ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&tmp[..n]);
        };

        let head_str = std::str::from_utf8(&buf[..sep]).ok()?;
        let mut lines = head_str.lines();
        let status_line = lines.next()?;
        let status = status_line.split_whitespace().nth(1)?.parse::<u16>().ok()?;

        let mut content_length: Option<u64> = None;
        let mut is_chunked = false;
        let mut conn_close = false;
        let mut cf_ray: Option<String> = None;

        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                if key.eq_ignore_ascii_case("content-length") {
                    content_length = val.parse::<u64>().ok();
                } else if key.eq_ignore_ascii_case("transfer-encoding")
                    && val.to_ascii_lowercase().contains("chunked")
                {
                    is_chunked = true;
                } else if key.eq_ignore_ascii_case("connection")
                    && val.to_ascii_lowercase().contains("close")
                {
                    conn_close = true;
                } else if key.eq_ignore_ascii_case("cf-ray") {
                    cf_ray = Some(val.to_string());
                }
            }
        }

        let leftover = buf[sep + 4..].to_vec();
        let keep_alive = !conn_close && (content_length.is_some() || is_chunked);
        Some(ParsedHead {
            status,
            content_length,
            is_chunked,
            keep_alive,
            cf_ray,
            leftover,
        })
    })
    .await
    .ok()
    .flatten()
}

async fn drain_http_body<R: AsyncRead + Unpin>(
    stream: &mut R,
    head: &ParsedHead,
    bytes_counter: Option<&AtomicU64>,
    deadline: Option<Instant>,
    cancel: &AtomicBool,
) -> Option<bool> {
    if head.is_chunked {
        let mut buf = head.leftover.clone();
        let mut pos = 0usize;
        let mut tmp = vec![0u8; IO_SLICE_BYTES];
        loop {
            if cancel.load(Ordering::Relaxed)
                || deadline.is_some_and(|d| Instant::now() >= d)
            {
                return Some(false);
            }
            let line_end = loop {
                if let Some(rel) = buf[pos..].windows(2).position(|w| w == b"\r\n") {
                    break pos + rel;
                }
                if pos > 0 {
                    buf.drain(..pos);
                    pos = 0;
                }
                let n = tokio::time::timeout(Duration::from_secs(4), stream.read(&mut tmp))
                    .await
                    .ok()?
                    .ok()?;
                if n == 0 {
                    return Some(false);
                }
                buf.extend_from_slice(&tmp[..n]);
            };
            let hex_line = std::str::from_utf8(&buf[pos..line_end]).ok()?.trim();
            let hex_only = hex_line.split(';').next().unwrap_or(hex_line).trim();
            let chunk_size = usize::from_str_radix(hex_only, 16).ok()?;
            pos = line_end + 2;
            if chunk_size == 0 {
                // Consume final CRLF cleanly for Keep-Alive reuse.
                while buf.len() < pos + 2 {
                    let n = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut tmp[..64]))
                        .await
                        .ok()?
                        .ok()?;
                    if n == 0 {
                        return Some(false);
                    }
                    buf.extend_from_slice(&tmp[..n]);
                }
                return Some(head.keep_alive && pos + 2 == buf.len());
            }

            // Drain chunk_size bytes + trailing CRLF while counting bytes immediately.
            let mut remaining = chunk_size + 2;
            let buffered = buf.len().saturating_sub(pos);
            let take_buf = buffered.min(remaining);
            if let Some(counter) = bytes_counter {
                let data_part = take_buf.min(chunk_size);
                if data_part > 0 {
                    counter.fetch_add(data_part as u64, Ordering::Relaxed);
                }
            }
            pos += take_buf;
            remaining -= take_buf;
            if pos == buf.len() {
                buf.clear();
                pos = 0;
            }
            while remaining > 0 {
                if cancel.load(Ordering::Relaxed)
                    || deadline.is_some_and(|d| Instant::now() >= d)
                {
                    return Some(false);
                }
                let cap = remaining.min(tmp.len());
                let n = tokio::time::timeout(Duration::from_secs(4), stream.read(&mut tmp[..cap]))
                    .await
                    .ok()?
                    .ok()?;
                if n == 0 {
                    return Some(false);
                }
                if let Some(counter) = bytes_counter {
                    let data_bytes = n.min(remaining.saturating_sub(2).max(0));
                    if data_bytes > 0 {
                        counter.fetch_add(data_bytes as u64, Ordering::Relaxed);
                    }
                }
                remaining -= n;
            }
        }
    }

    if let Some(cl) = head.content_length {
        let mut remaining = cl;
        let pre = (head.leftover.len() as u64).min(remaining);
        if pre > 0 {
            if let Some(counter) = bytes_counter {
                counter.fetch_add(pre, Ordering::Relaxed);
            }
            remaining -= pre;
        }
        let trailing = (head.leftover.len() as u64) > cl;
        let mut tmp = vec![0u8; IO_SLICE_BYTES];
        while remaining > 0 {
            if cancel.load(Ordering::Relaxed)
                || deadline.is_some_and(|d| Instant::now() >= d)
            {
                return Some(false);
            }
            let cap = (remaining as usize).min(tmp.len());
            let n = tokio::time::timeout(Duration::from_secs(4), stream.read(&mut tmp[..cap]))
                .await
                .ok()?
                .ok()?;
            if n == 0 {
                return Some(false);
            }
            if let Some(counter) = bytes_counter {
                counter.fetch_add(n as u64, Ordering::Relaxed);
            }
            remaining -= n as u64;
        }
        return Some(head.keep_alive && !trailing);
    }

    // No Content-Length/chunked framing: drain until EOF.
    if let Some(counter) = bytes_counter {
        if !head.leftover.is_empty() {
            counter.fetch_add(head.leftover.len() as u64, Ordering::Relaxed);
        }
    }
    let mut tmp = vec![0u8; IO_SLICE_BYTES];
    loop {
        if cancel.load(Ordering::Relaxed) || deadline.is_some_and(|d| Instant::now() >= d) {
            return Some(false);
        }
        let n = tokio::time::timeout(Duration::from_secs(4), stream.read(&mut tmp))
            .await
            .ok()?
            .ok()?;
        if n == 0 {
            break;
        }
        if let Some(counter) = bytes_counter {
            counter.fetch_add(n as u64, Ordering::Relaxed);
        }
    }
    Some(false)
}

async fn fetch_fast_discovery(
    proxy: Option<&LocalSocksProxy>,
    connector: &TlsConnector,
    protect: Option<&ProtectFn>,
) -> Option<FastDiscovery> {
    let mut tls = connect_speed_tls(
        FAST_DISCOVERY_HOST,
        443,
        proxy,
        connector,
        protect,
        Duration::from_millis(4500),
    )
    .await?;
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: GhostDPI/2.1 SpeedTest\r\nAccept: application/json\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        FAST_DISCOVERY_PATH, FAST_DISCOVERY_HOST
    );
    tokio::time::timeout(Duration::from_secs(4), async {
        tls.write_all(req.as_bytes()).await?;
        tls.flush().await
    })
    .await
    .ok()?
    .ok()?;
    let resp = read_http_response(&mut tls, 32 * 1024, Duration::from_millis(4500)).await?;
    if resp.status != 200 {
        return None;
    }
    let text = String::from_utf8(resp.body).ok()?;
    parse_fast_discovery_json(&text)
}

async fn measure_ping_tokio<F>(
    target: &ParsedHttpsUrl,
    proxy: Option<&LocalSocksProxy>,
    connector: &TlsConnector,
    protect: Option<&ProtectFn>,
    cancel: &AtomicBool,
    mut on_sample: F,
) -> Option<(f64, f64, Option<String>)>
where
    F: FnMut(usize, usize, f64),
{
    let timeout = Duration::from_millis(4500);
    let mut tls = connect_speed_tls(&target.host, target.port, proxy, connector, protect, timeout).await?;
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: GhostDPI/2.1 SpeedTest\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\n",
        target.path_and_query, target.host
    );

    let mut samples = Vec::with_capacity(8);
    let mut cf_colo: Option<String> = None;
    let total_measured = 8usize;

    for attempt in 0..=total_measured {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let t0 = Instant::now();
        let write_ok = tokio::time::timeout(timeout, async {
            tls.write_all(req.as_bytes()).await?;
            tls.flush().await
        })
        .await
        .ok()
        .and_then(|r| r.ok())
        .is_some();

        let head = if write_ok {
            read_http_head(&mut tls, timeout).await
        } else {
            None
        };

        let Some(head) = head else {
            if attempt == 0 {
                return None;
            }
            // Reconnect once if idle socket dropped.
            tls = connect_speed_tls(&target.host, target.port, proxy, connector, protect, timeout).await?;
            continue;
        };

        if cf_colo.is_none() {
            if let Some(ref ray) = head.cf_ray {
                cf_colo = extract_cf_ray_colo(ray);
            }
        }
        let keep_alive = drain_http_body(&mut tls, &head, None, None, cancel)
            .await
            .unwrap_or(false);

        if head.status == 200 || head.status == 206 {
            if attempt > 0 {
                let ms = (t0.elapsed().as_secs_f64() * 1000.0).max(0.5);
                samples.push(ms);
                let (cur_ping, _) = compute_ping_and_jitter(&samples);
                on_sample(attempt, total_measured, cur_ping);
            }
        } else if attempt == 0 {
            return None;
        }

        if !keep_alive && attempt < total_measured {
            tls = connect_speed_tls(&target.host, target.port, proxy, connector, protect, timeout).await?;
        }
    }

    if samples.is_empty() {
        return None;
    }
    let (ping, jitter) = compute_ping_and_jitter(&samples);
    Some((ping, jitter, cf_colo))
}

async fn run_download_tokio<F>(
    targets: &[ParsedHttpsUrl],
    proxy: Option<LocalSocksProxy>,
    connector: TlsConnector,
    protect: Option<ProtectFn>,
    cancel: Arc<AtomicBool>,
    mut on_tick: F,
) -> f64
where
    F: FnMut(f32, f64),
{
    let bytes_total = Arc::new(AtomicU64::new(0));
    let phase_done = Arc::new(AtomicBool::new(false));
    let start = Instant::now();
    let deadline = start + DOWNLOAD_DURATION;

    let mut workers = Vec::with_capacity(DOWNLOAD_STREAMS);
    for idx in 0..DOWNLOAD_STREAMS {
        let target = targets[idx % targets.len()].clone();
        let bytes = bytes_total.clone();
        let stop = phase_done.clone();
        let cancel_ref = cancel.clone();
        let proxy_ref = proxy.clone();
        let conn_ref = connector.clone();
        let prot_ref = protect.clone();

        workers.push(tokio::spawn(async move {
            let req = format!(
                "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: GhostDPI/2.1 SpeedTest\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\n",
                target.path_and_query, target.host
            );
            let mut stream: Option<TlsStream<TcpStream>> = None;

            while Instant::now() < deadline
                && !stop.load(Ordering::Relaxed)
                && !cancel_ref.load(Ordering::Relaxed)
            {
                if stream.is_none() {
                    stream = connect_speed_tls(
                        &target.host,
                        target.port,
                        proxy_ref.as_ref(),
                        &conn_ref,
                        prot_ref.as_ref(),
                        Duration::from_secs(5),
                    )
                    .await;
                    if stream.is_none() {
                        tokio::time::sleep(Duration::from_millis(80)).await;
                        continue;
                    }
                }
                let tls = stream.as_mut().unwrap();
                let write_ok = tokio::time::timeout(Duration::from_secs(4), async {
                    tls.write_all(req.as_bytes()).await?;
                    tls.flush().await
                })
                .await
                .ok()
                .and_then(|r| r.ok())
                .is_some();
                if !write_ok {
                    stream = None;
                    continue;
                }
                let Some(head) = read_http_head(tls, Duration::from_secs(4)).await else {
                    stream = None;
                    continue;
                };
                if head.status != 200 && head.status != 206 {
                    break;
                }
                let ka = drain_http_body(
                    tls,
                    &head,
                    Some(&bytes),
                    Some(deadline),
                    &cancel_ref,
                )
                .await
                .unwrap_or(false);
                if !ka {
                    stream = None;
                }
            }
        }));
    }

    let mut baseline: Option<(Instant, u64)> = None;
    let mut last_mbps = 0.0;
    while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(TICK_INTERVAL).await;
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
    for w in workers {
        w.abort();
    }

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
}

async fn run_upload_tokio<F>(
    targets: &[ParsedHttpsUrl],
    proxy: Option<LocalSocksProxy>,
    connector: TlsConnector,
    protect: Option<ProtectFn>,
    cancel: Arc<AtomicBool>,
    mut on_tick: F,
) -> f64
where
    F: FnMut(f32, f64),
{
    let bytes_total = Arc::new(AtomicU64::new(0));
    let phase_done = Arc::new(AtomicBool::new(false));
    let start = Instant::now();
    let deadline = start + UPLOAD_DURATION;
    let payload_slice = Arc::new(vec![0x5Au8; IO_SLICE_BYTES]);

    let mut workers = Vec::with_capacity(UPLOAD_STREAMS);
    for idx in 0..UPLOAD_STREAMS {
        let target = targets[idx % targets.len()].clone();
        let bytes = bytes_total.clone();
        let stop = phase_done.clone();
        let cancel_ref = cancel.clone();
        let proxy_ref = proxy.clone();
        let conn_ref = connector.clone();
        let prot_ref = protect.clone();
        let slice = payload_slice.clone();

        workers.push(tokio::spawn(async move {
            let req_head = format!(
                "POST {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: GhostDPI/2.1 SpeedTest\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\n",
                target.path_and_query, target.host, UPLOAD_CHUNK_TOTAL
            );
            let mut stream: Option<TlsStream<TcpStream>> = None;

            while Instant::now() < deadline
                && !stop.load(Ordering::Relaxed)
                && !cancel_ref.load(Ordering::Relaxed)
            {
                if stream.is_none() {
                    stream = connect_speed_tls(
                        &target.host,
                        target.port,
                        proxy_ref.as_ref(),
                        &conn_ref,
                        prot_ref.as_ref(),
                        Duration::from_secs(5),
                    )
                    .await;
                    if stream.is_none() {
                        tokio::time::sleep(Duration::from_millis(80)).await;
                        continue;
                    }
                }
                let tls = stream.as_mut().unwrap();
                let head_ok = tokio::time::timeout(
                    Duration::from_secs(4),
                    tls.write_all(req_head.as_bytes()),
                )
                .await
                .ok()
                .and_then(|r| r.ok())
                .is_some();
                if !head_ok {
                    stream = None;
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
                    let n = remaining.min(slice.len());
                    let ok = tokio::time::timeout(
                        Duration::from_secs(4),
                        tls.write_all(&slice[..n]),
                    )
                    .await
                    .ok()
                    .and_then(|r| r.ok())
                    .is_some();
                    if !ok {
                        aborted = true;
                        break;
                    }
                    remaining -= n;
                    bytes.fetch_add(n as u64, Ordering::Relaxed);
                }

                if aborted {
                    stream = None;
                    continue;
                }

                let _ = tokio::time::timeout(Duration::from_secs(2), tls.flush()).await;
                if let Some(head) = read_http_head(tls, Duration::from_secs(4)).await {
                    let ka = drain_http_body(tls, &head, None, Some(deadline), &cancel_ref)
                        .await
                        .unwrap_or(false);
                    if !ka {
                        stream = None;
                    }
                } else {
                    stream = None;
                }
            }
        }));
    }

    let mut baseline: Option<(Instant, u64)> = None;
    let mut last_mbps = 0.0;
    while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(TICK_INTERVAL).await;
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
    for w in workers {
        w.abort();
    }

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
}

pub async fn run_speed_test<F>(
    proxy: Option<LocalSocksProxy>,
    protect: Option<ProtectFn>,
    cancel: Arc<AtomicBool>,
    mut on_update: F,
) -> SpeedTestUpdate
where
    F: FnMut(SpeedTestUpdate),
{
    let via_ghostdpi = proxy.is_some();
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

    let connector = build_tls_connector();
    let fast = fetch_fast_discovery(proxy.as_ref(), &connector, protect.as_ref()).await;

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
            state.server_label = format_fast_server_label(&disc.server_city, &disc.server_country);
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

    // Ping phase
    state.phase = SpeedTestPhase::Ping;
    state.progress = 0.08;
    on_update(state.clone());

    let mut ping_res = measure_ping_tokio(
        ping_target.as_ref().unwrap(),
        proxy.as_ref(),
        &connector,
        protect.as_ref(),
        &cancel,
        |idx, total, cur_ping| {
            state.ping_ms = cur_ping;
            state.progress = 0.08 + 0.12 * (idx as f32 / total as f32);
            on_update(state.clone());
        },
    )
    .await;

    if ping_res.is_none() && use_fast && !cancel.load(Ordering::Relaxed) {
        use_fast = false;
        dl_targets = vec![cf_dl.clone()];
        ul_targets = vec![cf_ul.clone()];
        state.provider = "cloudflare".into();
        state.server_label = "Cloudflare".into();
        ping_res = measure_ping_tokio(
            &cf_ping,
            proxy.as_ref(),
            &connector,
            protect.as_ref(),
            &cancel,
            |idx, total, cur_ping| {
                state.ping_ms = cur_ping;
                state.progress = 0.08 + 0.12 * (idx as f32 / total as f32);
                on_update(state.clone());
            },
        )
        .await;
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

    // Download phase
    state.phase = SpeedTestPhase::Download;
    let mut dl_mbps = run_download_tokio(
        &dl_targets,
        proxy.clone(),
        connector.clone(),
        protect.clone(),
        cancel.clone(),
        |frac, mbps| {
            state.live_mbps = mbps;
            state.download_mbps = mbps;
            state.progress = 0.20 + 0.42 * frac;
            on_update(state.clone());
        },
    )
    .await;

    if dl_mbps <= 0.05 && use_fast && !cancel.load(Ordering::Relaxed) {
        use_fast = false;
        ul_targets = vec![cf_ul.clone()];
        state.provider = "cloudflare".into();
        state.server_label = "Cloudflare".into();
        dl_mbps = run_download_tokio(
            &[cf_dl],
            proxy.clone(),
            connector.clone(),
            protect.clone(),
            cancel.clone(),
            |frac, mbps| {
                state.live_mbps = mbps;
                state.download_mbps = mbps;
                state.progress = 0.20 + 0.42 * frac;
                on_update(state.clone());
            },
        )
        .await;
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

    // Upload phase
    state.phase = SpeedTestPhase::Upload;
    let mut ul_mbps = run_upload_tokio(
        &ul_targets,
        proxy.clone(),
        connector.clone(),
        protect.clone(),
        cancel.clone(),
        |frac, mbps| {
            state.live_mbps = mbps;
            state.upload_mbps = mbps;
            state.progress = 0.62 + 0.36 * frac;
            on_update(state.clone());
        },
    )
    .await;

    if ul_mbps <= 0.05 && use_fast && !cancel.load(Ordering::Relaxed) {
        ul_mbps = run_upload_tokio(
            &[cf_ul],
            proxy,
            connector,
            protect,
            cancel.clone(),
            |frac, mbps| {
                state.live_mbps = mbps;
                state.upload_mbps = mbps;
                state.progress = 0.62 + 0.36 * frac;
                on_update(state.clone());
            },
        )
        .await;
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
    }

    #[test]
    fn parses_fast_v2_discovery_json_and_filters_untrusted_targets() {
        let payload = r#"{
            "client": {
                "isp": "Turkcell",
                "location": { "city": "Istanbul", "country": "TR" }
            },
            "targets": [
                {
                    "url": "https://evil.example.net/speedtest?c=tr",
                    "location": { "city": "Bad", "country": "XX" }
                },
                {
                    "url": "https://ipv4-c001-ist002-turkcell.1.oca.nflxvideo.net/speedtest?c=tr",
                    "location": { "city": "Istanbul", "country": "TR" }
                },
                {
                    "url": "https://ipv4-c002-ank001-dsmart-isp.1.oca.nflxvideo.net/speedtest?c=tr",
                    "location": { "city": "Ankara", "country": "TR" }
                }
            ]
        }"#;

        let disc = parse_fast_discovery_json(payload).expect("valid discovery");
        assert_eq!(disc.urls.len(), 1);
        assert!(disc.urls[0].contains("turkcell"));
        assert_eq!(disc.server_city, "Istanbul");
        assert_eq!(disc.server_country, "TR");
        assert_eq!(disc.client_isp, "Turkcell");
    }

    #[test]
    fn extracts_cf_ray_and_computes_metrics_accurately() {
        assert_eq!(extract_cf_ray_colo("91a2b3c4-IST").as_deref(), Some("IST"));
        let (ping, jitter) = compute_ping_and_jitter(&[20.0, 16.0, 18.0, 16.0]);
        assert!((ping - 16.0).abs() < 0.01);
        // diffs: 4, 2, 2 -> mean = 8/3 = 2.6667
        assert!((jitter - (8.0 / 3.0)).abs() < 0.01);
        assert!((compute_mbps(6_250_000, 1.0) - 50.0).abs() < 0.01);
    }
}
