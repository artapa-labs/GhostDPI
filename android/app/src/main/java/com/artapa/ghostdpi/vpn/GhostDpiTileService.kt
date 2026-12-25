package com.artapa.ghostdpi.vpn

import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import androidx.core.content.ContextCompat
import com.artapa.ghostdpi.model.GhostCatalog
import com.artapa.ghostdpi.model.SettingsStore
import com.artapa.ghostdpi.ui.MainActivity

class GhostDpiTileService : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        refreshTile()
    }

    override fun onClick() {
        super.onClick()
        val runtime = SettingsStore.loadRuntime(this)
        if (runtime.running) {
            val stopIntent = Intent(this, GhostDpiVpnService::class.java).apply {
                action = GhostDpiVpnService.ACTION_STOP
            }
            startService(stopIntent)
            updateTileState(active = false)
            return
        }

        val prepare = VpnService.prepare(this)
        if (prepare != null) {
            val uiIntent = Intent(this, MainActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                val pending = android.app.PendingIntent.getActivity(
                    this,
                    10,
                    uiIntent,
                    android.app.PendingIntent.FLAG_UPDATE_CURRENT or android.app.PendingIntent.FLAG_IMMUTABLE,
                )
                startActivityAndCollapse(pending)
            } else {
                @Suppress("DEPRECATION")
                startActivityAndCollapse(uiIntent)
            }
            return
        }

        val startIntent = Intent(this, GhostDpiVpnService::class.java).apply {
            action = GhostDpiVpnService.ACTION_START
        }
        ContextCompat.startForegroundService(this, startIntent)
        updateTileState(active = true)
    }

    private fun refreshTile() {
        val runtime = SettingsStore.loadRuntime(this)
        updateTileState(runtime.running)
    }

    private fun updateTileState(active: Boolean) {
        val tile = qsTile ?: return
        val cfg = SettingsStore.loadConfig(this)
        val isTr = cfg.lang != "en"
        tile.label = "GhostDPI"
        tile.state = if (active) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = if (active) {
                if (cfg.dnsEnabled) GhostCatalog.findProvider(cfg.dnsProfile).name.substringBefore(" (")
                else if (isTr) "Etkin" else "Active"
            } else {
                if (isTr) "Kapalı" else "Off"
            }
        }
        tile.updateTile()
    }
}
