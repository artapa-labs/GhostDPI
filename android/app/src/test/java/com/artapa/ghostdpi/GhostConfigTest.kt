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
}
