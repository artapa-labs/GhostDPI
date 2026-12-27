package com.artapa.ghostdpi.model

import org.json.JSONArray
import org.json.JSONObject

enum class DpiStrategy(
    val id: String,
    val titleTr: String,
    val titleEn: String,
    val descTr: String,
    val descEn: String,
) {
    TLSREC_SNI(
        id = "tlsrec_sni",
        titleTr = "TLS Kayıt Bölme (Önerilen)",
        titleEn = "TLS Record Split (Recommended)",
        descTr = "Site adını iki geçerli TLS kaydına böler; Türk Telekom ve çoğu operatörde çalışır.",
        descEn = "Splits SNI into two valid TLS records; reliable across Turkish mobile and Wi-Fi ISPs.",
    ),
    TLSREC_MULTI(
        id = "tlsrec_multi",
        titleTr = "3 Parçalı TLS Bölme (Güçlü)",
        titleEn = "3-Way TLS Split (Strong)",
        descTr = "Başlangıcı üç ayrı TLS kaydına böler; sıkı DPI sistemleri içindir.",
        descEn = "Splits ClientHello into three TLS records for strict reassembling DPI boxes.",
    ),
    SPLIT_SNI(
        id = "split_sni",
        titleTr = "TCP SNI Bölme (Hafif)",
        titleEn = "TCP SNI Split (Light)",
        descTr = "TLS başlığına dokunmadan yalnızca TCP paketini ortadan böler.",
        descEn = "Splits raw TCP writes across SNI without rewriting TLS record headers.",
    ),
    OOB_SNI(
        id = "oob_sni",
        titleTr = "Acil Baytlı Bölme (OOB)",
        titleEn = "Out-of-Band Split (OOB)",
        descTr = "SNI ortasına TCP acil bayt (OOB) ekleyerek derin paket incelemesini şaşırtır.",
        descEn = "Injects an out-of-band urgent byte mid-SNI between split segments.",
    ),
    DIRECT(
        id = "direct",
        titleTr = "Doğrudan (Yalnızca Şifreli DNS)",
        titleEn = "Direct (Encrypted DNS Only)",
        descTr = "DPI engeli olmayan ağlarda bağlantılara hiç dokunmaz, yalnızca DNS'i şifreler.",
        descEn = "Leaves HTTPS traffic untouched on DNS-only networks.",
    );

    fun title(isTr: Boolean): String = if (isTr) titleTr else titleEn
    fun desc(isTr: Boolean): String = if (isTr) descTr else descEn

    companion object {
        fun fromId(id: String?): DpiStrategy =
            entries.firstOrNull { it.id.equals(id?.trim(), ignoreCase = true) } ?: TLSREC_SNI
    }
}

data class DnsProviderItem(
    val id: String,
    val name: String,
    val host: String,
    val path: String,
    val bootstrapIp: String?,
    val category: String,
    val descTr: String,
    val descEn: String,
) {
    fun desc(isTr: Boolean): String = if (isTr) descTr else descEn
}

data class DnsBenchResult(
    val id: String,
    val ok: Boolean,
    val dohMs: Int,
)

data class SiteProbeReport(
    val host: String,
    val verdict: String,
    val dohIp: String,
    val directOk: Boolean,
    val bypassedOk: Boolean,
    val directMs: Int,
    val bypassedMs: Int,
    val directTcpMs: Int = 0,
    val directTlsMs: Int = 0,
    val bypassedTcpMs: Int = 0,
    val bypassedTlsMs: Int = 0,
    val suggestedStrategy: String,
)

data class AutoTuneReport(
    val strategy: String,
    val passed: Int,
    val total: Int,
    val controlOk: Boolean,
)

data class SpeedTestReport(
    val phase: String = "idle",
    val progress: Float = 0f,
    val liveMbps: Double = 0.0,
    val pingMs: Double = 0.0,
    val jitterMs: Double = 0.0,
    val downloadMbps: Double = 0.0,
    val uploadMbps: Double = 0.0,
    val serverLabel: String = "",
    val ispLabel: String = "",
    val provider: String = "",
    val viaGhostDpi: Boolean = false,
    val error: String = "",
) {
    val isRunning: Boolean
        get() = phase == "discovering" || phase == "ping" || phase == "download" || phase == "upload"

    companion object {
        fun fromJson(raw: String?): SpeedTestReport {
            if (raw.isNullOrBlank()) return SpeedTestReport()
            return try {
                val o = JSONObject(raw)
                SpeedTestReport(
                    phase = o.optString("phase", "idle"),
                    progress = o.optDouble("progress", 0.0).toFloat().coerceIn(0f, 1f),
                    liveMbps = o.optDouble("live_mbps", 0.0).takeIf { it.isFinite() } ?: 0.0,
                    pingMs = o.optDouble("ping_ms", 0.0).takeIf { it.isFinite() } ?: 0.0,
                    jitterMs = o.optDouble("jitter_ms", 0.0).takeIf { it.isFinite() } ?: 0.0,
                    downloadMbps = o.optDouble("download_mbps", 0.0).takeIf { it.isFinite() } ?: 0.0,
                    uploadMbps = o.optDouble("upload_mbps", 0.0).takeIf { it.isFinite() } ?: 0.0,
                    serverLabel = o.optString("server_label", ""),
                    ispLabel = o.optString("isp_label", ""),
                    provider = o.optString("provider", ""),
                    viaGhostDpi = o.optBoolean("via_ghostdpi", false),
                    error = o.optString("error", ""),
                )
            } catch (_: Exception) {
                SpeedTestReport()
            }
        }
    }
}

data class GhostConfig(
    val strategy: DpiStrategy = DpiStrategy.TLSREC_SNI,
    val dnsEnabled: Boolean = true,
    val dnsProfile: String = "cloudflare",
    val dnsUrl: String = "",
    val dnsBootstrap: String = "",
    val blockQuic: Boolean = true,
    val httpHostcase: Boolean = true,
    val splitDelayMs: Int = 1,
    val listMode: String = "exclude",
    val excludeDomains: List<String> = emptyList(),
    val includeDomains: List<String> = emptyList(),
    val excludedPackages: List<String> = emptyList(),
    val autoStartOnBoot: Boolean = true,
    val lang: String = "tr",
    val consentAccepted: Boolean = false,
) {
    fun toJson(): String = JSONObject().apply {
        put("strategy", strategy.id)
        put("dns_enabled", dnsEnabled)
        put("dns_profile", dnsProfile)
        put("dns_url", dnsUrl)
        put("dns_bootstrap", dnsBootstrap)
        put("block_quic", blockQuic)
        put("http_hostcase", httpHostcase)
        put("split_delay_ms", splitDelayMs.coerceIn(0, 250))
        put("config_version", CONFIG_VERSION)
        put("list_mode", if (listMode == "include") "include" else "exclude")
        put("exclude", JSONArray(excludeDomains))
        put("include", JSONArray(includeDomains))
        put("excluded_packages", JSONArray(excludedPackages))
        put("auto_start_on_boot", autoStartOnBoot)
        put("lang", if (lang == "en") "en" else "tr")
        put("consent_accepted", consentAccepted)
    }.toString()

    fun toRustEngineJson(authToken: String = ""): String = JSONObject().apply {
        put("strategy", strategy.id)
        put("dns_enabled", dnsEnabled)
        put("dns_profile", dnsProfile)
        put("dns_url", dnsUrl)
        put("dns_bootstrap", dnsBootstrap)
        put("block_quic", blockQuic)
        put("http_hostcase", httpHostcase)
        put("split_delay_ms", splitDelayMs.coerceIn(0, 250))
        put("config_version", CONFIG_VERSION)
        put("list_mode", if (listMode == "include") "include" else "exclude")
        put("exclude", JSONArray(excludeDomains))
        put("include", JSONArray(includeDomains))
        if (authToken.isNotBlank()) put("auth_token", authToken)
    }.toString()

    companion object {
        const val CONFIG_VERSION = 2

        fun fromJson(raw: String?): GhostConfig {
            if (raw.isNullOrBlank()) return GhostConfig()
            return try {
                val obj = JSONObject(raw)
                val cfgVersion = obj.optInt("config_version", 1)
                val rawDelay = obj.optInt("split_delay_ms", 1).coerceIn(0, 250)
                // Migrate legacy v2.0.x hardcoded 20 ms split delay to 1 ms for faster TLS setup.
                val migratedDelay = if (cfgVersion < CONFIG_VERSION && rawDelay == 20) 1 else rawDelay
                GhostConfig(
                    strategy = DpiStrategy.fromId(obj.optString("strategy", "tlsrec_sni")),
                    dnsEnabled = obj.optBoolean("dns_enabled", true),
                    dnsProfile = obj.optString("dns_profile", "cloudflare").ifBlank { "cloudflare" },
                    dnsUrl = obj.optString("dns_url", ""),
                    dnsBootstrap = obj.optString("dns_bootstrap", ""),
                    blockQuic = obj.optBoolean("block_quic", true),
                    httpHostcase = obj.optBoolean("http_hostcase", true),
                    splitDelayMs = migratedDelay,
                    listMode = if (obj.optString("list_mode") == "include") "include" else "exclude",
                    excludeDomains = readStringArray(obj.optJSONArray("exclude")),
                    includeDomains = readStringArray(obj.optJSONArray("include")),
                    excludedPackages = readStringArray(obj.optJSONArray("excluded_packages")),
                    autoStartOnBoot = obj.optBoolean("auto_start_on_boot", true),
                    lang = if (obj.optString("lang") == "en") "en" else "tr",
                    consentAccepted = obj.optBoolean("consent_accepted", false),
                )
            } catch (_: Exception) {
                GhostConfig()
            }
        }

        private fun readStringArray(arr: JSONArray?): List<String> {
            if (arr == null) return emptyList()
            val out = ArrayList<String>(arr.length())
            for (i in 0 until arr.length()) {
                val s = arr.optString(i).trim()
                if (s.isNotEmpty() && !out.contains(s)) out.add(s)
            }
            return out
        }
    }
}

data class RuntimeState(
    val running: Boolean = false,
    val listenPort: Int = 0,
    val activeConns: Long = 0,
    val totalConns: Long = 0,
    val dpiBypasses: Long = 0,
    val dohQueries: Long = 0,
    val dohCacheHits: Long = 0,
    val quicDropped: Long = 0,
    val txBytes: Long = 0,
    val rxBytes: Long = 0,
    val uptimeSecs: Long = 0,
    val lastError: String = "",
) {
    fun toJson(): String = JSONObject().apply {
        put("running", running)
        put("listen_port", listenPort)
        put("active_conns", activeConns)
        put("total_conns", totalConns)
        put("dpi_bypasses", dpiBypasses)
        put("doh_queries", dohQueries)
        put("doh_cache_hits", dohCacheHits)
        put("quic_dropped", quicDropped)
        put("tx_bytes", txBytes)
        put("rx_bytes", rxBytes)
        put("uptime_secs", uptimeSecs)
        put("last_error", lastError)
    }.toString()

    companion object {
        fun fromJson(raw: String?): RuntimeState {
            if (raw.isNullOrBlank()) return RuntimeState()
            return try {
                val o = JSONObject(raw)
                RuntimeState(
                    running = o.optBoolean("running", false),
                    listenPort = o.optInt("listen_port", 0),
                    activeConns = o.optLong("active_conns", 0),
                    totalConns = o.optLong("total_conns", 0),
                    dpiBypasses = o.optLong("dpi_bypasses", 0),
                    dohQueries = o.optLong("doh_queries", 0),
                    dohCacheHits = o.optLong("doh_cache_hits", 0),
                    quicDropped = o.optLong("quic_dropped", 0),
                    txBytes = o.optLong("tx_bytes", 0),
                    rxBytes = o.optLong("rx_bytes", 0),
                    uptimeSecs = o.optLong("uptime_secs", 0),
                    lastError = o.optString("last_error", ""),
                )
            } catch (_: Exception) {
                RuntimeState()
            }
        }
    }
}

object GhostCatalog {
    val TURKISH_BANK_AND_GOV_PACKAGES: Set<String> = setOf(
        "tr.gov.turkiye.edevlet.kapisi",
        "tr.gov.saglik.enabiz",
        "com.garanti.cepsubesi",
        "com.akbank.android.apps.akbank_direkt",
        "com.ykb.android",
        "com.ziraat.ziraatmobil",
        "com.tmobtech.halkbank",
        "com.vakifbank.mobile",
        "com.pozitron.iscep",
        "com.finansbank.mobile.cepsube",
        "com.teb",
        "com.denizbank.mobildeniz",
        "com.kuveytturk.mobil",
        "com.ingbanktr.ingmobil",
        "com.enpara.mobile",
        "com.papara.app",
    )

    val TURKISH_BANK_DOMAINS: List<String> = listOf(
        "turkiye.gov.tr",
        "garantibbva.com.tr",
        "akbank.com",
        "yapikredi.com.tr",
        "ziraatbank.com.tr",
        "isbank.com.tr",
        "vakifbank.com.tr",
        "halkbank.com.tr",
        "qnb.com.tr",
    )

    val DEFAULT_DNS_PROVIDERS: List<DnsProviderItem> = listOf(
        DnsProviderItem("cloudflare", "Cloudflare (1.1.1.1)", "1.1.1.1", "/dns-query", null, "speed", "En hızlı genel şifreli DNS; filtresiz, günlük tutmaz.", "Fastest general encrypted DNS; unfiltered, no-log policy."),
        DnsProviderItem("google", "Google Public DNS (8.8.8.8)", "8.8.8.8", "/dns-query", null, "speed", "Türkiye CDN sunucularına çok yakın, yüksek kararlılık.", "Strong local CDN routing in Turkey with high reliability."),
        DnsProviderItem("adblock", "AdGuard Adblock", "94.140.14.14", "/dns-query", null, "adblock", "Tüm cihazda reklamları ve izleyicileri DNS düzeyinde engeller.", "Blocks ads and trackers system-wide at the DNS layer."),
        DnsProviderItem("quad9", "Quad9 Güvenlik (9.9.9.9)", "9.9.9.9", "/dns-query", null, "security", "İsviçre gizliliği ve zararlı site/oltalama koruması.", "Swiss privacy with malware and phishing blocking."),
        DnsProviderItem("cloudflare-sec", "Cloudflare Zararlı Koruması (1.1.1.2)", "1.1.1.2", "/dns-query", null, "security", "Cloudflare hızı + zararlı yazılım ve kimlik avı engeli.", "Cloudflare speed plus malware and phishing protection."),
        DnsProviderItem("cloudflare-family", "Cloudflare Aile (1.1.1.3)", "1.1.1.3", "/dns-query", null, "family", "Zararlı siteleri ve yetişkin içeriğini otomatik engeller.", "Blocks malware and adult content automatically."),
        DnsProviderItem("dnssb", "DNS.SB Gizlilik", "45.11.45.11", "/dns-query", null, "privacy", "Sıfır kayıt, filtresiz ve gizlilik odaklı Avrupa ağı.", "Zero-log, unfiltered, privacy-first European network."),
        DnsProviderItem("adguard-unfiltered", "AdGuard Filtresiz", "94.140.14.140", "/dns-query", null, "privacy", "Reklam filtresi olmadan saf ve hızlı AdGuard şifreli DNS.", "Pure unfiltered AdGuard encrypted DNS without blocking."),
        DnsProviderItem("adguard-family", "AdGuard Aile Koruması", "94.140.14.15", "/dns-query", null, "family", "Reklamları, izleyicileri ve yetişkin içerikleri engeller.", "Blocks ads, trackers, and adult sites with SafeSearch."),
        DnsProviderItem("quad9-ecs", "Quad9 Hızlı CDN (ECS)", "9.9.9.11", "/dns-query", null, "security", "Zararlı site koruması + oyun ve video için yakın CDN seçimi.", "Malware blocking plus ECS routing for closer game/video CDNs."),
        DnsProviderItem("quad9-unfiltered", "Quad9 Filtresiz (9.9.9.10)", "9.9.9.10", "/dns-query", null, "privacy", "Hiçbir engelleme olmadan saf İsviçre gizlilik odaklı DNS.", "Unfiltered Swiss privacy DNS with zero domain blocking."),
        DnsProviderItem("opendns", "Cisco OpenDNS", "208.67.222.222", "/dns-query", null, "security", "Cisco altyapısıyla kararlı oltalama koruması ve yüksek hız.", "Cisco global network with reliable phishing protection."),
        DnsProviderItem("opendns-family", "Cisco OpenDNS FamilyShield", "208.67.222.123", "/dns-query", null, "family", "Yetişkin içeriklere ve kimlik avına karşı hazır aile koruması.", "Pre-configured family filter blocking adult and phishing sites."),
        DnsProviderItem("gcore", "Gcore DNS (95.85.95.85)", "95.85.95.85", "/dns-query", null, "speed", "Oyun ve düşük gecikme için optimize edilmiş Lüksemburg ağı.", "Low-latency Luxembourg anycast network built for gaming."),
        DnsProviderItem("standard", "Çoklu Yedekli (CF + Google + Quad9)", "1.1.1.1", "/dns-query", null, "speed", "Biri yavaşlarsa otomatik olarak diğer sağlayıcıya geçer.", "Automatically fails over across Cloudflare, Google, and Quad9."),
        DnsProviderItem("controld-unfiltered", "Control D Filtresiz", "freedns.controld.com", "/p0", "76.76.2.0", "privacy", "Kanada merkezli, kayıt tutmayan modern filtresiz DNS.", "Canadian no-log unfiltered DNS over HTTPS."),
        DnsProviderItem("controld-malware", "Control D Zararlı Koruması", "freedns.controld.com", "/p1", "76.76.2.1", "security", "Zararlı yazılımları ve oltalama bağlantılarını engeller.", "Blocks malware and phishing domains cleanly."),
        DnsProviderItem("controld-adblock", "Control D Reklam ve Zararlı", "freedns.controld.com", "/p2", "76.76.2.2", "adblock", "Reklam, izleyici ve zararlı siteleri tek pakette engeller.", "Blocks ads, trackers, and malware together."),
        DnsProviderItem("controld-family", "Control D Aile", "freedns.controld.com", "/p3", "76.76.2.4", "family", "Reklam, zararlı site ve yetişkin içeriğini birlikte süzer.", "Filters ads, malware, and adult content together."),
        DnsProviderItem("cleanbrowsing-sec", "CleanBrowsing Güvenlik", "doh.cleanbrowsing.org", "/doh/security-filter/", "185.228.168.9", "security", "Oltalama, spam ve zararlı alan adlarına odaklanan koruma.", "Focused protection against phishing, spam, and malware."),
        DnsProviderItem("cleanbrowsing-family", "CleanBrowsing Aile", "doh.cleanbrowsing.org", "/doh/family-filter/", "185.228.168.168", "family", "Çocuklar için güvenli arama zorunlu, sıkı aile filtresi.", "Strict family filter with SafeSearch enforced."),
        DnsProviderItem("wikimedia", "Wikimedia DNS", "wikimedia-dns.org", "/dns-query", "185.71.138.138", "privacy", "Wikipedia vakfının kâr amacı gütmeyen, şeffaf şifreli DNS'i.", "Non-profit transparent encrypted DNS operated by Wikimedia."),
        DnsProviderItem("nextdns", "NextDNS (Genel)", "dns.nextdns.io", "/dns-query", "45.90.28.0", "privacy", "Hızlı genel NextDNS; kişisel profilin için Özel URL gir.", "Fast public NextDNS; use Custom URL for your personal ID."),
    )

    fun findProvider(id: String): DnsProviderItem =
        DEFAULT_DNS_PROVIDERS.firstOrNull { it.id == id } ?: DEFAULT_DNS_PROVIDERS.first()

    fun filterAndSortProviders(
        providers: List<DnsProviderItem>,
        category: String,
        query: String,
        sortMode: String,
        isTr: Boolean,
        benchMap: Map<String, DnsBenchResult>,
    ): List<DnsProviderItem> {
        if (category == "custom") return emptyList()
        val q = query.trim().lowercase()
        val filtered = providers.filter { p ->
            (category == "all" || p.category == category) && (
                q.isEmpty() ||
                    p.name.lowercase().contains(q) ||
                    p.id.lowercase().contains(q) ||
                    p.host.lowercase().contains(q) ||
                    p.desc(isTr).lowercase().contains(q)
                )
        }
        return when (sortMode) {
            "fastest" -> filtered.sortedWith(
                compareBy<DnsProviderItem> {
                    val b = benchMap[it.id]
                    when {
                        b != null && b.ok -> 0
                        b == null -> 1
                        else -> 2
                    }
                }.thenBy { benchMap[it.id]?.takeIf { r -> r.ok }?.dohMs ?: Int.MAX_VALUE }
            )
            "name" -> filtered.sortedBy { it.name.lowercase() }
            else -> filtered
        }
    }
}
