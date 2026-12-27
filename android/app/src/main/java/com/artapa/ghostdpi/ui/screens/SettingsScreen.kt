package com.artapa.ghostdpi.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.BatteryChargingFull
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material.icons.rounded.VpnKey
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.artapa.ghostdpi.BuildConfig
import com.artapa.ghostdpi.model.DpiStrategy
import com.artapa.ghostdpi.model.GhostConfig
import com.artapa.ghostdpi.ui.components.EmeraldPrimaryButton
import com.artapa.ghostdpi.ui.components.FilterPill
import com.artapa.ghostdpi.ui.components.ObsidianCard
import com.artapa.ghostdpi.ui.components.QuietActionButton
import com.artapa.ghostdpi.ui.components.StatusPill
import com.artapa.ghostdpi.ui.components.ToggleSettingRow
import com.artapa.ghostdpi.ui.theme.GhostColors
import com.artapa.ghostdpi.util.DeviceHelpers
import com.artapa.ghostdpi.util.UpdateCheckResult

@Composable
fun SettingsScreen(
    config: GhostConfig,
    ignoringBattery: Boolean,
    logs: List<String>,
    checkingUpdate: Boolean,
    updateResult: UpdateCheckResult?,
    contentPadding: PaddingValues,
    onSelectStrategy: (DpiStrategy) -> Unit,
    onToggleQuic: (Boolean) -> Unit,
    onToggleHttpHostcase: (Boolean) -> Unit,
    onToggleBoot: (Boolean) -> Unit,
    onSetLang: (String) -> Unit,
    onOpenBatterySettings: () -> Unit,
    onOpenVpnSettings: () -> Unit,
    onOpenOemSettings: () -> Unit,
    onCopyLogs: () -> Unit,
    onCheckUpdates: () -> Unit,
    onOpenReleaseUrl: (String) -> Unit,
) {
    val isTr = config.lang != "en"

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = contentPadding,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Column {
                Text(
                    text = if (isTr) "Ayarlar ve Gelişmiş" else "Settings and Advanced",
                    style = MaterialTheme.typography.headlineSmall,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = if (isTr) {
                        "Arka plan sürekliliği, DPI profili, dil ve güncellemeleri tek yerden yönet."
                    } else {
                        "Manage background survival, DPI strategy, language, and updates in one place."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = GhostColors.TextSubtitle,
                )
            }
        }

        // Background survival checklist (Xiaomi/Samsung/Android Doze)
        item {
            ObsidianCard(highlighted = !ignoringBattery) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (isTr) "Arka Plan Rehberi" else "Background Survival",
                        style = MaterialTheme.typography.titleMedium,
                    )
                    StatusPill(
                        text = if (ignoringBattery) {
                            if (isTr) "Pil Serbest" else "Unrestricted"
                        } else {
                            if (isTr) "Önerilen" else "Recommended"
                        },
                        tone = if (ignoringBattery) "positive" else "warning",
                    )
                }
                Spacer(Modifier.height(6.dp))
                Text(
                    text = DeviceHelpers.manufacturerHint(isTr),
                    style = MaterialTheme.typography.bodySmall,
                    color = GhostColors.TextSecondary,
                )
                Spacer(Modifier.height(12.dp))
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    QuietActionButton(
                        text = if (isTr) "1. Pil Kısıtlamasını Kaldır" else "1. Remove Battery Restriction",
                        icon = Icons.Rounded.BatteryChargingFull,
                        onClick = onOpenBatterySettings,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    QuietActionButton(
                        text = if (isTr) "2. Her Zaman Açık VPN'i Aç" else "2. Enable Always-On VPN",
                        icon = Icons.Rounded.VpnKey,
                        onClick = onOpenVpnSettings,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    QuietActionButton(
                        text = if (isTr) "3. Üretici Otomatik Başlatma Ayarı" else "3. OEM Autostart Settings",
                        onClick = onOpenOemSettings,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                Spacer(Modifier.height(12.dp))
                ToggleSettingRow(
                    title = if (isTr) "Telefon Açılınca Otomatik Başlat" else "Auto-Start on Boot",
                    subtitle = if (isTr) {
                        "Cihaz yeniden başladığında korumayı kendiliğinden devreye alır."
                    } else {
                        "Automatically restores protection after a reboot."
                    },
                    checked = config.autoStartOnBoot,
                    onCheckedChange = onToggleBoot,
                )
            }
        }

        // DPI Strategy section (flat liquid-glass cards, no nested cards)
        item {
            Text(
                text = if (isTr) "DPI Aşma Yöntemi" else "DPI Bypass Strategy",
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
        items(DpiStrategy.entries.size) { idx ->
            val strat = DpiStrategy.entries[idx]
            val selected = config.strategy == strat
            ObsidianCard(
                highlighted = selected,
                onClick = { onSelectStrategy(strat) },
                contentPadding = PaddingValues(14.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                        Text(
                            text = strat.title(isTr),
                            style = MaterialTheme.typography.titleSmall,
                            color = if (selected) GhostColors.Positive else GhostColors.TextPrimary,
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = strat.desc(isTr),
                            style = MaterialTheme.typography.bodySmall,
                            color = GhostColors.TextSecondary,
                        )
                    }
                    if (selected) {
                        StatusPill(
                            text = if (isTr) "Seçili" else "Active",
                            tone = "positive",
                        )
                    }
                }
            }
        }
        item {
            ObsidianCard {
                ToggleSettingRow(
                    title = if (isTr) "QUIC Engelleme (UDP 443)" else "Block QUIC (UDP 443)",
                    subtitle = if (isTr) {
                        "Tarayıcıların DPI aşılabilir TCP/TLS bağlantısına geçmesini sağlar."
                    } else {
                        "Nudges browsers to TCP/TLS 443 where DPI splitting works."
                    },
                    checked = config.blockQuic,
                    onCheckedChange = onToggleQuic,
                )
                Spacer(Modifier.height(10.dp))
                ToggleSettingRow(
                    title = if (isTr) "HTTP Başlık Koruması" else "HTTP Host Header Mutation",
                    subtitle = if (isTr) {
                        "Şifresiz HTTP sitelerinde Host başlığını böler ve harf düzenini değiştirir."
                    } else {
                        "Mutates and splits plain HTTP Host headers for legacy filters."
                    },
                    checked = config.httpHostcase,
                    onCheckedChange = onToggleHttpHostcase,
                )
            }
        }

        // Language & Updates
        item {
            ObsidianCard {
                Text(
                    text = if (isTr) "Dil ve Güncelleme" else "Language and Updates",
                    style = MaterialTheme.typography.titleMedium,
                )
                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterPill(
                        text = "Türkçe",
                        selected = isTr,
                        onClick = { onSetLang("tr") },
                    )
                    FilterPill(
                        text = "English",
                        selected = !isTr,
                        onClick = { onSetLang("en") },
                    )
                }
                Spacer(Modifier.height(12.dp))
                QuietActionButton(
                    text = if (checkingUpdate) {
                        if (isTr) "Kontrol Ediliyor..." else "Checking..."
                    } else {
                        if (isTr) "Güncelleme Kontrol Et" else "Check for Updates"
                    },
                    icon = Icons.Rounded.SystemUpdate,
                    loading = checkingUpdate,
                    onClick = onCheckUpdates,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (updateResult != null) {
                    Spacer(Modifier.height(8.dp))
                    val msg = when {
                        updateResult.error.isNotBlank() ->
                            if (isTr) "Güncelleme kontrolü başarısız oldu." else "Update check failed."
                        updateResult.hasUpdate ->
                            if (isTr) "Yeni sürüm bulundu: ${updateResult.latestTag}." else "New version available: ${updateResult.latestTag}."
                        else ->
                            if (isTr) "GhostDPI Android ${BuildConfig.VERSION_NAME} güncel." else "GhostDPI Android ${BuildConfig.VERSION_NAME} is up to date."
                    }
                    Text(
                        text = msg,
                        style = MaterialTheme.typography.bodySmall,
                        color = if (updateResult.hasUpdate) GhostColors.Positive else GhostColors.TextSecondary,
                    )
                    if (updateResult.hasUpdate) {
                        val cleanVer = updateResult.latestTag.removePrefix("android-v").removePrefix("v")
                        Spacer(Modifier.height(8.dp))
                        if (updateResult.apkDownloadUrl.isNotBlank()) {
                            EmeraldPrimaryButton(
                                text = if (isTr) "APK İndir (v$cleanVer)" else "Download APK (v$cleanVer)",
                                onClick = { onOpenReleaseUrl(updateResult.apkDownloadUrl) },
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Spacer(Modifier.height(8.dp))
                            QuietActionButton(
                                text = if (isTr) "GitHub Sürüm Notları" else "GitHub Release Notes",
                                onClick = { onOpenReleaseUrl(updateResult.releaseUrl) },
                                modifier = Modifier.fillMaxWidth(),
                            )
                        } else {
                            EmeraldPrimaryButton(
                                text = if (isTr) "GitHub Sürümlerini Aç" else "Open GitHub Releases",
                                onClick = { onOpenReleaseUrl(updateResult.releaseUrl) },
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }
            }
        }

        // Service Log
        item {
            ObsidianCard {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (isTr) "Hizmet Günlüğü" else "Service Log",
                        style = MaterialTheme.typography.titleMedium,
                    )
                    QuietActionButton(
                        text = if (isTr) "Kopyala" else "Copy",
                        icon = Icons.Rounded.ContentCopy,
                        onClick = onCopyLogs,
                    )
                }
                Spacer(Modifier.height(8.dp))
                val preview = if (logs.isEmpty()) {
                    if (isTr) "Henüz kayıt yok." else "No log lines yet."
                } else {
                    logs.takeLast(14).joinToString("\n")
                }
                Text(
                    text = preview,
                    fontFamily = FontFamily.Monospace,
                    fontSize = 11.5.sp,
                    lineHeight = 16.sp,
                    color = GhostColors.TextSecondary,
                )
            }
        }

        item {
            Text(
                text = "GhostDPI Android ${BuildConfig.VERSION_NAME} · © 2026 Artapa · MIT",
                style = MaterialTheme.typography.bodySmall,
                color = GhostColors.TextMuted,
                modifier = Modifier.padding(bottom = 4.dp),
            )
        }
    }
}
