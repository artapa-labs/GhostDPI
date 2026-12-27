use crate::config::{AndroidConfig, DpiStrategy};
use crate::doh::{
    DohClient, ProtectFn, build_dns_query, build_tls_connector, connect_protected_tcp,
    parse_ipv4_answers,
};
use crate::socks5::start_socks5_server;
use crate::tls::normalize_domain;
use rustls::pki_types::ServerName;
use serde::Serialize;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

const DEFAULT_PROBE_HOSTS: &[&str] = &[
    "discord.com",
    "gateway.discord.gg",
    "cdn.discordapp.com",
    "www.roblox.com",
    "tr.rbxcdn.com",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockVerdict {
    Clean,
    DnsBlock,
    DpiBlock,
    IpBlock,
    NoInternet,
    InvalidHost,
}

#[derive(Debug, Clone, Serialize)]
pub struct SiteProbeResult {
    pub host: String,
    pub verdict: BlockVerdict,
    pub doh_ip: String,
    pub direct_ok: bool,
    pub bypassed_ok: bool,
    pub direct_ms: u32,
    pub bypassed_ms: u32,
    pub direct_tcp_ms: u32,
    pub direct_tls_ms: u32,
    pub bypassed_tcp_ms: u32,
    pub bypassed_tls_ms: u32,
    pub suggested_strategy: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoTuneResult {
    pub strategy: String,
    pub passed: usize,
    pub total: usize,
    pub control_ok: bool,
}

pub fn classify_probe_verdict(
    control_ok: bool,
    doh_resolved: bool,
    direct_ok: bool,
    bypassed_ok: bool,
) -> BlockVerdict {
    if !control_ok {
        return BlockVerdict::NoInternet;
    }
    if !doh_resolved {
        return BlockVerdict::DnsBlock;
    }
    if direct_ok {
        return BlockVerdict::Clean;
    }
    if bypassed_ok {
        return BlockVerdict::DpiBlock;
    }
    BlockVerdict::IpBlock
}

async fn tls_handshake_direct(
    ip: Ipv4Addr,
    host: &str,
    connector: &TlsConnector,
    protect: Option<&ProtectFn>,
    timeout: Duration,
) -> (bool, u32, u32) {
    let t_tcp = Instant::now();
    let addr = SocketAddr::new(IpAddr::V4(ip), 443);
    let Ok(tcp) = connect_protected_tcp(addr, timeout, protect).await else {
        return (false, 0, 0);
    };
    let tcp_ms = t_tcp.elapsed().as_millis().min(9999).max(1) as u32;
    let Ok(sni) = ServerName::try_from(host.to_string()) else {
        return (false, tcp_ms, 0);
    };
    let t_tls = Instant::now();
    let ok = tokio::time::timeout(timeout, connector.connect(sni, tcp))
        .await
        .ok()
        .and_then(|r| r.ok())
        .is_some();
    let tls_ms = t_tls.elapsed().as_millis().min(9999).max(1) as u32;
    (ok, tcp_ms, if ok { tls_ms } else { 0 })
}

async fn tls_handshake_via_socks5(
    proxy_port: u16,
    ip: Ipv4Addr,
    host: &str,
    connector: &TlsConnector,
    timeout: Duration,
) -> (bool, u32, u32) {
    let res = tokio::time::timeout(timeout, async {
        let t_tcp = Instant::now();
        let mut sock = TcpStream::connect(("127.0.0.1", proxy_port)).await.ok()?;
        let _ = sock.set_nodelay(true);
        sock.write_all(&[5, 1, 0]).await.ok()?;
        let mut greet = [0u8; 2];
        sock.read_exact(&mut greet).await.ok()?;
        if greet != [5, 0] {
            return None;
        }
        let mut req = vec![5, 1, 0, 1];
        req.extend_from_slice(&ip.octets());
        req.extend_from_slice(&443u16.to_be_bytes());
        sock.write_all(&req).await.ok()?;
        let mut rep = [0u8; 10];
        sock.read_exact(&mut rep).await.ok()?;
        if rep[1] != 0 {
            return None;
        }
        let tcp_ms = t_tcp.elapsed().as_millis().min(9999).max(1) as u32;
        let sni = ServerName::try_from(host.to_string()).ok()?;
        let t_tls = Instant::now();
        connector.connect(sni, sock).await.ok()?;
        let tls_ms = t_tls.elapsed().as_millis().min(9999).max(1) as u32;
        Some((tcp_ms, tls_ms))
    })
    .await
    .ok()
    .flatten();
    match res {
        Some((tcp_ms, tls_ms)) => (true, tcp_ms, tls_ms),
        None => (false, 0, 0),
    }
}

async fn resolve_host_ipv4(doh: &DohClient, host: &str) -> Option<Ipv4Addr> {
    let query = build_dns_query(0, host, 1)?;
    let (resp, _) = doh.resolve_wire(&query).await?;
    parse_ipv4_answers(&resp).into_iter().next()
}

pub async fn probe_site(
    raw_host: &str,
    cfg: &AndroidConfig,
    protect: Option<ProtectFn>,
) -> SiteProbeResult {
    let Some(host) = normalize_domain(raw_host) else {
        return SiteProbeResult {
            host: raw_host.trim().to_string(),
            verdict: BlockVerdict::InvalidHost,
            doh_ip: String::new(),
            direct_ok: false,
            bypassed_ok: false,
            direct_ms: 0,
            bypassed_ms: 0,
            direct_tcp_ms: 0,
            direct_tls_ms: 0,
            bypassed_tcp_ms: 0,
            bypassed_tls_ms: 0,
            suggested_strategy: String::new(),
        };
    };

    let connector = build_tls_connector();
    let timeout = Duration::from_millis(3000);

    // 1) Control check via Cloudflare 1.1.1.1:443 to separate offline from ISP block.
    let (control_ok, _, _) = tls_handshake_direct(
        Ipv4Addr::new(1, 1, 1, 1),
        "1.1.1.1",
        &connector,
        protect.as_ref(),
        timeout,
    )
    .await;
    if !control_ok {
        return SiteProbeResult {
            host,
            verdict: BlockVerdict::NoInternet,
            doh_ip: String::new(),
            direct_ok: false,
            bypassed_ok: false,
            direct_ms: 0,
            bypassed_ms: 0,
            direct_tcp_ms: 0,
            direct_tls_ms: 0,
            bypassed_tcp_ms: 0,
            bypassed_tls_ms: 0,
            suggested_strategy: String::new(),
        };
    }

    // 2) Resolve via encrypted DoH.
    let doh = DohClient::new(cfg, protect.clone());
    let Some(ip) = resolve_host_ipv4(&doh, &host).await else {
        return SiteProbeResult {
            host,
            verdict: BlockVerdict::DnsBlock,
            doh_ip: String::new(),
            direct_ok: false,
            bypassed_ok: false,
            direct_ms: 0,
            bypassed_ms: 0,
            direct_tcp_ms: 0,
            direct_tls_ms: 0,
            bypassed_tcp_ms: 0,
            bypassed_tls_ms: 0,
            suggested_strategy: cfg.strategy.id().to_string(),
        };
    };

    // 3) Direct TLS check (untouched).
    let (direct_ok, direct_tcp_ms, direct_tls_ms) =
        tls_handshake_direct(ip, &host, &connector, protect.as_ref(), timeout).await;
    let direct_ms = if direct_ok {
        direct_tcp_ms.saturating_add(direct_tls_ms)
    } else {
        0
    };

    // 4) Bypassed TLS check across candidate strategies if direct failed (or test active strategy).
    let candidates = if direct_ok {
        vec![cfg.strategy]
    } else {
        vec![
            DpiStrategy::TlsrecSni,
            DpiStrategy::TlsrecMulti,
            DpiStrategy::SplitSni,
            DpiStrategy::OobSni,
        ]
    };

    let mut bypassed_ok = direct_ok;
    let mut bypassed_tcp_ms = direct_tcp_ms;
    let mut bypassed_tls_ms = direct_tls_ms;
    let mut bypassed_ms = direct_ms;
    let mut winner = if direct_ok {
        DpiStrategy::Direct
    } else {
        cfg.strategy
    };

    if !direct_ok {
        for strat in candidates {
            let mut test_cfg = cfg.clone();
            test_cfg.strategy = strat;
            test_cfg.exclude.clear();
            test_cfg.auto_exclude.clear();
            test_cfg.list_mode = "exclude".into();
            if let Ok(srv) = start_socks5_server(test_cfg, protect.clone()).await {
                let (ok, tcp_ms, tls_ms) =
                    tls_handshake_via_socks5(srv.port, ip, &host, &connector, timeout).await;
                srv.stop();
                if ok {
                    bypassed_ok = true;
                    bypassed_tcp_ms = tcp_ms;
                    bypassed_tls_ms = tls_ms;
                    bypassed_ms = tcp_ms.saturating_add(tls_ms);
                    winner = strat;
                    break;
                }
            }
        }
    }

    let verdict = classify_probe_verdict(true, true, direct_ok, bypassed_ok);
    SiteProbeResult {
        host,
        verdict,
        doh_ip: ip.to_string(),
        direct_ok,
        bypassed_ok,
        direct_ms,
        bypassed_ms,
        direct_tcp_ms,
        direct_tls_ms,
        bypassed_tcp_ms,
        bypassed_tls_ms,
        suggested_strategy: winner.id().to_string(),
    }
}

pub async fn auto_tune(cfg: &AndroidConfig, protect: Option<ProtectFn>) -> AutoTuneResult {
    let connector = build_tls_connector();
    let timeout = Duration::from_millis(2600);
    let (control_ok, _, _) = tls_handshake_direct(
        Ipv4Addr::new(1, 1, 1, 1),
        "1.1.1.1",
        &connector,
        protect.as_ref(),
        timeout,
    )
    .await;
    if !control_ok {
        return AutoTuneResult {
            strategy: cfg.strategy.id().to_string(),
            passed: 0,
            total: DEFAULT_PROBE_HOSTS.len(),
            control_ok: false,
        };
    }

    let doh = DohClient::new(cfg, protect.clone());
    let mut resolved: Vec<(&'static str, Ipv4Addr)> = Vec::new();
    for &h in DEFAULT_PROBE_HOSTS {
        if let Some(ip) = resolve_host_ipv4(&doh, h).await {
            resolved.push((h, ip));
        }
    }
    let total = DEFAULT_PROBE_HOSTS.len();
    if resolved.is_empty() {
        return AutoTuneResult {
            strategy: DpiStrategy::TlsrecSni.id().to_string(),
            passed: 0,
            total,
            control_ok: true,
        };
    }

    let order = [
        DpiStrategy::Direct,
        DpiStrategy::TlsrecSni,
        DpiStrategy::TlsrecMulti,
        DpiStrategy::SplitSni,
        DpiStrategy::OobSni,
    ];

    let mut best_strategy = DpiStrategy::TlsrecSni;
    let mut best_passed = 0usize;

    for strat in order {
        let mut passed = 0usize;
        if strat == DpiStrategy::Direct {
            for &(h, ip) in &resolved {
                let (ok, _, _) =
                    tls_handshake_direct(ip, h, &connector, protect.as_ref(), timeout).await;
                if ok {
                    passed += 1;
                }
            }
        } else {
            let mut test_cfg = cfg.clone();
            test_cfg.strategy = strat;
            test_cfg.list_mode = "exclude".into();
            test_cfg.exclude.clear();
            test_cfg.auto_exclude.clear();
            if let Ok(srv) = start_socks5_server(test_cfg, protect.clone()).await {
                for &(h, ip) in &resolved {
                    let (ok, _, _) =
                        tls_handshake_via_socks5(srv.port, ip, h, &connector, timeout).await;
                    if ok {
                        passed += 1;
                    }
                }
                srv.stop();
            }
        }

        if passed > best_passed || (passed == best_passed && best_passed == 0 && strat == DpiStrategy::TlsrecSni) {
            best_passed = passed;
            best_strategy = strat;
        }
        if passed == total {
            break;
        }
    }

    AutoTuneResult {
        strategy: best_strategy.id().to_string(),
        passed: best_passed,
        total,
        control_ok: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_site_block_verdicts_accurately() {
        assert_eq!(
            classify_probe_verdict(false, false, false, false),
            BlockVerdict::NoInternet
        );
        assert_eq!(
            classify_probe_verdict(true, false, false, false),
            BlockVerdict::DnsBlock
        );
        assert_eq!(
            classify_probe_verdict(true, true, true, true),
            BlockVerdict::Clean
        );
        assert_eq!(
            classify_probe_verdict(true, true, false, true),
            BlockVerdict::DpiBlock
        );
        assert_eq!(
            classify_probe_verdict(true, true, false, false),
            BlockVerdict::IpBlock
        );
    }

    #[test]
    fn invalid_host_returns_invalid_verdict_without_network() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let res = rt.block_on(probe_site("bad host!!", &AndroidConfig::default(), None));
        assert_eq!(res.verdict, BlockVerdict::InvalidHost);
    }

    #[test]
    fn site_probe_result_serializes_separate_tcp_and_tls_ms() {
        let report = SiteProbeResult {
            host: "example.com".into(),
            verdict: BlockVerdict::Clean,
            doh_ip: "93.184.216.34".into(),
            direct_ok: true,
            bypassed_ok: true,
            direct_ms: 48,
            bypassed_ms: 48,
            direct_tcp_ms: 17,
            direct_tls_ms: 31,
            bypassed_tcp_ms: 17,
            bypassed_tls_ms: 31,
            suggested_strategy: "direct".into(),
        };
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("\"direct_tcp_ms\":17"));
        assert!(json.contains("\"direct_tls_ms\":31"));
        assert!(json.contains("\"bypassed_tcp_ms\":17"));
        assert!(json.contains("\"bypassed_tls_ms\":31"));
    }
}
