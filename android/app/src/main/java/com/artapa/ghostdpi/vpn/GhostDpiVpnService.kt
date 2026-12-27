package com.artapa.ghostdpi.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.service.quicksettings.TileService
import androidx.core.app.NotificationCompat
import com.artapa.ghostdpi.R
import com.artapa.ghostdpi.model.GhostCatalog
import com.artapa.ghostdpi.model.GhostConfig
import com.artapa.ghostdpi.model.RuntimeState
import com.artapa.ghostdpi.model.SettingsStore
import com.artapa.ghostdpi.model.SpeedTestReport
import com.artapa.ghostdpi.ui.MainActivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.io.File
import java.security.SecureRandom

/**
 * Runs inside the isolated `android:process=":vpn"` process so swiping the UI closed
 * reclaims 100% of Compose UI RAM while DPI bypass and encrypted DoH keep running.
 */
class GhostDpiVpnService : VpnService() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var tunInterface: ParcelFileDescriptor? = null
    private var statsJob: Job? = null
    private var speedTestJob: Job? = null
    @Volatile
    private var activePort: Int = 0
    @Volatile
    private var activeSessionToken: String = ""

    override fun onCreate() {
        super.onCreate()
        ensureNotificationChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                stopVpn(clearError = true)
                return START_NOT_STICKY
            }
            ACTION_RELOAD -> {
                val cfg = SettingsStore.loadConfig(this)
                if (activePort > 0 || tunInterface != null) {
                    startVpn(cfg)
                }
                return START_STICKY
            }
            ACTION_SPEEDTEST_START -> {
                startSpeedTestInVpn()
                return START_STICKY
            }
            ACTION_SPEEDTEST_CANCEL -> {
                cancelSpeedTestInVpn()
                return START_STICKY
            }
            else -> {
                val cfg = SettingsStore.loadConfig(this)
                startVpn(cfg)
                return START_STICKY
            }
        }
    }

    override fun onRevoke() {
        stopVpn(clearError = false, errorMsg = "VPN permission revoked by system.")
        super.onRevoke()
    }

    override fun onDestroy() {
        stopVpn(clearError = true)
        scope.cancel()
        super.onDestroy()
    }

    private fun startVpn(config: GhostConfig) {
        promoteToForeground(config)

        stopInternalOnly()

        if (!NativeBridge.ensureLoaded() || !TunnelBridge.ensureLoaded()) {
            failAndStop("Native DPI or tunnel library could not be loaded.")
            return
        }

        val protector = object : SocketProtector {
            override fun protect(fd: Int): Boolean = this@GhostDpiVpnService.protect(fd)
        }

        // Per-session random token prevents any other local app from connecting to 127.0.0.1:<port>.
        val tokenBytes = ByteArray(16)
        SecureRandom().nextBytes(tokenBytes)
        val sessionToken = tokenBytes.joinToString("") { "%02x".format(it) }

        val port = NativeBridge.startEngine(config.toRustEngineJson(sessionToken), protector)
        if (port <= 0) {
            failAndStop("Could not start local GhostDPI core.")
            return
        }
        activePort = port
        activeSessionToken = sessionToken

        val builder = Builder()
            .setSession("GhostDPI")
            .setMtu(8500)
            .addAddress("10.111.222.1", 30)
            .addRoute("0.0.0.0", 0)
            .addAddress("fd00:1111:2222::1", 126)
            .addRoute("::", 0)
            .addDnsServer("10.111.222.2")

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            builder.setMetered(false)
        }

        // Always exclude GhostDPI itself so outbound sockets never loop back into the TUN.
        runCatching { builder.addDisallowedApplication(packageName) }
        for (pkg in config.excludedPackages) {
            if (pkg.isNotBlank() && pkg != packageName) {
                runCatching { builder.addDisallowedApplication(pkg) }
            }
        }

        val pfd = try {
            builder.establish()
        } catch (e: Exception) {
            failAndStop(e.message ?: "VPN interface establish failed.")
            return
        }

        if (pfd == null) {
            failAndStop("VPN permission is required before starting.")
            return
        }
        tunInterface = pfd

        val yamlFile = File(cacheDir, "hev_tunnel.yml")
        val yaml = buildString {
            appendLine("tunnel:")
            appendLine("  mtu: 8500")
            appendLine("  ipv4: 10.111.222.1")
            appendLine("  ipv6: 'fd00:1111:2222::1'")
            appendLine("socks5:")
            appendLine("  port: $port")
            appendLine("  address: 127.0.0.1")
            appendLine("  udp: 'udp'")
            appendLine("  pipeline: true")
            appendLine("  username: 'ghostdpi'")
            appendLine("  password: '$sessionToken'")
            appendLine("misc:")
            appendLine("  tcp-buffer-size: 262144")
            appendLine("  udp-recv-buffer-size: 524288")
            appendLine("  udp-copy-buffer-nums: 32")
            appendLine("  log-level: warn")
        }
        yamlFile.writeText(yaml, Charsets.UTF_8)
        runCatching {
            yamlFile.setReadable(false, false)
            yamlFile.setReadable(true, true)
            yamlFile.setWritable(false, false)
            yamlFile.setWritable(true, true)
        }

        val tunnelStarted = TunnelBridge.TProxyStartService(yamlFile.absolutePath, pfd.fd)
        if (!tunnelStarted) {
            failAndStop("Could not start TUN packet tunnel.")
            return
        }

        publishRuntime(lastError = "")
        requestTileRefresh()
        startStatsTicker()
    }

    private fun startStatsTicker() {
        statsJob?.cancel()
        statsJob = scope.launch {
            while (isActive && activePort > 0) {
                publishRuntime(lastError = "")
                delay(1500)
            }
        }
    }

    private fun publishRuntime(lastError: String) {
        val rawStats = runCatching { NativeBridge.getStatsJson() }.getOrDefault("{}")
        val statsObj = runCatching { JSONObject(rawStats) }.getOrDefault(JSONObject())
        val tunStats = runCatching { TunnelBridge.TProxyGetStats() }.getOrElse { longArrayOf(0, 0, 0, 0) }
        val txBytes = if (tunStats.size >= 2) tunStats[1] else 0L
        val rxBytes = if (tunStats.size >= 4) tunStats[3] else 0L

        val state = RuntimeState(
            running = activePort > 0 && tunInterface != null,
            listenPort = activePort,
            activeConns = statsObj.optLong("active_conns", 0),
            totalConns = statsObj.optLong("total_conns", 0),
            dpiBypasses = statsObj.optLong("dpi_bypasses", 0),
            dohQueries = statsObj.optLong("doh_queries", 0),
            dohCacheHits = statsObj.optLong("doh_cache_hits", 0),
            quicDropped = statsObj.optLong("quic_dropped", 0),
            txBytes = txBytes,
            rxBytes = rxBytes,
            uptimeSecs = statsObj.optLong("uptime_secs", 0),
            lastError = lastError,
        )
        SettingsStore.saveRuntime(this, state)
        runCatching { SettingsStore.saveLogs(this, NativeBridge.getLogsJson()) }

        val bc = Intent(ACTION_STATUS_CHANGED).setPackage(packageName)
        sendBroadcast(bc)
    }

    private fun startSpeedTestInVpn() {
        val port = activePort
        val token = activeSessionToken
        if (port <= 0 || tunInterface == null || !NativeBridge.ensureLoaded()) {
            return
        }
        val protector = object : SocketProtector {
            override fun protect(fd: Int): Boolean = this@GhostDpiVpnService.protect(fd)
        }
        NativeBridge.startSpeedTest(port, token, protector)
        speedTestJob?.cancel()
        speedTestJob = scope.launch {
            while (isActive) {
                val raw = runCatching { NativeBridge.getSpeedTestJson() }.getOrDefault("{}")
                SettingsStore.saveSpeedTestJson(this@GhostDpiVpnService, raw)
                sendBroadcast(Intent(ACTION_SPEEDTEST_CHANGED).setPackage(packageName))
                val parsed = SpeedTestReport.fromJson(raw)
                if (!parsed.isRunning) {
                    break
                }
                delay(140)
            }
        }
    }

    private fun cancelSpeedTestInVpn() {
        speedTestJob?.cancel()
        speedTestJob = null
        if (NativeBridge.ensureLoaded()) {
            runCatching { NativeBridge.cancelSpeedTest() }
            scope.launch {
                delay(120)
                val raw = runCatching { NativeBridge.getSpeedTestJson() }.getOrDefault("{}")
                SettingsStore.saveSpeedTestJson(this@GhostDpiVpnService, raw)
                sendBroadcast(Intent(ACTION_SPEEDTEST_CHANGED).setPackage(packageName))
            }
        }
    }

    private fun stopInternalOnly() {
        statsJob?.cancel()
        statsJob = null
        speedTestJob?.cancel()
        speedTestJob = null
        runCatching {
            if (NativeBridge.ensureLoaded()) {
                NativeBridge.cancelSpeedTest()
            }
        }
        runCatching {
            if (TunnelBridge.ensureLoaded() && TunnelBridge.TProxyIsRunning()) {
                TunnelBridge.TProxyStopService()
            }
        }
        runCatching { tunInterface?.close() }
        tunInterface = null
        activeSessionToken = ""
        if (activePort > 0) {
            runCatching { NativeBridge.stopEngine() }
            activePort = 0
        }
    }

    private fun failAndStop(reason: String) {
        stopInternalOnly()
        SettingsStore.saveRuntime(this, RuntimeState(running = false, lastError = reason))
        sendBroadcast(Intent(ACTION_STATUS_CHANGED).setPackage(packageName))
        requestTileRefresh()
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun stopVpn(clearError: Boolean, errorMsg: String = "") {
        stopInternalOnly()
        val prev = SettingsStore.loadRuntime(this)
        val err = if (clearError) "" else errorMsg.ifBlank { prev.lastError }
        SettingsStore.saveRuntime(this, RuntimeState(running = false, lastError = err))
        sendBroadcast(Intent(ACTION_STATUS_CHANGED).setPackage(packageName))
        requestTileRefresh()
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun requestTileRefresh() {
        runCatching {
            TileService.requestListeningState(
                this,
                ComponentName(this, GhostDpiTileService::class.java),
            )
        }
    }

    private fun promoteToForeground(config: GhostConfig) {
        val notification = buildNotification(config)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(
                NOTIF_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE,
            )
        } else {
            startForeground(NOTIF_ID, notification)
        }
    }

    private fun ensureNotificationChannel() {
        val mgr = getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(
            CHANNEL_ID,
            getString(R.string.notif_channel_name),
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = getString(R.string.notif_channel_desc)
            setShowBadge(false)
        }
        mgr.createNotificationChannel(channel)
    }

    private fun buildNotification(config: GhostConfig): Notification {
        val isTr = config.lang != "en"
        val openIntent = PendingIntent.getActivity(
            this,
            1,
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val stopIntent = PendingIntent.getService(
            this,
            2,
            Intent(this, GhostDpiVpnService::class.java).apply { action = ACTION_STOP },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val dnsLabel = if (!config.dnsEnabled) {
            if (isTr) "DNS Kapalı" else "DNS Off"
        } else if (config.dnsUrl.isNotBlank()) {
            if (isTr) "Özel DoH" else "Custom DoH"
        } else {
            GhostCatalog.findProvider(config.dnsProfile).name
        }

        val title = if (isTr) "GhostDPI etkin" else "GhostDPI is active"
        val text = "${config.strategy.title(isTr)} · $dnsLabel"
        val stopLabel = if (isTr) "Durdur" else "Stop"

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_qs_shield)
            .setContentTitle(title)
            .setContentText(text)
            .setOngoing(true)
            .setSilent(true)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .setContentIntent(openIntent)
            .addAction(0, stopLabel, stopIntent)
            .build()
    }

    companion object {
        const val ACTION_START = "com.artapa.ghostdpi.action.START"
        const val ACTION_STOP = "com.artapa.ghostdpi.action.STOP"
        const val ACTION_RELOAD = "com.artapa.ghostdpi.action.RELOAD"
        const val ACTION_STATUS_CHANGED = "com.artapa.ghostdpi.action.STATUS_CHANGED"
        const val ACTION_SPEEDTEST_START = "com.artapa.ghostdpi.action.SPEEDTEST_START"
        const val ACTION_SPEEDTEST_CANCEL = "com.artapa.ghostdpi.action.SPEEDTEST_CANCEL"
        const val ACTION_SPEEDTEST_CHANGED = "com.artapa.ghostdpi.action.SPEEDTEST_CHANGED"
        private const val CHANNEL_ID = "ghostdpi_vpn_channel"
        private const val NOTIF_ID = 1042
    }
}
