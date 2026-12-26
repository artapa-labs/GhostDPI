package com.artapa.ghostdpi.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Builds the canonical GhostDPI shield outline in the 1000x1000 brand coordinate system
 * (exact parity with assets/logo.svg and crates/ghostdpi-ui/ui/icons.slint).
 */
private fun buildShieldPath(): Path = Path().apply {
    moveTo(500f, 205f)
    cubicTo(592f, 244f, 680f, 268f, 748f, 282f)
    lineTo(748f, 492f)
    cubicTo(748f, 644f, 644f, 748f, 500f, 808f)
    cubicTo(356f, 748f, 252f, 644f, 252f, 492f)
    lineTo(252f, 282f)
    cubicTo(320f, 268f, 408f, 244f, 500f, 205f)
    close()
}

/**
 * Pure vector iOS-style obsidian liquid-glass GhostDPI logo mark:
 * dark glass squircle + dome highlight + emerald backlight + white-to-emerald specular bevel
 * + canonical white-to-mint shield with split-packet bars. Renders razor-sharp at any DPI.
 */
@Composable
fun GhostLogoMark(
    modifier: Modifier = Modifier,
    size: Dp = 36.dp,
) {
    val shield = remember { buildShieldPath() }
    Canvas(modifier = modifier.size(size)) {
        val s = this.size.minDimension / 1000f
        withTransform({ scale(s, s, pivot = Offset.Zero) }) {
            val tileTopLeft = Offset(16f, 16f)
            val tileSize = Size(968f, 968f)
            val tileCorner = CornerRadius(228f, 228f)

            // 1. Deep obsidian glass tile body
            drawRoundRect(
                brush = Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xFF171F1B),
                        0.52f to Color(0xFF0C100E),
                        1.0f to Color(0xFF060807),
                    ),
                    start = Offset(180f, 80f),
                    end = Offset(820f, 940f),
                ),
                topLeft = tileTopLeft,
                size = tileSize,
                cornerRadius = tileCorner,
            )

            // 2. Soft top-left dome gloss
            drawRoundRect(
                brush = Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0x21FFFFFF),
                        0.45f to Color(0x08FFFFFF),
                        1.0f to Color.Transparent,
                    ),
                    start = Offset(220f, 40f),
                    end = Offset(640f, 520f),
                ),
                topLeft = tileTopLeft,
                size = tileSize,
                cornerRadius = tileCorner,
            )

            // 3. Soft emerald backlight behind shield
            drawRoundRect(
                brush = Brush.radialGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0x4234D399),
                        0.55f to Color(0x1410B981),
                        1.0f to Color.Transparent,
                    ),
                    center = Offset(500f, 510f),
                    radius = 420f,
                ),
                topLeft = tileTopLeft,
                size = tileSize,
                cornerRadius = tileCorner,
            )

            // 4. Dual-corner white-to-emerald specular glass bezel
            drawRoundRect(
                brush = Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xD2FFFFFF),
                        0.22f to Color(0x66A7F3D0),
                        0.50f to Color(0x1AFFFFFF),
                        0.78f to Color(0x7A34D399),
                        1.0f to Color(0xC710B981),
                    ),
                    start = Offset(90f, 90f),
                    end = Offset(910f, 910f),
                ),
                topLeft = Offset(28f, 28f),
                size = Size(944f, 944f),
                cornerRadius = CornerRadius(216f, 216f),
                style = Stroke(width = 24f),
            )

            // 5. Canonical shield ring, dark gap, white-to-mint shield, and split-packet bars
            withTransform({ scale(0.90f, 0.90f, pivot = Offset(500f, 500f)) }) {
                val ringBrush = Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xFF6EE7B7),
                        0.38f to Color(0xFF34D399),
                        0.72f to Color(0xFF10B981),
                        1.0f to Color(0xFF0D9488),
                    ),
                    start = Offset(200f, 160f),
                    end = Offset(800f, 840f),
                )
                drawPath(path = shield, brush = ringBrush)
                drawPath(
                    path = shield,
                    brush = ringBrush,
                    style = Stroke(width = 234f, join = StrokeJoin.Round),
                )

                val gapColor = Color(0xFF0B110E)
                drawPath(path = shield, color = gapColor)
                drawPath(
                    path = shield,
                    color = gapColor,
                    style = Stroke(width = 104f, join = StrokeJoin.Round),
                )

                drawPath(
                    path = shield,
                    brush = Brush.linearGradient(
                        colorStops = arrayOf(
                            0.0f to Color(0xFFFFFFFF),
                            0.55f to Color(0xFFE6FFF5),
                            1.0f to Color(0xFFA7F3D0),
                        ),
                        start = Offset(500f, 205f),
                        end = Offset(500f, 808f),
                    ),
                )

                val barColor = Color(0xFF0A130F)
                val barRadius = CornerRadius(23f, 23f)
                drawRoundRect(barColor, Offset(352f, 424f), Size(116f, 46f), barRadius)
                drawRoundRect(barColor, Offset(514f, 424f), Size(134f, 46f), barRadius)
                drawRoundRect(barColor, Offset(352f, 514f), Size(176f, 46f), barRadius)
                drawRoundRect(barColor, Offset(574f, 514f), Size(74f, 46f), barRadius)
            }
        }
    }
}

/**
 * Pure vector emerald-to-teal hero protection shield emblem (matching Desktop Layout A
 * HeroShieldEmblem): radiant emerald gradient shield when active, calm obsidian-silver when idle.
 */
@Composable
fun HeroShieldEmblem(
    active: Boolean,
    modifier: Modifier = Modifier,
    size: Dp = 64.dp,
) {
    val shield = remember { buildShieldPath() }
    Canvas(modifier = modifier.size(size)) {
        val s = this.size.minDimension / 1000f
        withTransform({ scale(s, s, pivot = Offset.Zero) }) {
            // Outer shield frame (thin emerald glow rim when active, silver rim when idle)
            val rimBrush = if (active) {
                Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xFFA7F3D0),
                        0.32f to Color(0xFF34D399),
                        0.72f to Color(0xFF10B981),
                        1.0f to Color(0xFF0D9488),
                    ),
                    start = Offset(220f, 170f),
                    end = Offset(780f, 830f),
                )
            } else {
                Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xFF9EA8A4),
                        0.5f to Color(0xFF6B7470),
                        1.0f to Color(0xFF454C49),
                    ),
                    start = Offset(220f, 170f),
                    end = Offset(780f, 830f),
                )
            }

            withTransform({ scale(1.06f, 1.06f, pivot = Offset(500f, 506f)) }) {
                drawPath(
                    path = shield,
                    brush = rimBrush,
                    style = Stroke(width = 76f, join = StrokeJoin.Round),
                )
                drawPath(
                    path = shield,
                    color = if (active) Color(0xFF071610) else Color(0xFF0C100E),
                    style = Stroke(width = 34f, join = StrokeJoin.Round),
                )
            }

            // Inner gradient shield body
            val bodyBrush = if (active) {
                Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xFF7CF0C2),
                        0.42f to Color(0xFF34D399),
                        0.78f to Color(0xFF10B981),
                        1.0f to Color(0xFF0B8A7E),
                    ),
                    start = Offset(500f, 195f),
                    end = Offset(500f, 815f),
                )
            } else {
                Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xFF5D6662),
                        0.55f to Color(0xFF3E4542),
                        1.0f to Color(0xFF2B312F),
                    ),
                    start = Offset(500f, 195f),
                    end = Offset(500f, 815f),
                )
            }
            drawPath(path = shield, brush = bodyBrush)

            // Soft specular top sheen across the upper shield dome
            drawPath(
                path = shield,
                brush = Brush.linearGradient(
                    colorStops = arrayOf(
                        0.0f to Color(if (active) 0x52FFFFFF else 0x26FFFFFF),
                        0.45f to Color.Transparent,
                    ),
                    start = Offset(340f, 200f),
                    end = Offset(580f, 540f),
                ),
            )

            // Split-packet bars (canonical GhostDPI signature)
            val barColor = if (active) Color(0xFF061610) else Color(0xFF0B0E0D)
            val barRadius = CornerRadius(24f, 24f)
            drawRoundRect(barColor, Offset(352f, 424f), Size(116f, 48f), barRadius)
            drawRoundRect(barColor, Offset(514f, 424f), Size(134f, 48f), barRadius)
            drawRoundRect(barColor, Offset(352f, 514f), Size(176f, 48f), barRadius)
            drawRoundRect(barColor, Offset(574f, 514f), Size(74f, 48f), barRadius)
        }
    }
}
