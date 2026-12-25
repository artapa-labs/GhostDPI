package com.artapa.ghostdpi.ui.screens

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoFixHigh
import androidx.compose.material.icons.rounded.PowerSettingsNew
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.VerifiedUser
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.artapa.ghostdpi.model.AutoTuneReport
import com.artapa.ghostdpi.model.DpiStrategy
import com.artapa.ghostdpi.model.GhostCatalog
import com.artapa.ghostdpi.model.GhostConfig
import com.artapa.ghostdpi.model.RuntimeState
import com.artapa.ghostdpi.model.SiteProbeReport
import com.artapa.ghostdpi.ui.components.BannerAlert
import com.artapa.ghostdpi.ui.components.EmeraldPrimaryButton
import com.artapa.ghostdpi.ui.components.ObsidianCard
import com.artapa.ghostdpi.ui.components.ObsidianTextField
import com.artapa.ghostdpi.ui.components.QuietActionButton
import com.artapa.ghostdpi.ui.components.StatusPill
import com.artapa.ghostdpi.ui.theme.GhostColors
import com.artapa.ghostdpi.util.DeviceHelpers
import com.artapa.ghostdpi.util.PrivateDnsStatus

@Composable
fun HomeScreen(
    config: GhostConfig,
    runtime: RuntimeState,
    privateDns: PrivateDnsStatus,
    autoTuning: Boolean,
    autoTuneReport: AutoTuneReport?,
    probing: Boolean,
    probeReport: SiteProbeReport?,
    onToggleVpn: () -> Unit,
    onAutoTune: () -> Unit,
    onProbeSite: (String) -> Unit,
    onApplySuggestedStrategy: (String) -> Unit,
    onOpenWirelessSettings: () -> Unit,
    onOpenDnsTab: () -> Unit,
    onOpenBackgroundGuide: () -> Unit,
    onAcceptConsent: () -> Unit,
) {
    val isTr = config.lang != "en"
    var siteInput by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 18.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // First-run transparent consent card (Decision 0001 D2)
        if (!config.consentAccepted) {
            ObsidianCard(highlighted = true) {
                Text(
                    text = if (isTr) "Başlamadan Önce Bilgilendirme" else "Before You Start",
                    style = MaterialTheme.typography.titleMedium,
                    color = GhostColors.TextPrimary,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    text = if (isTr) {
                        "GhostDPI uzak bir VPN sunucusu kullanmaz. Telefonunda yerel bir VPN tüneli açarak DNS sorgularını şifreler ve DPI engeline takılan bağlantıları cihaz içinde bölerek doğrudan hedef siteye ulaştırır."
                    } else {
                        "GhostDPI uses no remote VPN server. It creates a local on-device VPN tunnel to encrypt DNS queries and split DPI-filtered handshakes locally before sending traffic straight to each site."
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = GhostColors.TextSecondary,
                )
                Spacer(Modifier.height(14.dp))
                EmeraldPrimaryButton(
                    text = if (isTr) "Anladım ve Başla" else "Accept and Continue",
                    icon = Icons.Rounded.VerifiedUser,
                    onClick = onAcceptConsent,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        // Private DNS conflict warning banner
        if (privateDns.conflictsWithGhostDpi && config.dnsEnabled) {
            BannerAlert(
                title = if (isTr) "Android Özel DNS Çakışması" else "Android Private DNS Conflict",
                body = if (isTr) {
                    "Telefonunda '${privateDns.specifier}' Özel DNS olarak ayarlı. GhostDPI'ın 23 şifreli DNS sunucusunu kullanabilmesi için Özel DNS'i Otomatik veya Kapalı yap."
                } else {
                    "Your phone has '${privateDns.specifier}' set as Private DNS. Switch Private DNS to Automatic or Off so GhostDPI's encrypted DNS can take effect."
                },
                actionText = if (isTr) "Ağ Ayarlarını Aç" else "Open Network Settings",
                onAction = onOpenWirelessSettings,
            )
        }

        if (runtime.lastError.isNotBlank()) {
            BannerAlert(
                title = if (isTr) "Bağlantı Uyarısı" else "Connection Notice",
                body = runtime.lastError,
                tone = "danger",
            )
        }

        // Protection Hero
        ProtectionHeroCard(
            config = config,
            runtime = runtime,
            isTr = isTr,
            onToggleVpn = onToggleVpn,
            onOpenDnsTab = onOpenDnsTab,
        )

        // Quick Auto-Tune & Background Setup Actions
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            QuietActionButton(
                text = if (autoTuning) {
                    if (isTr) "Ölçülüyor..." else "Measuring..."
                } else {
                    if (isTr) "Otomatik Ayarla" else "Auto Tune"
                },
                icon = Icons.Rounded.AutoFixHigh,
                loading = autoTuning,
                onClick = onAutoTune,
                modifier = Modifier.weight(1f),
            )
            QuietActionButton(
                text = if (isTr) "Arka Plan Rehberi" else "Background Guide",
                onClick = onOpenBackgroundGuide,
                modifier = Modifier.weight(1f),
            )
        }

        if (autoTuneReport != null) {
            val strat = DpiStrategy.fromId(autoTuneReport.strategy)
            ObsidianCard(highlighted = autoTuneReport.controlOk && autoTuneReport.passed > 0) {
                Text(
                    text = if (!autoTuneReport.controlOk) {
                        if (isTr) "İnternet bağlantısı doğrulanamadı." else "Could not confirm internet access."
                    } else {
                        if (isTr) {
                            "Otomatik ölçüm tamamlandı: ${strat.title(true)} (${autoTuneReport.passed}/${autoTuneReport.total})."
                        } else {
                            "Auto-tune complete: ${strat.title(false)} (${autoTuneReport.passed}/${autoTuneReport.total})."
                        }
                    },
                    style = MaterialTheme.typography.titleSmall,
                    color = GhostColors.TextPrimary,
                )
            }
        }

        // Quick Site Test
        ObsidianCard {
            Text(
                text = if (isTr) "Site Testi" else "Site Test",
                style = MaterialTheme.typography.titleMedium,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = if (isTr) {
                    "Bir site açılmıyor mu? Adresini yaz, engel türünü anında tespit edelim."
                } else {
                    "Site not loading? Enter a domain to diagnose the exact block type."
                },
                style = MaterialTheme.typography.bodySmall,
                color = GhostColors.TextSecondary,
            )
            Spacer(Modifier.height(12.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ObsidianTextField(
                    value = siteInput,
                    onValueChange = { siteInput = it },
                    placeholder = "example.com",
                    mono = true,
                    modifier = Modifier.weight(1f),
                )
                EmeraldPrimaryButton(
                    text = if (probing) {
                        if (isTr) "Test..." else "Testing..."
                    } else {
                        if (isTr) "Kontrol Et" else "Check"
                    },
                    icon = if (probing) null else Icons.Rounded.Search,
                    loading = probing,
                    enabled = siteInput.isNotBlank() && !probing,
                    onClick = { onProbeSite(siteInput) },
                )
            }

            if (probeReport != null) {
                Spacer(Modifier.height(12.dp))
                val (badgeLabel, badgeTone, detail) = formatProbeVerdict(probeReport, isTr)
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    StatusPill(text = badgeLabel, tone = badgeTone)
                    if (probeReport.dohIp.isNotBlank()) {
                        Text(
                            text = probeReport.dohIp,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.sp,
                            color = GhostColors.TextMuted,
                        )
                    }
                }
                Spacer(Modifier.height(6.dp))
                Text(
                    text = detail,
                    style = MaterialTheme.typography.bodySmall,
                    color = GhostColors.TextSecondary,
                )
                if (probeReport.verdict == "dpi_block" && probeReport.suggestedStrategy.isNotBlank()) {
                    Spacer(Modifier.height(10.dp))
                    QuietActionButton(
                        text = if (isTr) "Önerilen Profili Uygula" else "Apply Suggested Profile",
                        onClick = { onApplySuggestedStrategy(probeReport.suggestedStrategy) },
                    )
                }
            }
        }

        // Beginner plain-language explanation when stopped
        if (!runtime.running) {
            ObsidianCard {
                Text(
                    text = if (isTr) "Nasıl Çalışır?" else "How It Works",
                    style = MaterialTheme.typography.titleMedium,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    text = if (isTr) {
                        "Bir kez açtıktan sonra uygulamayı son uygulamalardan kaydırıp kapatsan bile koruma arka planda sıfır arayüz belleğiyle çalışmaya devam eder. Üst bildirim panelindeki Hızlı Ayarlar kutucuğundan da tek dokunuşla açıp kapatabilirsin."
                    } else {
                        "Once turned on, you can swipe GhostDPI away completely. UI memory drops to 0 MB while local DPI bypass and encrypted DNS stay active in the background. You can also toggle it anytime from Android Quick Settings."
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = GhostColors.TextSecondary,
                )
            }
        }

        Spacer(Modifier.height(8.dp))
    }
}

@Composable
private fun ProtectionHeroCard(
    config: GhostConfig,
    runtime: RuntimeState,
    isTr: Boolean,
    onToggleVpn: () -> Unit,
    onOpenDnsTab: () -> Unit,
) {
    val active = runtime.running
    val ringColor by animateColorAsState(
        targetValue = if (active) GhostColors.Emerald2 else GhostColors.HairlineStrong,
        animationSpec = tween(180, easing = FastOutSlowInEasing),
        label = "ringColor",
    )
    val dnsName = if (!config.dnsEnabled) {
        if (isTr) "DNS Kapalı" else "DNS Off"
    } else if (config.dnsUrl.isNotBlank()) {
        if (isTr) "Özel DoH" else "Custom DoH"
    } else {
        GhostCatalog.findProvider(config.dnsProfile).name
    }

    ObsidianCard(highlighted = active) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            StatusPill(
                text = if (active) {
                    if (isTr) "Etkin · ${DeviceHelpers.formatUptime(runtime.uptimeSecs)}" else "Active · ${DeviceHelpers.formatUptime(runtime.uptimeSecs)}"
                } else {
                    if (isTr) "Hazır" else "Ready"
                },
                tone = if (active) "positive" else "neutral",
            )
            Spacer(Modifier.height(18.dp))

            // Interactive circular shield button
            val haloBrush = if (active) {
                Brush.radialGradient(
                    colors = listOf(GhostColors.EmeraldGlow, Color.Transparent),
                )
            } else {
                SolidColor(Color.Transparent)
            }
            Box(
                modifier = Modifier
                    .size(144.dp)
                    .background(haloBrush, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier = Modifier
                        .size(116.dp)
                        .clip(CircleShape)
                        .background(if (active) GhostColors.WellActive else GhostColors.Surface1, CircleShape)
                        .border(
                            width = 2.dp,
                            brush = if (active) GhostColors.AccentBrush else SolidColor(ringColor),
                            shape = CircleShape,
                        )
                        .clickable(onClick = onToggleVpn),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (active) Icons.Rounded.Shield else Icons.Rounded.PowerSettingsNew,
                        contentDescription = if (active) "Stop GhostDPI" else "Start GhostDPI",
                        tint = if (active) GhostColors.Emerald1 else GhostColors.TextPrimary,
                        modifier = Modifier.size(46.dp),
                    )
                }
            }

            Spacer(Modifier.height(14.dp))
            Text(
                text = if (active) {
                    if (isTr) "Bağlantın korunuyor." else "Your connection is protected."
                } else {
                    if (isTr) "Koruma kapalı." else "Protection is off."
                },
                style = MaterialTheme.typography.headlineSmall,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = if (active) {
                    if (isTr) "Uygulamayı kapatsan da arka planda sessizce çalışır."
                    else "Keeps running quietly in the background even if closed."
                } else {
                    if (isTr) "Yerel koruma. Hız kaybı olmadan engelleri aş."
                    else "Local protection. Bypass blocks with zero speed loss."
                },
                style = MaterialTheme.typography.bodyMedium,
                color = GhostColors.TextSecondary,
                textAlign = TextAlign.Center,
            )

            Spacer(Modifier.height(16.dp))
            if (active) {
                QuietActionButton(
                    text = if (isTr) "Korumayı Durdur" else "Stop Protection",
                    danger = true,
                    onClick = onToggleVpn,
                    modifier = Modifier.fillMaxWidth(),
                )
            } else if (!config.consentAccepted) {
                QuietActionButton(
                    text = if (isTr) "Korumayı Başlat" else "Start Protection",
                    icon = Icons.Rounded.Shield,
                    onClick = onToggleVpn,
                    modifier = Modifier.fillMaxWidth(),
                )
            } else {
                EmeraldPrimaryButton(
                    text = if (isTr) "Korumayı Başlat" else "Start Protection",
                    icon = Icons.Rounded.Shield,
                    onClick = onToggleVpn,
                    modifier = Modifier.fillMaxWidth(),
                )
            }

            Spacer(Modifier.height(14.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(GhostColors.Surface1)
                    .border(1.dp, GhostColors.HairlineSoft, RoundedCornerShape(12.dp))
                    .clickable(onClick = onOpenDnsTab)
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = config.strategy.title(isTr),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp),
                        color = GhostColors.TextPrimary,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = dnsName,
                        style = MaterialTheme.typography.bodySmall,
                        color = GhostColors.TextSecondary,
                    )
                }
                if (active) {
                    Column(horizontalAlignment = Alignment.End) {
                        Text(
                            text = "DPI ${runtime.dpiBypasses} · DNS ${runtime.dohQueries}",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 11.5.sp,
                            color = GhostColors.Positive,
                        )
                        Text(
                            text = "↓ ${DeviceHelpers.formatBytes(runtime.rxBytes)}  ↑ ${DeviceHelpers.formatBytes(runtime.txBytes)}",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 11.sp,
                            color = GhostColors.TextMuted,
                        )
                    }
                }
            }
        }
    }
}

private fun formatProbeVerdict(report: SiteProbeReport, isTr: Boolean): Triple<String, String, String> =
    when (report.verdict) {
        "clean" -> Triple(
            if (isTr) "Erişim Açık" else "Reachable",
            "positive",
            if (isTr) "${report.host} doğrudan erişilebilir (${report.directMs} ms)."
            else "${report.host} is directly reachable (${report.directMs} ms).",
        )
        "dpi_block" -> Triple(
            if (isTr) "DPI / SNI Engeli" else "DPI / SNI Block",
            "warning",
            if (isTr) "Doğrudan engelleniyor, ancak GhostDPI (${report.suggestedStrategy}) ile ${report.bypassedMs} ms içinde açıldı."
            else "Blocked directly, opened in ${report.bypassedMs} ms using GhostDPI (${report.suggestedStrategy}).",
        )
        "dns_block" -> Triple(
            if (isTr) "DNS Engeli" else "DNS Block",
            "warning",
            if (isTr) "Alan adı çözümlenemedi. Şifreli DNS (DoH) sunucusunu değiştirmeyi dene."
            else "Domain could not be resolved. Try switching encrypted DNS provider.",
        )
        "ip_block" -> Triple(
            if (isTr) "IP Engeli" else "IP Block",
            "danger",
            if (isTr) "Sunucu IP'si tüm yöntemlerle yanıt vermedi; operatör IP düzeyinde engelliyor olabilir."
            else "Server IP did not respond to any method; it may be blocked at the IP layer.",
        )
        "no_internet" -> Triple(
            if (isTr) "İnternet Yok" else "No Internet",
            "danger",
            if (isTr) "Referans sunuculara ulaşılamadı. Wi-Fi veya mobil veriyi kontrol et."
            else "Reference servers unreachable. Check Wi-Fi or mobile data.",
        )
        else -> Triple(
            if (isTr) "Geçersiz Adres" else "Invalid Host",
            "danger",
            if (isTr) "Lütfen geçerli bir alan adı yaz (örnek: example.com)."
            else "Please enter a valid domain name (for example: example.com).",
        )
    }
