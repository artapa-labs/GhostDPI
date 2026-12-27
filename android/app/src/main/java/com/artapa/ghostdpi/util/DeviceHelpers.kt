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
import org.json.JSONArray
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
    val apkDownloadUrl: String = "",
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

    private const val RELEASES_FALLBACK_URL = "https://github.com/artapa-labs/GhostDPI/releases"

    fun isTrustedReleaseUrl(url: String): Boolean {
        val trimmed = url.trim()
        return trimmed.startsWith("https://github.com/artapa-labs/GhostDPI/") ||
            trimmed.startsWith("https://objects.githubusercontent.com/")
    }

    fun parseSemver(raw: String): Triple<Int, Int, Int>? {
        val cleaned = raw.trim()
            .removePrefix("android-v")
            .removePrefix("Android-v")
            .removePrefix("v")
            .removePrefix("V")
            .substringBefore('-')
            .substringBefore('+')
        val parts = cleaned.split('.')
        if (parts.isEmpty() || parts.size > 3) return null
        val major = parts.getOrNull(0)?.toIntOrNull() ?: return null
        val minor = parts.getOrNull(1)?.toIntOrNull() ?: 0
        val patch = parts.getOrNull(2)?.toIntOrNull() ?: 0
        if (major < 0 || minor < 0 || patch < 0) return null
        return Triple(major, minor, patch)
    }

    fun isNewerVersion(latestTag: String, currentVersion: String): Boolean {
        val latest = parseSemver(latestTag) ?: return false
        val current = parseSemver(currentVersion) ?: return false
        return compareSemver(latest, current) > 0
    }

    private fun compareSemver(a: Triple<Int, Int, Int>, b: Triple<Int, Int, Int>): Int {
        if (a.first != b.first) return a.first.compareTo(b.first)
        if (a.second != b.second) return a.second.compareTo(b.second)
        return a.third.compareTo(b.third)
    }

    fun parseLatestAndroidRelease(releasesJson: String, currentVersion: String): UpdateCheckResult {
        val arr = runCatching { JSONArray(releasesJson) }.getOrNull()
            ?: return UpdateCheckResult("", RELEASES_FALLBACK_URL, false, "Invalid release payload")

        var bestVer: Triple<Int, Int, Int>? = null
        var bestTag = ""
        var bestHtmlUrl = RELEASES_FALLBACK_URL
        var bestApkUrl = ""

        for (i in 0 until arr.length()) {
            val obj = arr.optJSONObject(i) ?: continue
            if (obj.optBoolean("draft", false) || obj.optBoolean("prerelease", false)) continue
            val tag = obj.optString("tag_name", "").trim()
            if (tag.isEmpty()) continue

            var apkUrl = ""
            val assets = obj.optJSONArray("assets")
            if (assets != null) {
                for (aIdx in 0 until assets.length()) {
                    val asset = assets.optJSONObject(aIdx) ?: continue
                    val name = asset.optString("name", "")
                    if (name.endsWith(".apk", ignoreCase = true)) {
                        val dl = asset.optString("browser_download_url", "")
                        if (isTrustedReleaseUrl(dl)) {
                            apkUrl = dl
                            break
                        }
                    }
                }
            }

            val isAndroidTag = tag.startsWith("android-v", ignoreCase = true)
            if (!isAndroidTag && apkUrl.isEmpty()) continue

            val ver = parseSemver(tag) ?: continue
            if (bestVer == null || compareSemver(ver, bestVer) > 0) {
                bestVer = ver
                bestTag = tag
                val html = obj.optString("html_url", RELEASES_FALLBACK_URL)
                bestHtmlUrl = if (isTrustedReleaseUrl(html)) html else RELEASES_FALLBACK_URL
                bestApkUrl = apkUrl
            }
        }

        if (bestVer == null) {
            return UpdateCheckResult("", RELEASES_FALLBACK_URL, false)
        }

        return UpdateCheckResult(
            latestTag = bestTag,
            releaseUrl = bestHtmlUrl,
            hasUpdate = isNewerVersion(bestTag, currentVersion),
            apkDownloadUrl = bestApkUrl,
        )
    }

    fun checkGitHubUpdate(currentVersion: String): UpdateCheckResult {
        return try {
            // Query recent releases list because /releases/latest points to the Windows release.
            val url = URL("https://api.github.com/repos/artapa-labs/GhostDPI/releases?per_page=20")
            val conn = (url.openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 6000
                readTimeout = 6000
                setRequestProperty("Accept", "application/vnd.github+json")
                setRequestProperty("User-Agent", "GhostDPI-Android/$currentVersion")
            }
            val code = conn.responseCode
            if (code != 200) {
                return UpdateCheckResult("", RELEASES_FALLBACK_URL, false, "HTTP $code")
            }
            val body = conn.inputStream.bufferedReader().use { it.readText() }
            parseLatestAndroidRelease(body, currentVersion)
        } catch (e: Exception) {
            UpdateCheckResult(
                latestTag = "",
                releaseUrl = RELEASES_FALLBACK_URL,
                hasUpdate = false,
                error = e.message ?: "Network error",
            )
        }
    }
}
