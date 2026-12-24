use crate::config::{
    ENGINE_FILES, HostPin, State, install_dir, log_file_path, read_system_hosts_pins,
    sync_hostlist_files, verify_engine_files,
};
use crate::i18n::Lang;
use crate::presets::{build_engine_args, format_windows_cmdline};
use crate::probe::{MeasureOutcome, ProbeResult, probe_hosts, select_working_strategy, wide};
use crate::{ENGINE_EXE, SERVICE_NAME};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const LEGACY_SERVICES: &[&str] = &["GoodbyeDPI"];
const DRIVER_SERVICES: &[&str] = &["WinDivert", "WinDivert14"];
const LEGACY_TASKS: &[&str] = &["GhostDPI DNS"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    NotInstalled,
    Running,
    Stopped,
    Pending,
}

#[derive(Debug, Clone)]
pub struct EngineTelemetry {
    pub service_state: ServiceState,
    pub manual_running: bool,
    pub driver_running: bool,
    pub files_verified: bool,
    pub old_install: bool,
    pub legacy_goodbyedpi: bool,
    pub working_set_mb: f64,
    pub private_mb: f64,
    pub cpu_percent: f64,
}

#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev: TOKEN_ELEVATION = std::mem::zeroed();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elev as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        ) != 0;
        CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

#[cfg(windows)]
pub fn relaunch_elevated(args: &[String]) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params_str = format_windows_cmdline(args);
    let params = wide(&params_str);
    let dir = exe
        .parent()
        .map(|p| wide(&p.to_string_lossy()))
        .unwrap_or_else(|| wide("."));

    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            dir.as_ptr(),
            SW_SHOWNORMAL,
        ) as isize
    };
    if rc <= 32 {
        Err(format!("UAC elevation cancelled or failed ({rc})."))
    } else {
        Ok(())
    }
}

#[cfg(windows)]
pub fn flush_dns_cache() {
    #[link(name = "dnsapi")]
    unsafe extern "system" {
        fn DnsFlushResolverCache() -> i32;
    }
    unsafe {
        let _ = DnsFlushResolverCache();
    }
}

#[cfg(not(windows))]
pub fn flush_dns_cache() {}

#[cfg(windows)]
pub fn service_status(name: &str) -> ServiceState {
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus,
        SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
        SERVICE_STOPPED,
    };

    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return ServiceState::NotInstalled;
        }
        let name_w = wide(name);
        let svc = OpenServiceW(scm, name_w.as_ptr(), SERVICE_QUERY_STATUS);
        if svc.is_null() {
            CloseServiceHandle(scm);
            return ServiceState::NotInstalled;
        }
        let mut st: SERVICE_STATUS = std::mem::zeroed();
        let ok = QueryServiceStatus(svc, &mut st) != 0;
        CloseServiceHandle(svc);
        CloseServiceHandle(scm);
        if !ok {
            return ServiceState::Stopped;
        }
        match st.dwCurrentState {
            SERVICE_RUNNING => ServiceState::Running,
            SERVICE_STOPPED => ServiceState::Stopped,
            _ => ServiceState::Pending,
        }
    }
}

#[cfg(not(windows))]
pub fn service_status(_name: &str) -> ServiceState {
    ServiceState::NotInstalled
}

pub fn is_service_installed() -> bool {
    service_status(SERVICE_NAME) != ServiceState::NotInstalled
}

pub fn active_data_dir() -> PathBuf {
    let inst = install_dir();
    if is_service_installed() || inst.join("state.json").exists() {
        return inst;
    }
    exe_root_dir()
}

pub fn active_state_file() -> PathBuf {
    let inst = install_dir();
    if is_service_installed() || inst.join("state.json").exists() {
        return inst.join("state.json");
    }
    exe_root_dir().join("portable-state.json")
}

pub fn exe_root_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// Locates the directory containing `ghostdpi-engine.exe`, `WinDivert.dll`, `WinDivert64.sys`.
pub fn find_engine_source_dir() -> PathBuf {
    let root = exe_root_dir();
    let candidates = [
        root.clone(),
        root.join("bin"),
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("bin"),
        install_dir(),
    ];
    for dir in &candidates {
        if dir.join(ENGINE_EXE).exists() {
            return dir.clone();
        }
    }
    root
}

#[cfg(windows)]
pub fn find_pids_by_name(exe_name: &str) -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let mut pids = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return pids;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case(exe_name) {
                    pids.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    pids
}

#[cfg(not(windows))]
pub fn find_pids_by_name(_exe_name: &str) -> Vec<u32> {
    Vec::new()
}

#[cfg(windows)]
pub fn terminate_pid(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !h.is_null() {
            TerminateProcess(h, 1);
            CloseHandle(h);
        }
    }
}

#[cfg(windows)]
fn process_metrics(pid: u32) -> (f64, f64, f64) {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    fn ft_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return (0.0, 0.0, 0.0);
        }
        let mut pmc: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let (ws_mb, priv_mb) = if K32GetProcessMemoryInfo(
            h,
            (&mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            pmc.cb,
        ) != 0
        {
            (
                pmc.WorkingSetSize as f64 / 1_048_576.0,
                pmc.PrivateUsage as f64 / 1_048_576.0,
            )
        } else {
            (0.0, 0.0)
        };

        let mut create: FILETIME = std::mem::zeroed();
        let mut exit: FILETIME = std::mem::zeroed();
        let mut kernel: FILETIME = std::mem::zeroed();
        let mut user: FILETIME = std::mem::zeroed();
        let mut now: FILETIME = std::mem::zeroed();
        let cpu = if GetProcessTimes(h, &mut create, &mut exit, &mut kernel, &mut user) != 0 {
            GetSystemTimeAsFileTime(&mut now);
            let wall = ft_to_u64(now).saturating_sub(ft_to_u64(create));
            let proc_time = ft_to_u64(kernel).saturating_add(ft_to_u64(user));
            let cpus = std::thread::available_parallelism()
                .map(|n| n.get() as f64)
                .unwrap_or(1.0);
            if wall > 0 {
                (100.0 * (proc_time as f64) / (wall as f64) / cpus).min(100.0)
            } else {
                0.0
            }
        } else {
            0.0
        };
        CloseHandle(h);
        (ws_mb, priv_mb, cpu)
    }
}

#[cfg(windows)]
fn is_old_install() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let subkey = wide(r"SYSTEM\CurrentControlSet\Services\GhostDPI");
    let val = wide("ImagePath");
    let mut buf = [0u16; 512];
    let mut bytes = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if rc != 0 {
        return false;
    }
    let len = (bytes as usize / 2).saturating_sub(1);
    let path = String::from_utf16_lossy(&buf[..len]);
    !path.is_empty() && !path.to_ascii_lowercase().contains("ghostdpi-engine.exe")
}

#[cfg(not(windows))]
fn is_old_install() -> bool {
    false
}

pub fn get_engine_telemetry() -> EngineTelemetry {
    let svc = service_status(SERVICE_NAME);
    let pids = find_pids_by_name(ENGINE_EXE);
    let manual_running = svc != ServiceState::Running && !pids.is_empty();
    let driver_running = service_status("WinDivert") == ServiceState::Running;
    let files_verified = verify_engine_files(&install_dir());
    let legacy_goodbyedpi = service_status("GoodbyeDPI") != ServiceState::NotInstalled;
    let (working_set_mb, private_mb, cpu_percent) = {
        #[cfg(windows)]
        {
            pids.first()
                .map(|&pid| process_metrics(pid))
                .unwrap_or((0.0, 0.0, 0.0))
        }
        #[cfg(not(windows))]
        {
            (0.0, 0.0, 0.0)
        }
    };

    EngineTelemetry {
        service_state: svc,
        manual_running,
        driver_running,
        files_verified,
        old_install: is_old_install(),
        legacy_goodbyedpi,
        working_set_mb,
        private_mb,
        cpu_percent,
    }
}

fn run_hidden(program: &str, args: &[&str]) -> bool {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

pub fn stop_engine() {
    for &name in std::iter::once(&SERVICE_NAME).chain(LEGACY_SERVICES.iter()) {
        if service_status(name) != ServiceState::NotInstalled {
            let _ = run_hidden("sc.exe", &["stop", name]);
        }
    }
    #[cfg(windows)]
    {
        for exe in [ENGINE_EXE, "goodbyedpi.exe"] {
            for pid in find_pids_by_name(exe) {
                terminate_pid(pid);
            }
        }
    }
    let deadline = Instant::now() + Duration::from_secs(4);
    while Instant::now() < deadline && !find_pids_by_name(ENGINE_EXE).is_empty() {
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn remove_service_entry(name: &str) {
    if service_status(name) != ServiceState::NotInstalled {
        let _ = run_hidden("sc.exe", &["stop", name]);
        let _ = run_hidden("sc.exe", &["delete", name]);
    }
}

pub fn remove_legacy_setup() {
    for &name in LEGACY_SERVICES.iter().chain(DRIVER_SERVICES.iter()) {
        remove_service_entry(name);
    }
    for &task in LEGACY_TASKS {
        let _ = run_hidden("schtasks.exe", &["/Delete", "/TN", task, "/F"]);
    }
}

pub fn remove_old_layout_files(inst: &Path) {
    for old in [
        "goodbyedpi.exe",
        "ghostdpi.log",
        "GhostDPI.ps1",
        "GhostDPI-Tray.ps1",
        "lang.json",
        "GhostDPI-Manuel.cmd",
        "GhostDPI-Tepsi.cmd",
        "GhostDPI-Tepsi.ps1",
        "GhostDPI.cmd",
        "GhostDPI-Manual.cmd",
        "GhostDPI-Tray.cmd",
    ] {
        let _ = fs::remove_file(inst.join(old));
    }
}

pub fn copy_verified_engine(src: &Path, dst: &Path) -> Result<(), String> {
    if !verify_engine_files(src) {
        return Err(format!(
            "Engine file SHA-256 verification failed in '{}'.",
            src.display()
        ));
    }
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let same = fs::canonicalize(src)
        .ok()
        .zip(fs::canonicalize(dst).ok())
        .is_some_and(|(a, b)| a == b);
    if !same {
        for &(file, _) in ENGINE_FILES {
            fs::copy(src.join(file), dst.join(file))
                .map_err(|e| format!("Failed copying {file}: {e}"))?;
        }
        // Copy current GhostDPI.exe into Program Files if launched from a portable folder.
        if let Ok(cur_exe) = std::env::current_exe() {
            let dst_exe = dst.join("GhostDPI.exe");
            let same_exe = fs::canonicalize(&cur_exe)
                .ok()
                .zip(fs::canonicalize(&dst_exe).ok())
                .is_some_and(|(a, b)| a == b);
            if !same_exe {
                let _ = fs::copy(&cur_exe, &dst_exe);
            }
        }
    }
    if !verify_engine_files(dst) {
        return Err("Installed engine files failed post-copy SHA-256 verification.".into());
    }
    Ok(())
}

#[cfg(windows)]
pub fn install_or_update_service(engine_args: &str, lang: Lang) -> Result<(), String> {
    use windows_sys::Win32::System::Services::{
        ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, CreateServiceW,
        OpenSCManagerW, OpenServiceW, SC_MANAGER_ALL_ACCESS, SERVICE_ALL_ACCESS,
        SERVICE_AUTO_START, SERVICE_CONFIG_DESCRIPTION, SERVICE_DESCRIPTIONW,
        SERVICE_ERROR_NORMAL, SERVICE_NO_CHANGE, SERVICE_WIN32_OWN_PROCESS, StartServiceW,
    };

    let exe = install_dir().join(ENGINE_EXE);
    let image_path = if engine_args.trim().is_empty() {
        format!("\"{}\" --service", exe.display())
    } else {
        format!("\"{}\" --service {}", exe.display(), engine_args.trim())
    };
    let desc_text = match lang {
        Lang::Tr => "GhostDPI DPI ve Şifreli DNS Koruma Hizmeti (Artapa)",
        Lang::En => "GhostDPI DPI and Encrypted DNS Protection Service (Artapa)",
    };

    let svc_w = wide(SERVICE_NAME);
    let disp_w = wide("GhostDPI");
    let bin_w = wide(&image_path);
    let mut desc_w = wide(desc_text);

    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if scm.is_null() {
            return Err("Administrator rights are required to configure the Windows service.".into());
        }
        let existing = OpenServiceW(scm, svc_w.as_ptr(), SERVICE_ALL_ACCESS);
        let svc = if !existing.is_null() {
            let ok = ChangeServiceConfigW(
                existing,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                bin_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                disp_w.as_ptr(),
            ) != 0;
            if !ok {
                CloseServiceHandle(existing);
                CloseServiceHandle(scm);
                return Err("Failed to update GhostDPI service configuration.".into());
            }
            existing
        } else {
            let created = CreateServiceW(
                scm,
                svc_w.as_ptr(),
                disp_w.as_ptr(),
                SERVICE_ALL_ACCESS,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                bin_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
            );
            if created.is_null() {
                CloseServiceHandle(scm);
                return Err("Failed to create the GhostDPI Windows service.".into());
            }
            created
        };

        let sd = SERVICE_DESCRIPTIONW {
            lpDescription: desc_w.as_mut_ptr(),
        };
        ChangeServiceConfig2W(svc, SERVICE_CONFIG_DESCRIPTION, (&sd as *const SERVICE_DESCRIPTIONW).cast());
        let _ = SERVICE_NO_CHANGE;

        // Auto-restart after 5s, 10s, 30s on unexpected stop.
        let _ = run_hidden(
            "sc.exe",
            &[
                "failure",
                SERVICE_NAME,
                "reset=",
                "86400",
                "actions=",
                "restart/5000/restart/10000/restart/30000",
            ],
        );

        let started = StartServiceW(svc, 0, std::ptr::null()) != 0;
        CloseServiceHandle(svc);
        CloseServiceHandle(scm);
        if !started && service_status(SERVICE_NAME) != ServiceState::Running {
            return Err("Could not start the GhostDPI service.".into());
        }
    }

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if service_status(SERVICE_NAME) == ServiceState::Running
            && !find_pids_by_name(ENGINE_EXE).is_empty()
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    Err("GhostDPI service did not reach Running state in time.".into())
}

#[cfg(not(windows))]
pub fn install_or_update_service(_engine_args: &str, _lang: Lang) -> Result<(), String> {
    Err("Windows service management is only supported on Windows.".into())
}

pub fn toggle_service() -> Result<bool, String> {
    match service_status(SERVICE_NAME) {
        ServiceState::NotInstalled => Err("GhostDPI service is not installed.".into()),
        ServiceState::Running | ServiceState::Pending => {
            stop_engine();
            Ok(false)
        }
        ServiceState::Stopped => {
            if !verify_engine_files(&install_dir()) {
                return Err("Installed engine files failed SHA-256 verification.".into());
            }
            if !run_hidden("sc.exe", &["start", SERVICE_NAME]) {
                return Err("Could not start GhostDPI service.".into());
            }
            let deadline = Instant::now() + Duration::from_secs(4);
            while Instant::now() < deadline {
                if service_status(SERVICE_NAME) == ServiceState::Running {
                    return Ok(true);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err("GhostDPI service did not start.".into())
        }
    }
}

pub fn apply_active_config(state: &State, lang: Lang) -> Result<(), String> {
    let dir = active_data_dir();
    sync_hostlist_files(state, &dir).map_err(|e| e.to_string())?;
    if is_service_installed() {
        stop_engine();
        let tokens = build_engine_args(state.strategy, state, None, &install_dir(), true, false);
        let cmdline = format_windows_cmdline(&tokens);
        install_or_update_service(&cmdline, lang)?;
        state
            .save(&install_dir().join("state.json"))
            .map_err(|e| e.to_string())?;
    } else {
        state.save(&active_state_file()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn remove_installation() {
    stop_engine();
    remove_service_entry(SERVICE_NAME);
    remove_legacy_setup();
    flush_dns_cache();
}

#[derive(Debug, Clone)]
pub struct InstallReport {
    pub chosen_strategy: usize,
    pub chosen_ttl: u8,
    pub full_pass: bool,
    pub manual_kept: bool,
    pub spare_domains: Vec<String>,
    pub probe_results: Vec<ProbeResult>,
    pub hosts_pins: Vec<HostPin>,
    pub elapsed_secs: f32,
}

/// Executes full guided Install / Repair: verifies files, copies to Program Files, auto-measures
/// (or preserves manual preset), installs/starts Windows service, and runs post-install check.
pub fn run_install_or_repair<F>(
    state: &mut State,
    lang: Lang,
    mut progress: F,
) -> Result<InstallReport, String>
where
    F: FnMut(f32, &str),
{
    let t0 = Instant::now();
    let inst = install_dir();
    let src = find_engine_source_dir();

    progress(
        0.08,
        if lang.is_tr() {
            "Dosyalar doğrulanıyor ve hazırlanıyor..."
        } else {
            "Verifying and preparing engine files..."
        },
    );
    stop_engine();
    remove_legacy_setup();
    copy_verified_engine(&src, &inst)?;

    let (chosen_strategy, chosen_ttl, full_pass, spare_domains);
    if state.manual_strategy {
        progress(
            0.55,
            if lang.is_tr() {
                "Seçili manuel ayar korunuyor..."
            } else {
                "Keeping your manually selected strategy..."
            },
        );
        chosen_strategy = state.strategy;
        chosen_ttl = state.ttl;
        full_pass = true;
        spare_domains = state.auto_exclude.clone();
    } else {
        // Quick raw-IP connectivity check first
        let net_check = probe_hosts(
            &["one.one.one.one".into(), "dns.google".into()],
            Some(&[Some("1.1.1.1".into()), Some("8.8.8.8".into())]),
            3000,
        );
        if !net_check.iter().any(|r| r.tls) {
            return Err(if lang.is_tr() {
                "İnternet bağlantısı algılanamadı. Ağını kontrol edip tekrar dene."
            } else {
                "No internet connection detected. Check your network and try again."
            }
            .into());
        }

        let probe_hosts_all: Vec<String> = {
            let mut v = state.probe_hosts();
            for &c in crate::CONTROL_HOSTS {
                if !v.iter().any(|h| h == c) {
                    v.push(c.to_string());
                }
            }
            v
        };
        let pins = read_system_hosts_pins(&probe_hosts_all);
        let pinned_names: Vec<String> = pins.iter().map(|p| p.name.clone()).collect();
        let active_probes: Vec<String> = probe_hosts_all
            .into_iter()
            .filter(|h| !pinned_names.iter().any(|p| p.eq_ignore_ascii_case(h)))
            .collect();

        let exe = inst.join(ENGINE_EXE);
        let mut step_num = 0u32;
        let outcome: MeasureOutcome = select_working_strategy(state, &pinned_names, |idx, ttl, spared, tmo| {
            step_num += 1;
            let pct = (0.15 + (step_num as f32 / 24.0) * 0.65).min(0.80);
            let msg = if lang.is_tr() {
                if !spared.is_empty() {
                    "Engelsiz siteler hariç tutularak tekrar ölçülüyor...".to_string()
                } else if ttl > 0 {
                    format!("İnce ayar yapılıyor (TTL {}, deneme {})...", ttl, step_num)
                } else {
                    format!("Bağlantın için en uygun yöntem ölçülüyor ({})...", step_num)
                }
            } else if !spared.is_empty() {
                "Re-measuring with unblocked hosts spared...".to_string()
            } else if ttl > 0 {
                format!("Fine-tuning decoy TTL ({}, run {})...", ttl, step_num)
            } else {
                format!("Measuring best strategy for your network ({})...", step_num)
            };
            progress(pct, &msg);

            let mut tmp_state = state.clone();
            tmp_state.list_mode = "all".into();
            tmp_state.exclude.clear();
            tmp_state.include.clear();
            tmp_state.auto_exclude = spared.to_vec();
            tmp_state.ttl = 0;

            let tmp_dir = if spared.is_empty() {
                inst.clone()
            } else {
                let d = std::env::temp_dir().join("GhostDPI-measure");
                let _ = sync_hostlist_files(&tmp_state, &d);
                d
            };
            let args = build_engine_args(idx, &tmp_state, Some(ttl), &tmp_dir, false, false);
            let mut cmd = Command::new(&exe);
            cmd.args(&args)
                .current_dir(&inst)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .stdin(Stdio::null());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let Ok(mut child) = cmd.spawn() else {
                return Vec::new();
            };
            std::thread::sleep(Duration::from_millis(400));
            flush_dns_cache();
            let results = probe_hosts(&active_probes, None, tmo);
            let _ = child.kill();
            let _ = child.wait();
            if !spared.is_empty() {
                let _ = fs::remove_dir_all(&tmp_dir);
            }
            results
        });

        let Some(idx) = outcome.chosen_index else {
            return Err(if lang.is_tr() {
                "Hiçbir ayar internet bağlantısını koruyamadı."
            } else {
                "No strategy preserved normal internet connectivity."
            }
            .into());
        };
        chosen_strategy = idx;
        chosen_ttl = outcome.chosen_ttl;
        full_pass = outcome.full_pass_index.is_some();
        spare_domains = outcome.spare_domains;
    }

    state.strategy = chosen_strategy;
    state.ttl = chosen_ttl;
    state.auto_exclude = spare_domains.clone();
    state.consent = "install".into();

    progress(
        0.85,
        if lang.is_tr() {
            "GhostDPI Windows hizmeti kuruluyor ve başlatılıyor..."
        } else {
            "Installing and starting GhostDPI Windows service..."
        },
    );
    sync_hostlist_files(state, &inst).map_err(|e| e.to_string())?;
    let svc_tokens = build_engine_args(chosen_strategy, state, None, &inst, true, false);
    install_or_update_service(&format_windows_cmdline(&svc_tokens), lang)?;
    state
        .save(&inst.join("state.json"))
        .map_err(|e| e.to_string())?;
    remove_old_layout_files(&inst);

    progress(
        0.95,
        if lang.is_tr() {
            "Erişim son kez doğrulanıyor..."
        } else {
            "Running final access check..."
        },
    );
    flush_dns_cache();
    let hosts = state.probe_hosts();
    let hosts_pins = read_system_hosts_pins(&hosts);
    let probe_results = probe_hosts(&hosts, None, 4000);
    progress(
        1.0,
        if lang.is_tr() {
            "Kurulum tamamlandı."
        } else {
            "Setup complete."
        },
    );

    Ok(InstallReport {
        chosen_strategy,
        chosen_ttl,
        full_pass,
        manual_kept: state.manual_strategy,
        spare_domains,
        probe_results,
        hosts_pins,
        elapsed_secs: t0.elapsed().as_secs_f32(),
    })
}

pub fn read_service_log() -> String {
    let path = log_file_path();
    fs::read_to_string(&path).unwrap_or_default()
}

/// Manages an embedded temporary (no-install) engine child process with live log streaming.
pub struct ManualEngineHandle {
    child: Option<Child>,
    stop_flag: Arc<AtomicBool>,
    resumed_service: bool,
}

impl ManualEngineHandle {
    pub fn start<F>(
        state: &State,
        verbose: bool,
        mut on_line: F,
    ) -> Result<Self, String>
    where
        F: FnMut(String) + Send + 'static,
    {
        let src = find_engine_source_dir();
        if !verify_engine_files(&src) {
            return Err("Engine binary SHA-256 verification failed.".into());
        }
        let mut resumed_service = false;
        if service_status(SERVICE_NAME) == ServiceState::Running {
            stop_engine();
            resumed_service = true;
        }
        let data_dir = active_data_dir();
        let _ = sync_hostlist_files(state, &data_dir);
        let tokens = build_engine_args(state.strategy, state, None, &data_dir, false, verbose);
        let mut cmd = Command::new(src.join(ENGINE_EXE));
        cmd.args(&tokens)
            .current_dir(&src)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().map_err(|e| format!("Could not start engine: {e}"))?;
        let stop_flag = Arc::new(AtomicBool::new(false));

        if let Some(stderr) = child.stderr.take() {
            let flag = stop_flag.clone();
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if flag.load(Ordering::Relaxed) {
                        break;
                    }
                    on_line(line);
                }
            });
        }

        Ok(Self {
            child: Some(child),
            stop_flag,
            resumed_service,
        })
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if self.resumed_service {
            self.resumed_service = false;
            let _ = run_hidden("sc.exe", &["start", SERVICE_NAME]);
        }
    }
}

impl Drop for ManualEngineHandle {
    fn drop(&mut self) {
        self.stop();
    }
}
