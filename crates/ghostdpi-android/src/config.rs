use crate::dns_catalog::{find_provider, validate_custom_doh_url, validate_ipv4};
use crate::tls::normalize_domain;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DpiStrategy {
    TlsrecSni,
    TlsrecMulti,
    SplitSni,
    OobSni,
    Direct,
}

impl DpiStrategy {
    pub fn from_id(id: &str) -> Self {
        match id.trim().to_ascii_lowercase().as_str() {
            "tlsrec_sni" => Self::TlsrecSni,
            "tlsrec_multi" => Self::TlsrecMulti,
            "split_sni" => Self::SplitSni,
            "oob_sni" => Self::OobSni,
            "direct" => Self::Direct,
            _ => Self::TlsrecSni,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::TlsrecSni => "tlsrec_sni",
            Self::TlsrecMulti => "tlsrec_multi",
            Self::SplitSni => "split_sni",
            Self::OobSni => "oob_sni",
            Self::Direct => "direct",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AndroidConfig {
    pub strategy: DpiStrategy,
    pub dns_enabled: bool,
    pub dns_profile: String,
    pub dns_url: String,
    pub dns_bootstrap: String,
    pub block_quic: bool,
    pub http_hostcase: bool,
    pub split_delay_ms: u64,
    pub list_mode: String,
    pub exclude: Vec<String>,
    pub include: Vec<String>,
    pub auto_exclude: Vec<String>,
    #[serde(default)]
    pub auth_token: String,
}

impl Default for AndroidConfig {
    fn default() -> Self {
        Self {
            strategy: DpiStrategy::TlsrecSni,
            dns_enabled: true,
            dns_profile: "cloudflare".into(),
            dns_url: String::new(),
            dns_bootstrap: String::new(),
            block_quic: true,
            http_hostcase: true,
            split_delay_ms: 1,
            list_mode: "exclude".into(),
            exclude: Vec::new(),
            include: Vec::new(),
            auto_exclude: Vec::new(),
            auth_token: String::new(),
        }
    }
}

fn sanitize_domains(list: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(list.len());
    for raw in list {
        if let Some(d) = normalize_domain(&raw) {
            if seen.insert(d.clone()) {
                out.push(d);
            }
        }
    }
    out
}

impl AndroidConfig {
    pub fn from_json_sanitized(json: &str) -> Self {
        let mut cfg: Self = serde_json::from_str(json).unwrap_or_default();
        cfg.sanitize();
        cfg
    }

    pub fn sanitize(&mut self) {
        self.split_delay_ms = self.split_delay_ms.min(250);
        if let Some(p) = find_provider(&self.dns_profile) {
            self.dns_profile = p.id.to_string();
        } else {
            self.dns_profile = "cloudflare".to_string();
        }
        if !self.dns_url.is_empty() && validate_custom_doh_url(&self.dns_url).is_none() {
            self.dns_url.clear();
        }
        if !self.dns_bootstrap.is_empty() && !validate_ipv4(&self.dns_bootstrap) {
            self.dns_bootstrap.clear();
        }
        self.list_mode = if self.list_mode.eq_ignore_ascii_case("include") {
            "include".into()
        } else {
            "exclude".into()
        };
        self.exclude = sanitize_domains(std::mem::take(&mut self.exclude));
        self.include = sanitize_domains(std::mem::take(&mut self.include));
        self.auto_exclude = sanitize_domains(std::mem::take(&mut self.auto_exclude));
    }

    pub fn effective_exclude(&self) -> Vec<String> {
        let mut out = self.exclude.clone();
        for d in &self.auto_exclude {
            if !out.contains(d) {
                out.push(d.clone());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strategy_roundtrips_and_defaults_safely() {
        assert_eq!(DpiStrategy::from_id("tlsrec_sni"), DpiStrategy::TlsrecSni);
        assert_eq!(DpiStrategy::from_id("tlsrec_multi"), DpiStrategy::TlsrecMulti);
        assert_eq!(DpiStrategy::from_id("split_sni"), DpiStrategy::SplitSni);
        assert_eq!(DpiStrategy::from_id("oob_sni"), DpiStrategy::OobSni);
        assert_eq!(DpiStrategy::from_id("direct"), DpiStrategy::Direct);
        assert_eq!(DpiStrategy::from_id("unknown"), DpiStrategy::TlsrecSni);
        assert_eq!(DpiStrategy::TlsrecSni.id(), "tlsrec_sni");
    }

    #[test]
    fn default_split_delay_is_low_latency() {
        let cfg = AndroidConfig::default();
        assert_eq!(cfg.split_delay_ms, 1);
    }

    #[test]
    fn config_sanitizes_bounds_and_invalid_dns_profiles() {
        let cfg = AndroidConfig::from_json_sanitized(
            r#"{"strategy":"tlsrec_multi","dns_profile":"nonexistent","split_delay_ms":9999,"list_mode":"weird","exclude":["  Example.COM. ","bad host"]}"#,
        );
        assert_eq!(cfg.strategy, DpiStrategy::TlsrecMulti);
        assert_eq!(cfg.dns_profile, "cloudflare");
        assert!(cfg.split_delay_ms <= 250);
        assert_eq!(cfg.list_mode, "exclude");
        assert_eq!(cfg.exclude, vec!["example.com"]);
    }
}
