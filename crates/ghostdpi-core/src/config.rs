use crate::dns_catalog::{is_valid_profile, validate_custom_doh_url, validate_ipv4};
use crate::presets::STRATEGIES;
use crate::{APP_VERSION, DEFAULT_PROBE_HOSTS};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// SHA-256 hashes of shipped engine files in `bin/`, updated by `scripts/build.ps1`.
/// A file whose hash does not match is never installed or executed.
// BEGIN ENGINE HASHES
pub const ENGINE_FILES: &[(&str, &str)] = &[
    (
        "ghostdpi-engine.exe",
        "c303474983f40d5b45070bd5e53c36c17f882225e3cc149483861bc258d770c8",
    ),
    (
        "WinDivert.dll",
        "6110bfa44667405179c3e15e12af1b62037e447ed59b054b19042032995e6c7e",
    ),
    (
        "WinDivert64.sys",
        "e69b5ba3f0cd6cfb2983e442636e7f0b342b61b15264b0328317d4559c82cf50",
    ),
];
// END ENGINE HASHES

/// Optional 1-click safe exclusion pack for Turkish banking & government portals.
pub const TURKISH_BANKING_EDEVLET_PACK: &[&str] = &[
    "turkiye.gov.tr",
    "giris.turkiye.gov.tr",
    "garantibbva.com.tr",
    "isbank.com.tr",
    "ziraatbank.com.tr",
    "akbank.com",
    "yapikredi.com.tr",
    "vakifbank.com.tr",
    "halkbank.com.tr",
    "qnb.com.tr",
    "denizbank.com",
    "enpara.com",
    "papara.com",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default)]
    pub strategy: usize,
    #[serde(default)]
    pub manual_strategy: bool,
    #[serde(default)]
    pub ttl: u8,
    #[serde(default = "default_true")]
    pub dns: bool,
    #[serde(default = "default_dns_profile")]
    pub dns_profile: String,
    #[serde(default)]
    pub dns_url: String,
    #[serde(default)]
    pub dns_bootstrap: String,
    #[serde(default = "default_true")]
    pub quic: bool,
    #[serde(default = "default_list_mode")]
    pub list_mode: String,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub sites: Vec<String>,
    #[serde(default)]
    pub auto_exclude: Vec<String>,
    #[serde(default)]
    pub consent: String,
    #[serde(default)]
    pub fake_md5sig: bool,
    #[serde(default)]
    pub split_multi: bool,
    #[serde(default)]
    pub http_hostcase: bool,
    #[serde(default)]
    pub fake_sni: String,
}

fn default_version() -> String {
    APP_VERSION.to_string()
}
fn default_lang() -> String {
    "auto".to_string()
}
fn default_true() -> bool {
    true
}
fn default_dns_profile() -> String {
    "cloudflare".to_string()
}
fn default_list_mode() -> String {
    "all".to_string()
}

impl Default for State {
    fn default() -> Self {
        Self {
            version: default_version(),
            lang: default_lang(),
            strategy: 0,
            manual_strategy: false,
            ttl: 0,
            dns: true,
            dns_profile: default_dns_profile(),
            dns_url: String::new(),
            dns_bootstrap: String::new(),
            quic: true,
            list_mode: default_list_mode(),
            exclude: Vec::new(),
            include: Vec::new(),
            sites: Vec::new(),
            auto_exclude: Vec::new(),
            consent: String::new(),
            fake_md5sig: false,
            split_multi: false,
            http_hostcase: false,
            fake_sni: String::new(),
        }
    }
}

impl State {
    /// Normalizes loaded state (migrating legacy v1.x values and clamping invalid fields).
    pub fn normalize(&mut self) {
        let saved_ver = self.version.clone();
        self.lang = match self.lang.trim().to_ascii_lowercase().as_str() {
            "en" => "en".to_string(),
            "tr" => "tr".to_string(),
            _ => "auto".to_string(),
        };
        if self.strategy >= STRATEGIES.len() {
            self.strategy = 0;
        }
        if self.ttl > 64 {
            self.ttl = 0;
        }

        let mut prof = self.dns_profile.trim().to_ascii_lowercase();
        if prof == "adguard" {
            prof = "adblock".to_string();
        }
        if prof == "standard" && is_older_version(&saved_ver, (1, 3, 0)) {
            prof = "cloudflare".to_string();
        }
        if !is_valid_profile(&prof) {
            prof = "cloudflare".to_string();
        }
        self.dns_profile = prof;

        self.dns_url = self.dns_url.trim().to_string();
        if !self.dns_url.is_empty() && validate_custom_doh_url(&self.dns_url).is_none() {
            self.dns_url.clear();
        }
        self.dns_bootstrap = self.dns_bootstrap.trim().to_string();
        if !self.dns_bootstrap.is_empty() && !validate_ipv4(&self.dns_bootstrap) {
            self.dns_bootstrap.clear();
        }

        self.list_mode = match self.list_mode.trim().to_ascii_lowercase().as_str() {
            "exclude" => "exclude".to_string(),
            "include" => "include".to_string(),
            _ => "all".to_string(),
        };

        self.exclude = dedup_hosts(&self.exclude);
        self.include = dedup_hosts(&self.include);
        self.sites = dedup_hosts(&self.sites);
        self.auto_exclude = dedup_hosts(&self.auto_exclude);

        self.consent = match self.consent.trim().to_ascii_lowercase().as_str() {
            "install" => "install".to_string(),
            "manual" => "manual".to_string(),
            _ => String::new(),
        };

        self.fake_sni = self.fake_sni.trim().to_string();
        if !self.fake_sni.is_empty() && !is_valid_fake_sni(&self.fake_sni) {
            self.fake_sni.clear();
        }
    }

    pub fn from_json_str(raw: &str) -> Self {
        let stripped = raw.strip_prefix('\u{feff}').unwrap_or(raw);
        let mut s: State = serde_json::from_str(stripped).unwrap_or_default();
        s.normalize();
        s
    }

    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => Self::from_json_str(&raw),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut copy = self.clone();
        copy.version = APP_VERSION.to_string();
        copy.normalize();
        let json = serde_json::to_string_pretty(&copy)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let crlf = json.replace('\n', "\r\n") + "\r\n";
        fs::write(path, crlf.as_bytes())
    }

    pub fn has_consent(&self, for_install: bool) -> bool {
        if for_install {
            self.consent == "install"
        } else {
            self.consent == "install" || self.consent == "manual"
        }
    }

    pub fn effective_exclude_list(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.list_mode == "exclude" {
            out.extend(self.exclude.iter().cloned());
        }
        if self.list_mode != "include" {
            out.extend(self.auto_exclude.iter().cloned());
        }
        dedup_hosts(&out)
    }

    pub fn probe_hosts(&self) -> Vec<String> {
        let mut out: Vec<String> = DEFAULT_PROBE_HOSTS.iter().map(|s| s.to_string()).collect();
        out.extend(self.sites.iter().cloned());
        dedup_hosts(&out)
    }
}

pub fn install_dir() -> PathBuf {
    let pf = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    pf.join("GhostDPI")
}

pub fn hosts_file_path() -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join(r"System32\drivers\etc\hosts")
}

pub fn log_file_path() -> PathBuf {
    install_dir().join("engine-error.log")
}

pub fn is_valid_fake_sni(s: &str) -> bool {
    if s.is_empty() || s.len() > 200 {
        return false;
    }
    let bytes = s.as_bytes();
    if matches!(bytes[0], b'.' | b'-') || matches!(bytes[bytes.len() - 1], b'.' | b'-') {
        return false;
    }
    let mut has_dot = false;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'.' {
            if matches!(bytes[i - 1], b'.' | b'-') {
                return false;
            }
            has_dot = true;
        } else if b == b'-' {
            if bytes[i - 1] == b'.' {
                return false;
            }
        } else if !b.is_ascii_alphanumeric() {
            return false;
        }
    }
    has_dot
}

pub fn normalize_hostname(raw: &str) -> Option<String> {
    let mut t = raw.trim().to_ascii_lowercase();
    if let Some(pos) = t.find("://") {
        let scheme = &t[..pos];
        if scheme.bytes().all(|b| b.is_ascii_alphabetic()) {
            t = t[pos + 3..].to_string();
        }
    }
    if let Some(end) = t.find(['/', '?', '#', ':']) {
        t.truncate(end);
    }
    while t.ends_with('.') {
        t.pop();
    }
    if t.is_empty() || t.len() > 253 || !t.contains('.') {
        return None;
    }
    for label in t.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return None;
        }
    }
    Some(t)
}

fn dedup_hosts(items: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let trimmed = item.trim().to_ascii_lowercase();
        if !trimmed.is_empty() && seen.insert(trimmed.clone()) {
            out.push(trimmed);
        }
    }
    out
}

fn is_older_version(ver: &str, target: (u32, u32, u32)) -> bool {
    let parts: Vec<u32> = ver
        .trim_start_matches(['v', 'V'])
        .split('.')
        .filter_map(|p| p.parse().ok())
        .collect();
    if parts.len() < 2 {
        return false;
    }
    let cur = (parts[0], parts[1], *parts.get(2).unwrap_or(&0));
    cur < target
}

pub fn sync_hostlist_files(state: &State, data_dir: &Path) -> io::Result<()> {
    let exc = state.effective_exclude_list();
    let inc = if state.list_mode == "include" {
        state.include.clone()
    } else {
        Vec::new()
    };
    for (file, items) in [("exclude.txt", exc), ("include.txt", inc)] {
        let path = data_dir.join(file);
        if items.is_empty() {
            let _ = fs::remove_file(&path);
        } else {
            fs::create_dir_all(data_dir)?;
            let body = items.join("\r\n") + "\r\n";
            fs::write(&path, body.as_bytes())?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPin {
    pub name: String,
    pub ip: String,
}

/// Parses Windows `hosts` file text and returns pinned entries matching `names`
/// (first line per hostname wins, matching Windows resolver semantics).
pub fn parse_hosts_pins(hosts_text: &str, names: &[String]) -> Vec<HostPin> {
    let wanted: HashSet<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
    let mut seen = HashSet::new();
    let mut pins = Vec::new();
    for line in hosts_text.lines() {
        let clean = match line.find('#') {
            Some(i) => &line[..i],
            None => line,
        };
        let mut parts = clean.split_whitespace();
        let Some(ip) = parts.next() else {
            continue;
        };
        for raw_name in parts {
            let name = raw_name.trim_end_matches('.').to_ascii_lowercase();
            if wanted.contains(&name) && seen.insert(name.clone()) {
                pins.push(HostPin {
                    name,
                    ip: ip.to_string(),
                });
            }
        }
    }
    pins
}

pub fn read_system_hosts_pins(names: &[String]) -> Vec<HostPin> {
    match fs::read_to_string(hosts_file_path()) {
        Ok(text) => parse_hosts_pins(&text, names),
        Err(_) => Vec::new(),
    }
}

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let data = fs::read(path)?;
    let digest = Sha256::digest(&data);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

/// Verifies every file in `ENGINE_FILES` exists in `dir` and matches its expected SHA-256.
pub fn verify_engine_files(dir: &Path) -> bool {
    verify_files_against(dir, ENGINE_FILES)
}

pub fn verify_files_against(dir: &Path, expected: &[(&str, &str)]) -> bool {
    for &(name, hash) in expected {
        if hash.len() != 64 {
            return false;
        }
        let Ok(actual) = sha256_file(&dir.join(name)) else {
            return false;
        };
        if !actual.eq_ignore_ascii_case(hash) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_v1_state_json_cleanly() {
        let legacy = r#"{
            "version": "1.2.0",
            "lang": "tr",
            "strategy": 0,
            "manualStrategy": false,
            "ttl": 5,
            "dns": true,
            "dnsProfile": "standard",
            "quic": true,
            "listMode": "exclude",
            "exclude": ["Bank.com.tr", "bank.com.tr"],
            "include": [],
            "sites": ["Example.ORG"],
            "autoExclude": ["rbxcdn.com"],
            "consent": "install"
        }"#;
        let s = State::from_json_str(legacy);
        assert_eq!(s.lang, "tr");
        assert_eq!(s.dns_profile, "cloudflare"); // 1.2.0 standard -> cloudflare
        assert_eq!(s.exclude, vec!["bank.com.tr"]);
        assert_eq!(s.effective_exclude_list(), vec!["bank.com.tr", "rbxcdn.com"]);
        assert!(s.has_consent(true));
        assert!(s.has_consent(false));
    }

    #[test]
    fn adguard_alias_and_invalid_fields_sanitized() {
        let raw = r#"{
            "version": "1.5.5",
            "strategy": 99,
            "ttl": 99,
            "dnsProfile": "adguard",
            "dnsUrl": "http://insecure.example/dns-query",
            "dnsBootstrap": "0.0.0.0",
            "fakeSni": "bad\r\nhost",
            "consent": "manual"
        }"#;
        let s = State::from_json_str(raw);
        assert_eq!(s.strategy, 0);
        assert_eq!(s.ttl, 0);
        assert_eq!(s.dns_profile, "adblock");
        assert!(s.dns_url.is_empty());
        assert!(s.dns_bootstrap.is_empty());
        assert!(s.fake_sni.is_empty());
        assert!(!s.has_consent(true));
        assert!(s.has_consent(false));
    }

    #[test]
    fn normalize_hostname_handles_urls_ports_and_rejects_bad() {
        assert_eq!(
            normalize_hostname("https://Sub.Example.ORG:443/path?a=1"),
            Some("sub.example.org".into())
        );
        assert_eq!(normalize_hostname("discord.com."), Some("discord.com".into()));
        assert_eq!(normalize_hostname("localhost"), None);
        assert_eq!(normalize_hostname("bad host.com"), None);
        assert_eq!(normalize_hostname("-bad.com"), None);
    }

    #[test]
    fn parse_hosts_pins_first_line_wins() {
        let hosts = "# comment\n18.65.0.15 tr.rbxcdn.com # old fix\n1.2.3.4 tr.rbxcdn.com\n127.0.0.1 example.com\n";
        let pins = parse_hosts_pins(hosts, &["tr.rbxcdn.com".into(), "discord.com".into()]);
        assert_eq!(
            pins,
            vec![HostPin {
                name: "tr.rbxcdn.com".into(),
                ip: "18.65.0.15".into(),
            }]
        );
    }

    #[test]
    fn sha256_verification_catches_tampering() {
        let tmp = std::env::temp_dir().join(format!("ghostdpi-hash-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&tmp);
        let f = tmp.join("sample.bin");
        fs::write(&f, b"GhostDPI").unwrap();
        let h = sha256_file(&f).unwrap();
        assert!(verify_files_against(&tmp, &[("sample.bin", h.as_str())]));
        assert!(!verify_files_against(&tmp, &[("sample.bin", &"0".repeat(64))]));
        let _ = fs::remove_dir_all(&tmp);
    }
}
