package com.artapa.ghostdpi.util

import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

data class PrivateDnsStatus(
    val mode: String,
    val specifier: String,
    val conflictsWithGhostDpi: Boolean,
)

data class InstalledAppItem(
    val packageName: String,
    val label: String,
    val isTurkishBankOrGov: Boolean,
)

data class UpdateCheckResult(
    val latestTag: String,
    val releaseUrl: String,
    val hasUpdate: Boolean,
    val error: String = "",
)

object DeviceHelpers {

    fun checkPrivateDns(context: Context): PrivateDnsStatus {
        val mode = runCatching {
            Settings.Global.getString(context.contentResolver, "private_dns_mode")
        }.getOrNull().orEmpty()
        val spec = runCatching {
            Settings.Global.getString(context.contentResolver, "private_dns_specifier")
        }.getOrNull().orEmpty()
        return PrivateDnsStatus(
            mode = mode,
            specifier = spec,
            conflictsWithGhostDpi = isPrivateDnsConflicting(mode, spec),
        )
    }

    fun isPrivateDnsConflicting(mode: String?, specifier: String?): Boolean {
        return mode.equals("hostname", ignoreCase = true) && !specifier.isNullOrBlank()
    }

    fun isIgnoringBatteryOptimizations(context: Context): Boolean {
        val pm = context.getSystemService(PowerManager::class.java) ?: return false
        return pm.isIgnoringBatteryOptimizations(context.packageName)
    }

    fun openBatterySettings(context: Context) {
        val direct = Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
        val appDetails = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
            data = Uri.fromParts("package", context.packageName, null)
        }
        try {
            context.startActivity(direct.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: ActivityNotFoundException) {
            runCatching { context.startActivity(appDetails.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
        }
    }

    fun openVpnSettings(context: Context) {
        val intent = Intent(Settings.ACTION_VPN_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { context.startActivity(intent) }
    }

    fun openWirelessSettings(context: Context) {
        val intent = Intent(Settings.ACTION_WIRELESS_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            context.startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            runCatching {
                context.startActivity(
                    Intent(Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
            }
        }
    }

    fun manufacturerHint(isTr: Boolean): String {
        val m = Build.MANUFACTURER.lowercase()
        return when {
            m.contains("xiaomi") || m.contains("redmi") || m.contains("poco") -> if (isTr) {
                "Xiaomi/Redmi/POCO: Güvenlik > Uygulamalar > İzinler > Otomatik Başlatma bölümünden GhostDPI'ı aç ve Pil Tasarrufu'nu 'Kısıtlama yok' yap."
            } else {
                "Xiaomi/Redmi/POCO: Enable Autostart for GhostDPI and set Battery Saver to 'No restrictions'."
            }
            m.contains("samsung") -> if (isTr) {
                "Samsung One UI: Pil > Arka plan kullanım sınırları > 'Asla uykuya alınmayan uygulamalar' listesine GhostDPI'ı ekle."
            } else {
                "Samsung One UI: Add GhostDPI to Battery > Background usage limits > 'Never sleeping apps'."
            }
            m.contains("oppo") || m.contains("realme") || m.contains("oneplus") -> if (isTr) {
                "OPPO/Realme/OnePlus: Uygulama Bilgileri > Pil Kullanımı bölümünden 'Arka plan etkinliğine izin ver' ve 'Otomatik başlatma'yı aç."
            } else {
                "OPPO/Realme/OnePlus: Enable 'Allow background activity' and 'Allow auto-launch' in App Info > Battery."
            }
            m.contains("huawei") || m.contains("honor") -> if (isTr) {
                "Huawei/Honor: Pil > Uygulama Başlatma > GhostDPI için 'El ile yönet' seç ve üç seçeneği de aç."
            } else {
                "Huawei/Honor: Battery > App launch > switch GhostDPI to 'Manage manually' and enable all three toggles."
            }
            else -> if (isTr) {
                "Uygulama Bilgileri > Pil ayarından 'Kısıtlanmamış' seçildiğinde GhostDPI arka planda kesintisiz çalışır."
            } else {
                "Setting App Info > Battery to 'Unrestricted' keeps GhostDPI running smoothly in the background."
            }
        }
    }

    fun openOemBackgroundSettings(context: Context) {
        val m = Build.MANUFACTURER.lowercase()
        val candidates = mutableListOf<Intent>()
        if (m.contains("xiaomi") || m.contains("redmi") || m.contains("poco")) {
            candidates += Intent().setComponent(
                ComponentName(
                    "com.miui.securitycenter",
                    "com.miui.permcenter.autostart.AutoStartManagementActivity",
                ),
            )
        } else if (m.contains("samsung")) {
            candidates += Intent().setComponent(
                ComponentName(
                    "com.samsung.android.lool",
                    "com.samsung.android.sm.battery.ui.BatteryActivity",
                ),
            )
        } else if (m.contains("huawei") || m.contains("honor")) {
            candidates += Intent().setComponent(
                ComponentName(
                    "com.huawei.systemmanager",
                    "com.huawei.systemmanager.startupmgr.ui.StartupNormalAppListActivity",
                ),
            )
        }
        for (intent in candidates) {
            try {
                context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                return
            } catch (_: Exception) {
                // Fall through to standard App Info details
            }
        }
        val appDetails = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
            data = Uri.fromParts("package", context.packageName, null)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        runCatching { context.startActivity(appDetails) }
    }

    fun loadLaunchableApps(context: Context, bankPackages: Set<String>): List<InstalledAppItem> {
        val pm = context.packageManager
        val mainIntent = Intent(Intent.ACTION_MAIN, null).addCategory(Intent.CATEGORY_LAUNCHER)
        val resolveList = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.queryIntentActivities(mainIntent, PackageManager.ResolveInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            pm.queryIntentActivities(mainIntent, 0)
        }
        val seen = HashSet<String>()
        val out = ArrayList<InstalledAppItem>(resolveList.size)
        for (ri in resolveList) {
            val pkg = ri.activityInfo?.packageName ?: continue
            if (pkg == context.packageName || !seen.add(pkg)) continue
            val label = ri.loadLabel(pm)?.toString()?.trim().takeUnless { it.isNullOrBlank() } ?: pkg
            out.add(
                InstalledAppItem(
                    packageName = pkg,
                    label = label,
                    isTurkishBankOrGov = bankPackages.contains(pkg),
                ),
            )
        }
        return out.sortedWith(
            compareByDescending<InstalledAppItem> { it.isTurkishBankOrGov }
                .thenBy { it.label.lowercase() },
        )
    }

    fun formatBytes(bytes: Long): String {
        if (bytes < 1024L) return "$bytes B"
        val kb = bytes / 1024.0
        if (kb < 1024.0) return String.format("%.1f KB", kb)
        val mb = kb / 1024.0
        if (mb < 1024.0) return String.format("%.1f MB", mb)
        return String.format("%.2f GB", mb / 1024.0)
    }

    fun formatUptime(secs: Long): String {
        val h = secs / 3600
        val m = (secs % 3600) / 60
        val s = secs % 60
        return if (h > 0) String.format("%02d:%02d:%02d", h, m, s)
        else String.format("%02d:%02d", m, s)
    }

    fun checkGitHubUpdate(currentVersion: String): UpdateCheckResult {
        return try {
            val url = URL("https://api.github.com/repos/artapa-labs/GhostDPI/releases/latest")
            val conn = (url.openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 5000
                readTimeout = 5000
                setRequestProperty("Accept", "application/vnd.github+json")
                setRequestProperty("User-Agent", "GhostDPI-Android/$currentVersion")
            }
            val code = conn.responseCode
            if (code != 200) {
                return UpdateCheckResult("", "https://github.com/artapa-labs/GhostDPI/releases", false, "HTTP $code")
            }
            val body = conn.inputStream.bufferedReader().use { it.readText() }
            val obj = JSONObject(body)
            val tag = obj.optString("tag_name", "")
            val htmlUrl = obj.optString("html_url", "https://github.com/artapa-labs/GhostDPI/releases")
            val hasAndroidAsset = obj.optJSONArray("assets")?.let { arr ->
                (0 until arr.length()).any { idx ->
                    arr.optJSONObject(idx)?.optString("name", "")?.endsWith(".apk", ignoreCase = true) == true
                }
            } ?: false
            val cleanTag = tag.removePrefix("v").removePrefix("android-v")
            UpdateCheckResult(
                latestTag = tag,
                releaseUrl = htmlUrl,
                hasUpdate = hasAndroidAsset && cleanTag.isNotBlank() && cleanTag != currentVersion,
            )
        } catch (e: Exception) {
            UpdateCheckResult(
                latestTag = "",
                releaseUrl = "https://github.com/artapa-labs/GhostDPI/releases",
                hasUpdate = false,
                error = e.message ?: "Network error",
            )
        }
    }
}
