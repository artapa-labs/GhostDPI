//! Pure unelevated Win32 `Shell_NotifyIconW` system tray (`GhostDPI.exe --tray`).
//! Avoids Slint's built-in `SystemTrayIcon` (Windows freeze bug slint#17470) and uses zero PowerShell.

#[cfg(windows)]
pub fn run_tray() {
    use crate::win_native::wide;
    use ghostdpi_core::APP_VERSION;
    use ghostdpi_core::config::State;
    use ghostdpi_core::i18n::Lang;
    use ghostdpi_core::service::{ServiceState, active_state_file, get_engine_telemetry};
    use std::process::Command;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, GetCursorPos, GetMessageW, IDI_APPLICATION, KillTimer, LoadIconW,
        MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostQuitMessage, RegisterClassW,
        SetForegroundWindow, SetTimer, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD,
        TrackPopupMenu, TranslateMessage, WM_APP, WM_DESTROY, WM_LBUTTONDBLCLK, WM_RBUTTONUP,
        WM_TIMER, WNDCLASSW,
    };

    const WM_TRAY: u32 = WM_APP + 1;
    const TIMER_POLL: usize = 1;
    const CMD_TOGGLE: u32 = 1001;
    const CMD_OPEN: u32 = 1002;
    const CMD_DIAG: u32 = 1003;
    const CMD_EXIT: u32 = 1004;

    fn load_lang() -> Lang {
        let st = State::load(&active_state_file());
        Lang::resolve(&st.lang)
    }

    fn spawn_self(args: &[&str]) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).args(args).spawn();
        }
    }

    fn build_tooltip() -> String {
        let lang = load_lang();
        let tel = get_engine_telemetry();
        let mem = if tel.working_set_mb > 0.1 {
            format!(" ({:.1} MB)", tel.working_set_mb)
        } else {
            String::new()
        };
        let s = match (tel.service_state, tel.manual_running, lang.is_tr()) {
            (ServiceState::Running, _, true) => format!("GhostDPI {APP_VERSION} · Aktif{mem}"),
            (ServiceState::Running, _, false) => format!("GhostDPI {APP_VERSION} · Running{mem}"),
            (_, true, true) => format!("GhostDPI {APP_VERSION} · Geçici Mod{mem}"),
            (_, true, false) => format!("GhostDPI {APP_VERSION} · Manual{mem}"),
            (ServiceState::Stopped, _, true) => format!("GhostDPI {APP_VERSION} · Durduruldu"),
            (ServiceState::Stopped, _, false) => format!("GhostDPI {APP_VERSION} · Stopped"),
            (_, _, true) => format!("GhostDPI {APP_VERSION} · Kurulmadı"),
            (_, _, false) => format!("GhostDPI {APP_VERSION} · Not Installed"),
        };
        s.chars().take(63).collect()
    }

    unsafe fn set_tip(nid: &mut NOTIFYICONDATAW, text: &str) {
        nid.szTip.fill(0);
        for (i, u) in text.encode_utf16().take(nid.szTip.len() - 1).enumerate() {
            nid.szTip[i] = u;
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe {
            match msg {
                WM_TIMER => {
                    let hinst = GetModuleHandleW(std::ptr::null());
                    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                    nid.hWnd = hwnd;
                    nid.uID = 1;
                    nid.uFlags = NIF_TIP;
                    let _ = hinst;
                    set_tip(&mut nid, &build_tooltip());
                    Shell_NotifyIconW(NIM_MODIFY, &nid);
                    0
                }
                WM_TRAY => {
                    let ev = (lparam as u32) & 0xFFFF;
                    if ev == WM_LBUTTONDBLCLK {
                        spawn_self(&[]);
                        return 0;
                    }
                    if ev == WM_RBUTTONUP {
                        let lang = load_lang();
                        let tr = lang.is_tr();
                        let tel = get_engine_telemetry();
                        let status_line = match (tel.service_state, tel.manual_running) {
                            (ServiceState::Running, _) => {
                                if tr {
                                    format!("Hizmet Çalışıyor ({:.1} MB)", tel.working_set_mb)
                                } else {
                                    format!("Service Running ({:.1} MB)", tel.working_set_mb)
                                }
                            }
                            (_, true) => {
                                if tr {
                                    "Geçici Mod Çalışıyor".into()
                                } else {
                                    "Temporary Mode Running".into()
                                }
                            }
                            (ServiceState::Stopped, _) => {
                                if tr {
                                    "Hizmet Durduruldu".into()
                                } else {
                                    "Service Stopped".into()
                                }
                            }
                            _ => {
                                if tr {
                                    "Kurulmadı".into()
                                } else {
                                    "Not Installed".into()
                                }
                            }
                        };
                        let toggle_label = if tel.service_state == ServiceState::Running {
                            if tr { "Korumayı Durdur" } else { "Stop Service" }
                        } else if tel.service_state == ServiceState::Stopped {
                            if tr { "Korumayı Başlat" } else { "Start Service" }
                        } else if tr {
                            "Hizmet Kurulu Değil"
                        } else {
                            "Service Not Installed"
                        };

                        let menu = CreatePopupMenu();
                        if !menu.is_null() {
                            let s_w = wide(&status_line);
                            let t_w = wide(toggle_label);
                            let o_w = wide(if tr { "GhostDPI Panelini Aç" } else { "Open GhostDPI" });
                            let d_w = wide(if tr { "Tanılama Çalıştır" } else { "Run Diagnostics" });
                            let e_w = wide(if tr { "Tepsiyi Kapat" } else { "Exit Tray" });

                            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, s_w.as_ptr());
                            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                            let tog_flags = if tel.service_state == ServiceState::NotInstalled {
                                MF_STRING | MF_GRAYED
                            } else {
                                MF_STRING
                            };
                            AppendMenuW(menu, tog_flags, CMD_TOGGLE as usize, t_w.as_ptr());
                            AppendMenuW(menu, MF_STRING, CMD_OPEN as usize, o_w.as_ptr());
                            AppendMenuW(menu, MF_STRING, CMD_DIAG as usize, d_w.as_ptr());
                            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                            AppendMenuW(menu, MF_STRING, CMD_EXIT as usize, e_w.as_ptr());

                            let mut pt = POINT { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            let cmd = TrackPopupMenu(
                                menu,
                                TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                std::ptr::null(),
                            ) as u32;
                            DestroyMenu(menu);

                            match cmd {
                                CMD_TOGGLE => spawn_self(&["--toggle-service"]),
                                CMD_OPEN => spawn_self(&[]),
                                CMD_DIAG => spawn_self(&["--diagnostics"]),
                                CMD_EXIT => {
                                    DestroyWindow(hwnd);
                                }
                                _ => {}
                            }
                        }
                        return 0;
                    }
                    0
                }
                WM_DESTROY => {
                    KillTimer(hwnd, TIMER_POLL);
                    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                    nid.hWnd = hwnd;
                    nid.uID = 1;
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                    PostQuitMessage(0);
                    0
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }

    unsafe {
        let mutex_name = wide(r"Local\GhostDPI_Tray_Artapa");
        let mutex = CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
            return;
        }

        let hinst = GetModuleHandleW(std::ptr::null());
        let cls_name = wide("GhostDPITrayHiddenWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            lpszClassName: cls_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            cls_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            CloseHandle(mutex);
            return;
        }

        // Load embedded resource icon #1 (embedded by winresource), fallback to default app icon.
        let mut hicon = LoadIconW(hinst, 1usize as *const u16);
        if hicon.is_null() {
            hicon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        }

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = hicon;
        set_tip(&mut nid, &build_tooltip());
        Shell_NotifyIconW(NIM_ADD, &nid);
        SetTimer(hwnd, TIMER_POLL, 3000, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        CloseHandle(mutex);
    }
}

#[cfg(not(windows))]
pub fn run_tray() {}
