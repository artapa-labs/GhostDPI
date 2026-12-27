package com.artapa.ghostdpi.ui

import android.Manifest
import android.content.BroadcastReceiver
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.net.Uri
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Dns
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import com.artapa.ghostdpi.BuildConfig
import com.artapa.ghostdpi.R
import com.artapa.ghostdpi.model.AutoTuneReport
import com.artapa.ghostdpi.model.DnsBenchResult
import com.artapa.ghostdpi.model.DpiStrategy
import com.artapa.ghostdpi.model.GhostCatalog
import com.artapa.ghostdpi.model.GhostConfig
import com.artapa.ghostdpi.model.RuntimeState
import com.artapa.ghostdpi.model.SettingsStore
import com.artapa.ghostdpi.model.SiteProbeReport
import com.artapa.ghostdpi.model.SpeedTestReport
import com.artapa.ghostdpi.ui.components.GhostLogoMark
import com.artapa.ghostdpi.ui.components.LocalMotionClock
import com.artapa.ghostdpi.ui.components.ProvideMotionClock
import com.artapa.ghostdpi.ui.components.WorldMapBackdrop
import com.artapa.ghostdpi.ui.components.orbitingEmeraldBorder
import com.artapa.ghostdpi.ui.screens.AppsSitesScreen
import com.artapa.ghostdpi.ui.screens.DnsCenterScreen
import com.artapa.ghostdpi.ui.screens.HomeScreen
import com.artapa.ghostdpi.ui.screens.SettingsScreen
import com.artapa.ghostdpi.ui.screens.SpeedTestScreen
import com.artapa.ghostdpi.ui.theme.GhostColors
import com.artapa.ghostdpi.ui.theme.GhostDpiTheme
import com.artapa.ghostdpi.util.DeviceHelpers
import com.artapa.ghostdpi.util.InstalledAppItem
import com.artapa.ghostdpi.util.PrivateDnsStatus
import com.artapa.ghostdpi.util.UpdateCheckResult
import com.artapa.ghostdpi.vpn.GhostDpiVpnService
import com.artapa.ghostdpi.vpn.NativeBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

class MainActivity : ComponentActivity() {

    private var config by mutableStateOf(GhostConfig())
    private var runtime by mutableStateOf(RuntimeState())
    private var logs by mutableStateOf<List<String>>(emptyList())
    private var privateDns by mutableStateOf(PrivateDnsStatus("", "", false))
    private var ignoringBattery by mutableStateOf(false)
    private var installedApps by mutableStateOf<List<InstalledAppItem>>(emptyList())
    private var benchMap by mutableStateOf<Map<String, DnsBenchResult>>(emptyMap())
    private var racing by mutableStateOf(false)
    private var autoTuning by mutableStateOf(false)
    private var autoTuneReport by mutableStateOf<AutoTuneReport?>(null)
    private var probing by mutableStateOf(false)
    private var probeReport by mutableStateOf<SiteProbeReport?>(null)
    private var checkingUpdate by mutableStateOf(false)
    private var updateResult by mutableStateOf<UpdateCheckResult?>(null)
    private var speedTestReport by mutableStateOf(SpeedTestReport())
    private var localSpeedPollJob: Job? = null
    private var activeTab by mutableIntStateOf(0)

    private val vpnPermissionLauncher =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            if (result.resultCode == RESULT_OK) {
                startVpnService()
            }
        }

    private val notifPermissionLauncher =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { _ ->
            // Start VPN regardless; foreground service remains functional even if muted.
            requestVpnConsentOrStart()
        }

    private val statusReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            when (intent?.action) {
                GhostDpiVpnService.ACTION_SPEEDTEST_CHANGED -> {
                    speedTestReport = SettingsStore.loadSpeedTest(this@MainActivity)
                }
                else -> refreshRuntimeFromStore()
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // True transparent edge-to-edge system bars so the obsidian world map flows seamlessly
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )

        config = SettingsStore.loadConfig(this)
        refreshRuntimeFromStore()
        refreshSystemChecks()

        lifecycleScope.launch {
            val apps = withContext(Dispatchers.IO) {
                DeviceHelpers.loadLaunchableApps(
                    this@MainActivity,
                    GhostCatalog.TURKISH_BANK_AND_GOV_PACKAGES,
                )
            }
            installedApps = apps
        }

        setContent {
            GhostDpiTheme {
                ProvideMotionClock {
                    GhostDpiAppShell()
                }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        val filter = IntentFilter().apply {
            addAction(GhostDpiVpnService.ACTION_STATUS_CHANGED)
            addAction(GhostDpiVpnService.ACTION_SPEEDTEST_CHANGED)
        }
        ContextCompat.registerReceiver(
            this,
            statusReceiver,
            filter,
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
        refreshRuntimeFromStore()
        refreshSystemChecks()
    }

    override fun onStop() {
        runCatching { unregisterReceiver(statusReceiver) }
        super.onStop()
    }

    private fun refreshRuntimeFromStore() {
        runtime = SettingsStore.loadRuntime(this)
        logs = SettingsStore.loadLogs(this)
    }

    private fun refreshSystemChecks() {
        privateDns = DeviceHelpers.checkPrivateDns(this)
        ignoringBattery = DeviceHelpers.isIgnoringBatteryOptimizations(this)
    }

    private fun updateConfig(reloadIfRunning: Boolean = true, transform: (GhostConfig) -> GhostConfig) {
        val next = transform(config)
        config = next
        SettingsStore.saveConfig(this, next)
        if (reloadIfRunning && runtime.running) {
            val reload = Intent(this, GhostDpiVpnService::class.java).apply {
                action = GhostDpiVpnService.ACTION_RELOAD
            }
            ContextCompat.startForegroundService(this, reload)
        }
    }

    private fun toggleVpn() {
        if (!config.consentAccepted) {
            updateConfig(reloadIfRunning = false) { it.copy(consentAccepted = true) }
        }
        if (runtime.running) {
            val stop = Intent(this, GhostDpiVpnService::class.java).apply {
                action = GhostDpiVpnService.ACTION_STOP
            }
            startService(stop)
            return
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
            != PackageManager.PERMISSION_GRANTED
        ) {
            notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            return
        }
        requestVpnConsentOrStart()
    }

    private fun requestVpnConsentOrStart() {
        val prep = VpnService.prepare(this)
        if (prep != null) {
            vpnPermissionLauncher.launch(prep)
        } else {
            startVpnService()
        }
    }

    private fun startVpnService() {
        val start = Intent(this, GhostDpiVpnService::class.java).apply {
            action = GhostDpiVpnService.ACTION_START
        }
        ContextCompat.startForegroundService(this, start)
    }

    private fun runDnsRace() {
        if (racing) return
        racing = true
        lifecycleScope.launch {
            val results = withContext(Dispatchers.IO) {
                if (!NativeBridge.ensureLoaded()) return@withContext emptyMap<String, DnsBenchResult>()
                val ids = JSONArray(GhostCatalog.DEFAULT_DNS_PROVIDERS.map { it.id }).toString()
                val raw = NativeBridge.benchmarkDnsJson(ids, null)
                val map = LinkedHashMap<String, DnsBenchResult>()
                runCatching {
                    val arr = JSONArray(raw)
                    for (i in 0 until arr.length()) {
                        val o = arr.getJSONObject(i)
                        val id = o.optString("id")
                        if (id.isNotBlank()) {
                            map[id] = DnsBenchResult(
                                id = id,
                                ok = o.optBoolean("ok", false),
                                dohMs = o.optInt("doh_ms", 0),
                            )
                        }
                    }
                }
                map
            }
            benchMap = results
            racing = false
        }
    }

    private fun runAutoTune() {
        if (autoTuning) return
        autoTuning = true
        autoTuneReport = null
        lifecycleScope.launch {
            val report = withContext(Dispatchers.IO) {
                if (!NativeBridge.ensureLoaded()) return@withContext null
                val raw = NativeBridge.autoTuneJson(config.toRustEngineJson(), null)
                runCatching {
                    val o = JSONObject(raw)
                    AutoTuneReport(
                        strategy = o.optString("strategy", "tlsrec_sni"),
                        passed = o.optInt("passed", 0),
                        total = o.optInt("total", 5),
                        controlOk = o.optBoolean("control_ok", false),
                    )
                }.getOrNull()
            }
            autoTuning = false
            autoTuneReport = report
            if (report != null && report.controlOk) {
                val chosen = DpiStrategy.fromId(report.strategy)
                updateConfig { it.copy(strategy = chosen) }
            }
        }
    }

    private fun runSiteProbe(host: String) {
        if (probing) return
        probing = true
        probeReport = null
        lifecycleScope.launch {
            val report = withContext(Dispatchers.IO) {
                if (!NativeBridge.ensureLoaded()) return@withContext null
                val raw = NativeBridge.probeSiteJson(host, config.toRustEngineJson(), null)
                runCatching {
                    val o = JSONObject(raw)
                    SiteProbeReport(
                        host = o.optString("host", host),
                        verdict = o.optString("verdict", "invalid_host"),
                        dohIp = o.optString("doh_ip", ""),
                        directOk = o.optBoolean("direct_ok", false),
                        bypassedOk = o.optBoolean("bypassed_ok", false),
                        directMs = o.optInt("direct_ms", 0),
                        bypassedMs = o.optInt("bypassed_ms", 0),
                        directTcpMs = o.optInt("direct_tcp_ms", 0),
                        directTlsMs = o.optInt("direct_tls_ms", 0),
                        bypassedTcpMs = o.optInt("bypassed_tcp_ms", 0),
                        bypassedTlsMs = o.optInt("bypassed_tls_ms", 0),
                        suggestedStrategy = o.optString("suggested_strategy", ""),
                    )
                }.getOrNull()
            }
            probing = false
            probeReport = report
        }
    }

    private fun runUpdateCheck() {
        if (checkingUpdate) return
        checkingUpdate = true
        lifecycleScope.launch {
            val res = withContext(Dispatchers.IO) {
                DeviceHelpers.checkGitHubUpdate(BuildConfig.VERSION_NAME)
            }
            updateResult = res
            checkingUpdate = false
        }
    }

    private fun startSpeedTest() {
        if (speedTestReport.isRunning) return
        localSpeedPollJob?.cancel()
        localSpeedPollJob = null

        if (runtime.running) {
            speedTestReport = SpeedTestReport(phase = "discovering", progress = 0.03f, viaGhostDpi = true)
            val start = Intent(this, GhostDpiVpnService::class.java).apply {
                action = GhostDpiVpnService.ACTION_SPEEDTEST_START
            }
            ContextCompat.startForegroundService(this, start)
            return
        }

        speedTestReport = SpeedTestReport(phase = "discovering", progress = 0.03f, viaGhostDpi = false)
        localSpeedPollJob = lifecycleScope.launch {
            val loaded = withContext(Dispatchers.IO) { NativeBridge.ensureLoaded() }
            if (!loaded) {
                speedTestReport = SpeedTestReport(phase = "error", error = "Native library unavailable.")
                return@launch
            }
            withContext(Dispatchers.IO) {
                NativeBridge.startSpeedTest(0, "", null)
            }
            while (isActive) {
                val snap = withContext(Dispatchers.IO) {
                    SpeedTestReport.fromJson(NativeBridge.getSpeedTestJson())
                }
                speedTestReport = snap
                if (!snap.isRunning) break
                delay(140)
            }
        }
    }

    private fun cancelSpeedTest() {
        localSpeedPollJob?.cancel()
        localSpeedPollJob = null
        if (runtime.running) {
            val cancel = Intent(this, GhostDpiVpnService::class.java).apply {
                action = GhostDpiVpnService.ACTION_SPEEDTEST_CANCEL
            }
            startService(cancel)
        } else {
            lifecycleScope.launch(Dispatchers.IO) {
                if (NativeBridge.ensureLoaded()) {
                    NativeBridge.cancelSpeedTest()
                }
            }
        }
        speedTestReport = speedTestReport.copy(phase = "cancelled")
    }

    @Composable
    private fun GhostDpiAppShell() {
        val isTr = config.lang != "en"
        LaunchedEffect(activeTab) {
            refreshSystemChecks()
            refreshRuntimeFromStore()
        }

        val statusTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
        val navBottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
        // Generous safe scroll insets so content glides cleanly under the floating frosted chrome
        val screenPadding = PaddingValues(
            start = 18.dp,
            end = 18.dp,
            top = statusTop + 72.dp,
            bottom = navBottom + 96.dp,
        )

        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(GhostColors.CanvasBg),
        ) {
            // 1. Full-bleed atmospheric obsidian + dithered emerald glow + halftone world map
            WorldMapBackdrop(
                protectionOn = runtime.running || speedTestReport.isRunning,
                isHome = activeTab == 0 || activeTab == 2,
            )

            // 2. Scrollable content layer (glides smoothly under floating top & bottom glass veils)
            when (activeTab) {
                0 -> HomeScreen(
                    config = config,
                    runtime = runtime,
                    privateDns = privateDns,
                    autoTuning = autoTuning,
                    autoTuneReport = autoTuneReport,
                    probing = probing,
                    probeReport = probeReport,
                    contentPadding = screenPadding,
                    onToggleVpn = ::toggleVpn,
                    onAutoTune = ::runAutoTune,
                    onProbeSite = ::runSiteProbe,
                    onApplySuggestedStrategy = { stratId ->
                        updateConfig { it.copy(strategy = DpiStrategy.fromId(stratId)) }
                    },
                    onOpenWirelessSettings = { DeviceHelpers.openWirelessSettings(this@MainActivity) },
                    onOpenDnsTab = { activeTab = 1 },
                    onOpenBackgroundGuide = { activeTab = 4 },
                    onAcceptConsent = {
                        updateConfig(reloadIfRunning = false) { it.copy(consentAccepted = true) }
                    },
                )
                1 -> DnsCenterScreen(
                    config = config,
                    providers = GhostCatalog.DEFAULT_DNS_PROVIDERS,
                    benchMap = benchMap,
                    racing = racing,
                    contentPadding = screenPadding,
                    onToggleDns = { enabled ->
                        updateConfig { it.copy(dnsEnabled = enabled) }
                    },
                    onSelectProvider = { id ->
                        updateConfig { it.copy(dnsEnabled = true, dnsProfile = id, dnsUrl = "") }
                    },
                    onSaveCustomDoh = { url, bootstrap ->
                        updateConfig {
                            it.copy(
                                dnsEnabled = true,
                                dnsUrl = url,
                                dnsBootstrap = bootstrap,
                            )
                        }
                    },
                    onStartRace = ::runDnsRace,
                )
                2 -> SpeedTestScreen(
                    config = config,
                    runtime = runtime,
                    report = speedTestReport,
                    contentPadding = screenPadding,
                    onStartTest = ::startSpeedTest,
                    onCancelTest = ::cancelSpeedTest,
                )
                3 -> AppsSitesScreen(
                    config = config,
                    installedApps = installedApps,
                    contentPadding = screenPadding,
                    onToggleExcludedPackage = { pkg, excluded ->
                        updateConfig { cur ->
                            val next = cur.excludedPackages.toMutableList()
                            if (excluded && !next.contains(pkg)) next.add(pkg)
                            if (!excluded) next.remove(pkg)
                            cur.copy(excludedPackages = next)
                        }
                    },
                    onExcludeTurkishBanks = {
                        val matches = installedApps
                            .filter { it.isTurkishBankOrGov }
                            .map { it.packageName }
                        updateConfig { cur ->
                            val merged = (cur.excludedPackages + matches).distinct()
                            cur.copy(excludedPackages = merged)
                        }
                        val msg = if (isTr) {
                            if (matches.isEmpty()) "Yüklü banka/e-Devlet uygulaması bulunamadı."
                            else "${matches.size} banka/kamu uygulaması hariç tutuldu."
                        } else {
                            if (matches.isEmpty()) "No installed banking/gov apps found."
                            else "Excluded ${matches.size} banking/gov apps."
                        }
                        Toast.makeText(this@MainActivity, msg, Toast.LENGTH_SHORT).show()
                    },
                    onSetListMode = { mode ->
                        updateConfig { it.copy(listMode = mode) }
                    },
                    onAddDomain = { raw ->
                        val clean = raw.trim().lowercase()
                            .removePrefix("https://")
                            .removePrefix("http://")
                            .substringBefore("/")
                            .trim('.')
                        if (clean.isNotBlank()) {
                            updateConfig { cur ->
                                if (cur.listMode == "include") {
                                    cur.copy(includeDomains = (cur.includeDomains + clean).distinct())
                                } else {
                                    cur.copy(excludeDomains = (cur.excludeDomains + clean).distinct())
                                }
                            }
                        }
                    },
                    onRemoveDomain = { domain ->
                        updateConfig { cur ->
                            if (cur.listMode == "include") {
                                cur.copy(includeDomains = cur.includeDomains - domain)
                            } else {
                                cur.copy(excludeDomains = cur.excludeDomains - domain)
                            }
                        }
                    },
                    onAddTurkishBankDomains = {
                        updateConfig { cur ->
                            cur.copy(
                                excludeDomains = (cur.excludeDomains + GhostCatalog.TURKISH_BANK_DOMAINS).distinct(),
                            )
                        }
                    },
                )
                4 -> SettingsScreen(
                    config = config,
                    ignoringBattery = ignoringBattery,
                    logs = logs,
                    checkingUpdate = checkingUpdate,
                    updateResult = updateResult,
                    contentPadding = screenPadding,
                    onSelectStrategy = { strat -> updateConfig { it.copy(strategy = strat) } },
                    onToggleQuic = { enabled -> updateConfig { it.copy(blockQuic = enabled) } },
                    onToggleHttpHostcase = { enabled -> updateConfig { it.copy(httpHostcase = enabled) } },
                    onToggleBoot = { enabled ->
                        updateConfig(reloadIfRunning = false) { it.copy(autoStartOnBoot = enabled) }
                    },
                    onSetLang = { lang ->
                        updateConfig(reloadIfRunning = false) { it.copy(lang = lang) }
                    },
                    onOpenBatterySettings = { DeviceHelpers.openBatterySettings(this@MainActivity) },
                    onOpenVpnSettings = { DeviceHelpers.openVpnSettings(this@MainActivity) },
                    onOpenOemSettings = { DeviceHelpers.openOemBackgroundSettings(this@MainActivity) },
                    onCopyLogs = {
                        val cm = getSystemService(ClipboardManager::class.java)
                        val text = logs.joinToString("\n").ifBlank { "No logs." }
                        cm?.setPrimaryClip(ClipData.newPlainText("GhostDPI Logs", text))
                        Toast.makeText(
                            this@MainActivity,
                            if (isTr) "Günlük panoya kopyalandı." else "Logs copied.",
                            Toast.LENGTH_SHORT,
                        ).show()
                    },
                    onCheckUpdates = ::runUpdateCheck,
                    onOpenReleaseUrl = { url ->
                        if (DeviceHelpers.isTrustedReleaseUrl(url)) {
                            runCatching {
                                startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                            }
                        }
                    },
                )
            }

            // 3. Floating Artapa translucent top header with progressive frosted fade skirt
            GhostTopBar(
                isTr = isTr,
                onOpenBrandSite = {
                    runCatching {
                        startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://ghostdpi.artapa.com")))
                    }
                },
                onToggleLang = {
                    val next = if (isTr) "en" else "tr"
                    updateConfig(reloadIfRunning = false) { it.copy(lang = next) }
                },
                modifier = Modifier.align(Alignment.TopCenter),
            )

            // 4. Floating liquid-glass bottom dock over soft scroll fade veil
            GhostBottomBar(
                activeTab = activeTab,
                isTr = isTr,
                onSelect = { activeTab = it },
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
    }
}

@Composable
private fun GhostTopBar(
    isTr: Boolean,
    onOpenBrandSite: () -> Unit,
    onToggleLang: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val brandInteraction = remember { MutableInteractionSource() }
    val brandPressed by brandInteraction.collectIsPressedAsState()
    val brandScale by animateFloatAsState(
        targetValue = if (brandPressed) 0.965f else 1f,
        animationSpec = tween(100, easing = FastOutSlowInEasing),
        label = "brandPressScale",
    )
    val langInteraction = remember { MutableInteractionSource() }
    val langPressed by langInteraction.collectIsPressedAsState()
    val langScale by animateFloatAsState(
        targetValue = if (langPressed) 0.95f else 1f,
        animationSpec = tween(100, easing = FastOutSlowInEasing),
        label = "langPillScale",
    )

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(
                Brush.verticalGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xF2060606),
                        0.66f to Color(0xCC060807),
                        0.86f to Color(0x66060807),
                        1.0f to Color.Transparent,
                    ),
                ),
            ),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .statusBarsPadding()
                .padding(start = 14.dp, end = 18.dp, top = 10.dp, bottom = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                modifier = Modifier
                    .graphicsLayer {
                        scaleX = brandScale
                        scaleY = brandScale
                    }
                    .clip(RoundedCornerShape(14.dp))
                    .clickable(
                        interactionSource = brandInteraction,
                        indication = null,
                        onClick = onOpenBrandSite,
                    )
                    .padding(horizontal = 4.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GhostLogoMark(size = 36.dp)
                Spacer(Modifier.width(10.dp))
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = "GhostDPI",
                            style = MaterialTheme.typography.titleMedium.copy(
                                fontSize = 17.sp,
                                lineHeight = 19.sp,
                            ),
                            color = GhostColors.TextPrimary,
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = "v${BuildConfig.VERSION_NAME}",
                            style = MaterialTheme.typography.labelMedium.copy(
                                fontSize = 11.sp,
                                lineHeight = 13.sp,
                            ),
                            color = GhostColors.TextMuted,
                        )
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = "by",
                            style = MaterialTheme.typography.labelMedium.copy(
                                fontSize = 10.5.sp,
                                lineHeight = 12.sp,
                            ),
                            color = GhostColors.TextMuted,
                        )
                        Spacer(Modifier.width(5.dp))
                        Icon(
                            painter = painterResource(id = R.drawable.ic_artapa_logo),
                            contentDescription = "Artapa",
                            tint = Color(0xFFB4C0BB),
                            modifier = Modifier
                                .height(10.dp)
                                .width(84.dp),
                        )
                    }
                }
            }

            // Liquid-glass TR/EN language switcher pill (matching Desktop top-right header pill)
            Row(
                modifier = Modifier
                    .graphicsLayer {
                        scaleX = langScale
                        scaleY = langScale
                    }
                    .clip(CircleShape)
                    .background(GhostColors.GlassFloat, CircleShape)
                    .border(
                        width = 1.dp,
                        brush = Brush.verticalGradient(
                            listOf(Color(0x2EFFFFFF), Color(0x16FFFFFF)),
                        ),
                        shape = CircleShape,
                    )
                    .clickable(
                        interactionSource = langInteraction,
                        indication = null,
                        onClick = onToggleLang,
                    )
                    .padding(horizontal = 12.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Language,
                    contentDescription = if (isTr) "Dili değiştir" else "Switch language",
                    tint = GhostColors.TextSubtitle,
                    modifier = Modifier.size(15.dp),
                )
                Text(
                    text = if (isTr) "TR" else "EN",
                    style = MaterialTheme.typography.labelMedium.copy(
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 12.sp,
                    ),
                    color = GhostColors.TextPrimary,
                )
            }
        }
    }
}

private data class NavTab(val labelTr: String, val labelEn: String, val icon: ImageVector)

@Composable
private fun GhostBottomBar(
    activeTab: Int,
    isTr: Boolean,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val clock = LocalMotionClock.current
    val tabs = listOf(
        NavTab("Koruma", "Home", Icons.Rounded.Shield),
        NavTab("DNS", "DNS", Icons.Rounded.Dns),
        NavTab("Hız", "Speed", Icons.Rounded.Speed),
        NavTab("Listeler", "Lists", Icons.Rounded.Apps),
        NavTab("Ayarlar", "Settings", Icons.Rounded.Tune),
    )

    Box(
        modifier = modifier
            .fillMaxWidth()
            .background(
                Brush.verticalGradient(
                    colorStops = arrayOf(
                        0.0f to Color.Transparent,
                        0.24f to Color(0xB8060606),
                        0.52f to Color(0xF4060606),
                        1.0f to Color(0xFF060606),
                    ),
                ),
            )
            .navigationBarsPadding()
            .padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 10.dp),
    ) {
        val dockShape = RoundedCornerShape(22.dp)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(dockShape)
                .background(Color(0xEE0B0F0D), dockShape)
                .background(GhostColors.GlassCardSheen, dockShape)
                .border(
                    width = 1.dp,
                    brush = Brush.verticalGradient(
                        listOf(Color(0x2EFFFFFF), Color(0x14FFFFFF), Color(0x20FFFFFF)),
                    ),
                    shape = dockShape,
                )
                .padding(horizontal = 5.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            tabs.forEachIndexed { idx, tab ->
                val selected = idx == activeTab
                val itemShape = RoundedCornerShape(16.dp)
                val interactionSource = remember { MutableInteractionSource() }
                val pressed by interactionSource.collectIsPressedAsState()

                val iconScale by animateFloatAsState(
                    targetValue = when {
                        pressed -> 0.92f
                        selected -> 1.08f
                        else -> 1f
                    },
                    animationSpec = tween(140, easing = FastOutSlowInEasing),
                    label = "navIconScale",
                )
                val pillBg by animateColorAsState(
                    targetValue = if (selected) Color(0xCC11241C) else Color.Transparent,
                    animationSpec = tween(160, easing = FastOutSlowInEasing),
                    label = "navPillBg",
                )
                val iconTint by animateColorAsState(
                    targetValue = if (selected) GhostColors.Emerald1 else GhostColors.TextMuted,
                    animationSpec = tween(160, easing = FastOutSlowInEasing),
                    label = "navIconTint",
                )
                val labelColor by animateColorAsState(
                    targetValue = if (selected) Color.White else GhostColors.TextMuted,
                    animationSpec = tween(160, easing = FastOutSlowInEasing),
                    label = "navLabelColor",
                )

                val activeBorder = if (selected) {
                    Modifier.orbitingEmeraldBorder(
                        clock = clock,
                        cornerRadius = 16.dp,
                        strokeWidth = 1.dp,
                        bright = false,
                        enabled = true,
                    )
                } else {
                    Modifier
                }

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clip(itemShape)
                        .background(pillBg, itemShape)
                        .then(activeBorder)
                        .clickable(
                            interactionSource = interactionSource,
                            indication = null,
                            onClick = { onSelect(idx) },
                        )
                        .padding(vertical = 8.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(
                        imageVector = tab.icon,
                        contentDescription = if (isTr) tab.labelTr else tab.labelEn,
                        tint = iconTint,
                        modifier = Modifier
                            .size(20.dp)
                            .graphicsLayer {
                                scaleX = iconScale
                                scaleY = iconScale
                            },
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = if (isTr) tab.labelTr else tab.labelEn,
                        style = MaterialTheme.typography.labelMedium.copy(
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                            fontSize = 10.5.sp,
                        ),
                        color = labelColor,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
        }
    }
}
