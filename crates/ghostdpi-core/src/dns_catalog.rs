use crate::i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsCategory {
    Speed,
    Privacy,
    Adblock,
    Security,
    Family,
}

impl DnsCategory {
    pub fn id(self) -> &'static str {
        match self {
            Self::Speed => "speed",
            Self::Privacy => "privacy",
            Self::Adblock => "adblock",
            Self::Security => "security",
            Self::Family => "family",
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Speed, Lang::Tr) => "Hız",
            (Self::Speed, Lang::En) => "Speed",
            (Self::Privacy, Lang::Tr) => "Gizlilik",
            (Self::Privacy, Lang::En) => "Privacy",
            (Self::Adblock, Lang::Tr) => "Reklam Engeli",
            (Self::Adblock, Lang::En) => "Ad Block",
            (Self::Security, Lang::Tr) => "Güvenlik",
            (Self::Security, Lang::En) => "Security",
            (Self::Family, Lang::Tr) => "Aile Koruması",
            (Self::Family, Lang::En) => "Family Safe",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DnsProvider {
    pub id: &'static str,
    pub name: &'static str,
    pub host: &'static str,
    pub path: &'static str,
    pub bootstrap_ip: Option<&'static str>,
    pub category: DnsCategory,
    pub desc_tr: &'static str,
    pub desc_en: &'static str,
}

impl DnsProvider {
    pub fn desc(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Tr => self.desc_tr,
            Lang::En => self.desc_en,
        }
    }

    /// True when the DoH endpoint connects directly by IP certificate with zero DNS bootstrap.
    pub fn is_ip_san(&self) -> bool {
        self.bootstrap_ip.is_none()
    }
}

/// All 23 live-verified built-in DoH profiles matching `engine/dns.c` 1:1.
pub const DNS_CATALOG: &[DnsProvider] = &[
    DnsProvider {
        id: "cloudflare",
        name: "Cloudflare (1.1.1.1)",
        host: "1.1.1.1",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Speed,
        desc_tr: "En hızlı genel şifreli DNS; filtresiz, günlük tutmaz.",
        desc_en: "Fastest general encrypted DNS; unfiltered, no-log policy.",
    },
    DnsProvider {
        id: "google",
        name: "Google Public DNS (8.8.8.8)",
        host: "8.8.8.8",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Speed,
        desc_tr: "Türkiye CDN sunucularına çok yakın, yüksek kararlılık.",
        desc_en: "Strong local CDN routing in Turkey with high reliability.",
    },
    DnsProvider {
        id: "adblock",
        name: "AdGuard Adblock",
        host: "94.140.14.14",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Adblock,
        desc_tr: "Tüm cihazda reklamları ve izleyicileri DNS düzeyinde engeller.",
        desc_en: "Blocks ads and trackers system-wide at the DNS layer.",
    },
    DnsProvider {
        id: "quad9",
        name: "Quad9 Güvenlik (9.9.9.9)",
        host: "9.9.9.9",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Security,
        desc_tr: "İsviçre gizliliği ve zararlı site/oltalama koruması.",
        desc_en: "Swiss privacy with malware and phishing blocking.",
    },
    DnsProvider {
        id: "cloudflare-sec",
        name: "Cloudflare Zararlı Koruması (1.1.1.2)",
        host: "1.1.1.2",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Security,
        desc_tr: "Cloudflare hızı + zararlı yazılım ve kimlik avı engeli.",
        desc_en: "Cloudflare speed plus malware and phishing protection.",
    },
    DnsProvider {
        id: "cloudflare-family",
        name: "Cloudflare Aile (1.1.1.3)",
        host: "1.1.1.3",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Family,
        desc_tr: "Zararlı siteleri ve yetişkin içeriğini otomatik engeller.",
        desc_en: "Blocks malware and adult content automatically.",
    },
    DnsProvider {
        id: "dnssb",
        name: "DNS.SB Gizlilik",
        host: "45.11.45.11",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Privacy,
        desc_tr: "Sıfır kayıt, filtresiz ve gizlilik odaklı Avrupa ağı.",
        desc_en: "Zero-log, unfiltered, privacy-first European network.",
    },
    DnsProvider {
        id: "adguard-unfiltered",
        name: "AdGuard Filtresiz",
        host: "94.140.14.140",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Privacy,
        desc_tr: "Reklam filtresi olmadan saf ve hızlı AdGuard şifreli DNS.",
        desc_en: "Pure unfiltered AdGuard encrypted DNS without blocking.",
    },
    DnsProvider {
        id: "adguard-family",
        name: "AdGuard Aile Koruması",
        host: "94.140.14.15",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Family,
        desc_tr: "Reklamları, izleyicileri ve yetişkin içerikleri engeller.",
        desc_en: "Blocks ads, trackers, and adult sites with SafeSearch.",
    },
    DnsProvider {
        id: "quad9-ecs",
        name: "Quad9 Hızlı CDN (ECS)",
        host: "9.9.9.11",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Security,
        desc_tr: "Zararlı site koruması + oyun ve video için yakın CDN seçimi.",
        desc_en: "Malware blocking plus ECS routing for closer game/video CDNs.",
    },
    DnsProvider {
        id: "quad9-unfiltered",
        name: "Quad9 Filtresiz (9.9.9.10)",
        host: "9.9.9.10",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Privacy,
        desc_tr: "Hiçbir engelleme olmadan saf İsviçre gizlilik odaklı DNS.",
        desc_en: "Unfiltered Swiss privacy DNS with zero domain blocking.",
    },
    DnsProvider {
        id: "opendns",
        name: "Cisco OpenDNS",
        host: "208.67.222.222",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Security,
        desc_tr: "Cisco altyapısıyla kararlı oltalama koruması ve yüksek hız.",
        desc_en: "Cisco global network with reliable phishing protection.",
    },
    DnsProvider {
        id: "opendns-family",
        name: "Cisco OpenDNS FamilyShield",
        host: "208.67.222.123",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Family,
        desc_tr: "Yetişkin içeriklere ve kimlik avına karşı hazır aile koruması.",
        desc_en: "Pre-configured family filter blocking adult and phishing sites.",
    },
    DnsProvider {
        id: "gcore",
        name: "Gcore DNS (95.85.95.85)",
        host: "95.85.95.85",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Speed,
        desc_tr: "Oyun ve düşük gecikme için optimize edilmiş Lüksemburg ağı.",
        desc_en: "Low-latency Luxembourg anycast network built for gaming.",
    },
    DnsProvider {
        id: "standard",
        name: "Çoklu Yedekli (CF + Google + Quad9)",
        host: "1.1.1.1",
        path: "/dns-query",
        bootstrap_ip: None,
        category: DnsCategory::Speed,
        desc_tr: "Biri yavaşlarsa otomatik olarak diğer sağlayıcıya geçer.",
        desc_en: "Automatically fails over across Cloudflare, Google, and Quad9.",
    },
    DnsProvider {
        id: "controld-unfiltered",
        name: "Control D Filtresiz",
        host: "freedns.controld.com",
        path: "/p0",
        bootstrap_ip: Some("76.76.2.0"),
        category: DnsCategory::Privacy,
        desc_tr: "Kanada merkezli, kayıt tutmayan modern filtresiz DNS.",
        desc_en: "Canadian no-log unfiltered DNS over HTTP/2.",
    },
    DnsProvider {
        id: "controld-malware",
        name: "Control D Zararlı Koruması",
        host: "freedns.controld.com",
        path: "/p1",
        bootstrap_ip: Some("76.76.2.1"),
        category: DnsCategory::Security,
        desc_tr: "Zararlı yazılımları ve oltalama bağlantılarını engeller.",
        desc_en: "Blocks malware and phishing domains cleanly.",
    },
    DnsProvider {
        id: "controld-adblock",
        name: "Control D Reklam ve Zararlı",
        host: "freedns.controld.com",
        path: "/p2",
        bootstrap_ip: Some("76.76.2.2"),
        category: DnsCategory::Adblock,
        desc_tr: "Reklam, izleyici ve zararlı siteleri tek pakette engeller.",
        desc_en: "Blocks ads, trackers, and malware together.",
    },
    DnsProvider {
        id: "controld-family",
        name: "Control D Aile",
        host: "freedns.controld.com",
        path: "/p3",
        bootstrap_ip: Some("76.76.2.4"),
        category: DnsCategory::Family,
        desc_tr: "Reklam, zararlı site ve yetişkin içeriğini birlikte süzer.",
        desc_en: "Filters ads, malware, and adult content together.",
    },
    DnsProvider {
        id: "cleanbrowsing-sec",
        name: "CleanBrowsing Güvenlik",
        host: "doh.cleanbrowsing.org",
        path: "/doh/security-filter/",
        bootstrap_ip: Some("185.228.168.9"),
        category: DnsCategory::Security,
        desc_tr: "Oltalama, spam ve zararlı alan adlarına odaklanan koruma.",
        desc_en: "Focused protection against phishing, spam, and malware.",
    },
    DnsProvider {
        id: "cleanbrowsing-family",
        name: "CleanBrowsing Aile",
        host: "doh.cleanbrowsing.org",
        path: "/doh/family-filter/",
        bootstrap_ip: Some("185.228.168.168"),
        category: DnsCategory::Family,
        desc_tr: "Çocuklar için güvenli arama zorunlu, sıkı aile filtresi.",
        desc_en: "Strict family filter with SafeSearch enforced.",
    },
    DnsProvider {
        id: "wikimedia",
        name: "Wikimedia DNS",
        host: "wikimedia-dns.org",
        path: "/dns-query",
        bootstrap_ip: Some("185.71.138.138"),
        category: DnsCategory::Privacy,
        desc_tr: "Wikipedia vakfının kâr amacı gütmeyen, şeffaf şifreli DNS'i.",
        desc_en: "Non-profit transparent encrypted DNS operated by Wikimedia.",
    },
    DnsProvider {
        id: "nextdns",
        name: "NextDNS (Genel)",
        host: "dns.nextdns.io",
        path: "/dns-query",
        bootstrap_ip: Some("45.90.28.0"),
        category: DnsCategory::Privacy,
        desc_tr: "Hızlı genel NextDNS; kişisel profilin için aşağıdan Özel URL gir.",
        desc_en: "Fast public NextDNS; use Custom URL below for your personal ID.",
    },
];

/// Beginner wizard goal choices (zero jargon).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardDnsGoal {
    FastestAuto,
    Adblock,
    Privacy,
    Family,
    Off,
}

impl WizardDnsGoal {
    pub fn resolve_profile(self, measured_fastest: Option<&str>) -> (bool, String) {
        match self {
            Self::FastestAuto => (
                true,
                measured_fastest
                    .filter(|p| find_provider(p).is_some())
                    .unwrap_or("cloudflare")
                    .to_string(),
            ),
            Self::Adblock => (true, "adblock".to_string()),
            Self::Privacy => (true, "quad9".to_string()),
            Self::Family => (true, "cloudflare-family".to_string()),
            Self::Off => (false, "cloudflare".to_string()),
        }
    }
}

pub fn find_provider(id: &str) -> Option<&'static DnsProvider> {
    let norm = id.trim().to_ascii_lowercase();
    let target = if norm == "adguard" {
        "adblock"
    } else {
        norm.as_str()
    };
    DNS_CATALOG.iter().find(|p| p.id == target)
}

pub fn is_valid_profile(id: &str) -> bool {
    find_provider(id).is_some()
}

/// User-selectable sort order for the DNS Center provider list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsSortMode {
    Default,
    Fastest,
    Name,
}

impl DnsSortMode {
    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fastest" => Self::Fastest,
            "name" => Self::Name,
            _ => Self::Default,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Fastest => "fastest",
            Self::Name => "name",
        }
    }
}

/// Filters `DNS_CATALOG` by category and free-text search query, then orders by `sort_mode`.
/// `bench_lookup` returns `Some((ok, doh_ms, cdn_ms))` when a provider has been measured.
pub fn filter_and_sort_providers<F>(
    category: &str,
    search: &str,
    sort_mode: DnsSortMode,
    lang: Lang,
    bench_lookup: F,
) -> Vec<&'static DnsProvider>
where
    F: Fn(&str) -> Option<(bool, u32, u32)>,
{
    if category == "custom" {
        return Vec::new();
    }
    let q = search.trim().to_lowercase();
    let mut indexed: Vec<(usize, &'static DnsProvider)> = DNS_CATALOG
        .iter()
        .enumerate()
        .filter(|(_, p)| category == "all" || p.category.id() == category)
        .filter(|(_, p)| {
            if q.is_empty() {
                return true;
            }
            p.name.to_lowercase().contains(&q)
                || p.id.to_lowercase().contains(&q)
                || p.host.to_lowercase().contains(&q)
                || p.desc(lang).to_lowercase().contains(&q)
                || p.category.label(lang).to_lowercase().contains(&q)
        })
        .collect();

    match sort_mode {
        DnsSortMode::Default => {}
        DnsSortMode::Fastest => {
            indexed.sort_by_key(|(idx, p)| match bench_lookup(p.id) {
                Some((true, doh_ms, cdn_ms)) => (0u8, doh_ms, cdn_ms, *idx),
                None => (1u8, u32::MAX, u32::MAX, *idx),
                Some((false, _, _)) => (2u8, u32::MAX, u32::MAX, *idx),
            });
        }
        DnsSortMode::Name => {
            indexed.sort_by(|(idx_a, a), (idx_b, b)| {
                a.name
                    .to_lowercase()
                    .cmp(&b.name.to_lowercase())
                    .then_with(|| idx_a.cmp(idx_b))
            });
        }
    }

    indexed.into_iter().map(|(_, p)| p).collect()
}

/// Validates a dotted-quad IPv4 bootstrap address (rejecting 0.0.0.0, 255.255.255.255, leading 0s).
/// Matches `engine/dns.c:dns_parse_ipv4` 1:1.
pub fn validate_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    let mut octets = [0u8; 4];
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        if part.len() > 1 && part.starts_with('0') {
            return false;
        }
        let Ok(v) = part.parse::<u8>() else {
            return false;
        };
        octets[idx] = v;
    }
    octets != [0, 0, 0, 0] && octets != [255, 255, 255, 255]
}

/// Validates a custom DoH HTTPS URL (`https://host[:port][/path]`).
/// Matches `engine/dns.c:dns_parse_custom_url` 1:1.
pub fn validate_custom_doh_url(url: &str) -> Option<(String, u16, String)> {
    let trimmed = url.trim();
    if trimmed.len() < 9 || !trimmed[..8].eq_ignore_ascii_case("https://") {
        return None;
    }
    let rest = &trimmed[8..];
    let (authority, path_raw) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/dns-query"),
    };
    if authority.is_empty()
        || authority
            .bytes()
            .any(|b| b <= 0x20 || b >= 0x7F || matches!(b, b'@' | b'?' | b'#' | b'\\'))
    {
        return None;
    }

    let (host, port_str) = if let Some(after_open) = authority.strip_prefix('[') {
        let close = after_open.find(']')?;
        let inner = &after_open[..close];
        if inner.is_empty()
            || inner.len() > 64
            || !inner.contains(':')
            || !inner.bytes().all(|b| b.is_ascii_hexdigit() || b == b':')
        {
            return None;
        }
        let rem = &after_open[close + 1..];
        if rem.is_empty() {
            (inner.to_ascii_lowercase(), None)
        } else if let Some(p) = rem.strip_prefix(':') {
            (inner.to_ascii_lowercase(), Some(p))
        } else {
            return None;
        }
    } else {
        let (h, p) = match authority.find(':') {
            Some(idx) => (&authority[..idx], Some(&authority[idx + 1..])),
            None => (authority, None),
        };
        if h.is_empty()
            || h.len() > 253
            || h.starts_with('.')
            || h.starts_with('-')
            || h.ends_with('.')
            || h.ends_with('-')
            || h.contains("..")
            || !h
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        {
            return None;
        }
        (h.to_ascii_lowercase(), p)
    };

    let port = match port_str {
        None => 443u16,
        Some(ps) => {
            if ps.is_empty() || ps.len() > 5 || !ps.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let p: u16 = ps.parse().ok()?;
            if p == 0 {
                return None;
            }
            p
        }
    };

    if path_raw.is_empty()
        || path_raw.len() > 255
        || !path_raw.starts_with('/')
        || path_raw
            .bytes()
            .any(|b| b <= 0x20 || b >= 0x7F || b == b'#' || b == b'\\')
    {
        return None;
    }

    Some((host, port, path_raw.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_all_23_verified_profiles_unique() {
        assert_eq!(DNS_CATALOG.len(), 23);
        let mut seen = std::collections::HashSet::new();
        for p in DNS_CATALOG {
            assert!(seen.insert(p.id), "duplicate profile id {}", p.id);
            if let Some(ip) = p.bootstrap_ip {
                assert!(validate_ipv4(ip), "invalid bootstrap ip for {}", p.id);
            }
        }
        assert!(is_valid_profile("adguard"));
        assert_eq!(find_provider("adguard").unwrap().id, "adblock");
        assert!(!is_valid_profile("mullvad"));
    }

    #[test]
    fn custom_url_validation_matches_engine_rules() {
        assert_eq!(
            validate_custom_doh_url("https://dns.nextdns.io/a1b2c3"),
            Some(("dns.nextdns.io".into(), 443, "/a1b2c3".into()))
        );
        assert_eq!(
            validate_custom_doh_url("https://1.1.1.1"),
            Some(("1.1.1.1".into(), 443, "/dns-query".into()))
        );
        assert_eq!(
            validate_custom_doh_url("https://doh.example.com:8443/custom"),
            Some(("doh.example.com".into(), 8443, "/custom".into()))
        );
        assert!(validate_custom_doh_url("http://1.1.1.1/dns-query").is_none());
        assert!(validate_custom_doh_url("https://user@1.1.1.1/dns-query").is_none());
        assert!(validate_custom_doh_url("https://1.1.1.1:0/dns-query").is_none());
        assert!(validate_custom_doh_url("https://1.1.1.1:70000/dns-query").is_none());
        assert!(validate_custom_doh_url("https://bad host/dns-query").is_none());
        assert!(validate_custom_doh_url("https:///dns-query").is_none());
    }

    #[test]
    fn ipv4_bootstrap_validation_matches_engine_rules() {
        assert!(validate_ipv4("76.76.2.0"));
        assert!(validate_ipv4("185.228.168.168"));
        assert!(!validate_ipv4("0.0.0.0"));
        assert!(!validate_ipv4("255.255.255.255"));
        assert!(!validate_ipv4("256.1.1.1"));
        assert!(!validate_ipv4("01.2.3.4"));
        assert!(!validate_ipv4("1.2.3"));
    }

    #[test]
    fn wizard_goals_resolve_expected_profiles() {
        assert_eq!(
            WizardDnsGoal::FastestAuto.resolve_profile(Some("google")),
            (true, "google".into())
        );
        assert_eq!(
            WizardDnsGoal::FastestAuto.resolve_profile(Some("invalid")),
            (true, "cloudflare".into())
        );
        assert_eq!(
            WizardDnsGoal::Adblock.resolve_profile(None),
            (true, "adblock".into())
        );
        assert_eq!(
            WizardDnsGoal::Privacy.resolve_profile(None),
            (true, "quad9".into())
        );
        assert_eq!(
            WizardDnsGoal::Family.resolve_profile(None),
            (true, "cloudflare-family".into())
        );
        assert_eq!(
            WizardDnsGoal::Off.resolve_profile(None),
            (false, "cloudflare".into())
        );
    }

    #[test]
    fn filter_and_sort_orders_fastest_name_default_and_search() {
        let lookup = |id: &str| match id {
            "nextdns" => Some((true, 8, 8)),
            "google" => Some((true, 14, 10)),
            "cloudflare" => Some((true, 14, 6)),
            "gcore" => Some((false, 0, 0)),
            _ => None,
        };

        // Fastest puts measured OK first (sorted by doh_ms then cdn_ms), unmeasured middle, failed last.
        let fastest = filter_and_sort_providers("all", "", DnsSortMode::Fastest, Lang::Tr, lookup);
        assert_eq!(fastest.len(), 23);
        assert_eq!(fastest[0].id, "nextdns");
        assert_eq!(fastest[1].id, "cloudflare");
        assert_eq!(fastest[2].id, "google");
        assert_eq!(fastest.last().unwrap().id, "gcore");

        // Category + search combines cleanly (IP or Turkish description).
        let adblock_q = filter_and_sort_providers("adblock", "reklam", DnsSortMode::Name, Lang::Tr, lookup);
        assert_eq!(adblock_q.len(), 2);
        assert_eq!(adblock_q[0].id, "adblock");
        assert_eq!(adblock_q[1].id, "controld-adblock");

        // Custom tab returns empty list so Custom DoH card is directly on top.
        let custom = filter_and_sort_providers("custom", "", DnsSortMode::Fastest, Lang::Tr, lookup);
        assert!(custom.is_empty());

        // Search by IP host finds exact provider.
        let by_ip = filter_and_sort_providers("all", "9.9.9.9", DnsSortMode::Default, Lang::En, lookup);
        assert_eq!(by_ip.len(), 1);
        assert_eq!(by_ip[0].id, "quad9");
    }
}
