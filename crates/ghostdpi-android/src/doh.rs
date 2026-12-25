use crate::config::AndroidConfig;
use crate::dns_catalog::{find_provider, validate_custom_doh_url, validate_ipv4};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use serde::Serialize;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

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

#[cfg(unix)]
pub fn connect_protected_tcp(
    addr: SocketAddr,
    timeout: Duration,
    protect: Option<&ProtectFn>,
) -> impl std::future::Future<Output = std::io::Result<TcpStream>> {
    let protect = protect.cloned();
    async move {
        let sock = match addr {
            SocketAddr::V4(_) => tokio::net::TcpSocket::new_v4()?,
            SocketAddr::V6(_) => tokio::net::TcpSocket::new_v6()?,
        };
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
    tokio::time::timeout(timeout, TcpStream::connect(addr))
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "connect timeout"))?
}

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

struct CacheEntry {
    response: Vec<u8>,
    expires_at: Instant,
}

pub struct DohClient {
    endpoints: Vec<DohEndpoint>,
    connector: TlsConnector,
    protect: Option<ProtectFn>,
    cache: Mutex<HashMap<(String, u16), CacheEntry>>,
}

impl DohClient {
    pub fn new(cfg: &AndroidConfig, protect: Option<ProtectFn>) -> Self {
        Self {
            endpoints: resolve_doh_endpoints(cfg),
            connector: build_tls_connector(),
            protect,
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub async fn resolve_wire(&self, query: &[u8]) -> Option<(Vec<u8>, bool)> {
        if query.len() < 12 || query.len() > 1400 {
            return None;
        }
        let txid = u16::from_be_bytes([query[0], query[1]]);
        let question = parse_dns_question(query);

        if let Some(ref q) = question {
            let key = (q.qname.clone(), q.qtype);
            if let Ok(guard) = self.cache.lock() {
                if let Some(entry) = guard.get(&key) {
                    if entry.expires_at > Instant::now() {
                        if let Some(reply) = rewrite_dns_txid(&entry.response, txid) {
                            return Some((reply, true));
                        }
                    }
                }
            }
        }

        let mut normalized_query = query.to_vec();
        normalized_query[0] = 0;
        normalized_query[1] = 0;

        for ep in &self.endpoints {
            if let Some(resp) = query_endpoint_once(
                ep,
                &normalized_query,
                &self.connector,
                self.protect.as_ref(),
                Duration::from_millis(3500),
            )
            .await
            {
                if resp.len() >= 12 {
                    if let Some(ref q) = question {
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
                                (q.qname.clone(), q.qtype),
                                CacheEntry {
                                    response: resp.clone(),
                                    expires_at: Instant::now() + Duration::from_secs(ttl as u64),
                                },
                            );
                        }
                    }
                    if let Some(reply) = rewrite_dns_txid(&resp, txid) {
                        return Some((reply, false));
                    }
                }
            }
        }
        None
    }
}

pub async fn query_endpoint_once(
    ep: &DohEndpoint,
    wire_query: &[u8],
    connector: &TlsConnector,
    protect: Option<&ProtectFn>,
    timeout: Duration,
) -> Option<Vec<u8>> {
    let addr = SocketAddr::new(ep.connect_ip, ep.port);
    let tcp = connect_protected_tcp(addr, timeout, protect).await.ok()?;
    let _ = tcp.set_nodelay(true);
    let server_name = ServerName::try_from(ep.sni_host.clone()).ok()?;
    let mut tls = tokio::time::timeout(timeout, connector.connect(server_name, tcp))
        .await
        .ok()?
        .ok()?;

    let req_head = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/dns-message\r\nAccept: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        ep.path,
        ep.sni_host,
        wire_query.len()
    );
    tokio::time::timeout(timeout, async {
        tls.write_all(req_head.as_bytes()).await?;
        tls.write_all(wire_query).await?;
        tls.flush().await
    })
    .await
    .ok()?
    .ok()?;

    let mut raw = Vec::with_capacity(1024);
    let mut buf = [0u8; 2048];
    let _ = tokio::time::timeout(timeout, async {
        loop {
            match tls.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    raw.extend_from_slice(&buf[..n]);
                    if raw.len() > 16384 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    })
    .await;

    let body = decode_http_response(&raw)?;
    if body.len() >= 12 { Some(body) } else { None }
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
    let start = Instant::now();
    let ok = query_endpoint_once(&ep, &query, &connector, protect.as_ref(), Duration::from_millis(4500))
        .await
        .map(|resp| !parse_ipv4_answers(&resp).is_empty())
        .unwrap_or(false);
    let ms = start.elapsed().as_millis().min(9999) as u32;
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
}
