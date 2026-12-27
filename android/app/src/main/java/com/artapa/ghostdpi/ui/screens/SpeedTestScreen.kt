package com.artapa.ghostdpi.ui.screens

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Bolt
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.artapa.ghostdpi.model.GhostConfig
import com.artapa.ghostdpi.model.RuntimeState
import com.artapa.ghostdpi.model.SpeedTestReport
import com.artapa.ghostdpi.ui.components.BannerAlert
import com.artapa.ghostdpi.ui.components.EmeraldPrimaryButton
import com.artapa.ghostdpi.ui.components.LocalMotionClock
import com.artapa.ghostdpi.ui.components.ObsidianCard
import com.artapa.ghostdpi.ui.components.PulsingDot
import com.artapa.ghostdpi.ui.components.QuietActionButton
import com.artapa.ghostdpi.ui.components.StatusPill
import com.artapa.ghostdpi.ui.components.orbitingEmeraldCircleBorder
import com.artapa.ghostdpi.ui.theme.GhostColors
import java.util.Locale

@Composable
fun SpeedTestScreen(
    config: GhostConfig,
    runtime: RuntimeState,
    report: SpeedTestReport,
    contentPadding: PaddingValues,
    onStartTest: () -> Unit,
    onCancelTest: () -> Unit,
) {
    val isTr = config.lang != "en"
    val running = report.isRunning
    val done = report.phase == "done"
    val glowActive = running || done
    val animatedProgress by animateFloatAsState(
        targetValue = report.progress.coerceIn(0f, 1f),
        animationSpec = tween(durationMillis = 150, easing = FastOutSlowInEasing),
        label = "speedProgress",
    )

    val phaseText = when (report.phase) {
        "discovering" -> if (isTr) "Sunucu Aranıyor..." else "Finding Server..."
        "ping" -> if (isTr) "Gecikme Ölçülüyor..." else "Measuring Ping..."
        "download" -> if (isTr) "İndirme Ölçülüyor..." else "Measuring Download..."
        "upload" -> if (isTr) "Yükleme Ölçülüyor..." else "Measuring Upload..."
        "done" -> if (isTr) "Tamamlandı" else "Complete"
        "cancelled" -> if (isTr) "Durduruldu" else "Stopped"
        "error" -> if (isTr) "Bağlantı Hatası" else "Connection Error"
        else -> if (isTr) "Ölçüme Hazır" else "Ready"
    }

    val (liveVal, liveUnit) = when (report.phase) {
        "discovering" -> "..." to "Mbps"
        "ping" -> (if (report.pingMs > 0.0) formatOneDecimal(report.pingMs) else "...") to "ms"
        "download", "upload" -> formatOneDecimal(report.liveMbps) to "Mbps"
        "done" -> formatOneDecimal(report.downloadMbps) to "Mbps"
        else -> (if (report.downloadMbps > 0.0) formatOneDecimal(report.downloadMbps) else "—") to "Mbps"
    }

    val viaGhost = if (running || done) report.viaGhostDpi else runtime.running
    val clock = LocalMotionClock.current

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(contentPadding),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // Centered Hero Gauge Medallion (Artapa obsidian liquid-glass parity with Desktop)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 6.dp, bottom = 2.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier.size(182.dp),
                contentAlignment = Alignment.Center,
            ) {
                // Outer whisper ring
                Box(
                    modifier = Modifier
                        .size(174.dp)
                        .border(
                            width = 1.dp,
                            color = if (glowActive) Color(0x3634D399) else Color(0x1CFFFFFF),
                            shape = CircleShape,
                        ),
                )

                // Progress sweep arc ring
                Canvas(modifier = Modifier.size(164.dp)) {
                    val strokeW = 3.dp.toPx()
                    val inset = strokeW * 0.5f
                    val arcSize = Size(size.width - strokeW, size.height - strokeW)
                    drawArc(
                        color = Color(0x18FFFFFF),
                        startAngle = 135f,
                        sweepAngle = 270f,
                        useCenter = false,
                        topLeft = Offset(inset, inset),
                        size = arcSize,
                        style = Stroke(width = strokeW, cap = StrokeCap.Round),
                    )
                    if (animatedProgress > 0.005f) {
                        drawArc(
                            brush = Brush.sweepGradient(
                                colors = listOf(
                                    GhostColors.Emerald3,
                                    GhostColors.Emerald2,
                                    GhostColors.Emerald1,
                                    Color(0xFFA7F3D0),
                                ),
                            ),
                            startAngle = 135f,
                            sweepAngle = 270f * animatedProgress,
                            useCenter = false,
                            topLeft = Offset(inset, inset),
                            size = arcSize,
                            style = Stroke(width = strokeW, cap = StrokeCap.Round),
                        )
                    }
                }

                // Main obsidian liquid-glass dial
                Box(
                    modifier = Modifier
                        .size(144.dp)
                        .clip(CircleShape)
                        .background(
                            Brush.radialGradient(
                                colors = if (glowActive) {
                                    listOf(Color(0xFF142E23), Color(0xFF0A1511), Color(0xFF060908))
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
                            enabled = glowActive,
                        ),
                    contentAlignment = Alignment.Center,
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(
                            text = liveVal,
                            style = MaterialTheme.typography.headlineMedium.copy(
                                fontSize = 36.sp,
                                fontWeight = FontWeight.SemiBold,
                                fontFeatureSettings = "tnum",
                            ),
                            color = GhostColors.TextPrimary,
                            maxLines = 1,
                        )
                        Text(
                            text = liveUnit,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = if (glowActive) GhostColors.Positive else GhostColors.TextMuted,
                        )
                    }
                }
            }

            Spacer(Modifier.height(14.dp))

            Text(
                text = if (isTr) "İnternet Hız Testi" else "Internet Speed Test",
                style = MaterialTheme.typography.headlineSmall,
                textAlign = TextAlign.Center,
            )

            Spacer(Modifier.height(8.dp))

            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                StatusPill(
                    text = phaseText,
                    tone = when (report.phase) {
                        "error" -> "danger"
                        "discovering", "ping", "download", "upload", "done" -> "positive"
                        else -> "neutral"
                    },
                )
                StatusPill(
                    text = if (viaGhost) {
                        if (isTr) "GhostDPI Üzerinden" else "Via GhostDPI"
                    } else {
                        if (isTr) "Doğrudan Hat" else "Direct Line"
                    },
                    tone = if (viaGhost) "positive" else "neutral",
                )
            }

            Spacer(Modifier.height(8.dp))

            val serverSubtitle = when {
                report.serverLabel.isNotBlank() && report.ispLabel.isNotBlank() ->
                    "${report.serverLabel} · ${report.ispLabel}"
                report.serverLabel.isNotBlank() -> report.serverLabel
                else -> if (isTr) {
                    "En yakın yerel sunucudan gecikme, indirme ve yükleme hızını ölçer."
                } else {
                    "Measures latency, download, and upload speed from your nearest local edge server."
                }
            }
            Text(
                text = serverSubtitle,
                style = MaterialTheme.typography.bodySmall,
                color = GhostColors.TextSubtitle,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(horizontal = 10.dp),
            )

            Spacer(Modifier.height(16.dp))

            if (running) {
                QuietActionButton(
                    text = if (isTr) "Testi Durdur" else "Stop Test",
                    danger = true,
                    icon = Icons.Rounded.Stop,
                    onClick = onCancelTest,
                    modifier = Modifier.fillMaxWidth().height(48.dp),
                )
            } else {
                EmeraldPrimaryButton(
                    text = if (done) {
                        if (isTr) "Tekrar Ölç" else "Run Again"
                    } else {
                        if (isTr) "Hız Testini Başlat" else "Start Speed Test"
                    },
                    icon = Icons.Rounded.Speed,
                    onClick = onStartTest,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        if (report.phase == "error") {
            BannerAlert(
                title = if (isTr) "Hız Testi Başarısız" else "Speed Test Failed",
                body = if (isTr) {
                    "Ölçüm sunucularına ulaşılamadı. Wi-Fi veya mobil veri bağlantını kontrol edip tekrar dene."
                } else {
                    "Could not reach speed test servers. Check Wi-Fi or mobile data and try again."
                },
                tone = "danger",
            )
        }

        // 2x2 Liquid-Glass Metric Grid
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            SpeedMetricTile(
                icon = Icons.Rounded.Bolt,
                label = "Ping",
                value = if (report.pingMs > 0.0) formatOneDecimal(report.pingMs) else "—",
                unit = if (report.pingMs > 0.0) "ms" else "",
                active = report.phase == "ping" || (done && report.pingMs > 0.0),
                pulsing = report.phase == "ping",
                modifier = Modifier.weight(1f),
            )
            SpeedMetricTile(
                icon = Icons.Rounded.GraphicEq,
                label = "Jitter",
                value = if (report.jitterMs > 0.0) formatOneDecimal(report.jitterMs)
                else if (done && report.pingMs > 0.0) "0.0"
                else "—",
                unit = if (report.jitterMs > 0.0 || (done && report.pingMs > 0.0)) "ms" else "",
                active = report.phase == "ping",
                pulsing = report.phase == "ping",
                modifier = Modifier.weight(1f),
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            SpeedMetricTile(
                icon = Icons.Rounded.ArrowDownward,
                label = if (isTr) "İndirme" else "Download",
                value = if (report.downloadMbps > 0.0) formatOneDecimal(report.downloadMbps) else "—",
                unit = if (report.downloadMbps > 0.0) "Mbps" else "",
                active = report.phase == "download" || (done && report.downloadMbps > 0.0),
                pulsing = report.phase == "download",
                modifier = Modifier.weight(1f),
            )
            SpeedMetricTile(
                icon = Icons.Rounded.ArrowUpward,
                label = if (isTr) "Yükleme" else "Upload",
                value = if (report.uploadMbps > 0.0) formatOneDecimal(report.uploadMbps) else "—",
                unit = if (report.uploadMbps > 0.0) "Mbps" else "",
                active = report.phase == "upload" || (done && report.uploadMbps > 0.0),
                pulsing = report.phase == "upload",
                modifier = Modifier.weight(1f),
            )
        }

        ObsidianCard {
            Text(
                text = if (isTr) "GhostDPI Açık ve Kapalı Karşılaştırma" else "Compare With GhostDPI On vs Off",
                style = MaterialTheme.typography.titleSmall,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = if (isTr) {
                    "Koruma açıkken test doğrudan GhostDPI tüneli üzerinden çalışır; kapalıyken telefonun doğrudan hattını ölçer. Böylece gerçek hız farkını anında görebilirsin."
                } else {
                    "When protection is active, the test routes directly through GhostDPI's local engine; when off, it measures your direct line so you can compare real throughput."
                },
                style = MaterialTheme.typography.bodySmall,
                color = GhostColors.TextSecondary,
            )
        }
    }
}

@Composable
private fun SpeedMetricTile(
    icon: ImageVector,
    label: String,
    value: String,
    unit: String,
    active: Boolean,
    pulsing: Boolean,
    modifier: Modifier = Modifier,
) {
    ObsidianCard(
        modifier = modifier,
        highlighted = active,
        contentPadding = PaddingValues(14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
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
            if (pulsing) {
                PulsingDot(color = GhostColors.Emerald1, animated = true)
            }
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
        Row(
            verticalAlignment = Alignment.Bottom,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = value,
                style = MaterialTheme.typography.titleLarge.copy(
                    fontSize = 22.sp,
                    fontWeight = FontWeight.SemiBold,
                    fontFeatureSettings = "tnum",
                ),
                color = if (active) GhostColors.Positive else GhostColors.TextPrimary,
                maxLines = 1,
            )
            if (unit.isNotEmpty()) {
                Text(
                    text = unit,
                    fontFamily = FontFamily.Monospace,
                    fontSize = 11.5.sp,
                    color = GhostColors.TextMuted,
                    modifier = Modifier.padding(bottom = 2.dp),
                )
            }
        }
    }
}

private fun formatOneDecimal(v: Double): String =
    String.format(Locale.US, "%.1f", v.coerceAtLeast(0.0))
