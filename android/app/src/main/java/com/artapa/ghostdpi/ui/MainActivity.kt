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
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Dns
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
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
import com.artapa.ghostdpi.ui.screens.AppsSitesScreen
import com.artapa.ghostdpi.ui.screens.DnsCenterScreen
import com.artapa.ghostdpi.ui.screens.HomeScreen
import com.artapa.ghostdpi.ui.screens.SettingsScreen
import com.artapa.ghostdpi.ui.theme.GhostColors
import com.artapa.ghostdpi.ui.theme.GhostDpiTheme
import com.artapa.ghostdpi.util.DeviceHelpers
import com.artapa.ghostdpi.util.InstalledAppItem
import com.artapa.ghostdpi.util.PrivateDnsStatus
import com.artapa.ghostdpi.util.UpdateCheckResult
import com.artapa.ghostdpi.vpn.GhostDpiVpnService
import com.artapa.ghostdpi.vpn.NativeBridge
import kotlinx.coroutines.Dispatchers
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
            refreshRuntimeFromStore()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val darkArgb = GhostColors.CanvasBg.toArgb()
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(darkArgb),
            navigationBarStyle = SystemBarStyle.dark(darkArgb),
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
                GhostDpiAppShell()
            }
        }
    }

    override fun onStart() {
        super.onStart()
        val filter = IntentFilter(GhostDpiVpnService.ACTION_STATUS_CHANGED)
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

    @Composable
    private fun GhostDpiAppShell() {
        val isTr = config.lang != "en"
        LaunchedEffect(activeTab) {
            refreshSystemChecks()
            refreshRuntimeFromStore()
        }

        Scaffold(
            containerColor = GhostColors.CanvasBg,
            topBar = {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(GhostColors.CanvasBg)
                        .statusBarsPadding()
                        .padding(horizontal = 18.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .size(30.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .background(GhostColors.WellActive)
                                .border(1.dp, GhostColors.AccentBorderBrush, RoundedCornerShape(8.dp)),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_qs_shield),
                                contentDescription = null,
                                tint = GhostColors.Emerald1,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                        Spacer(Modifier.width(10.dp))
                        Text(
                            text = "GhostDPI",
                            style = MaterialTheme.typography.titleMedium.copy(fontSize = 17.sp),
                            color = GhostColors.TextPrimary,
                        )
                    }
                    Text(
                        text = "v${BuildConfig.VERSION_NAME}",
                        style = MaterialTheme.typography.labelMedium,
                        color = GhostColors.TextMuted,
                    )
                }
            },
            bottomBar = {
                GhostBottomBar(
                    activeTab = activeTab,
                    isTr = isTr,
                    onSelect = { activeTab = it },
                )
            },
        ) { innerPadding ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding)
                    .background(GhostColors.CanvasBg),
            ) {
                when (activeTab) {
                    0 -> HomeScreen(
                        config = config,
                        runtime = runtime,
                        privateDns = privateDns,
                        autoTuning = autoTuning,
                        autoTuneReport = autoTuneReport,
                        probing = probing,
                        probeReport = probeReport,
                        onToggleVpn = ::toggleVpn,
                        onAutoTune = ::runAutoTune,
                        onProbeSite = ::runSiteProbe,
                        onApplySuggestedStrategy = { stratId ->
                            updateConfig { it.copy(strategy = DpiStrategy.fromId(stratId)) }
                        },
                        onOpenWirelessSettings = { DeviceHelpers.openWirelessSettings(this@MainActivity) },
                        onOpenDnsTab = { activeTab = 1 },
                        onOpenBackgroundGuide = { activeTab = 3 },
                        onAcceptConsent = {
                            updateConfig(reloadIfRunning = false) { it.copy(consentAccepted = true) }
                        },
                    )
                    1 -> DnsCenterScreen(
                        config = config,
                        providers = GhostCatalog.DEFAULT_DNS_PROVIDERS,
                        benchMap = benchMap,
                        racing = racing,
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
                    2 -> AppsSitesScreen(
                        config = config,
                        installedApps = installedApps,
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
                    3 -> SettingsScreen(
                        config = config,
                        ignoringBattery = ignoringBattery,
                        logs = logs,
                        checkingUpdate = checkingUpdate,
                        updateResult = updateResult,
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
                            if (url.startsWith("https://github.com/artapa-labs/GhostDPI/")) {
                                runCatching {
                                    startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                                }
                            }
                        },
                    )
                }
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
) {
    val tabs = listOf(
        NavTab("Koruma", "Home", Icons.Rounded.Shield),
        NavTab("DNS", "DNS", Icons.Rounded.Dns),
        NavTab("Listeler", "Lists", Icons.Rounded.Apps),
        NavTab("Ayarlar", "Settings", Icons.Rounded.Tune),
    )

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(GhostColors.Surface1)
            .navigationBarsPadding(),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(1.dp)
                .background(GhostColors.HairlineSoft),
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 10.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            tabs.forEachIndexed { idx, tab ->
                val selected = idx == activeTab
                val shape = RoundedCornerShape(12.dp)
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clip(shape)
                        .background(if (selected) GhostColors.WellActive else Color.Transparent, shape)
                        .clickable { onSelect(idx) }
                        .padding(vertical = 8.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(
                        imageVector = tab.icon,
                        contentDescription = if (isTr) tab.labelTr else tab.labelEn,
                        tint = if (selected) GhostColors.Emerald1 else GhostColors.TextMuted,
                        modifier = Modifier.size(20.dp),
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = if (isTr) tab.labelTr else tab.labelEn,
                        style = MaterialTheme.typography.labelMedium.copy(
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                            fontSize = 11.5.sp,
                        ),
                        color = if (selected) GhostColors.Positive else GhostColors.TextMuted,
                    )
                }
            }
        }
    }
}
