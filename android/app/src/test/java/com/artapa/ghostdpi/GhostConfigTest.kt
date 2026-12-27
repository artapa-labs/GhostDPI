package com.artapa.ghostdpi

import com.artapa.ghostdpi.model.DnsBenchResult
import com.artapa.ghostdpi.model.DpiStrategy
import com.artapa.ghostdpi.model.GhostCatalog
import com.artapa.ghostdpi.model.GhostConfig
import com.artapa.ghostdpi.model.RuntimeState
import com.artapa.ghostdpi.ui.components.buildHalftoneDots
import com.artapa.ghostdpi.util.DeviceHelpers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GhostConfigTest {

    @Test
    fun configRoundTripsJsonAndSanitizesBounds() {
        val original = GhostConfig(
            strategy = DpiStrategy.TLSREC_MULTI,
            dnsEnabled = true,
            dnsProfile = "quad9",
            dnsUrl = "https://dns.nextdns.io/abc123",
            dnsBootstrap = "45.90.28.0",
            blockQuic = false,
            httpHostcase = true,
            splitDelayMs = 500,
            listMode = "include",
            excludeDomains = listOf("garantibbva.com.tr"),
            includeDomains = listOf("example.org"),
            excludedPackages = listOf("tr.gov.turkiye.edevlet.kapisi"),
            autoStartOnBoot = true,
            lang = "en",
            consentAccepted = true,
        )
        val parsed = GhostConfig.fromJson(original.toJson())
        assertEquals(DpiStrategy.TLSREC_MULTI, parsed.strategy)
        assertEquals("quad9", parsed.dnsProfile)
        assertEquals(250, parsed.splitDelayMs)
        assertEquals("include", parsed.listMode)
        assertEquals(listOf("tr.gov.turkiye.edevlet.kapisi"), parsed.excludedPackages)
        assertEquals("en", parsed.lang)
        assertTrue(parsed.consentAccepted)
    }

    @Test
    fun catalogHas23UniqueProvidersAndFastestSortingWorks() {
        assertEquals(23, GhostCatalog.DEFAULT_DNS_PROVIDERS.size)
        val ids = GhostCatalog.DEFAULT_DNS_PROVIDERS.map { it.id }.toSet()
        assertEquals(23, ids.size)

        val bench = mapOf(
            "nextdns" to DnsBenchResult("nextdns", ok = true, dohMs = 9),
            "google" to DnsBenchResult("google", ok = true, dohMs = 18),
            "gcore" to DnsBenchResult("gcore", ok = false, dohMs = 0),
        )
        val sorted = GhostCatalog.filterAndSortProviders(
            providers = GhostCatalog.DEFAULT_DNS_PROVIDERS,
            category = "all",
            query = "",
            sortMode = "fastest",
            isTr = true,
            benchMap = bench,
        )
        assertEquals("nextdns", sorted[0].id)
        assertEquals("google", sorted[1].id)
        assertEquals("gcore", sorted.last().id)
    }

    @Test
    fun privateDnsConflictDetectionAndRuntimeRoundTrip() {
        assertTrue(DeviceHelpers.isPrivateDnsConflicting("hostname", "dns.google"))
        assertFalse(DeviceHelpers.isPrivateDnsConflicting("opportunistic", ""))
        assertFalse(DeviceHelpers.isPrivateDnsConflicting("off", ""))

        val rt = RuntimeState(
            running = true,
            listenPort = 41234,
            dpiBypasses = 42,
            dohQueries = 128,
            txBytes = 102400,
            rxBytes = 512000,
        )
        val parsed = RuntimeState.fromJson(rt.toJson())
        assertTrue(parsed.running)
        assertEquals(41234, parsed.listenPort)
        assertEquals(42L, parsed.dpiBypasses)
        assertEquals(512000L, parsed.rxBytes)
    }

    @Test
    fun halftoneWorldMapGeneratesCrispContinentDots() {
        val dots = buildHalftoneDots(widthPx = 1080, heightPx = 2400, density = 2.625f)
        assertTrue("Expected >500 halftone continent dots, got ${dots.size}", dots.size > 500)
        assertTrue(dots.all { it.radius > 1.0f && it.baseAlpha in 0.0f..0.5f })
    }

    @Test
    fun legacySplitDelayMigratesFrom20To1WhileNewDefaultsTo1() {
        assertEquals(1, GhostConfig().splitDelayMs)
        val legacyJson = """{"strategy":"tlsrec_sni","split_delay_ms":20}"""
        assertEquals(1, GhostConfig.fromJson(legacyJson).splitDelayMs)
        val explicitV2Json = """{"strategy":"tlsrec_sni","config_version":2,"split_delay_ms":20}"""
        assertEquals(20, GhostConfig.fromJson(explicitV2Json).splitDelayMs)
    }

    @Test
    fun androidUpdaterSelectsLatestAndroidReleaseIgnoringWindowsDraftAndPrerelease() {
        val releasesJson = """
            [
              {
                "tag_name": "v2.5.0",
                "draft": false,
                "prerelease": false,
                "html_url": "https://github.com/artapa-labs/GhostDPI/releases/tag/v2.5.0",
                "assets": [
                  {"name": "GhostDPI-2.5.0-Setup.exe", "browser_download_url": "https://github.com/artapa-labs/GhostDPI/releases/download/v2.5.0/GhostDPI-2.5.0-Setup.exe"}
                ]
              },
              {
                "tag_name": "android-v9.0.0-beta1",
                "draft": false,
                "prerelease": true,
                "html_url": "https://github.com/artapa-labs/GhostDPI/releases/tag/android-v9.0.0-beta1",
                "assets": [
                  {"name": "GhostDPI-Android-9.0.0-beta1.apk", "browser_download_url": "https://github.com/artapa-labs/GhostDPI/releases/download/android-v9.0.0-beta1/GhostDPI-Android-9.0.0-beta1.apk"}
                ]
              },
              {
                "tag_name": "android-v2.1.0",
                "draft": false,
                "prerelease": false,
                "html_url": "https://github.com/artapa-labs/GhostDPI/releases/tag/android-v2.1.0",
                "assets": [
                  {"name": "GhostDPI-Android-2.1.0.apk", "browser_download_url": "https://github.com/artapa-labs/GhostDPI/releases/download/android-v2.1.0/GhostDPI-Android-2.1.0.apk"}
                ]
              },
              {
                "tag_name": "android-v2.0.1",
                "draft": false,
                "prerelease": false,
                "html_url": "https://github.com/artapa-labs/GhostDPI/releases/tag/android-v2.0.1",
                "assets": [
                  {"name": "GhostDPI-Android-2.0.1.apk", "browser_download_url": "https://github.com/artapa-labs/GhostDPI/releases/download/android-v2.0.1/GhostDPI-Android-2.0.1.apk"}
                ]
              }
            ]
        """.trimIndent()

        val updateFromOld = DeviceHelpers.parseLatestAndroidRelease(releasesJson, "2.0.1")
        assertTrue(updateFromOld.hasUpdate)
        assertEquals("android-v2.1.0", updateFromOld.latestTag)
        assertEquals(
            "https://github.com/artapa-labs/GhostDPI/releases/download/android-v2.1.0/GhostDPI-Android-2.1.0.apk",
            updateFromOld.apkDownloadUrl,
        )

        val upToDate = DeviceHelpers.parseLatestAndroidRelease(releasesJson, "2.1.0")
        assertFalse(upToDate.hasUpdate)
        assertEquals("android-v2.1.0", upToDate.latestTag)

        val ahead = DeviceHelpers.parseLatestAndroidRelease(releasesJson, "2.2.0")
        assertFalse(ahead.hasUpdate)

        assertTrue(DeviceHelpers.isNewerVersion("android-v2.10.0", "2.2.0"))
        assertFalse(DeviceHelpers.isNewerVersion("android-v2.1.0", "2.1.0"))
        assertFalse(DeviceHelpers.isNewerVersion("android-v2.0.9", "2.1.0"))
    }
}
