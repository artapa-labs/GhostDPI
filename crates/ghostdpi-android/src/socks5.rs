use crate::config::{AndroidConfig, DpiStrategy};
use crate::dns_catalog::is_local_domain;
use crate::doh::{
    DohClient, ProtectFn, build_dns_query, configure_tcp_socket_buffers, connect_protected_tcp,
    parse_dns_question, parse_ipv4_answers,
};
use crate::tls::{
    extract_sni_string, is_quic_initial, mutate_http_hostcase, should_apply_dpi, split_tcp_at_sni,
    split_tls_records_at_sni, split_tls_records_multi,
};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream, UdpSocket};
use tokio::sync::Notify;

const RELAY_BUF_SIZE: usize = 65_536;

#[derive(Debug, Clone, Default, Serialize)]
pub struct EngineStats {
    pub running: bool,
    pub listen_port: u16,
    pub active_conns: u64,
    pub total_conns: u64,
    pub dpi_bypasses: u64,
    pub doh_queries: u64,
    pub doh_cache_hits: u64,
    pub quic_dropped: u64,
    pub uptime_secs: u64,
}

struct SharedState {
    cfg: AndroidConfig,
    doh: DohClient,
    protect: Option<ProtectFn>,
    running: AtomicBool,
    listen_port: u16,
    started_at: Instant,
    active_conns: AtomicU64,
    total_conns: AtomicU64,
    dpi_bypasses: AtomicU64,
    doh_queries: AtomicU64,
    doh_cache_hits: AtomicU64,
    quic_dropped: AtomicU64,
    logs: Mutex<VecDeque<String>>,
    shutdown: Notify,
}

impl SharedState {
    fn log(&self, msg: String) {
        if let Ok(mut guard) = self.logs.lock() {
            if guard.len() >= 200 {
                guard.pop_front();
            }
            guard.push_back(msg);
        }
    }

    fn snapshot(&self) -> EngineStats {
        let running = self.running.load(Ordering::Relaxed);
        EngineStats {
            running,
            listen_port: self.listen_port,
            active_conns: self.active_conns.load(Ordering::Relaxed),
            total_conns: self.total_conns.load(Ordering::Relaxed),
            dpi_bypasses: self.dpi_bypasses.load(Ordering::Relaxed),
            doh_queries: self.doh_queries.load(Ordering::Relaxed),
            doh_cache_hits: self.doh_cache_hits.load(Ordering::Relaxed),
            quic_dropped: self.quic_dropped.load(Ordering::Relaxed),
            uptime_secs: if running {
                self.started_at.elapsed().as_secs()
            } else {
                0
            },
        }
    }
}

pub struct Socks5ServerHandle {
    pub port: u16,
    state: Arc<SharedState>,
}

impl Socks5ServerHandle {
    pub fn stats(&self) -> EngineStats {
        self.state.snapshot()
    }

    pub fn logs(&self) -> Vec<String> {
        self.state
            .logs
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn stop(&self) {
        if self.state.running.swap(false, Ordering::SeqCst) {
            self.state.log("GhostDPI Android engine stopped.".into());
            self.state.shutdown.notify_waiters();
        }
    }
}

#[derive(Debug, Clone)]
enum TargetAddr {
    Socket(SocketAddr),
    Domain(String, u16),
}

async fn bind_protected_udp(
    ipv6: bool,
    protect: Option<&ProtectFn>,
) -> std::io::Result<UdpSocket> {
    let bind_addr: SocketAddr = if ipv6 {
        SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0)
    } else {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0)
    };
    let sock = UdpSocket::bind(bind_addr).await?;
    #[cfg(unix)]
    if let Some(p) = protect {
        use std::os::unix::io::AsRawFd;
        if !p(sock.as_raw_fd()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "VpnService.protect failed for UDP",
            ));
        }
    }
    #[cfg(not(unix))]
    let _ = protect;
    Ok(sock)
}

#[cfg(unix)]
fn send_oob_byte(stream: &TcpStream, byte: u8) -> bool {
    use std::os::unix::io::AsRawFd;
    let fd = stream.as_raw_fd();
    let b = [byte];
    // SAFETY: `b` points to 1 valid initialized byte for the duration of the syscall.
    let rc = unsafe { libc::send(fd, b.as_ptr().cast(), 1, libc::MSG_OOB) };
    rc == 1
}

#[cfg(not(unix))]
fn send_oob_byte(_stream: &TcpStream, _byte: u8) -> bool {
    false
}

pub async fn start_socks5_server(
    mut cfg: AndroidConfig,
    protect: Option<ProtectFn>,
) -> std::io::Result<Socks5ServerHandle> {
    cfg.sanitize();
    // Configure 256 KB TCP socket buffers on the listener so every accepted loopback socket inherits them.
    let listen_sock = TcpSocket::new_v4()?;
    let _ = listen_sock.set_reuseaddr(true);
    configure_tcp_socket_buffers(&listen_sock);
    listen_sock.bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))?;
    let listener = listen_sock.listen(256)?;
    let port = listener.local_addr()?.port();
    let doh = DohClient::new(&cfg, protect.clone());

    let state = Arc::new(SharedState {
        cfg,
        doh,
        protect,
        running: AtomicBool::new(true),
        listen_port: port,
        started_at: Instant::now(),
        active_conns: AtomicU64::new(0),
        total_conns: AtomicU64::new(0),
        dpi_bypasses: AtomicU64::new(0),
        doh_queries: AtomicU64::new(0),
        doh_cache_hits: AtomicU64::new(0),
        quic_dropped: AtomicU64::new(0),
        logs: Mutex::new(VecDeque::with_capacity(200)),
        shutdown: Notify::new(),
    });

    state.log(format!(
        "GhostDPI Android core listening on 127.0.0.1:{} (strategy={}, dns={}, quic_block={})",
        port,
        state.cfg.strategy.id(),
        if state.cfg.dns_enabled {
            state.cfg.dns_profile.as_str()
        } else {
            "off"
        },
        state.cfg.block_quic
    ));

    let accept_state = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = accept_state.shutdown.notified() => break,
                res = listener.accept() => {
                    match res {
                        Ok((stream, _)) => {
                            let st = accept_state.clone();
                            tokio::spawn(async move {
                                st.active_conns.fetch_add(1, Ordering::Relaxed);
                                st.total_conns.fetch_add(1, Ordering::Relaxed);
                                let _ = handle_client(stream, st.clone()).await;
                                st.active_conns.fetch_sub(1, Ordering::Relaxed);
                            });
                        }
                        Err(_) => {
                            if !accept_state.running.load(Ordering::Relaxed) {
                                break;
                            }
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                    }
                }
            }
        }
    });

    Ok(Socks5ServerHandle { port, state })
}

async fn read_socks5_addr(stream: &mut TcpStream, atyp: u8) -> std::io::Result<TargetAddr> {
    match atyp {
        1 => {
            let mut buf = [0u8; 6];
            stream.read_exact(&mut buf).await?;
            let ip = IpAddr::V4(Ipv4Addr::new(buf[0], buf[1], buf[2], buf[3]));
            let port = u16::from_be_bytes([buf[4], buf[5]]);
            Ok(TargetAddr::Socket(SocketAddr::new(ip, port)))
        }
        3 => {
            let mut len_b = [0u8; 1];
            stream.read_exact(&mut len_b).await?;
            let dlen = len_b[0] as usize;
            let mut buf = vec![0u8; dlen + 2];
            stream.read_exact(&mut buf).await?;
            let host = String::from_utf8_lossy(&buf[..dlen]).into_owned();
            let port = u16::from_be_bytes([buf[dlen], buf[dlen + 1]]);
            Ok(TargetAddr::Domain(host, port))
        }
        4 => {
            let mut buf = [0u8; 18];
            stream.read_exact(&mut buf).await?;
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&buf[..16]);
            let ip = IpAddr::V6(Ipv6Addr::from(octets));
            let port = u16::from_be_bytes([buf[16], buf[17]]);
            Ok(TargetAddr::Socket(SocketAddr::new(ip, port)))
        }
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "unsupported SOCKS5 ATYP",
        )),
    }
}

async fn send_socks5_reply(stream: &mut TcpStream, rep: u8, bind_addr: SocketAddr) -> std::io::Result<()> {
    let mut out = Vec::with_capacity(22);
    out.push(5);
    out.push(rep);
    out.push(0);
    match bind_addr {
        SocketAddr::V4(v4) => {
            out.push(1);
            out.extend_from_slice(&v4.ip().octets());
            out.extend_from_slice(&v4.port().to_be_bytes());
        }
        SocketAddr::V6(v6) => {
            out.push(4);
            out.extend_from_slice(&v6.ip().octets());
            out.extend_from_slice(&v6.port().to_be_bytes());
        }
    }
    stream.write_all(&out).await
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn handle_client(mut client: TcpStream, state: Arc<SharedState>) -> std::io::Result<()> {
    let _ = client.set_nodelay(true);
    let mut head = [0u8; 2];
    client.read_exact(&mut head).await?;
    if head[0] != 5 {
        return Ok(());
    }
    let nmethods = head[1] as usize;
    let mut methods = vec![0u8; nmethods];
    client.read_exact(&mut methods).await?;

    if !state.cfg.auth_token.is_empty() {
        // Require RFC 1929 username/password auth (method 0x02) so other local apps cannot abuse 127.0.0.1.
        if !methods.contains(&2) {
            client.write_all(&[5, 0xFF]).await?;
            return Ok(());
        }
        client.write_all(&[5, 2]).await?;

        let mut auth_head = [0u8; 2];
        client.read_exact(&mut auth_head).await?;
        if auth_head[0] != 1 {
            client.write_all(&[1, 1]).await?;
            return Ok(());
        }
        let ulen = auth_head[1] as usize;
        let mut user = vec![0u8; ulen];
        client.read_exact(&mut user).await?;
        let mut plen_b = [0u8; 1];
        client.read_exact(&mut plen_b).await?;
        let plen = plen_b[0] as usize;
        let mut pass = vec![0u8; plen];
        client.read_exact(&mut pass).await?;

        let user_ok = constant_time_eq(&user, b"ghostdpi");
        let pass_ok = constant_time_eq(&pass, state.cfg.auth_token.as_bytes());
        if !(user_ok && pass_ok) {
            client.write_all(&[1, 1]).await?;
            return Ok(());
        }
        client.write_all(&[1, 0]).await?;
    } else {
        if !methods.contains(&0) {
            client.write_all(&[5, 0xFF]).await?;
            return Ok(());
        }
        client.write_all(&[5, 0]).await?;
    }

    let mut req = [0u8; 4];
    client.read_exact(&mut req).await?;
    if req[0] != 5 {
        return Ok(());
    }
    let cmd = req[1];
    let target = read_socks5_addr(&mut client, req[3]).await?;

    match cmd {
        1 => handle_tcp_connect(client, target, state).await,
        3 => handle_udp_associate(client, state).await,
        _ => {
            let zero = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
            let _ = send_socks5_reply(&mut client, 0x07, zero).await;
            Ok(())
        }
    }
}

async fn resolve_target(target: TargetAddr, state: &SharedState) -> std::io::Result<(SocketAddr, Option<String>)> {
    match target {
        TargetAddr::Socket(sa) => Ok((sa, None)),
        TargetAddr::Domain(host, port) => {
            if state.cfg.dns_enabled && !is_local_domain(&host) {
                if let Some(q) = build_dns_query(0, &host, 1) {
                    if let Some((resp, hit)) = state.doh.resolve_wire(&q).await {
                        state.doh_queries.fetch_add(1, Ordering::Relaxed);
                        if hit {
                            state.doh_cache_hits.fetch_add(1, Ordering::Relaxed);
                        }
                        if let Some(ip) = parse_ipv4_answers(&resp).into_iter().next() {
                            return Ok((SocketAddr::new(IpAddr::V4(ip), port), Some(host)));
                        }
                    }
                }
            }
            let resolved = tokio::net::lookup_host((host.as_str(), port))
                .await?
                .next()
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "resolve failed"))?;
            Ok((resolved, Some(host)))
        }
    }
}

async fn handle_tcp_dns(mut client: TcpStream, state: Arc<SharedState>) -> std::io::Result<()> {
    let mut len_buf = [0u8; 2];
    if client.read_exact(&mut len_buf).await.is_err() {
        return Ok(());
    }
    let qlen = u16::from_be_bytes(len_buf) as usize;
    if qlen < 12 || qlen > 1400 {
        return Ok(());
    }
    let mut query = vec![0u8; qlen];
    client.read_exact(&mut query).await?;
    if let Some((reply, hit)) = state.doh.resolve_wire(&query).await {
        state.doh_queries.fetch_add(1, Ordering::Relaxed);
        if hit {
            state.doh_cache_hits.fetch_add(1, Ordering::Relaxed);
        }
        let rlen = (reply.len() as u16).to_be_bytes();
        client.write_all(&rlen).await?;
        client.write_all(&reply).await?;
    }
    Ok(())
}

async fn handle_tcp_connect(
    mut client: TcpStream,
    target: TargetAddr,
    state: Arc<SharedState>,
) -> std::io::Result<()> {
    let zero = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
    let dst_port = match &target {
        TargetAddr::Socket(sa) => sa.port(),
        TargetAddr::Domain(_, p) => *p,
    };

    if dst_port == 53 && state.cfg.dns_enabled {
        send_socks5_reply(&mut client, 0x00, zero).await?;
        return handle_tcp_dns(client, state).await;
    }

    let (remote_addr, target_host) = match resolve_target(target, &state).await {
        Ok(v) => v,
        Err(_) => {
            let _ = send_socks5_reply(&mut client, 0x04, zero).await;
            return Ok(());
        }
    };

    let mut upstream = match connect_protected_tcp(
        remote_addr,
        Duration::from_secs(8),
        state.protect.as_ref(),
    )
    .await
    {
        Ok(s) => s,
        Err(_) => {
            let _ = send_socks5_reply(&mut client, 0x05, zero).await;
            return Ok(());
        }
    };
    let _ = upstream.set_nodelay(true);
    let local_bind = upstream.local_addr().unwrap_or(zero);
    send_socks5_reply(&mut client, 0x00, local_bind).await?;

    // Peek first application chunk briefly so server-speaks-first protocols never stall.
    let mut first = vec![0u8; 16384];
    let n = match tokio::time::timeout(Duration::from_millis(60), client.read(&mut first)).await {
        Ok(Ok(0)) => return Ok(()),
        Ok(Ok(n)) => n,
        Ok(Err(e)) => return Err(e),
        Err(_) => 0,
    };

    if n > 0 {
        first.truncate(n);
        // If TLS ClientHello record arrived partially across two tiny local writes, wait briefly for the rest.
        if first.len() >= 5 && first[0] == 0x16 {
            let rec_len = u16::from_be_bytes([first[3], first[4]]) as usize;
            let needed = 5 + rec_len;
            if needed <= 16384 && first.len() < needed {
                let mut extra = vec![0u8; needed - first.len()];
                if let Ok(Ok(m)) =
                    tokio::time::timeout(Duration::from_millis(25), client.read(&mut extra)).await
                {
                    if m > 0 {
                        first.extend_from_slice(&extra[..m]);
                    }
                }
            }
        }
        send_first_payload(&mut upstream, &first, target_host.as_deref(), &state).await?;
    }

    let _ = tokio::io::copy_bidirectional_with_sizes(
        &mut client,
        &mut upstream,
        RELAY_BUF_SIZE,
        RELAY_BUF_SIZE,
    )
    .await;
    Ok(())
}

async fn write_chunks_delayed(
    upstream: &mut TcpStream,
    chunks: &[Vec<u8>],
    delay_ms: u64,
) -> std::io::Result<()> {
    for (idx, chunk) in chunks.iter().enumerate() {
        upstream.write_all(chunk).await?;
        upstream.flush().await?;
        if delay_ms > 0 && idx + 1 < chunks.len() {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }
    Ok(())
}

async fn send_first_payload(
    upstream: &mut TcpStream,
    first: &[u8],
    fallback_host: Option<&str>,
    state: &SharedState,
) -> std::io::Result<()> {
    if state.cfg.strategy == DpiStrategy::Direct {
        return upstream.write_all(first).await;
    }

    let effective_exclude = state.cfg.effective_exclude();
    let sni_host = extract_sni_string(first);
    let host_for_policy = sni_host.as_deref().or(fallback_host);

    if first.len() >= 10 && first[0] == 0x16 && first[5] == 0x01 {
        if !should_apply_dpi(
            host_for_policy,
            &state.cfg.list_mode,
            &effective_exclude,
            &state.cfg.include,
        ) {
            return upstream.write_all(first).await;
        }

        let delay = state.cfg.split_delay_ms;
        match state.cfg.strategy {
            DpiStrategy::TlsrecSni => {
                if let Some(parts) = split_tls_records_at_sni(first) {
                    state.dpi_bypasses.fetch_add(1, Ordering::Relaxed);
                    return write_chunks_delayed(upstream, &parts, delay).await;
                }
            }
            DpiStrategy::TlsrecMulti => {
                if let Some(parts) = split_tls_records_multi(first) {
                    state.dpi_bypasses.fetch_add(1, Ordering::Relaxed);
                    return write_chunks_delayed(upstream, &parts, delay).await;
                }
            }
            DpiStrategy::SplitSni => {
                if let Some((a, b)) = split_tcp_at_sni(first) {
                    state.dpi_bypasses.fetch_add(1, Ordering::Relaxed);
                    return write_chunks_delayed(upstream, &[a, b], delay).await;
                }
            }
            DpiStrategy::OobSni => {
                if let Some((a, b)) = split_tcp_at_sni(first) {
                    state.dpi_bypasses.fetch_add(1, Ordering::Relaxed);
                    upstream.write_all(&a).await?;
                    upstream.flush().await?;
                    let _ = send_oob_byte(upstream, 0x00);
                    if delay > 0 {
                        tokio::time::sleep(Duration::from_millis(delay)).await;
                    }
                    return upstream.write_all(&b).await;
                }
            }
            DpiStrategy::Direct => {}
        }
    } else if state.cfg.http_hostcase {
        if should_apply_dpi(
            host_for_policy,
            &state.cfg.list_mode,
            &effective_exclude,
            &state.cfg.include,
        ) {
            if let Some(mutated) = mutate_http_hostcase(first) {
                state.dpi_bypasses.fetch_add(1, Ordering::Relaxed);
                let cut = 4.min(mutated.len());
                return write_chunks_delayed(
                    upstream,
                    &[mutated[..cut].to_vec(), mutated[cut..].to_vec()],
                    state.cfg.split_delay_ms,
                )
                .await;
            }
        }
    }

    upstream.write_all(first).await
}

fn parse_socks5_udp_packet(pkt: &[u8]) -> Option<(TargetAddr, &[u8])> {
    if pkt.len() < 7 || pkt[0] != 0 || pkt[1] != 0 || pkt[2] != 0 {
        return None;
    }
    match pkt[3] {
        1 => {
            if pkt.len() < 10 {
                return None;
            }
            let ip = IpAddr::V4(Ipv4Addr::new(pkt[4], pkt[5], pkt[6], pkt[7]));
            let port = u16::from_be_bytes([pkt[8], pkt[9]]);
            Some((TargetAddr::Socket(SocketAddr::new(ip, port)), &pkt[10..]))
        }
        3 => {
            let dlen = pkt[4] as usize;
            if pkt.len() < 5 + dlen + 2 {
                return None;
            }
            let host = String::from_utf8_lossy(&pkt[5..5 + dlen]).into_owned();
            let port = u16::from_be_bytes([pkt[5 + dlen], pkt[6 + dlen]]);
            Some((TargetAddr::Domain(host, port), &pkt[7 + dlen..]))
        }
        4 => {
            if pkt.len() < 22 {
                return None;
            }
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&pkt[4..20]);
            let ip = IpAddr::V6(Ipv6Addr::from(octets));
            let port = u16::from_be_bytes([pkt[20], pkt[21]]);
            Some((TargetAddr::Socket(SocketAddr::new(ip, port)), &pkt[22..]))
        }
        _ => None,
    }
}

fn wrap_socks5_udp_reply(src: SocketAddr, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(22 + payload.len());
    out.extend_from_slice(&[0, 0, 0]);
    match src {
        SocketAddr::V4(v4) => {
            out.push(1);
            out.extend_from_slice(&v4.ip().octets());
            out.extend_from_slice(&v4.port().to_be_bytes());
        }
        SocketAddr::V6(v6) => {
            out.push(4);
            out.extend_from_slice(&v6.ip().octets());
            out.extend_from_slice(&v6.port().to_be_bytes());
        }
    }
    out.extend_from_slice(payload);
    out
}

async fn handle_udp_associate(mut tcp_ctrl: TcpStream, state: Arc<SharedState>) -> std::io::Result<()> {
    let udp_in = Arc::new(UdpSocket::bind(("127.0.0.1", 0)).await?);
    let bind_addr = udp_in.local_addr()?;
    send_socks5_reply(&mut tcp_ctrl, 0x00, bind_addr).await?;

    let mut ctrl_buf = [0u8; 64];
    let mut pkt_buf = vec![0u8; 65535];
    let mut out_sockets: HashMap<bool, Arc<UdpSocket>> = HashMap::new();
    let client_peer: Arc<Mutex<Option<SocketAddr>>> = Arc::new(Mutex::new(None));
    let session_alive = Arc::new(AtomicBool::new(true));

    loop {
        tokio::select! {
            _ = state.shutdown.notified() => break,
            ctrl_res = tcp_ctrl.read(&mut ctrl_buf) => {
                match ctrl_res {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
            udp_res = udp_in.recv_from(&mut pkt_buf) => {
                let Ok((n, from_addr)) = udp_res else { break };
                if let Ok(mut g) = client_peer.lock() {
                    *g = Some(from_addr);
                }
                let Some((target, payload)) = parse_socks5_udp_packet(&pkt_buf[..n]) else {
                    continue;
                };
                let dst_addr = match target {
                    TargetAddr::Socket(sa) => sa,
                    TargetAddr::Domain(host, port) => {
                        match resolve_target(TargetAddr::Domain(host, port), &state).await {
                            Ok((sa, _)) => sa,
                            Err(_) => continue,
                        }
                    }
                };

                // 1) DNS interception over encrypted DoH
                if dst_addr.port() == 53 && state.cfg.dns_enabled {
                    let should_use_doh = parse_dns_question(payload)
                        .map(|q| !is_local_domain(&q.qname))
                        .unwrap_or(true);
                    if should_use_doh {
                        let st = state.clone();
                        let udp_reply_sock = udp_in.clone();
                        let qbytes = payload.to_vec();
                        tokio::spawn(async move {
                            if let Some((resp, hit)) = st.doh.resolve_wire(&qbytes).await {
                                st.doh_queries.fetch_add(1, Ordering::Relaxed);
                                if hit {
                                    st.doh_cache_hits.fetch_add(1, Ordering::Relaxed);
                                }
                                let wrapped = wrap_socks5_udp_reply(dst_addr, &resp);
                                let _ = udp_reply_sock.send_to(&wrapped, from_addr).await;
                            }
                        });
                        continue;
                    }
                }

                // 2) QUIC Initial drop so browsers fall back to TCP/TLS 443
                if dst_addr.port() == 443
                    && state.cfg.block_quic
                    && state.cfg.strategy != DpiStrategy::Direct
                    && is_quic_initial(payload)
                {
                    state.quic_dropped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }

                // 3) Transparent protected UDP forwarding (Discord voice, games, WebRTC)
                let is_v6 = dst_addr.is_ipv6();
                let out_sock = if let Some(existing) = out_sockets.get(&is_v6) {
                    existing.clone()
                } else {
                    match bind_protected_udp(is_v6, state.protect.as_ref()).await {
                        Ok(s) => {
                            let arc_s = Arc::new(s);
                            out_sockets.insert(is_v6, arc_s.clone());
                            let reader = arc_s.clone();
                            let reply_to = udp_in.clone();
                            let peer_slot = client_peer.clone();
                            let alive = session_alive.clone();
                            let st = state.clone();
                            tokio::spawn(async move {
                                let mut rbuf = vec![0u8; 65535];
                                while alive.load(Ordering::Relaxed) && st.running.load(Ordering::Relaxed) {
                                    match tokio::time::timeout(Duration::from_secs(30), reader.recv_from(&mut rbuf)).await {
                                        Ok(Ok((rn, rsrc))) => {
                                            let dest = peer_slot.lock().ok().and_then(|g| *g);
                                            if let Some(caddr) = dest {
                                                let wrapped = wrap_socks5_udp_reply(rsrc, &rbuf[..rn]);
                                                let _ = reply_to.send_to(&wrapped, caddr).await;
                                            }
                                        }
                                        Ok(Err(_)) => break,
                                        Err(_) => continue,
                                    }
                                }
                            });
                            arc_s
                        }
                        Err(_) => continue,
                    }
                };
                let _ = out_sock.send_to(payload, dst_addr).await;
            }
        }
    }

    session_alive.store(false, Ordering::SeqCst);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream, UdpSocket};

    fn sample_hello(sni: &str) -> Vec<u8> {
        let sni_b = sni.as_bytes();
        let mut ext = Vec::new();
        ext.extend_from_slice(&0u16.to_be_bytes());
        ext.extend_from_slice(&((sni_b.len() + 5) as u16).to_be_bytes());
        ext.extend_from_slice(&((sni_b.len() + 3) as u16).to_be_bytes());
        ext.push(0);
        ext.extend_from_slice(&(sni_b.len() as u16).to_be_bytes());
        ext.extend_from_slice(sni_b);

        let mut body = Vec::new();
        body.extend_from_slice(&0x0303u16.to_be_bytes());
        body.extend_from_slice(&[0x22u8; 32]);
        body.push(0);
        body.extend_from_slice(&2u16.to_be_bytes());
        body.extend_from_slice(&0x1301u16.to_be_bytes());
        body.push(1);
        body.push(0);
        body.extend_from_slice(&(ext.len() as u16).to_be_bytes());
        body.extend_from_slice(&ext);

        let mut hs = vec![
            0x01,
            0,
            ((body.len() >> 8) & 0xFF) as u8,
            (body.len() & 0xFF) as u8,
        ];
        hs.extend_from_slice(&body);
        let mut rec = vec![
            0x16,
            0x03,
            0x01,
            ((hs.len() >> 8) & 0xFF) as u8,
            (hs.len() & 0xFF) as u8,
        ];
        rec.extend_from_slice(&hs);
        rec
    }

    async fn socks5_connect(proxy_port: u16, target: SocketAddr) -> TcpStream {
        let mut client = TcpStream::connect(("127.0.0.1", proxy_port)).await.unwrap();
        client.write_all(&[5, 1, 0]).await.unwrap();
        let mut greet = [0u8; 2];
        client.read_exact(&mut greet).await.unwrap();
        assert_eq!(greet, [5, 0]);

        let ip = match target.ip() {
            IpAddr::V4(v4) => v4.octets(),
            _ => unreachable!(),
        };
        let mut req = vec![5, 1, 0, 1];
        req.extend_from_slice(&ip);
        req.extend_from_slice(&target.port().to_be_bytes());
        client.write_all(&req).await.unwrap();
        let mut rep = [0u8; 10];
        client.read_exact(&mut rep).await.unwrap();
        assert_eq!(rep[1], 0);
        client
    }

    #[tokio::test]
    async fn socks5_tcp_splits_tls_client_hello_across_records_and_relays_reply() {
        let target_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target_addr = target_listener.local_addr().unwrap();

        let target_task = tokio::spawn(async move {
            let (mut sock, _) = target_listener.accept().await.unwrap();
            let mut received = Vec::new();
            let mut buf = [0u8; 2048];
            let deadline = tokio::time::Instant::now() + Duration::from_millis(500);
            while tokio::time::Instant::now() < deadline {
                match tokio::time::timeout(Duration::from_millis(120), sock.read(&mut buf)).await {
                    Ok(Ok(0)) => break,
                    Ok(Ok(n)) => received.extend_from_slice(&buf[..n]),
                    _ => break,
                }
            }
            sock.write_all(b"SERVER_OK").await.unwrap();
            received
        });

        let mut cfg = AndroidConfig::default();
        cfg.strategy = DpiStrategy::TlsrecSni;
        cfg.split_delay_ms = 5;
        let handle = start_socks5_server(cfg, None).await.unwrap();

        let mut client = socks5_connect(handle.port, target_addr).await;
        let hello = sample_hello("blocked.example.test");
        client.write_all(&hello).await.unwrap();

        let mut reply = [0u8; 9];
        client.read_exact(&mut reply).await.unwrap();
        assert_eq!(&reply, b"SERVER_OK");

        let received = target_task.await.unwrap();
        assert_eq!(received.len(), hello.len() + 5);
        assert_eq!(received[0], 0x16);
        let r1_len = u16::from_be_bytes([received[3], received[4]]) as usize;
        assert_eq!(received[5 + r1_len], 0x16);
        assert!(handle.stats().dpi_bypasses >= 1);
        handle.stop();
    }

    #[tokio::test]
    async fn socks5_tcp_respects_exclude_list_and_mutates_http_hostcase() {
        let target_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target_addr = target_listener.local_addr().unwrap();

        let target_task = tokio::spawn(async move {
            let mut out = Vec::new();
            for _ in 0..2 {
                let (mut sock, _) = target_listener.accept().await.unwrap();
                let mut rec = Vec::new();
                let mut buf = [0u8; 2048];
                while let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(100), sock.read(&mut buf)).await {
                    if n == 0 { break; }
                    rec.extend_from_slice(&buf[..n]);
                }
                sock.write_all(b"OK").await.unwrap();
                out.push(rec);
            }
            out
        });

        let mut cfg = AndroidConfig::default();
        cfg.strategy = DpiStrategy::TlsrecSni;
        cfg.split_delay_ms = 2;
        cfg.exclude = vec!["garanti.com.tr".into()];
        let handle = start_socks5_server(cfg, None).await.unwrap();

        // 1) Excluded TLS host must pass untouched (exact byte length).
        let mut c1 = socks5_connect(handle.port, target_addr).await;
        let bank_hello = sample_hello("sub.garanti.com.tr");
        c1.write_all(&bank_hello).await.unwrap();
        let mut r1 = [0u8; 2];
        c1.read_exact(&mut r1).await.unwrap();

        // 2) Plain HTTP Host header gets mutated to hOsT:.
        let mut c2 = socks5_connect(handle.port, target_addr).await;
        let http_req = b"GET / HTTP/1.1\r\nHost: example.org\r\n\r\n";
        c2.write_all(http_req).await.unwrap();
        let mut r2 = [0u8; 2];
        c2.read_exact(&mut r2).await.unwrap();

        let captures = target_task.await.unwrap();
        assert_eq!(captures[0], bank_hello);
        assert!(captures[1].windows(6).any(|w| w == b"hOsT: "));
        handle.stop();
    }

    #[tokio::test]
    async fn socks5_udp_drops_quic_initial_and_forwards_regular_udp() {
        let echo_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let echo_addr = echo_sock.local_addr().unwrap();
        let echo_task = tokio::spawn(async move {
            let mut buf = [0u8; 2048];
            let (n, src) = echo_sock.recv_from(&mut buf).await.unwrap();
            echo_sock.send_to(&buf[..n], src).await.unwrap();
        });

        let cfg = AndroidConfig::default();
        let handle = start_socks5_server(cfg, None).await.unwrap();

        let mut ctrl = TcpStream::connect(("127.0.0.1", handle.port)).await.unwrap();
        ctrl.write_all(&[5, 1, 0]).await.unwrap();
        let mut greet = [0u8; 2];
        ctrl.read_exact(&mut greet).await.unwrap();
        // CMD=3 UDP ASSOCIATE to 0.0.0.0:0
        ctrl.write_all(&[5, 3, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
        let mut rep = [0u8; 10];
        ctrl.read_exact(&mut rep).await.unwrap();
        assert_eq!(rep[1], 0);
        let relay_port = u16::from_be_bytes([rep[8], rep[9]]);
        let relay_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), relay_port);

        let client_udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();

        // 1) Send QUIC Initial to 1.1.1.1:443 -> must be dropped and counted.
        let mut quic = vec![0u8; 1200];
        quic[0] = 0xC0;
        let quic_pkt = wrap_socks5_udp_reply(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443),
            &quic,
        );
        client_udp.send_to(&quic_pkt, relay_addr).await.unwrap();

        // 2) Send normal UDP datagram to local echo server -> must echo back.
        let ping_pkt = wrap_socks5_udp_reply(echo_addr, b"VOICE_PING");
        client_udp.send_to(&ping_pkt, relay_addr).await.unwrap();
        let mut rbuf = [0u8; 256];
        let (rn, _) = tokio::time::timeout(Duration::from_secs(2), client_udp.recv_from(&mut rbuf))
            .await
            .unwrap()
            .unwrap();
        let (_, echoed) = parse_socks5_udp_packet(&rbuf[..rn]).unwrap();
        assert_eq!(echoed, b"VOICE_PING");

        echo_task.await.unwrap();
        assert!(handle.stats().quic_dropped >= 1);
        handle.stop();
    }

    #[tokio::test]
    async fn socks5_enforces_rfc1929_auth_token_when_configured() {
        let mut cfg = AndroidConfig::default();
        cfg.auth_token = "secret-session-token-123".into();
        let handle = start_socks5_server(cfg, None).await.unwrap();

        // 1) Client offering only no-auth (0x00) must be rejected with 0xFF.
        let mut c1 = TcpStream::connect(("127.0.0.1", handle.port)).await.unwrap();
        c1.write_all(&[5, 1, 0]).await.unwrap();
        let mut r1 = [0u8; 2];
        c1.read_exact(&mut r1).await.unwrap();
        assert_eq!(r1, [5, 0xFF]);

        // 2) Client offering wrong password must be rejected with status 0x01.
        let mut c2 = TcpStream::connect(("127.0.0.1", handle.port)).await.unwrap();
        c2.write_all(&[5, 1, 2]).await.unwrap();
        let mut m2 = [0u8; 2];
        c2.read_exact(&mut m2).await.unwrap();
        assert_eq!(m2, [5, 2]);
        let mut bad = vec![1, 8];
        bad.extend_from_slice(b"ghostdpi");
        bad.push(5);
        bad.extend_from_slice(b"wrong");
        c2.write_all(&bad).await.unwrap();
        let mut a2 = [0u8; 2];
        c2.read_exact(&mut a2).await.unwrap();
        assert_eq!(a2, [1, 1]);

        // 3) Client with matching credentials succeeds with status 0x00.
        let mut c3 = TcpStream::connect(("127.0.0.1", handle.port)).await.unwrap();
        c3.write_all(&[5, 1, 2]).await.unwrap();
        let mut m3 = [0u8; 2];
        c3.read_exact(&mut m3).await.unwrap();
        assert_eq!(m3, [5, 2]);
        let tok = b"secret-session-token-123";
        let mut good = vec![1, 8];
        good.extend_from_slice(b"ghostdpi");
        good.push(tok.len() as u8);
        good.extend_from_slice(tok);
        c3.write_all(&good).await.unwrap();
        let mut a3 = [0u8; 2];
        c3.read_exact(&mut a3).await.unwrap();
        assert_eq!(a3, [1, 0]);

        handle.stop();
    }

    #[tokio::test]
    async fn socks5_supports_pipelined_auth_connect_and_bulk_transfer() {
        let target_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target_addr = target_listener.local_addr().unwrap();
        let payload_len = 256 * 1024;
        let expected: Vec<u8> = (0..payload_len).map(|i| (i % 251) as u8).collect();
        let expected_server = expected.clone();

        let target_task = tokio::spawn(async move {
            let (mut sock, _) = target_listener.accept().await.unwrap();
            let mut got = vec![0u8; expected_server.len()];
            sock.read_exact(&mut got).await.unwrap();
            assert_eq!(got, expected_server);
            sock.write_all(&got).await.unwrap();
        });

        let mut cfg = AndroidConfig::default();
        cfg.strategy = DpiStrategy::Direct;
        cfg.auth_token = "pipe-token-999".into();
        let handle = start_socks5_server(cfg, None).await.unwrap();

        let mut client = TcpStream::connect(("127.0.0.1", handle.port)).await.unwrap();
        let ip = match target_addr.ip() {
            IpAddr::V4(v4) => v4.octets(),
            _ => unreachable!(),
        };
        // Send greeting + RFC 1929 auth + CONNECT in one pipelined write (hev-socks5-tunnel pipeline: true).
        let tok = b"pipe-token-999";
        let mut pipelined = Vec::new();
        pipelined.extend_from_slice(&[5, 1, 2]);
        pipelined.extend_from_slice(&[1, 8]);
        pipelined.extend_from_slice(b"ghostdpi");
        pipelined.push(tok.len() as u8);
        pipelined.extend_from_slice(tok);
        pipelined.extend_from_slice(&[5, 1, 0, 1]);
        pipelined.extend_from_slice(&ip);
        pipelined.extend_from_slice(&target_addr.port().to_be_bytes());
        client.write_all(&pipelined).await.unwrap();

        let mut resp_head = [0u8; 14]; // 2 (method) + 2 (auth) + 10 (connect reply)
        client.read_exact(&mut resp_head).await.unwrap();
        assert_eq!(&resp_head[0..4], &[5, 2, 1, 0]);
        assert_eq!(resp_head[5], 0);

        client.write_all(&expected).await.unwrap();
        let mut echoed = vec![0u8; payload_len];
        client.read_exact(&mut echoed).await.unwrap();
        assert_eq!(echoed, expected);

        target_task.await.unwrap();
        handle.stop();
    }
}
