use crate::config::{State, is_valid_fake_sni, log_file_path};
use crate::dns_catalog::{validate_custom_doh_url, validate_ipv4};
use crate::i18n::Lang;
use crate::DEFAULT_PROBE_HOSTS;
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct Strategy {
    pub index: usize,
    pub key: &'static str,
    pub args: &'static str,
    pub name_tr: &'static str,
    pub name_en: &'static str,
    pub desc_tr: &'static str,
    pub desc_en: &'static str,
}

impl Strategy {
    pub fn name(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Tr => self.name_tr,
            Lang::En => self.name_en,
        }
    }

    pub fn desc(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Tr => self.desc_tr,
            Lang::En => self.desc_en,
        }
    }

    /// The decoy TTL encoded inside this preset's own args (0 if none).
    pub fn built_in_ttl(&self) -> u8 {
        let mut iter = self.args.split_whitespace();
        while let Some(tok) = iter.next() {
            if tok == "--fake-ttl" {
                if let Some(v) = iter.next().and_then(|s| s.parse::<u8>().ok()) {
                    return v;
                }
            }
        }
        0
    }
}

/// Preserves exact indices 0..=7 from v1.5.5 so existing `state.json` files stay valid.
/// New v2.0 strategies live at indices 8 and 9.
pub const STRATEGIES: &[Strategy] = &[
    Strategy {
        index: 0,
        key: "strat_0",
        args: "--fake-badsum --fake-badseq --fake-ttl 5",
        name_tr: "Dengeli",
        name_en: "Balanced",
        desc_tr: "Çoğu ISS için önerilen varsayılan ayar (sahte paket + 2 parça).",
        desc_en: "Recommended default for most ISPs (decoys + 2-part split).",
    },
    Strategy {
        index: 1,
        key: "strat_1",
        args: "--fake-ttl 5",
        name_tr: "Hafif",
        name_en: "Light",
        desc_tr: "Kısa TTL sahte paket ve temel bölme; düşük müdahale.",
        desc_en: "Short-TTL decoy and basic split with minimal overhead.",
    },
    Strategy {
        index: 2,
        key: "strat_2",
        args: "--split-sni --fake-badsum --fake-badseq --fake-repeat 2",
        name_tr: "Güçlü",
        name_en: "Strong",
        desc_tr: "Alan adını ortadan böler ve çift sahte paket gönderir.",
        desc_en: "Splits inside SNI with repeated decoys for strict filters.",
    },
    Strategy {
        index: 3,
        key: "strat_3",
        args: "--split-sni",
        name_tr: "SNI Bölme",
        name_en: "SNI Split",
        desc_tr: "Sahte paket olmadan yalnızca alan adını ikiye böler.",
        desc_en: "Splits inside the TLS server name with no decoys.",
    },
    Strategy {
        index: 4,
        key: "strat_4",
        args: "--fake-badsum --fake-badseq",
        name_tr: "Bozuk Sağlama + Sıra",
        name_en: "Checksum + Sequence",
        desc_tr: "TTL kısıtı olmadan sahte sağlama toplamı ve eski sıra paketi.",
        desc_en: "Bad checksum and old sequence decoys without TTL cap.",
    },
    Strategy {
        index: 5,
        key: "strat_5",
        args: "",
        name_tr: "Minimal",
        name_en: "Minimal",
        desc_tr: "Yalnızca ilk 2 bayttan sade paket bölme.",
        desc_en: "Plain 2-byte split with zero decoys.",
    },
    Strategy {
        index: 6,
        key: "strat_6",
        args: "--split 0 --fake-ttl 3",
        name_tr: "Kısa Ömürlü Paket",
        name_en: "Short TTL",
        desc_tr: "İsteği bölmeden yalnızca TTL 3 sahte paket (Türk Telekom uyumlu).",
        desc_en: "TTL 3 decoy with unsplit request (works well on Türk Telekom).",
    },
    Strategy {
        index: 7,
        key: "strat_7",
        args: "--no-tls --no-http",
        name_tr: "Doğrudan (Sadece Şifreli DNS)",
        name_en: "Direct (Encrypted DNS Only)",
        desc_tr: "DPI engeli olmayan hatlarda bağlantılara hiç dokunmaz.",
        desc_en: "Leaves HTTPS/HTTP untouched on lines with DNS-only blocks.",
    },
    Strategy {
        index: 8,
        key: "strat_8",
        args: "--split-multi --fake-md5sig --fake-ttl 5",
        name_tr: "MD5 Sahte + 3 Parça (v2.0)",
        name_en: "MD5 Decoy + 3-Way Split (v2.0)",
        desc_tr: "TCP MD5 sahte paket ve 3 parçalı bölme; zorlu DPI sistemleri için.",
        desc_en: "TCP MD5 option decoys plus 3-part split for tough DPI boxes.",
    },
    Strategy {
        index: 9,
        key: "strat_9",
        args: "--split-multi --fake-badsum --fake-badseq --http-hostcase",
        name_tr: "Derin 3 Parça (v2.0)",
        name_en: "Deep 3-Way Split (v2.0)",
        desc_tr: "3 parçalı SNI bölme, çift sahte paket ve HTTP başlık karıştırma.",
        desc_en: "3-part SNI split, dual decoys, and HTTP Host case mutation.",
    },
];

pub const DIRECT_STRATEGY: usize = 7;
pub const AUTO_TTL_CANDIDATES: &[u8] = &[4, 3, 5, 6, 8];
pub const AUTO_TTL_STRATEGIES: &[usize] = &[6, 1, 0, 8];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureCandidate {
    pub index: usize,
    pub ttl: u8,
}

/// Ordered candidate sequence for automatic measurement:
/// Direct first, then saved preset, then remaining presets, then TTL sweeps.
pub fn measure_candidate_order(saved_strategy: usize) -> Vec<MeasureCandidate> {
    let mut base = Vec::with_capacity(STRATEGIES.len());
    base.push(DIRECT_STRATEGY);
    if saved_strategy < STRATEGIES.len() && !base.contains(&saved_strategy) {
        base.push(saved_strategy);
    }
    for s in STRATEGIES {
        if !base.contains(&s.index) {
            base.push(s.index);
        }
    }

    let mut out: Vec<MeasureCandidate> = base
        .into_iter()
        .map(|index| MeasureCandidate { index, ttl: 0 })
        .collect();
    for &t in AUTO_TTL_CANDIDATES {
        for &idx in AUTO_TTL_STRATEGIES {
            if t != STRATEGIES[idx].built_in_ttl() {
                out.push(MeasureCandidate { index: idx, ttl: t });
            }
        }
    }
    out
}

pub fn quic_active(state: &State, strategy_index: usize) -> bool {
    state.quic && strategy_index != DIRECT_STRATEGY
}

/// Builds exact CLI argument tokens for `ghostdpi-engine.exe` from a strategy + state.
pub fn build_engine_args(
    strategy_index: usize,
    state: &State,
    ttl_override: Option<u8>,
    data_dir: &Path,
    for_service: bool,
    verbose: bool,
) -> Vec<String> {
    let idx = if strategy_index < STRATEGIES.len() {
        strategy_index
    } else {
        0
    };
    let raw = STRATEGIES[idx].args;
    let ttl = ttl_override.unwrap_or(state.ttl);
    let mut tokens: Vec<String> = Vec::new();
    let mut ttl_replaced = false;

    let parts: Vec<&str> = raw.split_whitespace().collect();
    let mut i = 0;
    while i < parts.len() {
        if parts[i] == "--fake-ttl" && i + 1 < parts.len() {
            tokens.push("--fake-ttl".to_string());
            if ttl > 0 {
                tokens.push(ttl.to_string());
                ttl_replaced = true;
            } else {
                tokens.push(parts[i + 1].to_string());
            }
            i += 2;
        } else {
            tokens.push(parts[i].to_string());
            i += 1;
        }
    }
    if ttl > 0 && !ttl_replaced && idx != DIRECT_STRATEGY {
        tokens.push("--fake-ttl".to_string());
        tokens.push(ttl.to_string());
    }

    if idx != DIRECT_STRATEGY {
        if state.fake_md5sig && !tokens.iter().any(|t| t == "--fake-md5sig") {
            tokens.push("--fake-md5sig".to_string());
        }
        if state.split_multi && !tokens.iter().any(|t| t == "--split-multi") {
            tokens.push("--split-multi".to_string());
        }
        if state.http_hostcase && !tokens.iter().any(|t| t == "--http-hostcase") {
            tokens.push("--http-hostcase".to_string());
        }
        if !state.fake_sni.is_empty() && is_valid_fake_sni(&state.fake_sni) {
            tokens.push("--fake-sni".to_string());
            tokens.push(state.fake_sni.clone());
        }
    }

    if !state.dns {
        tokens.push("--no-dns".to_string());
    } else if !state.dns_url.is_empty() && validate_custom_doh_url(&state.dns_url).is_some() {
        tokens.push("--dns-url".to_string());
        tokens.push(state.dns_url.clone());
        if !state.dns_bootstrap.is_empty() && validate_ipv4(&state.dns_bootstrap) {
            tokens.push("--dns-bootstrap".to_string());
            tokens.push(state.dns_bootstrap.clone());
        }
    } else if !state.dns_profile.is_empty() && state.dns_profile != "cloudflare" {
        tokens.push("--dns-profile".to_string());
        tokens.push(state.dns_profile.clone());
    }

    if !state.quic {
        tokens.push("--no-quic-block".to_string());
    }

    if state.list_mode == "include" && !state.include.is_empty() {
        tokens.push("--include-file".to_string());
        tokens.push(data_dir.join("include.txt").to_string_lossy().into_owned());
    } else if !state.effective_exclude_list().is_empty() {
        tokens.push("--exclude-file".to_string());
        tokens.push(data_dir.join("exclude.txt").to_string_lossy().into_owned());
    }

    if for_service {
        tokens.push("--log-file".to_string());
        tokens.push(log_file_path().to_string_lossy().into_owned());
    }
    if verbose {
        tokens.push("--verbose".to_string());
    }
    tokens
}

pub fn format_windows_cmdline(tokens: &[String]) -> String {
    tokens
        .iter()
        .map(|t| {
            if t.contains([' ', '\t', '"']) {
                format!("\"{}\"", t.replace('"', "\\\""))
            } else {
                t.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What measuring spares when a probe site opens untouched but fails under a preset:
/// built-in hosts spare their whole registrable domain (e.g. `tr.rbxcdn.com` -> `rbxcdn.com`),
/// user-added sites spare as typed.
pub fn spare_domain(host: &str) -> String {
    if DEFAULT_PROBE_HOSTS.contains(&host) {
        let parts: Vec<&str> = host.split('.').collect();
        if parts.len() >= 2 {
            return format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1]);
        }
    }
    host.to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CandidateScore {
    pub control_ok: bool,
    pub priority: usize,
    pub passed: usize,
}

/// More priority probe hosts win, then more total sites; Balanced (0, ttl 0) wins ties.
pub fn is_better_result(
    cand: CandidateScore,
    best: Option<CandidateScore>,
    index: usize,
    ttl: u8,
) -> bool {
    if !cand.control_ok {
        return false;
    }
    let Some(b) = best else {
        return true;
    };
    let gain = cand.priority as isize - b.priority as isize;
    let total_gain = cand.passed as isize - b.passed as isize;
    if gain != 0 {
        return gain > 0;
    }
    if total_gain != 0 {
        return total_gain > 0;
    }
    index == 0 && ttl == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_is_measured_first_and_builtin_ttl_is_not_duplicated() {
        let order = measure_candidate_order(2);
        assert_eq!(order[0], MeasureCandidate { index: DIRECT_STRATEGY, ttl: 0 });
        assert_eq!(order[1], MeasureCandidate { index: 2, ttl: 0 });
        assert!(!order.contains(&MeasureCandidate { index: 0, ttl: 5 }));
        assert!(!order.contains(&MeasureCandidate { index: 6, ttl: 3 }));
        assert!(order.contains(&MeasureCandidate { index: 6, ttl: 4 }));
        assert!(order.contains(&MeasureCandidate { index: 8, ttl: 4 }));
    }

    #[test]
    fn build_engine_args_handles_custom_doh_and_v2_flags() {
        let mut s = State::default();
        s.dns_url = "https://dns.nextdns.io/abc123".into();
        s.dns_bootstrap = "45.90.28.0".into();
        s.fake_md5sig = true;
        s.split_multi = true;
        s.http_hostcase = true;
        s.fake_sni = "cdn.example.net".into();
        s.ttl = 4;

        let args = build_engine_args(0, &s, None, Path::new(r"C:\Program Files\GhostDPI"), true, false);
        assert!(args.windows(2).any(|w| w == ["--fake-ttl", "4"]));
        assert!(!args.windows(2).any(|w| w == ["--fake-ttl", "5"]));
        assert!(args.contains(&"--fake-md5sig".to_string()));
        assert!(args.contains(&"--split-multi".to_string()));
        assert!(args.contains(&"--http-hostcase".to_string()));
        assert!(args.windows(2).any(|w| w == ["--fake-sni", "cdn.example.net"]));
        assert!(args.windows(2).any(|w| w == ["--dns-url", "https://dns.nextdns.io/abc123"]));
        assert!(args.windows(2).any(|w| w == ["--dns-bootstrap", "45.90.28.0"]));
        assert!(!args.contains(&"--dns-profile".to_string()));
    }

    #[test]
    fn direct_mode_omits_dpi_only_flags() {
        let mut s = State::default();
        s.fake_md5sig = true;
        s.split_multi = true;
        s.ttl = 5;
        let args = build_engine_args(DIRECT_STRATEGY, &s, None, Path::new("."), false, false);
        assert_eq!(args, vec!["--no-tls", "--no-http"]);
    }

    #[test]
    fn tie_break_favors_balanced_and_spare_domain_extracts_root() {
        let tie = CandidateScore { control_ok: true, priority: 4, passed: 5 };
        assert!(is_better_result(tie, Some(tie), 0, 0));
        assert!(!is_better_result(tie, Some(tie), 1, 0));
        assert_eq!(spare_domain("tr.rbxcdn.com"), "rbxcdn.com");
        assert_eq!(spare_domain("custom.example.org"), "custom.example.org");
    }
}
