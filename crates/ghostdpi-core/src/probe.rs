use crate::config::{HostPin, State, normalize_hostname, read_system_hosts_pins};
use crate::dns_catalog::{DNS_CATALOG, DnsProvider, validate_custom_doh_url};
use crate::presets::{
    CandidateScore, DIRECT_STRATEGY, is_better_result, measure_candidate_order, spare_domain,
};
use crate::{CDN_BENCH_HOST, CONTROL_HOSTS, DEFAULT_PROBE_HOSTS};
use schannel::schannel_cred::{Direction, SchannelCred};
use schannel::tls_stream;
use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const DNS_BENCH_CONCURRENCY: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeError {
    None,
    Dns,
    TcpTimeout,
    Tcp,
    TlsTimeout,
    TlsCert,
    TlsReset,
}

#[derive(Debug, Clone)]
pub struct ProbeResult {
    pub host: String,
    pub ip: String,
    pub dns: bool,
    pub tcp: bool,
    pub tls: bool,
    pub tcp_ms: u32,
    pub tls_ms: u32,
    pub error: ProbeError,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FailureCauses {
    pub total: usize,
    pub dns: usize,
    pub tcp_fail: usize,
    pub tls_timeout: usize,
    pub tls_cert: usize,
    pub tls_reset: usize,
}

pub fn classify_failure_causes(results: &[ProbeResult]) -> FailureCauses {
    let mut c = FailureCauses::default();
    for r in results.iter().filter(|r| !r.tls) {
        c.total += 1;
        match r.error {
            ProbeError::Dns => c.dns += 1,
            ProbeError::Tcp | ProbeError::TcpTimeout => c.tcp_fail += 1,
            ProbeError::TlsTimeout => c.tls_timeout += 1,
            ProbeError::TlsCert => c.tls_cert += 1,
            ProbeError::TlsReset => c.tls_reset += 1,
            ProbeError::None => {
                if !r.dns {
                    c.dns += 1;
                } else if !r.tcp {
                    c.tcp_fail += 1;
                } else {
                    c.tls_reset += 1;
                }
            }
        }
    }
    c
}

/// Opens a verified Windows Schannel TLS connection to every host concurrently and closes
/// right after the handshake (matches real Windows browser/app ClientHello fingerprints).
pub fn probe_hosts(
    hosts: &[String],
    ip_overrides: Option<&[Option<String>]>,
    timeout_ms: u64,
) -> Vec<ProbeResult> {
    std::thread::scope(|s| {
        let handles: Vec<_> = hosts
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let ip_ov = ip_overrides
                    .and_then(|arr| arr.get(i))
                    .and_then(|o| o.as_deref());
                s.spawn(move || probe_one(h, ip_ov, timeout_ms))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

fn probe_one(host: &str, ip_override: Option<&str>, timeout_ms: u64) -> ProbeResult {
    let mut res = ProbeResult {
        host: host.to_string(),
        ip: String::new(),
        dns: false,
        tcp: false,
        tls: false,
        tcp_ms: 0,
        tls_ms: 0,
        error: ProbeError::None,
    };

    let ip: Option<IpAddr> = if let Some(raw) = ip_override {
        raw.parse::<IpAddr>().ok()
    } else {
        resolve_system_ipv4_first(host)
    };

    let Some(addr_ip) = ip else {
        res.error = ProbeError::Dns;
        return res;
    };
    res.dns = true;
    res.ip = addr_ip.to_string();

    let timeout = Duration::from_millis(timeout_ms);
    let t0 = Instant::now();
    let stream = match TcpStream::connect_timeout(&SocketAddr::new(addr_ip, 443), timeout) {
        Ok(s) => s,
        Err(e) => {
            res.error = if e.kind() == std::io::ErrorKind::TimedOut {
                ProbeError::TcpTimeout
            } else {
                ProbeError::Tcp
            };
            return res;
        }
    };
    res.tcp = true;
    res.tcp_ms = t0.elapsed().as_millis() as u32;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let cred = match SchannelCred::builder().acquire(Direction::Outbound) {
        Ok(c) => c,
        Err(_) => {
            res.error = ProbeError::TlsReset;
            return res;
        }
    };

    let t1 = Instant::now();
    let mut tls_builder = tls_stream::Builder::new();
    tls_builder.domain(host);
    match tls_builder.connect(cred, stream) {
        Ok(_) => {
            res.tls = true;
            res.tls_ms = t1.elapsed().as_millis() as u32;
        }
        Err(err) => {
            let msg = err.to_string().to_ascii_lowercase();
            let raw_code = match &err {
                schannel::tls_stream::HandshakeError::Failure(io_err) => io_err.raw_os_error(),
                _ => None,
            };
            let is_cert = matches!(
                raw_code,
                Some(-2146762495..=-2146762480) // CERT_E_* HRESULTs (0x800B0101..0x800B0110)
                    | Some(-2146893019)        // SEC_E_UNTRUSTED_ROOT
                    | Some(-2146893022)        // SEC_E_WRONG_PRINCIPAL
                    | Some(-2146893016)        // SEC_E_CERT_EXPIRED
            ) || msg.contains("cert")
                || msg.contains("trust")
                || msg.contains("principal");
            let is_timeout = matches!(raw_code, Some(10060)) || msg.contains("timed out");
            res.error = if is_cert {
                ProbeError::TlsCert
            } else if is_timeout {
                ProbeError::TlsTimeout
            } else {
                ProbeError::TlsReset
            };
        }
    }
    res
}

pub fn resolve_system_ipv4_first(host: &str) -> Option<IpAddr> {
    let addrs: Vec<SocketAddr> = (host, 443).to_socket_addrs().ok()?.collect();
    addrs
        .iter()
        .find(|a| a.is_ipv4())
        .or_else(|| addrs.first())
        .map(|a| a.ip())
}

pub fn resolve_system_ipv4_list(host: &str) -> Vec<String> {
    match (host, 443).to_socket_addrs() {
        Ok(iter) => iter
            .filter_map(|a| match a.ip() {
                IpAddr::V4(v4) => Some(v4.to_string()),
                IpAddr::V6(_) => None,
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Builds a minimal RFC 1035 standard A query (TXID=0 for RFC 8484 cacheability).
pub fn build_dns_a_query(domain: &str) -> Vec<u8> {
    let mut b = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in domain.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > 63 {
            continue;
        }
        b.push(label.len() as u8);
        b.extend_from_slice(label.as_bytes());
    }
    b.extend_from_slice(&[0, 0, 1, 0, 1]);
    b
}

/// Parses RFC 1035 wire DNS response: returns `(rcode, ipv4_addresses)`.
pub fn parse_dns_a_reply(m: &[u8]) -> Option<(u8, Vec<String>)> {
    if m.len() < 12 {
        return None;
    }
    let rcode = m[3] & 0x0F;
    let qd = u16::from_be_bytes([m[4], m[5]]) as usize;
    let an = u16::from_be_bytes([m[6], m[7]]) as usize;
    let mut pos = 12usize;

    fn skip_name(m: &[u8], mut p: usize) -> Option<usize> {
        let mut steps = 0;
        while p < m.len() && steps < 128 {
            steps += 1;
            let c = m[p];
            if c == 0 {
                return Some(p + 1);
            }
            if (c & 0xC0) == 0xC0 {
                return (p + 2 <= m.len()).then_some(p + 2);
            }
            if (c & 0xC0) != 0 {
                return None;
            }
            p += 1 + c as usize;
        }
        None
    }

    for _ in 0..qd {
        pos = skip_name(m, pos)?;
        if pos + 4 > m.len() {
            return None;
        }
        pos += 4;
    }
    let mut ips = Vec::new();
    for _ in 0..an {
        pos = skip_name(m, pos)?;
        if pos + 10 > m.len() {
            break;
        }
        let rtype = u16::from_be_bytes([m[pos], m[pos + 1]]);
        let rdlen = u16::from_be_bytes([m[pos + 8], m[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > m.len() {
            break;
        }
        if rtype == 1 && rdlen == 4 {
            ips.push(format!(
                "{}.{}.{}.{}",
                m[pos],
                m[pos + 1],
                m[pos + 2],
                m[pos + 3]
            ));
        }
        pos += rdlen;
    }
    Some((rcode, ips))
}

#[cfg(windows)]
pub fn winhttp_doh_query(
    host: &str,
    port: u16,
    path: &str,
    query: &[u8],
    timeout_ms: u32,
) -> Option<(Vec<u8>, u32)> {
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL,
        WINHTTP_PROTOCOL_FLAG_HTTP2, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
        WinHttpSetTimeouts,
    };

    let ua = wide("GhostDPI");
    let host_w = wide(host);
    let verb_w = wide("POST");
    let path_w = wide(path);
    let headers_w = wide("Content-Type: application/dns-message\r\nAccept: application/dns-message\r\n");

    unsafe {
        let session = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            return None;
        }
        let t = timeout_ms as i32;
        WinHttpSetTimeouts(session, t, t, t, t);
        let http2: u32 = WINHTTP_PROTOCOL_FLAG_HTTP2;
        WinHttpSetOption(
            session,
            WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL,
            (&http2 as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let conn = WinHttpConnect(session, host_w.as_ptr(), port, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return None;
        }

        let t0 = Instant::now();
        let req = WinHttpOpenRequest(
            conn,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            WINHTTP_FLAG_SECURE,
        );
        let mut result = None;
        if !req.is_null() {
            let ok = WinHttpSendRequest(
                req,
                headers_w.as_ptr(),
                u32::MAX,
                query.as_ptr() as *mut _,
                query.len() as u32,
                query.len() as u32,
                0,
            ) != 0
                && WinHttpReceiveResponse(req, std::ptr::null_mut()) != 0;
            if ok {
                let mut status: u32 = 0;
                let mut sz: u32 = std::mem::size_of::<u32>() as u32;
                if WinHttpQueryHeaders(
                    req,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    std::ptr::null(),
                    (&mut status as *mut u32).cast(),
                    &mut sz,
                    std::ptr::null_mut(),
                ) != 0
                    && status == 200
                {
                    let mut body = Vec::with_capacity(512);
                    let mut chunk = [0u8; 1024];
                    loop {
                        let mut got: u32 = 0;
                        if WinHttpReadData(req, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut got) == 0
                            || got == 0
                        {
                            break;
                        }
                        body.extend_from_slice(&chunk[..got as usize]);
                        if body.len() > 8192 {
                            break;
                        }
                    }
                    if body.len() >= 12 {
                        result = Some((body, t0.elapsed().as_millis() as u32));
                    }
                }
            }
            WinHttpCloseHandle(req);
        }
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);
        result
    }
}

#[cfg(not(windows))]
pub fn winhttp_doh_query(
    _host: &str,
    _port: u16,
    _path: &str,
    _query: &[u8],
    _timeout_ms: u32,
) -> Option<(Vec<u8>, u32)> {
    None
}

/// Resolves a domain over Cloudflare (1.1.1.1) or Google (8.8.8.8) DoH directly by IP.
pub fn resolve_via_doh(domain: &str, timeout_ms: u32) -> Option<(u8, Vec<String>)> {
    let q = build_dns_a_query(domain);
    for ip in ["1.1.1.1", "8.8.8.8"] {
        if let Some((body, _)) = winhttp_doh_query(ip, 443, "/dns-query", &q, timeout_ms) {
            if let Some(parsed) = parse_dns_a_reply(&body) {
                return Some(parsed);
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct DnsBenchResult {
    pub profile: String,
    pub ok: bool,
    pub doh_ms: u32,
    pub cdn_ip: String,
    pub cdn_tcp_ms: u32,
    pub score: u32,
}

pub fn run_bounded_parallel<T, R, F>(items: &[T], max_workers: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    if items.is_empty() {
        return Vec::new();
    }
    let worker_count = max_workers.clamp(1, items.len());
    let next_idx = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());

    std::thread::scope(|s| {
        for _ in 0..worker_count {
            let next_ref = &next_idx;
            let slots_ref = &slots;
            let f_ref = &f;
            s.spawn(move || loop {
                let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                if idx >= items.len() {
                    break;
                }
                let val = f_ref(&items[idx]);
                if let Ok(mut guard) = slots_ref.lock() {
                    guard[idx] = Some(val);
                }
            });
        }
    });

    slots
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .map(|slot| slot.expect("every benchmark slot filled"))
        .collect()
}

/// Measures warm DoH latency + TCP 443 RTT to the resolved CDN node with bounded concurrency
/// (max 4 workers) so 23 providers do not saturate home routers and inflate ms readings.
pub fn benchmark_dns_providers(providers: &[&DnsProvider], timeout_ms: u32) -> Vec<DnsBenchResult> {
    let query = build_dns_a_query(CDN_BENCH_HOST);
    run_bounded_parallel(providers, DNS_BENCH_CONCURRENCY, |p| {
        bench_one_provider(p.id, p.host, 443, p.path, &query, timeout_ms)
    })
}

/// Fast 4-provider wizard race (Google, Cloudflare, AdGuard Unfiltered, Quad9).
pub fn benchmark_fast_dns(timeout_ms: u32) -> Vec<DnsBenchResult> {
    let ids = ["google", "cloudflare", "adguard-unfiltered", "quad9"];
    let subset: Vec<&DnsProvider> = DNS_CATALOG
        .iter()
        .filter(|p| ids.contains(&p.id))
        .collect();
    benchmark_dns_providers(&subset, timeout_ms)
}

/// Full 23-provider live DNS speed race for the DNS Center.
pub fn benchmark_all_dns(timeout_ms: u32) -> Vec<DnsBenchResult> {
    let all: Vec<&DnsProvider> = DNS_CATALOG.iter().collect();
    benchmark_dns_providers(&all, timeout_ms)
}

pub fn benchmark_custom_doh(url: &str, timeout_ms: u32) -> Option<DnsBenchResult> {
    let (host, port, path) = validate_custom_doh_url(url)?;
    let q = build_dns_a_query(CDN_BENCH_HOST);
    Some(bench_one_provider("custom", &host, port, &path, &q, timeout_ms))
}

fn bench_one_provider(
    profile: &str,
    host: &str,
    port: u16,
    path: &str,
    query: &[u8],
    timeout_ms: u32,
) -> DnsBenchResult {
    let mut res = DnsBenchResult {
        profile: profile.to_string(),
        ok: false,
        doh_ms: 0,
        cdn_ip: String::new(),
        cdn_tcp_ms: timeout_ms,
        score: u32::MAX,
    };

    #[cfg(windows)]
    {
        use windows_sys::Win32::Networking::WinHttp::{
            WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL,
            WINHTTP_PROTOCOL_FLAG_HTTP2, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
            WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
            WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
            WinHttpSetOption, WinHttpSetTimeouts,
        };

        let ua = wide("GhostDPI");
        let host_w = wide(host);
        let verb_w = wide("POST");
        let path_w = wide(path);
        let headers_w =
            wide("Content-Type: application/dns-message\r\nAccept: application/dns-message\r\n");

        unsafe {
            let session = WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
            if session.is_null() {
                return res;
            }
            let t = timeout_ms as i32;
            WinHttpSetTimeouts(session, t, t, t, t);
            let http2: u32 = WINHTTP_PROTOCOL_FLAG_HTTP2;
            WinHttpSetOption(
                session,
                WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL,
                (&http2 as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let conn = WinHttpConnect(session, host_w.as_ptr(), port, 0);
            if conn.is_null() {
                WinHttpCloseHandle(session);
                return res;
            }

            let mut min_doh = u32::MAX;
            let mut last_body: Vec<u8> = Vec::new();
            // Attempt 0 warms TLS + HTTP/2; attempts 1..3 take the fastest warm lookup.
            for attempt in 0..4 {
                let t0 = Instant::now();
                let req = WinHttpOpenRequest(
                    conn,
                    verb_w.as_ptr(),
                    path_w.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    WINHTTP_FLAG_SECURE,
                );
                if req.is_null() {
                    break;
                }
                let mut status: u32 = 0;
                let mut sz: u32 = std::mem::size_of::<u32>() as u32;
                let ok = WinHttpSendRequest(
                    req,
                    headers_w.as_ptr(),
                    u32::MAX,
                    query.as_ptr() as *mut _,
                    query.len() as u32,
                    query.len() as u32,
                    0,
                ) != 0
                    && WinHttpReceiveResponse(req, std::ptr::null_mut()) != 0
                    && WinHttpQueryHeaders(
                        req,
                        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                        std::ptr::null(),
                        (&mut status as *mut u32).cast(),
                        &mut sz,
                        std::ptr::null_mut(),
                    ) != 0
                    && status == 200;
                let mut body = Vec::with_capacity(512);
                if ok {
                    let mut chunk = [0u8; 1024];
                    loop {
                        let mut got: u32 = 0;
                        if WinHttpReadData(
                            req,
                            chunk.as_mut_ptr().cast(),
                            chunk.len() as u32,
                            &mut got,
                        ) == 0
                            || got == 0
                        {
                            break;
                        }
                        body.extend_from_slice(&chunk[..got as usize]);
                        if body.len() > 4096 {
                            break;
                        }
                    }
                }
                WinHttpCloseHandle(req);
                if ok && body.len() >= 12 {
                    last_body = body;
                    if attempt > 0 {
                        let ms = t0.elapsed().as_millis() as u32;
                        if ms < min_doh {
                            min_doh = ms;
                        }
                    }
                } else if attempt == 0 {
                    break;
                }
            }
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);

            if min_doh == u32::MAX {
                return res;
            }
            res.doh_ms = min_doh.max(1);
            if let Some((_, ips)) = parse_dns_a_reply(&last_body) {
                if let Some(cdn_ip) = ips.into_iter().next() {
                    if let Ok(ip_addr) = cdn_ip.parse::<IpAddr>() {
                        let mut min_tcp = u32::MAX;
                        let dur = Duration::from_millis(timeout_ms as u64);
                        for _ in 0..2 {
                            let sw = Instant::now();
                            if TcpStream::connect_timeout(&SocketAddr::new(ip_addr, 443), dur).is_ok() {
                                let ms = sw.elapsed().as_millis() as u32;
                                if ms < min_tcp {
                                    min_tcp = ms;
                                }
                            }
                        }
                        if min_tcp != u32::MAX {
                            res.cdn_tcp_ms = min_tcp.max(1);
                        }
                    }
                    res.cdn_ip = cdn_ip;
                }
            }
            res.ok = true;
            res.score = res.doh_ms.saturating_add(res.cdn_tcp_ms.saturating_mul(2));
        }
    }
    res
}

pub fn select_best_dns(results: &[DnsBenchResult]) -> Option<&DnsBenchResult> {
    results
        .iter()
        .filter(|r| r.ok)
        .min_by_key(|r| (r.score, r.doh_ms))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteDiagnosis {
    InvalidHost,
    Clean,
    NxDomain,
    DnsBlock,
    DohOnly,
    IpBlock,
    TlsCert,
    TlsTimeout,
    DpiBlock,
    DnsFail,
}

#[derive(Debug, Clone)]
pub struct SiteTestReport {
    pub host: String,
    pub hosts_pin: Option<HostPin>,
    pub system_ip: String,
    pub doh_ip: String,
    pub tcp_ms: u32,
    pub tls_ms: u32,
    pub diagnosis: SiteDiagnosis,
}

pub fn test_single_site(raw_input: &str) -> SiteTestReport {
    let Some(host) = normalize_hostname(raw_input) else {
        return SiteTestReport {
            host: raw_input.trim().to_string(),
            hosts_pin: None,
            system_ip: String::new(),
            doh_ip: String::new(),
            tcp_ms: 0,
            tls_ms: 0,
            diagnosis: SiteDiagnosis::InvalidHost,
        };
    };

    let hosts_pin = read_system_hosts_pins(std::slice::from_ref(&host))
        .into_iter()
        .next();
    let sys_ips = resolve_system_ipv4_list(&host);
    let system_ip = sys_ips.first().cloned().unwrap_or_default();
    let doh = resolve_via_doh(&host, 3000);
    let doh_ip = doh
        .as_ref()
        .and_then(|(_, ips)| ips.first().cloned())
        .unwrap_or_default();

    if let Some((3, _)) = doh {
        return SiteTestReport {
            host,
            hosts_pin,
            system_ip,
            doh_ip,
            tcp_ms: 0,
            tls_ms: 0,
            diagnosis: SiteDiagnosis::NxDomain,
        };
    }

    let direct = probe_one(&host, None, 4000);
    if direct.tls {
        return SiteTestReport {
            host,
            hosts_pin,
            system_ip: if system_ip.is_empty() {
                direct.ip
            } else {
                system_ip
            },
            doh_ip,
            tcp_ms: direct.tcp_ms,
            tls_ms: direct.tls_ms,
            diagnosis: SiteDiagnosis::Clean,
        };
    }

    let via_doh = if !doh_ip.is_empty() {
        Some(probe_one(&host, Some(&doh_ip), 4000))
    } else {
        None
    };

    let diagnosis = if via_doh.as_ref().is_some_and(|r| r.tls) {
        if system_ip.is_empty() {
            SiteDiagnosis::DnsBlock
        } else {
            SiteDiagnosis::DohOnly
        }
    } else {
        let check = via_doh.as_ref().unwrap_or(&direct);
        if !check.dns {
            if !doh_ip.is_empty() {
                SiteDiagnosis::DnsBlock
            } else {
                SiteDiagnosis::DnsFail
            }
        } else if !check.tcp {
            SiteDiagnosis::IpBlock
        } else if check.error == ProbeError::TlsCert {
            SiteDiagnosis::TlsCert
        } else if check.error == ProbeError::TlsTimeout {
            SiteDiagnosis::TlsTimeout
        } else {
            SiteDiagnosis::DpiBlock
        }
    };

    let ref_res = via_doh.as_ref().unwrap_or(&direct);
    SiteTestReport {
        host,
        hosts_pin,
        system_ip,
        doh_ip,
        tcp_ms: ref_res.tcp_ms,
        tls_ms: ref_res.tls_ms,
        diagnosis,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureOutcome {
    pub full_pass_index: Option<usize>,
    pub chosen_index: Option<usize>,
    pub chosen_ttl: u8,
    pub spare_domains: Vec<String>,
    pub runs_tried: usize,
}

/// Pure, testable strategy selection engine matching v1.5.5's proven algorithm + v2.0 presets.
/// `eval_candidate(strategy_index, ttl, spare_excludes, timeout_ms)` runs one engine candidate
/// and returns its probe results.
pub fn select_working_strategy<F>(
    state: &State,
    pinned_hosts: &[String],
    mut eval_candidate: F,
) -> MeasureOutcome
where
    F: FnMut(usize, u8, &[String], u64) -> Vec<ProbeResult>,
{
    let pinned_set: HashSet<String> = pinned_hosts
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let mut probe_list: Vec<String> = state.probe_hosts();
    for &c in CONTROL_HOSTS {
        if !probe_list.iter().any(|h| h == c) {
            probe_list.push(c.to_string());
        }
    }
    probe_list.retain(|h| !pinned_set.contains(&h.to_ascii_lowercase()));

    let candidates = measure_candidate_order(state.strategy);
    let mut best_score: Option<CandidateScore> = None;
    let mut best_idx: Option<usize> = None;
    let mut best_ttl: u8 = 0;
    let mut best_failed: Vec<String> = Vec::new();
    let mut direct_open: HashSet<String> = HashSet::new();
    let mut runs_tried = 0usize;

    for cand in &candidates {
        runs_tried += 1;
        let timeout_ms = if cand.index == DIRECT_STRATEGY {
            3000
        } else {
            2000
        };
        let results = eval_candidate(cand.index, cand.ttl, &[], timeout_ms);
        let (score, all_ok, open, failed) = evaluate_probe_batch(&results);

        if cand.index == DIRECT_STRATEGY {
            direct_open = open.into_iter().collect();
        }
        if is_better_result(score, best_score, cand.index, cand.ttl) {
            best_score = Some(score);
            best_idx = Some(cand.index);
            best_ttl = cand.ttl;
            best_failed = failed;
        }
        if all_ok {
            return MeasureOutcome {
                full_pass_index: Some(cand.index),
                chosen_index: Some(cand.index),
                chosen_ttl: cand.ttl,
                spare_domains: Vec::new(),
                runs_tried,
            };
        }
    }

    // Auto-exclude retry: any probe host that opened untouched under Direct but failed under
    // the best DPI preset is spared by domain (e.g. tr.rbxcdn.com -> rbxcdn.com) and re-tested.
    let mut spare: Vec<String> = Vec::new();
    for h in &best_failed {
        if direct_open.contains(h) {
            let dom = spare_domain(h);
            if !spare.contains(&dom) {
                spare.push(dom);
            }
        }
    }

    if let Some(idx) = best_idx {
        if idx != DIRECT_STRATEGY && !spare.is_empty() {
            runs_tried += 1;
            let results = eval_candidate(idx, best_ttl, &spare, 2000);
            let (score, all_ok, _, _) = evaluate_probe_batch(&results);
            if all_ok {
                return MeasureOutcome {
                    full_pass_index: Some(idx),
                    chosen_index: Some(idx),
                    chosen_ttl: best_ttl,
                    spare_domains: spare,
                    runs_tried,
                };
            }
            if is_better_result(score, best_score, usize::MAX, 0) {
                return MeasureOutcome {
                    full_pass_index: None,
                    chosen_index: Some(idx),
                    chosen_ttl: best_ttl,
                    spare_domains: spare,
                    runs_tried,
                };
            }
        }
    }

    MeasureOutcome {
        full_pass_index: None,
        chosen_index: best_idx,
        chosen_ttl: best_ttl,
        spare_domains: Vec::new(),
        runs_tried,
    }
}

fn evaluate_probe_batch(results: &[ProbeResult]) -> (CandidateScore, bool, Vec<String>, Vec<String>) {
    let control_ok = results
        .iter()
        .any(|r| CONTROL_HOSTS.contains(&r.host.as_str()) && r.tls);
    let mut open = Vec::new();
    let mut failed = Vec::new();
    let mut priority = 0usize;
    for r in results {
        if r.tls {
            if DEFAULT_PROBE_HOSTS.contains(&r.host.as_str()) {
                priority += 1;
            }
            open.push(r.host.clone());
        } else {
            failed.push(r.host.clone());
        }
    }
    let all_ok = control_ok && failed.is_empty() && !results.is_empty();
    (
        CandidateScore {
            control_ok,
            priority,
            passed: open.len(),
        },
        all_ok,
        open,
        failed,
    )
}

#[cfg(windows)]
pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_res(host: &str, tls: bool, err: ProbeError) -> ProbeResult {
        ProbeResult {
            host: host.to_string(),
            ip: "1.2.3.4".into(),
            dns: err != ProbeError::Dns,
            tcp: !matches!(err, ProbeError::Dns | ProbeError::Tcp | ProbeError::TcpTimeout),
            tls,
            tcp_ms: 10,
            tls_ms: 20,
            error: err,
        }
    }

    #[test]
    fn failure_causes_classifies_all_five_kinds() {
        let batch = vec![
            mk_res("a", true, ProbeError::None),
            mk_res("b", false, ProbeError::Dns),
            mk_res("c", false, ProbeError::TcpTimeout),
            mk_res("d", false, ProbeError::TlsTimeout),
            mk_res("e", false, ProbeError::TlsCert),
            mk_res("f", false, ProbeError::TlsReset),
        ];
        assert_eq!(
            classify_failure_causes(&batch),
            FailureCauses {
                total: 5,
                dns: 1,
                tcp_fail: 1,
                tls_timeout: 1,
                tls_cert: 1,
                tls_reset: 1,
            }
        );
    }

    #[test]
    fn select_best_dns_picks_lowest_score() {
        let res = vec![
            DnsBenchResult { profile: "cloudflare".into(), ok: true, doh_ms: 44, cdn_ip: "".into(), cdn_tcp_ms: 42, score: 128 },
            DnsBenchResult { profile: "google".into(), ok: true, doh_ms: 23, cdn_ip: "".into(), cdn_tcp_ms: 5, score: 33 },
            DnsBenchResult { profile: "quad9".into(), ok: false, doh_ms: 0, cdn_ip: "".into(), cdn_tcp_ms: 0, score: 0 },
        ];
        assert_eq!(select_best_dns(&res).unwrap().profile, "google");
    }

    #[test]
    fn strategy_measure_direct_wins_when_unblocked() {
        let state = State::default();
        let all_hosts: Vec<String> = DEFAULT_PROBE_HOSTS
            .iter()
            .chain(CONTROL_HOSTS.iter())
            .map(|s| s.to_string())
            .collect();
        let out = select_working_strategy(&state, &[], |_, _, _, _| {
            all_hosts
                .iter()
                .map(|h| mk_res(h, true, ProbeError::None))
                .collect()
        });
        assert_eq!(out.full_pass_index, Some(DIRECT_STRATEGY));
        assert_eq!(out.runs_tried, 1);
    }

    #[test]
    fn strategy_measure_auto_excludes_direct_open_cdn_host() {
        // Simulates Türk Telekom: 4 blocked hosts fail under Direct, tr.rbxcdn.com opens under Direct
        // but fails under DPI presets; sparing rbxcdn.com lets Balanced pass 100%.
        let state = State::default();
        let all_hosts: Vec<String> = DEFAULT_PROBE_HOSTS
            .iter()
            .chain(CONTROL_HOSTS.iter())
            .map(|s| s.to_string())
            .collect();
        let out = select_working_strategy(&state, &[], |idx, _ttl, spared, _| {
            all_hosts
                .iter()
                .map(|h| {
                    let is_spared = spared
                        .iter()
                        .any(|s| h == s || h.ends_with(&format!(".{s}")));
                    let ok = if idx == DIRECT_STRATEGY || is_spared {
                        h == "tr.rbxcdn.com" || CONTROL_HOSTS.contains(&h.as_str())
                    } else {
                        h != "tr.rbxcdn.com"
                    };
                    mk_res(h, ok, if ok { ProbeError::None } else { ProbeError::TlsReset })
                })
                .collect()
        });
        assert_eq!(out.full_pass_index, Some(0));
        assert_eq!(out.spare_domains, vec!["rbxcdn.com"]);
    }

    #[test]
    fn strategy_measure_ignores_hosts_pinned_domains() {
        let state = State::default();
        let pinned = vec!["tr.rbxcdn.com".to_string()];
        let all_hosts: Vec<String> = DEFAULT_PROBE_HOSTS
            .iter()
            .chain(CONTROL_HOSTS.iter())
            .filter(|&&h| h != "tr.rbxcdn.com")
            .map(|s| s.to_string())
            .collect();
        let out = select_working_strategy(&state, &pinned, |idx, _, _, _| {
            all_hosts
                .iter()
                .map(|h| {
                    let ok = idx != DIRECT_STRATEGY || CONTROL_HOSTS.contains(&h.as_str());
                    mk_res(h, ok, if ok { ProbeError::None } else { ProbeError::TlsReset })
                })
                .collect()
        });
        assert_eq!(out.full_pass_index, Some(0));
        assert_eq!(out.runs_tried, 2); // Direct + Balanced
    }

    #[test]
    fn dns_wire_query_and_reply_roundtrip() {
        let q = build_dns_a_query("example.org");
        assert!(q.len() > 17);
        let mut r = q.clone();
        r[2] = 0x81;
        r[3] = 0x80;
        r[7] = 1;
        r.extend_from_slice(&[0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
        let (rcode, ips) = parse_dns_a_reply(&r).unwrap();
        assert_eq!(rcode, 0);
        assert_eq!(ips, vec!["93.184.216.34"]);
    }

    #[test]
    fn bounded_parallel_caps_active_workers_and_preserves_order() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let items: Vec<usize> = (0..12).collect();

        let out = run_bounded_parallel(&items, 4, |&v| {
            let now = active.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(12));
            active.fetch_sub(1, Ordering::SeqCst);
            v * 10
        });

        assert_eq!(out, (0..12).map(|v| v * 10).collect::<Vec<_>>());
        assert!(peak.load(Ordering::SeqCst) <= 4, "peak concurrency exceeded 4");
        assert!(peak.load(Ordering::SeqCst) >= 2, "expected parallel execution");
    }

    #[test]
    #[ignore = "live network dns race"]
    fn live_dns_race_smoke() {
        let t0 = Instant::now();
        let all = benchmark_all_dns(3500);
        let ok_count = all.iter().filter(|r| r.ok).count();
        println!("LIVE DESKTOP DNS RACE (23 providers, max 4 workers) in {:.2}s: {ok_count}/{} ok", t0.elapsed().as_secs_f64(), all.len());
        let mut sorted = all.clone();
        sorted.sort_by_key(|r| if r.ok { r.doh_ms } else { u32::MAX });
        for r in sorted.iter().take(8) {
            println!("  {:<20} ok={} doh={}ms cdn_tcp={}ms ip={}", r.profile, r.ok, r.doh_ms, r.cdn_tcp_ms, r.cdn_ip);
        }
        assert!(ok_count >= 18);
    }
}
