package com.artapa.ghostdpi.vpn

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.VpnService
import androidx.core.content.ContextCompat
import com.artapa.ghostdpi.model.SettingsStore

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        if (action != Intent.ACTION_BOOT_COMPLETED && action != Intent.ACTION_MY_PACKAGE_REPLACED) {
            return
        }
        val config = SettingsStore.loadConfig(context)
        if (!config.autoStartOnBoot || !config.consentAccepted) {
            return
        }
        // Only auto-start when Android VPN consent has already been granted by the user.
        if (VpnService.prepare(context) == null) {
            val startIntent = Intent(context, GhostDpiVpnService::class.java).apply {
                this.action = GhostDpiVpnService.ACTION_START
            }
            ContextCompat.startForegroundService(context, startIntent)
        }
    }
}
