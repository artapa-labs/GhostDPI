package com.artapa.ghostdpi.ui.screens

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
import androidx.compose.material.icons.rounded.Bolt
import androidx.compose.material.icons.rounded.Dns
import androidx.compose.material.icons.rounded.Memory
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
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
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
import com.artapa.ghostdpi.ui.components.HeroShieldEmblem
import com.artapa.ghostdpi.ui.components.LocalMotionClock
import com.artapa.ghostdpi.ui.components.ObsidianCard
import com.artapa.ghostdpi.ui.components.ObsidianTextField
import com.artapa.ghostdpi.ui.components.QuietActionButton
import com.artapa.ghostdpi.ui.components.StatusPill
import com.artapa.ghostdpi.ui.components.orbitingEmeraldCircleBorder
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
    contentPadding: PaddingValues,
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
            .padding(contentPadding),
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
                    color = GhostColors.TextSubtitle,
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

        // Open Centered Protection Hero (Layout A parity with Desktop over the dotted world map)
        ProtectionHeroStage(
            config = config,
            runtime = runtime,
            isTr = isTr,
            autoTuning = autoTuning,
            onToggleVpn = onToggleVpn,
            onAutoTune = onAutoTune,
            onOpenBackgroundGuide = onOpenBackgroundGuide,
        )

        // Two-column Translucent Liquid-Glass Telemetry Bento Row
        TelemetryBentoRow(
            config = config,
            runtime = runtime,
            isTr = isTr,
            onOpenDnsTab = onOpenDnsTab,
            onOpenBackgroundGuide = onOpenBackgroundGuide,
        )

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

        // Translucent Liquid-Glass Quick Site Test Card
        ObsidianCard {
            Text(
                text = if (isTr) "Bir site açılmıyor mu? Hemen kontrol et." else "Site not opening? Check it now.",
                style = MaterialTheme.typography.titleMedium,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = if (isTr) {
                    "Adresi yaz; DNS engeli, DPI engeli veya IP engeli olup olmadığını saniyeler içinde tespit edelim."
                } else {
                    "Enter a domain to detect DNS blocks, DPI blocks, or IP blocks in seconds."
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
                        if (isTr) "Test Et" else "Test"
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
                    color = GhostColors.TextSubtitle,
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
                Spacer(Modifier.height(6.dp))
                Text(
                    text = if (isTr) {
                        "Bir kez açtıktan sonra uygulamayı son uygulamalardan kaydırıp kapatsan bile koruma arka planda sıfır arayüz belleğiyle çalışmaya devam eder. Üst bildirim panelindeki Hızlı Ayarlar kutucuğundan da tek dokunuşla açıp kapatabilirsin."
                    } else {
                        "Once turned on, you can swipe GhostDPI away completely. UI memory drops to 0 MB while local DPI bypass and encrypted DNS stay active in the background. You can also toggle it anytime from Android Quick Settings."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = GhostColors.TextSecondary,
                )
            }
        }
    }
}

@Composable
private fun ProtectionHeroStage(
    config: GhostConfig,
    runtime: RuntimeState,
    isTr: Boolean,
    autoTuning: Boolean,
    onToggleVpn: () -> Unit,
    onAutoTune: () -> Unit,
    onOpenBackgroundGuide: () -> Unit,
) {
    val active = runtime.running
    val clock = LocalMotionClock.current
    val shieldInteraction = remember { MutableInteractionSource() }
    val shieldPressed by shieldInteraction.collectIsPressedAsState()
    val orbScale by animateFloatAsState(
        targetValue = if (shieldPressed) 0.94f else 1f,
        animationSpec = tween(durationMillis = 110, easing = FastOutSlowInEasing),
        label = "heroOrbScale",
    )

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 10.dp, bottom = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // Centered Unclipped Orbiting Shield Medallion (Layout A parity)
        Box(
            modifier = Modifier
                .size(156.dp)
                .graphicsLayer {
                    scaleX = orbScale
                    scaleY = orbScale
                },
            contentAlignment = Alignment.Center,
        ) {
            // Outer whisper halo ring (unclipped, calm resonance)
            Box(
                modifier = Modifier
                    .size(146.dp)
                    .border(
                        width = 1.dp,
                        color = if (active) Color(0x3034D399) else Color(0x1CFFFFFF),
                        shape = CircleShape,
                    ),
            )

            // Main interactive liquid-glass shield orb with draw-phase orbiting emerald comet rim
            Box(
                modifier = Modifier
                    .size(124.dp)
                    .clip(CircleShape)
                    .background(
                        Brush.radialGradient(
                            colors = if (active) {
                                listOf(Color(0xFF13261E), Color(0xFF0A1410), Color(0xFF060908))
                            } else {
                                listOf(Color(0xFF171A19), Color(0xFF0D100F), Color(0xFF070908))
                            },
                        ),
                        CircleShape,
                    )
                    .background(
                        Brush.verticalGradient(
                            colors = listOf(Color(0x1EFFFFFF), Color.Transparent),
                        ),
                        CircleShape,
                    )
                    .orbitingEmeraldCircleBorder(
                        clock = clock,
                        strokeWidth = 2.dp,
                        enabled = active,
                    )
                    .clickable(
                        interactionSource = shieldInteraction,
                        indication = null,
                        onClick = onToggleVpn,
                    ),
                contentAlignment = Alignment.Center,
            ) {
                HeroShieldEmblem(
                    active = active,
                    size = 62.dp,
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

        Spacer(Modifier.height(8.dp))

        StatusPill(
            text = if (active) {
                if (isTr) "Etkin · ${DeviceHelpers.formatUptime(runtime.uptimeSecs)}"
                else "Active · ${DeviceHelpers.formatUptime(runtime.uptimeSecs)}"
            } else {
                if (isTr) "Hazır" else "Ready"
            },
            tone = if (active) "positive" else "neutral",
        )

        Spacer(Modifier.height(10.dp))

        Text(
            text = if (active) {
                if (isTr) "GhostDPI arka planda çalışır; engelli siteleri VPN olmadan ve hızını düşürmeden açar."
                else "GhostDPI runs quietly in the background, opening blocked sites with no VPN and no slowdown."
            } else {
                if (isTr) "Cihaz içi yerel koruma. VPN sunucusu olmadan ve hız kaybı yaşamadan engelleri aş."
                else "On-device local protection. Bypass blocks with no remote VPN server and zero slowdown."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = GhostColors.TextSubtitle,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(horizontal = 8.dp),
        )

        Spacer(Modifier.height(18.dp))

        // Primary hero action bar
        if (active) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                EmeraldPrimaryButton(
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
                    text = if (isTr) "Korumayı Durdur" else "Stop Protection",
                    danger = true,
                    icon = Icons.Rounded.PowerSettingsNew,
                    onClick = onToggleVpn,
                    modifier = Modifier.weight(1f).height(48.dp),
                )
            }
        } else {
            EmeraldPrimaryButton(
                text = if (isTr) "Korumayı Başlat" else "Start Protection",
                icon = Icons.Rounded.Shield,
                onClick = onToggleVpn,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(10.dp))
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
        }
    }
}

@Composable
private fun TelemetryBentoRow(
    config: GhostConfig,
    runtime: RuntimeState,
    isTr: Boolean,
    onOpenDnsTab: () -> Unit,
    onOpenBackgroundGuide: () -> Unit,
) {
    val active = runtime.running
    val dnsName = if (!config.dnsEnabled) {
        if (isTr) "DNS Kapalı" else "DNS Off"
    } else if (config.dnsUrl.isNotBlank()) {
        if (isTr) "Özel DoH" else "Custom DoH"
    } else {
        GhostCatalog.findProvider(config.dnsProfile).name
    }

    val compactStrategyTitle = config.strategy.title(isTr)
        .replace(" (Önerilen)", "")
        .replace(" (Recommended)", "")

    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        TelemetryTile(
            icon = Icons.Rounded.Bolt,
            label = if (isTr) "Aktif Yöntem" else "Active Strategy",
            value = compactStrategyTitle,
            subValue = dnsName,
            active = active,
            onClick = onOpenDnsTab,
            modifier = Modifier.weight(1f),
        )
        TelemetryTile(
            icon = if (active) Icons.Rounded.Memory else Icons.Rounded.Dns,
            label = if (isTr) "Yerel Motor" else "Local Engine",
            value = if (active) {
                "DPI ${runtime.dpiBypasses} · DNS ${runtime.dohQueries}"
            } else {
                if (isTr) "Beklemede" else "Idle"
            },
            subValue = if (active) {
                "↓ ${DeviceHelpers.formatBytes(runtime.rxBytes)} · ↑ ${DeviceHelpers.formatBytes(runtime.txBytes)}"
            } else {
                if (isTr) "Arka Plan Rehberi" else "Background Guide"
            },
            active = active,
            monoValue = active,
            onClick = onOpenBackgroundGuide,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun TelemetryTile(
    icon: ImageVector,
    label: String,
    value: String,
    subValue: String,
    active: Boolean,
    monoValue: Boolean = false,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ObsidianCard(
        modifier = modifier,
        onClick = onClick,
        contentPadding = PaddingValues(14.dp),
    ) {
        val iconShape = RoundedCornerShape(10.dp)
        Box(
            modifier = Modifier
                .size(32.dp)
                .clip(iconShape)
                .background(
                    if (active) Brush.verticalGradient(listOf(Color(0x2810B981), Color(0x1010B981)))
                    else Brush.verticalGradient(listOf(Color(0x18FFFFFF), Color(0x08FFFFFF))),
                    iconShape,
                )
                .border(
                    width = 1.dp,
                    color = if (active) Color(0x4734D399) else GhostColors.HairlineSoft,
                    shape = iconShape,
                ),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (active) GhostColors.Emerald1 else GhostColors.TextSecondary,
                modifier = Modifier.size(16.dp),
            )
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(fontSize = 11.5.sp),
            color = GhostColors.TextMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = value,
            style = MaterialTheme.typography.titleSmall.copy(
                fontFamily = if (monoValue) FontFamily.Monospace else MaterialTheme.typography.titleSmall.fontFamily,
                fontWeight = FontWeight.SemiBold,
                fontSize = if (monoValue) 12.5.sp else 13.5.sp,
            ),
            color = if (monoValue && active) GhostColors.Positive else GhostColors.TextPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = subValue,
            style = MaterialTheme.typography.bodySmall.copy(
                fontFamily = if (monoValue) FontFamily.Monospace else MaterialTheme.typography.bodySmall.fontFamily,
                fontSize = 11.5.sp,
            ),
            color = GhostColors.TextSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

private fun formatProbeVerdict(report: SiteProbeReport, isTr: Boolean): Triple<String, String, String> {
    val directTiming = if (report.directTcpMs > 0 && report.directTlsMs > 0) {
        "TCP ${report.directTcpMs} ms · TLS ${report.directTlsMs} ms"
    } else {
        "${report.directMs} ms"
    }
    val bypassTiming = if (report.bypassedTcpMs > 0 && report.bypassedTlsMs > 0) {
        "TCP ${report.bypassedTcpMs} ms · TLS ${report.bypassedTlsMs} ms"
    } else {
        "${report.bypassedMs} ms"
    }
    return when (report.verdict) {
        "clean" -> Triple(
            if (isTr) "Erişim Açık" else "Reachable",
            "positive",
            if (isTr) "${report.host} doğrudan erişilebilir ($directTiming)."
            else "${report.host} is directly reachable ($directTiming).",
        )
        "dpi_block" -> Triple(
            if (isTr) "DPI / SNI Engeli" else "DPI / SNI Block",
            "warning",
            if (isTr) "Doğrudan engelleniyor, ancak GhostDPI (${report.suggestedStrategy}) ile açıldı ($bypassTiming)."
            else "Blocked directly, opened with GhostDPI (${report.suggestedStrategy}) ($bypassTiming).",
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
}
