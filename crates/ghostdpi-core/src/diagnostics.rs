use crate::config::{State, hosts_file_path, install_dir, read_system_hosts_pins};
use crate::dns_catalog::find_provider;
use crate::i18n::Lang;
use crate::presets::{STRATEGIES, quic_active};
use crate::probe::{
    build_dns_a_query, classify_failure_causes, probe_hosts, resolve_system_ipv4_list,
    resolve_via_doh, wide,
};
use crate::service::{ServiceState, find_pids_by_name, flush_dns_cache, get_engine_telemetry};
use crate::{APP_VERSION, CONTROL_HOSTS};
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const OTHER_DPI_TOOLS: &[&str] = &[
    "goodbyedpi.exe",
    "winws.exe",
    "byedpi.exe",
    "ciadpi.exe",
    "spoofdpi.exe",
    "zapret.exe",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagSeverity {
    Ok,
    Warn,
    Error,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepairAction {
    None,
    FixWindowsDoh(Vec<String>),
    StopConflictingDpi(Vec<String>),
    FixTcpAutoTuning,
    FixRss,
    OpenHostsFile,
}

#[derive(Debug, Clone)]
pub struct DiagItem {
    pub title: String,
    pub detail: String,
    pub severity: DiagSeverity,
    pub repair: RepairAction,
    pub repair_label: String,
}

#[derive(Debug, Clone)]
pub struct DiagnosticsReport {
    pub items: Vec<DiagItem>,
    pub clipboard_text: String,
}

fn tcp_ping_avg(host_ip: &str, count: usize) -> (usize, u32) {
    let Ok(ip) = host_ip.parse::<IpAddr>() else {
        return (0, 0);
    };
    let mut sum = 0u64;
    let mut ok = 0usize;
    let tmo = Duration::from_millis(1200);
    for _ in 0..count {
        let t0 = Instant::now();
        if TcpStream::connect_timeout(&SocketAddr::new(ip, 443), tmo).is_ok() {
            sum += t0.elapsed().as_millis() as u64;
            ok += 1;
        }
    }
    if ok == 0 {
        (0, 0)
    } else {
        (ok, (sum / ok as u64) as u32)
    }
}

/// Sends a DNS query to non-routable TEST-NET-2 (`198.51.100.7:5353`); any reply proves ISP DNS interception.
pub fn check_dns_interception() -> bool {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return false;
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(1200)));
    let q = build_dns_a_query("example.com");
    if sock.send_to(&q, "198.51.100.7:5353").is_err() {
        return false;
    }
    let mut buf = [0u8; 512];
    sock.recv_from(&mut buf).is_ok_and(|(n, _)| n >= 12)
}

#[cfg(windows)]
pub fn check_system_proxy() -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
    };

    let sub = wide(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings");
    let en_name = wide("ProxyEnable");
    let mut enabled: u32 = 0;
    let mut sz = std::mem::size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            en_name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut enabled as *mut u32).cast(),
            &mut sz,
        )
    };
    if rc != 0 || enabled == 0 {
        return None;
    }
    let srv_name = wide("ProxyServer");
    let mut buf = [0u16; 256];
    let mut bsz = (buf.len() * 2) as u32;
    let rc2 = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            srv_name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bsz,
        )
    };
    if rc2 == 0 && bsz >= 2 {
        let len = (bsz as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buf[..len]))
    } else {
        Some("enabled".into())
    }
}

#[cfg(not(windows))]
pub fn check_system_proxy() -> Option<String> {
    None
}

pub fn list_conflicting_dpi_tools() -> Vec<String> {
    let mut found = Vec::new();
    for &exe in OTHER_DPI_TOOLS {
        if !find_pids_by_name(exe).is_empty() {
            found.push(exe.trim_end_matches(".exe").to_string());
        }
    }
    found
}

pub fn stop_conflicting_dpi_tools(names: &[String]) -> Result<(), String> {
    #[cfg(windows)]
    for name in names {
        let exe = if name.ends_with(".exe") {
            name.clone()
        } else {
            format!("{name}.exe")
        };
        for pid in find_pids_by_name(&exe) {
            crate::service::terminate_pid(pid);
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn detect_kaspersky() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW};
    for key in [
        r"SOFTWARE\KasperskyLab",
        r"SOFTWARE\WOW6432Node\KasperskyLab",
        r"SYSTEM\CurrentControlSet\Services\AVP",
        r"SYSTEM\CurrentControlSet\Services\AVP21.3",
        r"SYSTEM\CurrentControlSet\Services\AVP21.18",
        r"SYSTEM\CurrentControlSet\Services\AVP21.19",
    ] {
        let k = wide(key);
        let mut h = std::ptr::null_mut();
        let rc = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, k.as_ptr(), 0, KEY_READ, &mut h) };
        if rc == 0 {
            unsafe {
                RegCloseKey(h);
            }
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
pub fn detect_kaspersky() -> bool {
    false
}

fn run_capture(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Detects active interface IPv4 DNS servers that Windows auto-upgrades to its own DoH,
/// bypassing GhostDPI's port-53 interceptor.
pub fn find_windows_doh_bypass() -> Vec<String> {
    let Some(enc_out) = run_capture("netsh.exe", &["dns", "show", "encryption"]) else {
        return Vec::new();
    };
    let Some(dns_out) = run_capture("netsh.exe", &["interface", "ipv4", "show", "dnsservers"]) else {
        return Vec::new();
    };
    let active = parse_netsh_active_dns_ips(&dns_out);
    let auto_entries = parse_netsh_doh_autoupgrade(&enc_out);
    auto_entries
        .into_iter()
        .map(|(ip, _)| ip)
        .filter(|ip| active.contains(ip))
        .collect()
}

/// Pure parser for `netsh interface ipv4 show dnsservers` output.
pub fn parse_netsh_active_dns_ips(text: &str) -> Vec<String> {
    let mut ips = Vec::new();
    for line in text.lines() {
        for tok in line.split_whitespace() {
            let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
            if crate::dns_catalog::validate_ipv4(clean) && !ips.iter().any(|x| x == clean) {
                ips.push(clean.to_string());
            }
        }
    }
    ips
}

/// Pure parser for `netsh dns show encryption` output. Returns `(ip, template)` pairs with Auto-upgrade enabled.
pub fn parse_netsh_doh_autoupgrade(text: &str) -> Vec<(String, String)> {
    let mut cur_ip: Option<String> = None;
    let mut cur_tpl = String::new();
    let mut auto_entries: Vec<(String, String)> = Vec::new();

    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("---") {
            continue;
        }
        if let Some((lhs, rhs)) = t.split_once(':') {
            let v = rhs.trim();
            if crate::dns_catalog::validate_ipv4(v) {
                cur_ip = Some(v.to_string());
                cur_tpl.clear();
                continue;
            }
            let lower = lhs.to_ascii_lowercase();
            if lower.contains("template") || lower.contains("şablon") || v.starts_with("https://") {
                cur_tpl = v.to_string();
            } else if (lower.contains("auto") || lower.contains("otomatik"))
                && (v.eq_ignore_ascii_case("yes") || v.eq_ignore_ascii_case("evet"))
            {
                if let Some(ip) = cur_ip.clone() {
                    if !auto_entries.iter().any(|(x, _)| x == &ip) {
                        auto_entries.push((ip, cur_tpl.clone()));
                    }
                }
            }
        } else {
            for tok in t.split_whitespace() {
                if crate::dns_catalog::validate_ipv4(tok) {
                    cur_ip = Some(tok.to_string());
                    cur_tpl.clear();
                    break;
                }
            }
        }
    }
    auto_entries
}

pub fn repair_windows_doh_bypass(ips: &[String]) -> Result<(), String> {
    let templates = run_capture("netsh.exe", &["dns", "show", "encryption"])
        .map(|t| parse_netsh_doh_autoupgrade(&t))
        .unwrap_or_default();
    for ip in ips {
        let srv_arg = format!("server={ip}");
        let tpl = templates
            .iter()
            .find(|(x, _)| x == ip)
            .map(|(_, t)| t.as_str())
            .unwrap_or("");
        let mut args = vec!["dns".to_string(), "set".to_string(), "encryption".to_string(), srv_arg];
        if !tpl.is_empty()
            && tpl.starts_with("https://")
            && !tpl.bytes().any(|b| b <= 0x20 || b == b'"' || b == b'\'')
        {
            args.push(format!("dohtemplate={tpl}"));
        }
        args.push("autoupgrade=no".to_string());
        args.push("udpfallback=yes".to_string());

        let mut cmd = Command::new("netsh.exe");
        cmd.args(&args)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            return Err(format!("netsh failed updating Windows DoH setting for {ip}."));
        }
    }
    flush_dns_cache();
    Ok(())
}

pub fn check_tcp_global_health() -> (bool, bool) {
    let Some(out) = run_capture("netsh.exe", &["int", "tcp", "show", "global"]) else {
        return (true, true);
    };
    let lower = out.to_ascii_lowercase();
    let autotune_ok = !(lower.contains("disabled") && lower.contains("auto-tuning"))
        && !lower.contains("highlyrestricted");
    let rss_ok = !(lower.contains("receive-side scaling") && lower.contains("disabled"));
    (autotune_ok, rss_ok)
}

pub fn repair_tcp_autotuning() -> Result<(), String> {
    let mut cmd = Command::new("netsh.exe");
    cmd.args(["int", "tcp", "set", "global", "autotuninglevel=normal"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    if cmd.status().map(|s| s.success()).unwrap_or(false) {
        Ok(())
    } else {
        Err("Failed to set TCP Auto-Tuning to normal.".into())
    }
}

pub fn repair_rss() -> Result<(), String> {
    let mut cmd = Command::new("netsh.exe");
    cmd.args(["int", "tcp", "set", "global", "rss=enabled"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    if cmd.status().map(|s| s.success()).unwrap_or(false) {
        Ok(())
    } else {
        Err("Failed to enable Receive-Side Scaling (RSS).".into())
    }
}

pub fn open_hosts_in_notepad() {
    let path = hosts_file_path();
    let _ = Command::new("notepad.exe").arg(path).spawn();
}

pub fn run_full_diagnostics(state: &State, lang: Lang) -> DiagnosticsReport {
    let tr = lang.is_tr();
    let mut items = Vec::new();
    let mut rep = Vec::new();
    rep.push(format!("GhostDPI {APP_VERSION} Diagnostics Report"));
    rep.push("------------------------------------------------------------".into());

    // 1. Connectivity
    let (ok1, ms1) = tcp_ping_avg("1.1.1.1", 2);
    let (ok2, ms2) = tcp_ping_avg("8.8.8.8", 2);
    let (conn_sev, conn_detail) = if ok1 + ok2 == 0 {
        (
            DiagSeverity::Error,
            if tr {
                "1.1.1.1 ve 8.8.8.8 erişilemedi (internet yok veya engelli)."
            } else {
                "1.1.1.1 and 8.8.8.8 unreachable (no internet or blocked)."
            }
            .to_string(),
        )
    } else {
        let avg = match (ok1 > 0, ok2 > 0) {
            (true, true) => (ms1 + ms2) / 2,
            (true, false) => ms1,
            _ => ms2,
        };
        (
            DiagSeverity::Ok,
            if tr {
                format!("İnternet bağlantısı sağlıklı (ortalama {avg} ms).")
            } else {
                format!("Internet connection healthy (average {avg} ms).")
            },
        )
    };
    rep.push(format!("Connection: {conn_detail}"));
    items.push(DiagItem {
        title: if tr { "İnternet Bağlantısı" } else { "Internet Connectivity" }.into(),
        detail: conn_detail,
        severity: conn_sev,
        repair: RepairAction::None,
        repair_label: String::new(),
    });

    // 2. DNS, DoH & Interception
    let sys_ok = !resolve_system_ipv4_list("www.cloudflare.com").is_empty();
    let doh_ok = resolve_via_doh("www.cloudflare.com", 3000).is_some();
    let intercepted = check_dns_interception();
    let tel = get_engine_telemetry();
    let running = tel.service_state == ServiceState::Running || tel.manual_running;
    let dns_detail = if tr {
        format!(
            "Sistem DNS: {} | Şifreli DoH: {} | ISS DNS Müdahalesi: {}",
            if sys_ok { "Çalışıyor" } else { "Hata" },
            if doh_ok { "Açık" } else { "Erişilemedi" },
            if intercepted {
                if running && state.dns { "Tespit edildi (GhostDPI koruyor)" } else { "Tespit edildi" }
            } else {
                "Yok"
            }
        )
    } else {
        format!(
            "System DNS: {} | Encrypted DoH: {} | ISP DNS Interception: {}",
            if sys_ok { "OK" } else { "Failed" },
            if doh_ok { "OK" } else { "Unreachable" },
            if intercepted {
                if running && state.dns { "Detected (protected by GhostDPI)" } else { "Detected" }
            } else {
                "None"
            }
        )
    };
    let dns_sev = if !sys_ok || !doh_ok {
        DiagSeverity::Error
    } else if intercepted && !(running && state.dns) {
        DiagSeverity::Warn
    } else {
        DiagSeverity::Ok
    };
    rep.push(format!("DNS: {dns_detail}"));
    items.push(DiagItem {
        title: if tr { "DNS ve Şifreli DoH" } else { "DNS & Encrypted DoH" }.into(),
        detail: dns_detail,
        severity: dns_sev,
        repair: RepairAction::None,
        repair_label: String::new(),
    });

    // 3. Windows Auto-Upgrade DoH Bypass
    if state.dns {
        let bypass = find_windows_doh_bypass();
        if !bypass.is_empty() {
            let list = bypass.join(", ");
            let detail = if tr {
                format!("Windows bu DNS IP'lerini kendi şifreli DNS'ine yükseltiyor ({list}); GhostDPI DNS'ini atlayabilir.")
            } else {
                format!("Windows auto-upgrades these DNS IPs ({list}), which can bypass GhostDPI DoH.")
            };
            rep.push(format!("Windows DoH Bypass: {list}"));
            items.push(DiagItem {
                title: if tr { "Windows DoH Çakışması" } else { "Windows DoH Bypass" }.into(),
                detail,
                severity: DiagSeverity::Warn,
                repair: RepairAction::FixWindowsDoh(bypass),
                repair_label: if tr { "Otomatik Düzelt" } else { "Fix Automatically" }.into(),
            });
        }
    }

    // 4. Access Probes (anonymized — never names blocked probe hosts!)
    let hosts = state.probe_hosts();
    let pins = read_system_hosts_pins(&hosts);
    let mut all_probe = hosts.clone();
    for &c in CONTROL_HOSTS {
        if !all_probe.iter().any(|h| h == c) {
            all_probe.push(c.to_string());
        }
    }
    let results = probe_hosts(&all_probe, None, 3500);
    let pinned_names: Vec<String> = pins.iter().map(|p| p.name.clone()).collect();
    let unpinned: Vec<_> = results
        .iter()
        .filter(|r| !CONTROL_HOSTS.contains(&r.host.as_str()) && !pinned_names.contains(&r.host))
        .cloned()
        .collect();
    let ok_count = unpinned.iter().filter(|r| r.tls).count();
    let total_count = unpinned.len();
    let causes = classify_failure_causes(&unpinned);
    let (acc_sev, acc_detail) = if ok_count == total_count && total_count > 0 {
        let avg_ms: u32 = unpinned
            .iter()
            .map(|r| r.tcp_ms + r.tls_ms)
            .sum::<u32>()
            / (total_count as u32).max(1);
        (
            DiagSeverity::Ok,
            if tr {
                format!("Tüm test hedefleri açıldı ({ok_count}/{total_count}, ortalama {avg_ms} ms).")
            } else {
                format!("All access probes succeeded ({ok_count}/{total_count}, average {avg_ms} ms).")
            },
        )
    } else {
        (
            DiagSeverity::Warn,
            if tr {
                format!(
                    "{ok_count}/{total_count} hedef açıldı (DNS: {}, DPI sıfırlama: {}, zaman aşımı: {}, IP: {}).",
                    causes.dns, causes.tls_reset, causes.tls_timeout, causes.tcp_fail
                )
            } else {
                format!(
                    "{ok_count}/{total_count} probes reached (DNS: {}, DPI reset: {}, timeout: {}, IP: {}).",
                    causes.dns, causes.tls_reset, causes.tls_timeout, causes.tcp_fail
                )
            },
        )
    };
    rep.push(format!("Probes: {ok_count}/{total_count} OK"));
    items.push(DiagItem {
        title: if tr { "Erişim Ölçümü" } else { "Access Probes" }.into(),
        detail: acc_detail,
        severity: acc_sev,
        repair: RepairAction::None,
        repair_label: String::new(),
    });

    // 5. Hosts File Pins
    if !pins.is_empty() {
        let pin_desc: Vec<String> = pins.iter().map(|p| format!("{} -> {}", p.name, p.ip)).collect();
        let detail = if tr {
            format!("Windows hosts dosyasında sabitlenmiş adres var: {}.", pin_desc.join(", "))
        } else {
            format!("Pinned entries found in Windows hosts file: {}.", pin_desc.join(", "))
        };
        rep.push(format!("Hosts Pins: {}", pins.len()));
        items.push(DiagItem {
            title: if tr { "Hosts Dosyası Sabitlemeleri" } else { "Hosts File Pins" }.into(),
            detail,
            severity: DiagSeverity::Warn,
            repair: RepairAction::OpenHostsFile,
            repair_label: if tr { "Hosts Dosyasını Aç" } else { "Open Hosts File" }.into(),
        });
    }

    // 6. Conflicting DPI tools, Proxy, Kaspersky, TCP Auto-Tuning / RSS
    let conflicts = list_conflicting_dpi_tools();
    if !conflicts.is_empty() {
        let joined = conflicts.join(", ");
        rep.push(format!("Conflicting DPI tools: {joined}"));
        items.push(DiagItem {
            title: if tr { "Çakışan DPI Programı" } else { "Conflicting DPI Tool" }.into(),
            detail: if tr {
                format!("Aynı anda çalışan başka bir DPI aracı tespit edildi: {joined}.")
            } else {
                format!("Another DPI tool is running simultaneously: {joined}.")
            },
            severity: DiagSeverity::Warn,
            repair: RepairAction::StopConflictingDpi(conflicts),
            repair_label: if tr { "Diğer Aracı Durdur" } else { "Stop Other Tool" }.into(),
        });
    }

    if let Some(proxy) = check_system_proxy() {
        rep.push("Proxy: enabled".into());
        items.push(DiagItem {
            title: if tr { "Sistem Proxy Ayarı" } else { "System Proxy" }.into(),
            detail: if tr {
                format!("Windows sistem proxy'si açık ({proxy}); bağlantıyı yavaşlatabilir veya engelleyebilir.")
            } else {
                format!("Windows system proxy is active ({proxy}); it may interfere with connections.")
            },
            severity: DiagSeverity::Warn,
            repair: RepairAction::None,
            repair_label: String::new(),
        });
    }

    if detect_kaspersky() {
        rep.push("Antivirus: Kaspersky detected".into());
        items.push(DiagItem {
            title: "Kaspersky".into(),
            detail: if tr {
                "Kaspersky TLS taraması WinDivert paket bölme ile çakışabilir; sorun yaşarsan 'Şifreli bağlantıları tara' ayarını kontrol et."
            } else {
                "Kaspersky HTTPS scanning can conflict with packet splitting; check 'Scan encrypted connections' if sites fail."
            }
            .into(),
            severity: DiagSeverity::Warn,
            repair: RepairAction::None,
            repair_label: String::new(),
        });
    }

    let (autotune_ok, rss_ok) = check_tcp_global_health();
    if !autotune_ok {
        rep.push("TCP Auto-Tuning: restricted/disabled".into());
        items.push(DiagItem {
            title: "TCP Auto-Tuning".into(),
            detail: if tr {
                "Windows TCP otomatik ayarlama kapalı; indirme hızını düşürebilir."
            } else {
                "Windows TCP Auto-Tuning is restricted or disabled, which can cap throughput."
            }
            .into(),
            severity: DiagSeverity::Warn,
            repair: RepairAction::FixTcpAutoTuning,
            repair_label: if tr { "Normale Al" } else { "Set to Normal" }.into(),
        });
    }
    if !rss_ok {
        rep.push("RSS: disabled".into());
        items.push(DiagItem {
            title: "Receive-Side Scaling (RSS)".into(),
            detail: if tr {
                "Ağ trafiği tek işlemci çekirdeğine sıkışmış durumda."
            } else {
                "Network receive processing is limited to a single CPU core."
            }
            .into(),
            severity: DiagSeverity::Warn,
            repair: RepairAction::FixRss,
            repair_label: if tr { "Etkinleştir" } else { "Enable RSS" }.into(),
        });
    }

    // 7. GhostDPI Engine, WinDivert Driver & Integrity
    let strat_name = STRATEGIES
        .get(state.strategy)
        .map(|s| s.name(lang))
        .unwrap_or("Dengeli");
    let dns_name = if !state.dns {
        if tr { "Kapalı" } else { "Off" }
    } else if !state.dns_url.is_empty() {
        "Custom DoH"
    } else {
        find_provider(&state.dns_profile)
            .map(|p| p.name)
            .unwrap_or("Cloudflare")
    };
    let svc_detail = if tr {
        format!(
            "Durum: {} | Sürücü (WinDivert): {} | Dosya SHA-256: {} | Ayar: {} · DNS: {} · QUIC: {}",
            match tel.service_state {
                ServiceState::Running => "Çalışıyor",
                ServiceState::Stopped => "Durduruldu",
                ServiceState::Pending => "Bekliyor",
                ServiceState::NotInstalled => if tel.manual_running { "Geçici Mod" } else { "Kurulu değil" },
            },
            if tel.driver_running { "Aktif" } else { "Pasif" },
            if tel.files_verified { "Doğrulandı" } else if install_dir().join("ghostdpi-engine.exe").exists() { "Uyuşmuyor!" } else { "Kurulu değil" },
            strat_name,
            dns_name,
            if quic_active(state, state.strategy) { "Engelli" } else { "Serbest" }
        )
    } else {
        format!(
            "Service: {} | WinDivert: {} | SHA-256: {} | Preset: {} · DNS: {} · QUIC: {}",
            match tel.service_state {
                ServiceState::Running => "Running",
                ServiceState::Stopped => "Stopped",
                ServiceState::Pending => "Pending",
                ServiceState::NotInstalled => if tel.manual_running { "Temporary Mode" } else { "Not Installed" },
            },
            if tel.driver_running { "Active" } else { "Inactive" },
            if tel.files_verified { "Verified" } else if install_dir().join("ghostdpi-engine.exe").exists() { "Mismatch!" } else { "Not Installed" },
            strat_name,
            dns_name,
            if quic_active(state, state.strategy) { "Blocked" } else { "Allowed" }
        )
    };
    let svc_sev = if tel.service_state == ServiceState::Running && tel.files_verified {
        DiagSeverity::Ok
    } else if tel.manual_running {
        DiagSeverity::Info
    } else {
        DiagSeverity::Warn
    };
    rep.push(format!("GhostDPI: {svc_detail}"));
    items.push(DiagItem {
        title: if tr { "GhostDPI Hizmeti ve Bütünlük" } else { "GhostDPI Service & Integrity" }.into(),
        detail: svc_detail,
        severity: svc_sev,
        repair: RepairAction::None,
        repair_label: String::new(),
    });

    DiagnosticsReport {
        items,
        clipboard_text: rep.join("\r\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_netsh_doh_autoupgrade_and_active_dns() {
        let sample_en = "
Encryption settings for 1.1.1.1 
----------------------------------------------------------------------
DNS-over-HTTPS template     : https://cloudflare-dns.com/dns-query
Auto-upgrade                : yes
UDP-fallback                : no

Encryption settings for 8.8.8.8 
----------------------------------------------------------------------
DNS-over-HTTPS template     : https://dns.google/dns-query
Auto-upgrade                : no
";
        let entries = parse_netsh_doh_autoupgrade(sample_en);
        assert_eq!(
            entries,
            vec![("1.1.1.1".into(), "https://cloudflare-dns.com/dns-query".into())]
        );

        let sample_tr = "
1.1.1.2 için şifreleme ayarları
DNS-over-HTTPS şablonu      : https://security.cloudflare-dns.com/dns-query
Otomatik yükseltme          : Evet
";
        let entries_tr = parse_netsh_doh_autoupgrade(sample_tr);
        assert_eq!(entries_tr.len(), 1);
        assert_eq!(entries_tr[0].0, "1.1.1.2");

        let dns_out = "
Configuration for interface \"Ethernet\"
    DNS servers configured through DHCP:  8.8.8.8
                                          8.8.4.4
";
        assert_eq!(parse_netsh_active_dns_ips(dns_out), vec!["8.8.8.8", "8.8.4.4"]);
    }
}
