use crate::config::AndroidConfig;
use crate::dns_catalog::{find_provider, validate_custom_doh_url, validate_ipv4};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::watch;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

pub type ProtectFn = Arc<dyn Fn(i32) -> bool + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DohEndpoint {
    pub connect_ip: IpAddr,
    pub port: u16,
    pub sni_host: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsQuestion {
    pub qname: String,
    pub qtype: u16,
    pub qclass: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct DnsBenchItem {
    pub id: String,
    pub ok: bool,
    pub doh_ms: u32,
}

pub fn build_dns_query(id: u16, host: &str, qtype: u16) -> Option<Vec<u8>> {
    let clean = host.trim().trim_end_matches('.');
    if clean.is_empty() || clean.len() > 253 {
        return None;
    }
    let mut pkt = Vec::with_capacity(32 + clean.len());
    pkt.extend_from_slice(&id.to_be_bytes());
    pkt.extend_from_slice(&0x0100u16.to_be_bytes()); // standard query, RD=1
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT=1
    pkt.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT
    pkt.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    pkt.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT
    for label in clean.split('.') {
        if label.is_empty() || label.len() > 63 || !label.is_ascii() {
            return None;
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0);
    pkt.extend_from_slice(&qtype.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes()); // CLASS IN
    Some(pkt)
}

fn read_dns_name(pkt: &[u8], start: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut pos = start;
    let mut jumped = false;
    let mut after_jump = start;
    let mut steps = 0usize;

    while pos < pkt.len() && steps < 128 {
        steps += 1;
        let b = pkt[pos];
        if b == 0 {
            if !jumped {
                after_jump = pos + 1;
            }
            return Some((labels.join(".").to_ascii_lowercase(), after_jump));
        }
        if (b & 0xC0) == 0xC0 {
            if pos + 1 >= pkt.len() {
                return None;
            }
            let ptr = (((b & 0x3F) as usize) << 8) | (pkt[pos + 1] as usize);
            if ptr >= pkt.len() {
                return None;
            }
            if !jumped {
                after_jump = pos + 2;
                jumped = true;
            }
            pos = ptr;
        } else if (b & 0xC0) == 0 {
            let len = b as usize;
            pos += 1;
            if pos + len > pkt.len() {
                return None;
            }
            let lbl = std::str::from_utf8(&pkt[pos..pos + len]).ok()?;
            labels.push(lbl.to_string());
            pos += len;
        } else {
            return None;
        }
    }
    None
}

pub fn parse_dns_question(pkt: &[u8]) -> Option<DnsQuestion> {
    if pkt.len() < 12 {
        return None;
    }
    let qdcount = u16::from_be_bytes([pkt[4], pkt[5]]);
    if qdcount == 0 {
        return None;
    }
    let (qname, next) = read_dns_name(pkt, 12)?;
    if next + 4 > pkt.len() {
        return None;
    }
    let qtype = u16::from_be_bytes([pkt[next], pkt[next + 1]]);
    let qclass = u16::from_be_bytes([pkt[next + 2], pkt[next + 3]]);
    Some(DnsQuestion {
        qname,
        qtype,
        qclass,
    })
}

pub fn parse_ipv4_answers(resp: &[u8]) -> Vec<Ipv4Addr> {
    let mut ips = Vec::new();
    if resp.len() < 12 {
        return ips;
    }
    let qdcount = u16::from_be_bytes([resp[4], resp[5]]) as usize;
    let ancount = u16::from_be_bytes([resp[6], resp[7]]) as usize;
    let mut pos = 12usize;
    for _ in 0..qdcount {
        let Some((_, next)) = read_dns_name(resp, pos) else {
            return ips;
        };
        if next + 4 > resp.len() {
            return ips;
        }
        pos = next + 4;
    }
    for _ in 0..ancount {
        let Some((_, next)) = read_dns_name(resp, pos) else {
            break;
        };
        if next + 10 > resp.len() {
            break;
        }
        let rtype = u16::from_be_bytes([resp[next], resp[next + 1]]);
        let rclass = u16::from_be_bytes([resp[next + 2], resp[next + 3]]);
        let rdlen = u16::from_be_bytes([resp[next + 8], resp[next + 9]]) as usize;
        let rdata_start = next + 10;
        if rdata_start + rdlen > resp.len() {
            break;
        }
        if rtype == 1 && rclass == 1 && rdlen == 4 {
            ips.push(Ipv4Addr::new(
                resp[rdata_start],
                resp[rdata_start + 1],
                resp[rdata_start + 2],
                resp[rdata_start + 3],
            ));
        }
        pos = rdata_start + rdlen;
    }
    ips
}

pub fn extract_min_ttl(resp: &[u8]) -> u32 {
    if resp.len() < 12 {
        return 30;
    }
    let qdcount = u16::from_be_bytes([resp[4], resp[5]]) as usize;
    let ancount = u16::from_be_bytes([resp[6], resp[7]]) as usize;
    let mut pos = 12usize;
    for _ in 0..qdcount {
        let Some((_, next)) = read_dns_name(resp, pos) else {
            return 30;
        };
        if next + 4 > resp.len() {
            return 30;
        }
        pos = next + 4;
    }
    let mut min_ttl = 300u32;
    let mut saw_any = false;
    for _ in 0..ancount {
        let Some((_, next)) = read_dns_name(resp, pos) else {
            break;
        };
        if next + 10 > resp.len() {
            break;
        }
        let ttl = u32::from_be_bytes([resp[next + 4], resp[next + 5], resp[next + 6], resp[next + 7]]);
        let rdlen = u16::from_be_bytes([resp[next + 8], resp[next + 9]]) as usize;
        let rdata_start = next + 10;
        if rdata_start + rdlen > resp.len() {
            break;
        }
        min_ttl = min_ttl.min(ttl);
        saw_any = true;
        pos = rdata_start + rdlen;
    }
    if saw_any {
        min_ttl.clamp(15, 600)
    } else {
        30
    }
}

pub fn rewrite_dns_txid(resp: &[u8], txid: u16) -> Option<Vec<u8>> {
    if resp.len() < 12 {
        return None;
    }
    let mut out = resp.to_vec();
    out[0..2].copy_from_slice(&txid.to_be_bytes());
    Some(out)
}

pub fn resolve_doh_endpoints(cfg: &AndroidConfig) -> Vec<DohEndpoint> {
    if !cfg.dns_url.is_empty() {
        if let Some((host, port, path)) = validate_custom_doh_url(&cfg.dns_url) {
            let connect_ip = if !cfg.dns_bootstrap.is_empty() && validate_ipv4(&cfg.dns_bootstrap) {
                cfg.dns_bootstrap.parse::<IpAddr>().ok()
            } else {
                host.parse::<IpAddr>().ok()
            };
            if let Some(ip) = connect_ip {
                return vec![DohEndpoint {
                    connect_ip: ip,
                    port,
                    sni_host: host,
                    path,
                }];
            }
        }
    }

    if cfg.dns_profile.eq_ignore_ascii_case("standard") {
        return vec![
            DohEndpoint {
                connect_ip: IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
                port: 443,
                sni_host: "1.1.1.1".into(),
                path: "/dns-query".into(),
            },
            DohEndpoint {
                connect_ip: IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
                port: 443,
                sni_host: "8.8.8.8".into(),
                path: "/dns-query".into(),
            },
            DohEndpoint {
                connect_ip: IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)),
                port: 443,
                sni_host: "9.9.9.9".into(),
                path: "/dns-query".into(),
            },
        ];
    }

    if let Some(p) = find_provider(&cfg.dns_profile) {
        let ip_str = p.bootstrap_ip.unwrap_or(p.host);
        if let Ok(ip) = ip_str.parse::<IpAddr>() {
            return vec![DohEndpoint {
                connect_ip: ip,
                port: 443,
                sni_host: p.host.to_string(),
                path: p.path.to_string(),
            }];
        }
    }

    vec![DohEndpoint {
        connect_ip: IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
        port: 443,
        sni_host: "1.1.1.1".into(),
        path: "/dns-query".into(),
    }]
}

pub fn endpoint_for_provider_id(id: &str) -> Option<DohEndpoint> {
    let p = find_provider(id)?;
    let ip_str = p.bootstrap_ip.unwrap_or(p.host);
    let ip = ip_str.parse::<IpAddr>().ok()?;
    Some(DohEndpoint {
        connect_ip: ip,
        port: 443,
        sni_host: p.host.to_string(),
        path: p.path.to_string(),
    })
}

#[allow(deprecated)]
pub fn build_tls_connector() -> TlsConnector {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("valid TLS protocol versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    TlsConnector::from(Arc::new(cfg))
}

pub const TCP_SOCKET_BUF_BYTES: u32 = 262_144;
const POOL_MAX_IDLE_PER_EP: usize = 4;
const POOL_IDLE_TTL: Duration = Duration::from_secs(45);
const MAX_HTTP_HEADER_BYTES: usize = 8192;

pub fn configure_tcp_socket_buffers(sock: &TcpSocket) {
    let _ = sock.set_recv_buffer_size(TCP_SOCKET_BUF_BYTES);
    let _ = sock.set_send_buffer_size(TCP_SOCKET_BUF_BYTES);
}

#[cfg(unix)]
pub fn connect_protected_tcp(
    addr: SocketAddr,
    timeout: Duration,
    protect: Option<&ProtectFn>,
) -> impl std::future::Future<Output = std::io::Result<TcpStream>> {
    let protect = protect.cloned();
    async move {
        let sock = match addr {
            SocketAddr::V4(_) => TcpSocket::new_v4()?,
            SocketAddr::V6(_) => TcpSocket::new_v6()?,
        };
        configure_tcp_socket_buffers(&sock);
        if let Some(p) = protect {
            use std::os::unix::io::AsRawFd;
            let fd = sock.as_raw_fd();
            if !p(fd) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "VpnService.protect failed",
                ));
            }
        }
        tokio::time::timeout(timeout, sock.connect(addr))
            .await
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "connect timeout"))?
    }
}

#[cfg(not(unix))]
pub async fn connect_protected_tcp(
    addr: SocketAddr,
    timeout: Duration,
    _protect: Option<&ProtectFn>,
) -> std::io::Result<TcpStream> {
    let sock = match addr {
        SocketAddr::V4(_) => TcpSocket::new_v4()?,
        SocketAddr::V6(_) => TcpSocket::new_v6()?,
    };
    configure_tcp_socket_buffers(&sock);
    tokio::time::timeout(timeout, sock.connect(addr))
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "connect timeout"))?
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
    pub keep_alive: bool,
}

fn parse_status_code(status_line: &str) -> Option<u16> {
    let mut parts = status_line.split_whitespace();
    let proto = parts.next()?;
    if !proto.starts_with("HTTP/") {
        return None;
    }
    parts.next()?.parse::<u16>().ok()
}

pub async fn read_http_response<R: AsyncRead + Unpin>(
    stream: &mut R,
    max_body: usize,
    timeout: Duration,
) -> Option<HttpResponse> {
    tokio::time::timeout(timeout, async {
        let mut buf = Vec::with_capacity(1024);
        let mut tmp = [0u8; 1024];
        let header_sep = loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos;
            }
            if buf.len() >= MAX_HTTP_HEADER_BYTES {
                return None;
            }
            let n = stream.read(&mut tmp).await.ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&tmp[..n]);
        };

        let head_str = std::str::from_utf8(&buf[..header_sep]).ok()?;
        let mut lines = head_str.lines();
        let status = parse_status_code(lines.next()?)?;
        let mut content_length: Option<usize> = None;
        let mut is_chunked = false;
        let mut conn_close = false;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                if key.eq_ignore_ascii_case("content-length") {
                    content_length = val.parse::<usize>().ok();
                } else if key.eq_ignore_ascii_case("transfer-encoding")
                    && val.to_ascii_lowercase().contains("chunked")
                {
                    is_chunked = true;
                } else if key.eq_ignore_ascii_case("connection")
                    && val.to_ascii_lowercase().contains("close")
                {
                    conn_close = true;
                }
            }
        }

        let body_start = header_sep + 4;
        if is_chunked {
            let mut body = Vec::new();
            let mut pos = body_start;
            loop {
                let line_end = loop {
                    if let Some(rel) = buf[pos..].windows(2).position(|w| w == b"\r\n") {
                        break pos + rel;
                    }
                    if buf.len() - pos > MAX_HTTP_HEADER_BYTES {
                        return None;
                    }
                    let n = stream.read(&mut tmp).await.ok()?;
                    if n == 0 {
                        return None;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                };
                let hex_line = std::str::from_utf8(&buf[pos..line_end]).ok()?.trim();
                let hex_only = hex_line.split(';').next().unwrap_or(hex_line).trim();
                let chunk_size = usize::from_str_radix(hex_only, 16).ok()?;
                pos = line_end + 2;

                if chunk_size == 0 {
                    // Consume trailing CRLF (or trailer headers ending with CRLFCRLF).
                    loop {
                        if buf.len() >= pos + 2 && &buf[pos..pos + 2] == b"\r\n" {
                            pos += 2;
                            break;
                        }
                        if let Some(rel) = buf[pos..].windows(4).position(|w| w == b"\r\n\r\n") {
                            pos += rel + 4;
                            break;
                        }
                        if buf.len() - pos > MAX_HTTP_HEADER_BYTES {
                            return None;
                        }
                        let n = stream.read(&mut tmp).await.ok()?;
                        if n == 0 {
                            return Some(HttpResponse {
                                status,
                                body,
                                keep_alive: false,
                            });
                        }
                        buf.extend_from_slice(&tmp[..n]);
                    }
                    let aligned = pos == buf.len();
                    return Some(HttpResponse {
                        status,
                        body,
                        keep_alive: !conn_close && aligned,
                    });
                }

                if body.len().saturating_add(chunk_size) > max_body {
                    return None;
                }
                let needed = pos + chunk_size + 2;
                while buf.len() < needed {
                    let rem = needed - buf.len();
                    let read_cap = rem.min(tmp.len());
                    let n = stream.read(&mut tmp[..read_cap]).await.ok()?;
                    if n == 0 {
                        return None;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                }
                body.extend_from_slice(&buf[pos..pos + chunk_size]);
                if &buf[pos + chunk_size..pos + chunk_size + 2] != b"\r\n" {
                    return None;
                }
                pos = needed;
            }
        }

        if let Some(cl) = content_length {
            if cl > max_body {
                return None;
            }
            let mut body = Vec::with_capacity(cl);
            let avail = buf.len().saturating_sub(body_start);
            let take = avail.min(cl);
            body.extend_from_slice(&buf[body_start..body_start + take]);
            let trailing = avail > cl;
            if body.len() < cl {
                let start = body.len();
                body.resize(cl, 0);
                stream.read_exact(&mut body[start..]).await.ok()?;
            }
            return Some(HttpResponse {
                status,
                body,
                keep_alive: !conn_close && !trailing,
            });
        }

        // Neither Content-Length nor chunked framing: fall back to reading until EOF.
        let mut body = buf[body_start..].to_vec();
        if body.len() > max_body {
            return None;
        }
        loop {
            let n = stream.read(&mut tmp).await.ok()?;
            if n == 0 {
                break;
            }
            if body.len().saturating_add(n) > max_body {
                return None;
            }
            body.extend_from_slice(&tmp[..n]);
        }
        Some(HttpResponse {
            status,
            body,
            keep_alive: false,
        })
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
fn decode_http_response(raw: &[u8]) -> Option<Vec<u8>> {
    let sep = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..sep]).ok()?;
    let first_line = head.lines().next()?;
    if !first_line.contains(" 200") {
        return None;
    }
    let body = &raw[sep + 4..];
    let is_chunked = head
        .lines()
        .any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.to_ascii_lowercase().contains("chunked"));
    if !is_chunked {
        return Some(body.to_vec());
    }
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < body.len() {
        let crlf = body[pos..].windows(2).position(|w| w == b"\r\n")?;
        let hex_line = std::str::from_utf8(&body[pos..pos + crlf]).ok()?.trim();
        let hex_only = hex_line.split(';').next().unwrap_or(hex_line).trim();
        let size = usize::from_str_radix(hex_only, 16).ok()?;
        pos += crlf + 2;
        if size == 0 {
            break;
        }
        if pos + size > body.len() {
            return None;
        }
        out.extend_from_slice(&body[pos..pos + size]);
        pos += size + 2;
    }
    Some(out)
}

pub async fn connect_doh_tls(
    ep: &DohEndpoint,
    connector: &TlsConnector,
    protect: Option<&ProtectFn>,
    timeout: Duration,
) -> Option<TlsStream<TcpStream>> {
    let addr = SocketAddr::new(ep.connect_ip, ep.port);
    let tcp = connect_protected_tcp(addr, timeout, protect).await.ok()?;
    let _ = tcp.set_nodelay(true);
    let server_name = ServerName::try_from(ep.sni_host.clone()).ok()?;
    tokio::time::timeout(timeout, connector.connect(server_name, tcp))
        .await
        .ok()?
        .ok()
}

pub async fn send_doh_on_stream<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    ep: &DohEndpoint,
    wire_query: &[u8],
    keep_alive: bool,
    timeout: Duration,
) -> Option<(Vec<u8>, bool)> {
    let conn_hdr = if keep_alive { "keep-alive" } else { "close" };
    let req_head = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/dns-message\r\nAccept: application/dns-message\r\nContent-Length: {}\r\nConnection: {}\r\n\r\n",
        ep.path,
        ep.sni_host,
        wire_query.len(),
        conn_hdr
    );
    tokio::time::timeout(timeout, async {
        stream.write_all(req_head.as_bytes()).await?;
        stream.write_all(wire_query).await?;
        stream.flush().await
    })
    .await
    .ok()?
    .ok()?;

    let resp = read_http_response(stream, 16384, timeout).await?;
    if resp.status == 200 && resp.body.len() >= 12 {
        Some((resp.body, resp.keep_alive))
    } else {
        None
    }
}

/// Runs 1 untimed warm-up DoH query then measures 3 warm Keep-Alive queries on the same stream,
/// returning the fastest warm lookup in milliseconds (zero TCP/TLS handshake or EOF inflation).
pub async fn benchmark_doh_on_stream<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    ep: &DohEndpoint,
    wire_query: &[u8],
    timeout: Duration,
) -> Option<u32> {
    let (warm_body, warm_ka) = send_doh_on_stream(stream, ep, wire_query, true, timeout).await?;
    if parse_ipv4_answers(&warm_body).is_empty() || !warm_ka {
        return None;
    }

    let mut min_ms = u32::MAX;
    for _ in 0..3 {
        let t0 = Instant::now();
        let Some((body, ka)) = send_doh_on_stream(stream, ep, wire_query, true, timeout).await else {
            break;
        };
        let elapsed = t0.elapsed().as_millis().min(9999) as u32;
        if !parse_ipv4_answers(&body).is_empty() {
            min_ms = min_ms.min(elapsed.max(1));
        }
        if !ka {
            break;
        }
    }

    if min_ms == u32::MAX { None } else { Some(min_ms) }
}

struct CacheEntry {
    response: Vec<u8>,
    expires_at: Instant,
}

struct PooledConn {
    stream: TlsStream<TcpStream>,
    last_used: Instant,
}

type InFlightSlot = watch::Receiver<Option<Option<Vec<u8>>>>;

struct InFlightGuard<'a> {
    map: &'a Mutex<HashMap<(String, u16), InFlightSlot>>,
    key: (String, u16),
    tx: Option<watch::Sender<Option<Option<Vec<u8>>>>>,
}

impl<'a> InFlightGuard<'a> {
    fn finish(mut self, result: Option<Vec<u8>>) {
        if let Ok(mut guard) = self.map.lock() {
            guard.remove(&self.key);
        }
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Some(result));
        }
    }
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            if let Ok(mut guard) = self.map.lock() {
                guard.remove(&self.key);
            }
            let _ = tx.send(Some(None));
        }
    }
}

pub struct DohClient {
    endpoints: Vec<DohEndpoint>,
    connector: TlsConnector,
    protect: Option<ProtectFn>,
    cache: Mutex<HashMap<(String, u16), CacheEntry>>,
    pools: Vec<Mutex<VecDeque<PooledConn>>>,
    in_flight: Mutex<HashMap<(String, u16), InFlightSlot>>,
}

impl DohClient {
    pub fn new(cfg: &AndroidConfig, protect: Option<ProtectFn>) -> Self {
        let endpoints = resolve_doh_endpoints(cfg);
        let pools = (0..endpoints.len())
            .map(|_| Mutex::new(VecDeque::with_capacity(POOL_MAX_IDLE_PER_EP)))
            .collect();
        Self {
            endpoints,
            connector: build_tls_connector(),
            protect,
            cache: Mutex::new(HashMap::new()),
            pools,
            in_flight: Mutex::new(HashMap::new()),
        }
    }

    fn pop_pooled(&self, ep_idx: usize) -> Option<TlsStream<TcpStream>> {
        let pool = self.pools.get(ep_idx)?;
        let mut guard = pool.lock().ok()?;
        let now = Instant::now();
        while let Some(conn) = guard.pop_back() {
            if now.duration_since(conn.last_used) <= POOL_IDLE_TTL {
                return Some(conn.stream);
            }
        }
        None
    }

    fn push_pooled(&self, ep_idx: usize, stream: TlsStream<TcpStream>) {
        if let Some(pool) = self.pools.get(ep_idx) {
            if let Ok(mut guard) = pool.lock() {
                while guard.len() >= POOL_MAX_IDLE_PER_EP {
                    guard.pop_front();
                }
                guard.push_back(PooledConn {
                    stream,
                    last_used: Instant::now(),
                });
            }
        }
    }

    async fn query_endpoint_pooled(
        &self,
        ep_idx: usize,
        wire_query: &[u8],
        timeout: Duration,
    ) -> Option<Vec<u8>> {
        let ep = self.endpoints.get(ep_idx)?;
        // Try a warm pooled TLS socket first; if stale/closed, transparently fall back to a fresh one.
        if let Some(mut pooled) = self.pop_pooled(ep_idx) {
            if let Some((body, keep_alive)) =
                send_doh_on_stream(&mut pooled, ep, wire_query, true, timeout).await
            {
                if keep_alive {
                    self.push_pooled(ep_idx, pooled);
                }
                return Some(body);
            }
        }

        let mut fresh = connect_doh_tls(ep, &self.connector, self.protect.as_ref(), timeout).await?;
        let (body, keep_alive) =
            send_doh_on_stream(&mut fresh, ep, wire_query, true, timeout).await?;
        if keep_alive {
            self.push_pooled(ep_idx, fresh);
        }
        Some(body)
    }

    pub async fn resolve_wire(&self, query: &[u8]) -> Option<(Vec<u8>, bool)> {
        if query.len() < 12 || query.len() > 1400 {
            return None;
        }
        let txid = u16::from_be_bytes([query[0], query[1]]);
        let question = parse_dns_question(query);
        let key = question.as_ref().map(|q| (q.qname.clone(), q.qtype));

        if let Some(ref k) = key {
            if let Ok(guard) = self.cache.lock() {
                if let Some(entry) = guard.get(k) {
                    if entry.expires_at > Instant::now() {
                        if let Some(reply) = rewrite_dns_txid(&entry.response, txid) {
                            return Some((reply, true));
                        }
                    }
                }
            }
        }

        // Coalesce concurrent cache misses for the same (qname, qtype) into one upstream DoH query.
        let mut waiter_rx: Option<InFlightSlot> = None;
        let mut leader_guard: Option<InFlightGuard<'_>> = None;
        if let Some(ref k) = key {
            if let Ok(mut guard) = self.in_flight.lock() {
                if let Some(rx) = guard.get(k) {
                    waiter_rx = Some(rx.clone());
                } else {
                    let (tx, rx) = watch::channel(None);
                    guard.insert(k.clone(), rx);
                    leader_guard = Some(InFlightGuard {
                        map: &self.in_flight,
                        key: k.clone(),
                        tx: Some(tx),
                    });
                }
            }
        }

        if let Some(mut rx) = waiter_rx {
            let ready = rx.wait_for(|v| v.is_some()).await.ok()?;
            let resp = ready.as_ref().and_then(|inner| inner.as_ref())?;
            let reply = rewrite_dns_txid(resp, txid)?;
            return Some((reply, true));
        }

        let mut normalized_query = query.to_vec();
        normalized_query[0] = 0;
        normalized_query[1] = 0;

        let mut resolved: Option<Vec<u8>> = None;
        for ep_idx in 0..self.endpoints.len() {
            if let Some(resp) = self
                .query_endpoint_pooled(ep_idx, &normalized_query, Duration::from_millis(3500))
                .await
            {
                if resp.len() >= 12 {
                    if let Some(ref k) = key {
                        let ttl = extract_min_ttl(&resp);
                        if let Ok(mut guard) = self.cache.lock() {
                            if guard.len() >= 512 {
                                let now = Instant::now();
                                guard.retain(|_, v| v.expires_at > now);
                                if guard.len() >= 512 {
                                    guard.clear();
                                }
                            }
                            guard.insert(
                                k.clone(),
                                CacheEntry {
                                    response: resp.clone(),
                                    expires_at: Instant::now() + Duration::from_secs(ttl as u64),
                                },
                            );
                        }
                    }
                    resolved = Some(resp);
                    break;
                }
            }
        }

        if let Some(guard) = leader_guard {
            guard.finish(resolved.clone());
        }

        let resp = resolved?;
        let reply = rewrite_dns_txid(&resp, txid)?;
        Some((reply, false))
    }
}

pub async fn query_endpoint_once(
    ep: &DohEndpoint,
    wire_query: &[u8],
    connector: &TlsConnector,
    protect: Option<&ProtectFn>,
    timeout: Duration,
) -> Option<Vec<u8>> {
    let mut tls = connect_doh_tls(ep, connector, protect, timeout).await?;
    let (body, _) = send_doh_on_stream(&mut tls, ep, wire_query, false, timeout).await?;
    Some(body)
}

pub async fn benchmark_provider_id(id: &str, protect: Option<ProtectFn>) -> DnsBenchItem {
    let Some(ep) = endpoint_for_provider_id(id) else {
        return DnsBenchItem {
            id: id.to_string(),
            ok: false,
            doh_ms: 0,
        };
    };
    let Some(query) = build_dns_query(0, "www.cloudflare.com", 1) else {
        return DnsBenchItem {
            id: id.to_string(),
            ok: false,
            doh_ms: 0,
        };
    };
    let connector = build_tls_connector();
    let timeout = Duration::from_millis(3500);

    // Warm persistent TLS connection once, then time pure warm DoH round-trips (no cold handshake/EOF bias).
    let Some(mut tls) = connect_doh_tls(&ep, &connector, protect.as_ref(), timeout).await else {
        return DnsBenchItem {
            id: id.to_string(),
            ok: false,
            doh_ms: 0,
        };
    };

    if let Some(ms) = benchmark_doh_on_stream(&mut tls, &ep, &query, timeout).await {
        return DnsBenchItem {
            id: id.to_string(),
            ok: true,
            doh_ms: ms,
        };
    }

    // Fallback for servers that send Connection: close after the first query:
    // establish TLS first, then measure only the DoH request/response exchange.
    let Some(mut fresh) = connect_doh_tls(&ep, &connector, protect.as_ref(), timeout).await else {
        return DnsBenchItem {
            id: id.to_string(),
            ok: false,
            doh_ms: 0,
        };
    };
    let t0 = Instant::now();
    let ok = send_doh_on_stream(&mut fresh, &ep, &query, false, timeout)
        .await
        .map(|(resp, _)| !parse_ipv4_answers(&resp).is_empty())
        .unwrap_or(false);
    let ms = t0.elapsed().as_millis().min(9999) as u32;
    DnsBenchItem {
        id: id.to_string(),
        ok,
        doh_ms: if ok { ms.max(1) } else { 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn builds_and_parses_dns_wire_query_and_txid() {
        let q = build_dns_query(0x1234, "www.cloudflare.com", 1).expect("query");
        let parsed = parse_dns_question(&q).expect("parsed");
        assert_eq!(parsed.qname, "www.cloudflare.com");
        assert_eq!(parsed.qtype, 1);
        assert_eq!(parsed.qclass, 1);

        let rewritten = rewrite_dns_txid(&q, 0xABCD).expect("txid");
        assert_eq!(&rewritten[0..2], &[0xAB, 0xCD]);
        assert_eq!(&rewritten[2..], &q[2..]);
    }

    #[test]
    fn resolves_builtin_bootstrap_standard_and_custom_doh_endpoints() {
        let mut cfg = AndroidConfig::default();
        cfg.dns_profile = "controld-adblock".into();
        let eps = resolve_doh_endpoints(&cfg);
        assert_eq!(eps.len(), 1);
        assert_eq!(eps[0].connect_ip, IpAddr::V4(Ipv4Addr::new(76, 76, 2, 2)));
        assert_eq!(eps[0].sni_host, "freedns.controld.com");
        assert_eq!(eps[0].path, "/p2");

        cfg.dns_profile = "standard".into();
        let multi = resolve_doh_endpoints(&cfg);
        assert_eq!(multi.len(), 3);
        assert_eq!(multi[0].connect_ip, IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)));
        assert_eq!(multi[1].connect_ip, IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)));
        assert_eq!(multi[2].connect_ip, IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)));

        cfg.dns_url = "https://dns.nextdns.io/abc123".into();
        cfg.dns_bootstrap = "45.90.28.0".into();
        let custom = resolve_doh_endpoints(&cfg);
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].connect_ip, IpAddr::V4(Ipv4Addr::new(45, 90, 28, 0)));
        assert_eq!(custom[0].sni_host, "dns.nextdns.io");
        assert_eq!(custom[0].path, "/abc123");
    }

    #[test]
    fn extracts_ipv4_a_records_with_name_compression() {
        let mut resp = build_dns_query(0x4242, "example.com", 1).unwrap();
        resp[2] = 0x81;
        resp[3] = 0x80;
        resp[7] = 1;
        resp.extend_from_slice(&[
            0xC0, 0x0C,
            0x00, 0x01,
            0x00, 0x01,
            0x00, 0x00, 0x00, 0x3C,
            0x00, 0x04,
            93, 184, 216, 34,
        ]);
        assert_eq!(parse_ipv4_answers(&resp), vec![Ipv4Addr::new(93, 184, 216, 34)]);
        assert_eq!(extract_min_ttl(&resp), 60);
    }

    #[test]
    fn decodes_chunked_and_plain_http_responses() {
        let plain = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nABCD";
        assert_eq!(decode_http_response(plain).as_deref(), Some(b"ABCD".as_slice()));

        let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nAB\r\n2\r\nCD\r\n0\r\n\r\n";
        assert_eq!(decode_http_response(chunked).as_deref(), Some(b"ABCD".as_slice()));

        let err = b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
        assert!(decode_http_response(err).is_none());
    }

    #[tokio::test]
    async fn read_http_response_returns_immediately_on_content_length_without_eof() {
        use tokio::io::AsyncWriteExt;
        let (mut server, mut client) = tokio::io::duplex(4096);
        let server_task = tokio::spawn(async move {
            server
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: keep-alive\r\n\r\nABCD")
                .await
                .unwrap();
            // Intentionally keep `server` open to prove the reader does not wait for EOF.
            tokio::time::sleep(Duration::from_millis(40)).await;
            server
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nXYZ")
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });

        let first = tokio::time::timeout(
            Duration::from_millis(250),
            read_http_response(&mut client, 16384, Duration::from_secs(1)),
        )
        .await
        .expect("must not wait for EOF")
        .expect("first response");
        assert_eq!(first.status, 200);
        assert_eq!(first.body, b"ABCD");
        assert!(first.keep_alive);

        let second = tokio::time::timeout(
            Duration::from_millis(250),
            read_http_response(&mut client, 16384, Duration::from_secs(1)),
        )
        .await
        .expect("second response must reuse open stream")
        .expect("second response");
        assert_eq!(second.status, 200);
        assert_eq!(second.body, b"XYZ");
        assert!(second.keep_alive);

        server_task.abort();
    }

    #[tokio::test]
    async fn read_http_response_handles_chunked_transfer_without_eof() {
        use tokio::io::AsyncWriteExt;
        let (mut server, mut client) = tokio::io::duplex(4096);
        let server_task = tokio::spawn(async move {
            server
                .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nAB\r\n3\r\nCDE\r\n0\r\n\r\n")
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });

        let resp = tokio::time::timeout(
            Duration::from_millis(250),
            read_http_response(&mut client, 16384, Duration::from_secs(1)),
        )
        .await
        .expect("chunked reader must stop at zero chunk without EOF")
        .expect("chunked response");
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, b"ABCDE");
        assert!(resp.keep_alive);

        server_task.abort();
    }

    #[tokio::test]
    async fn benchmark_warm_stream_excludes_slow_warmup_and_picks_min_warm_ms() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (mut server, mut client) = tokio::io::duplex(8192);
        let query = build_dns_query(0, "www.cloudflare.com", 1).unwrap();

        let mut dns_reply = query.clone();
        dns_reply[2] = 0x81;
        dns_reply[3] = 0x80;
        dns_reply[7] = 1;
        dns_reply.extend_from_slice(&[
            0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x04, 1, 1, 1, 1,
        ]);

        let server_task = tokio::spawn(async move {
            let delays = [140u64, 38, 12, 30];
            let mut req_buf = [0u8; 1024];
            for delay in delays {
                let _ = server.read(&mut req_buf).await.unwrap();
                tokio::time::sleep(Duration::from_millis(delay)).await;
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n",
                    dns_reply.len()
                );
                server.write_all(head.as_bytes()).await.unwrap();
                server.write_all(&dns_reply).await.unwrap();
                server.flush().await.unwrap();
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        });

        let ep = DohEndpoint {
            connect_ip: IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
            port: 443,
            sni_host: "1.1.1.1".into(),
            path: "/dns-query".into(),
        };
        let measured = benchmark_doh_on_stream(&mut client, &ep, &query, Duration::from_secs(2)).await;
        server_task.abort();

        let ms = measured.expect("warm benchmark must succeed");
        assert!(ms >= 8 && ms < 90, "expected warm min latency (~12ms), got {ms}ms");
    }
}
