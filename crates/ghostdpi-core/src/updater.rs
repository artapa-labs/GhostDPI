use crate::config::{install_dir, sha256_file};
use crate::probe::wide;
use crate::{APP_VERSION, UPDATE_REPO};
use serde::Deserialize;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub is_newer: bool,
    pub html_url: String,
    pub setup_url: Option<String>,
    pub sha256_url: Option<String>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let base = clean.split('-').next()?;
    let mut parts = base.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// Validates that a GitHub release asset URL comes strictly from our official repository over HTTPS.
pub fn is_trusted_release_url(url: &str) -> bool {
    let prefix = format!("https://github.com/{UPDATE_REPO}/releases/download/");
    url.starts_with(&prefix)
}

#[cfg(windows)]
fn winhttp_get_bytes(url: &str, timeout_ms: u32, max_bytes: usize) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Networking::WinHttp::{
        URL_COMPONENTS, WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    };

    if !url.starts_with("https://") {
        return Err("Refused non-HTTPS update URL.".into());
    }
    let url_w = wide(url);
    let mut host_buf = [0u16; 256];
    let mut path_buf = [0u16; 1024];
    let mut comp: URL_COMPONENTS = unsafe { std::mem::zeroed() };
    comp.dwStructSize = std::mem::size_of::<URL_COMPONENTS>() as u32;
    comp.lpszHostName = host_buf.as_mut_ptr();
    comp.dwHostNameLength = host_buf.len() as u32;
    comp.lpszUrlPath = path_buf.as_mut_ptr();
    comp.dwUrlPathLength = path_buf.len() as u32;

    unsafe {
        if WinHttpCrackUrl(url_w.as_ptr(), 0, 0, &mut comp) == 0 {
            return Err("Invalid update URL.".into());
        }
        let ua = wide("GhostDPI");
        let verb = wide("GET");
        let session = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed.".into());
        }
        let t = timeout_ms as i32;
        WinHttpSetTimeouts(session, t, t, t, t);
        let redir_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        WinHttpSetOption(
            session,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&redir_policy as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let conn = WinHttpConnect(session, comp.lpszHostName, comp.nPort, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed.".into());
        }
        let req = WinHttpOpenRequest(
            conn,
            verb.as_ptr(),
            comp.lpszUrlPath,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            WINHTTP_FLAG_SECURE,
        );
        let mut out = Err("HTTP request failed.".to_string());
        if !req.is_null() {
            if WinHttpSendRequest(req, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) != 0
                && WinHttpReceiveResponse(req, std::ptr::null_mut()) != 0
            {
                let mut status: u32 = 0;
                let mut sz = std::mem::size_of::<u32>() as u32;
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
                    let mut data = Vec::new();
                    let mut buf = [0u8; 16384];
                    let mut ok = true;
                    loop {
                        let mut got: u32 = 0;
                        if WinHttpReadData(req, buf.as_mut_ptr().cast(), buf.len() as u32, &mut got)
                            == 0
                        {
                            ok = false;
                            break;
                        }
                        if got == 0 {
                            break;
                        }
                        if data.len() + got as usize > max_bytes {
                            ok = false;
                            break;
                        }
                        data.extend_from_slice(&buf[..got as usize]);
                    }
                    if ok {
                        out = Ok(data);
                    }
                } else {
                    out = Err(format!("GitHub returned HTTP {status}."));
                }
            }
            WinHttpCloseHandle(req);
        }
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);
        out
    }
}

#[cfg(not(windows))]
fn winhttp_get_bytes(_url: &str, _timeout_ms: u32, _max_bytes: usize) -> Result<Vec<u8>, String> {
    Err("Updates require Windows WinHTTP.".into())
}

pub fn check_for_update() -> Result<UpdateInfo, String> {
    let url = format!("https://api.github.com/repos/{UPDATE_REPO}/releases/latest");
    let raw = winhttp_get_bytes(&url, 8000, 512 * 1024)?;
    let rel: GhRelease = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let latest = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
    let setup_name = format!("GhostDPI-Setup-{latest}.exe");
    let sum_name = format!("{setup_name}.sha256");

    let setup_url = rel
        .assets
        .iter()
        .find(|a| a.name == setup_name && is_trusted_release_url(&a.browser_download_url))
        .map(|a| a.browser_download_url.clone());
    let sha256_url = rel
        .assets
        .iter()
        .find(|a| a.name == sum_name && is_trusted_release_url(&a.browser_download_url))
        .map(|a| a.browser_download_url.clone());

    Ok(UpdateInfo {
        current_version: APP_VERSION.to_string(),
        is_newer: is_newer_version(&latest, APP_VERSION),
        latest_version: latest,
        html_url: rel.html_url,
        setup_url,
        sha256_url,
    })
}

/// Downloads the verified Inno Setup installer into admin-only `Program Files\GhostDPI\update`,
/// checks its exact SHA-256 against the release `.sha256` file, and runs it silently.
pub fn download_and_install_update(info: &UpdateInfo) -> Result<(), String> {
    let setup_url = info
        .setup_url
        .as_deref()
        .filter(|u| is_trusted_release_url(u))
        .ok_or_else(|| "Release does not contain a trusted setup installer.".to_string())?;
    let sha_url = info
        .sha256_url
        .as_deref()
        .filter(|u| is_trusted_release_url(u))
        .ok_or_else(|| "Release does not contain a SHA-256 checksum file.".to_string())?;

    let update_dir = install_dir().join("update");
    fs::create_dir_all(&update_dir).map_err(|e| e.to_string())?;
    let setup_path = update_dir.join(format!("GhostDPI-Setup-{}.exe", info.latest_version));

    let res = (|| -> Result<(), String> {
        let sum_bytes = winhttp_get_bytes(sha_url, 20_000, 4096)?;
        let expected_hash = String::from_utf8_lossy(&sum_bytes)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if expected_hash.len() != 64 || !expected_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid SHA-256 checksum format from release.".into());
        }

        let setup_bytes = winhttp_get_bytes(setup_url, 180_000, 64 * 1024 * 1024)?;
        fs::write(&setup_path, &setup_bytes).map_err(|e| e.to_string())?;

        let actual_hash = sha256_file(&setup_path).map_err(|e| e.to_string())?;
        if actual_hash != expected_hash {
            return Err("Downloaded setup SHA-256 mismatch; installation aborted.".into());
        }

        let status = Command::new(&setup_path)
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
            .status()
            .map_err(|e| format!("Failed launching installer: {e}"))?;
        if !status.success() {
            return Err(format!("Installer exited with status {status}."));
        }
        Ok(())
    })();

    let _ = fs::remove_dir_all(&update_dir);
    res
}

pub fn uninstall_via_inno_if_present() -> bool {
    let unins = install_dir().join("unins000.exe");
    if Path::new(&unins).exists() {
        return Command::new(unins).spawn().is_ok();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("2.0.1", "2.0.0"));
        assert!(is_newer_version("v2.1.0", "2.0.9"));
        assert!(!is_newer_version("2.0.0", "2.0.0"));
        assert!(!is_newer_version("1.5.5", "2.0.0"));
    }

    #[test]
    fn trusted_url_rejects_external_or_http() {
        assert!(is_trusted_release_url(
            "https://github.com/artapa-labs/GhostDPI/releases/download/v2.0.0/GhostDPI-Setup-2.0.0.exe"
        ));
        assert!(!is_trusted_release_url(
            "http://github.com/artapa-labs/GhostDPI/releases/download/v2.0.0/GhostDPI-Setup-2.0.0.exe"
        ));
        assert!(!is_trusted_release_url(
            "https://evil.example/artapa-labs/GhostDPI/releases/download/v2.0.0/GhostDPI-Setup-2.0.0.exe"
        ));
    }
}
