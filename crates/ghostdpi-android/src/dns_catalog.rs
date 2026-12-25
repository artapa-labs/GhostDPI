use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DnsCategory {
    Speed,
    Privacy,
    Adblock,
    Security,
    Family,
}

#[derive(Debug, Clone, Copy, Serialize)]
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

/// All 23 live-verified built-in DoH profiles matching GhostDPI Desktop v2.0 1:1.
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
        desc_en: "Canadian no-log unfiltered DNS over HTTPS.",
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

pub fn find_provider(id: &str) -> Option<&'static DnsProvider> {
    let norm = id.trim().to_ascii_lowercase();
    let target = if norm == "adguard" { "adblock" } else { norm.as_str() };
    DNS_CATALOG.iter().find(|p| p.id == target)
}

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

pub fn is_local_domain(name: &str) -> bool {
    let trimmed = name.trim().trim_end_matches('.').to_ascii_lowercase();
    if trimmed.is_empty() || !trimmed.contains('.') {
        return true;
    }
    const LOCAL_SUFFIXES: &[&str] = &[
        ".local",
        ".lan",
        ".home",
        ".internal",
        ".localhost",
        ".arpa",
        ".ts.net",
        ".localdomain",
    ];
    LOCAL_SUFFIXES.iter().any(|s| trimmed.ends_with(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_23_unique_verified_providers() {
        assert_eq!(DNS_CATALOG.len(), 23);
        let mut ids = HashSet::new();
        for p in DNS_CATALOG {
            assert!(ids.insert(p.id), "duplicate id {}", p.id);
            if let Some(ip) = p.bootstrap_ip {
                assert!(validate_ipv4(ip), "invalid bootstrap ip for {}", p.id);
            }
        }
        assert_eq!(find_provider("adguard").unwrap().id, "adblock");
        assert!(find_provider("cloudflare").is_some());
        assert!(find_provider("nextdns").is_some());
        assert!(find_provider("missing").is_none());
    }

    #[test]
    fn custom_doh_and_local_domain_rules_match_desktop() {
        assert_eq!(
            validate_custom_doh_url("https://dns.nextdns.io/a1b2c3"),
            Some(("dns.nextdns.io".into(), 443, "/a1b2c3".into()))
        );
        assert!(validate_custom_doh_url("http://1.1.1.1/dns-query").is_none());
        assert!(validate_custom_doh_url("https://user@1.1.1.1/dns-query").is_none());

        assert!(is_local_domain("router.local"));
        assert!(is_local_domain("printer.lan"));
        assert!(is_local_domain("mybox.tail1234.ts.net"));
        assert!(is_local_domain("localhost"));
        assert!(is_local_domain("1.1.168.192.in-addr.arpa"));
        assert!(!is_local_domain("example.com"));
        assert!(!is_local_domain("cloudflare-dns.com"));
    }
}
