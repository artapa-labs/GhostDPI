package com.artapa.ghostdpi.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.artapa.ghostdpi.R

/**
 * Exact Artapa Obsidian + GhostDPI Emerald-to-Teal design tokens (`DESIGN.md`).
 */
object GhostColors {
    val CanvasBg = Color(0xFF060606)
    val Surface1 = Color(0xFF0D0D0D)
    val Surface2 = Color(0xFF141414)
    val WellBg = Color(0xFF1A1A1A)
    val WellActive = Color(0xFF0D1D17)

    val HairlineSoft = Color(0x14FFFFFF)
    val HairlineStrong = Color(0x29FFFFFF)

    val TextPrimary = Color(0xFFF5F5F5)
    val TextSecondary = Color(0xFFA6A6A6)
    val TextMuted = Color(0xFF868686)

    val Emerald1 = Color(0xFF34D399)
    val Emerald2 = Color(0xFF10B981)
    val Emerald3 = Color(0xFF0D9488)
    val EmeraldGlow = Color(0x3010B981)
    val OnAccent = Color(0xFF06150F)

    val Positive = Color(0xFF86E3B5)
    val Warning = Color(0xFFF4C983)
    val WarningTint = Color(0x18F4C983)
    val WarningBorder = Color(0x4DF4C983)
    val Danger = Color(0xFFFF8585)
    val DangerTint = Color(0x14FF5A5A)
    val DangerBorder = Color(0x4DFF5A5A)

    val AccentBrush = Brush.linearGradient(
        colors = listOf(Emerald1, Emerald2, Emerald3),
    )

    val AccentBorderBrush = Brush.linearGradient(
        colors = listOf(
            Color(0xD934D399),
            Color(0x9910B981),
            Color(0x590D9488),
        ),
    )
}

val OnestFamily = FontFamily(
    Font(R.font.onest_regular, FontWeight.Normal),
    Font(R.font.onest_medium, FontWeight.Medium),
    Font(R.font.onest_semibold, FontWeight.SemiBold),
)

private val GhostTypography = Typography(
    headlineSmall = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.SemiBold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
        letterSpacing = (-0.3).sp,
        color = GhostColors.TextPrimary,
    ),
    titleMedium = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
        color = GhostColors.TextPrimary,
    ),
    titleSmall = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.Medium,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        color = GhostColors.TextPrimary,
    ),
    bodyMedium = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        color = GhostColors.TextSecondary,
    ),
    bodySmall = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.Normal,
        fontSize = 12.5.sp,
        lineHeight = 18.sp,
        color = GhostColors.TextMuted,
    ),
    labelLarge = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.SemiBold,
        fontSize = 14.sp,
        lineHeight = 18.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
)

private val GhostColorScheme = darkColorScheme(
    primary = GhostColors.Emerald2,
    onPrimary = GhostColors.OnAccent,
    secondary = GhostColors.Emerald1,
    onSecondary = GhostColors.OnAccent,
    background = GhostColors.CanvasBg,
    onBackground = GhostColors.TextPrimary,
    surface = GhostColors.Surface2,
    onSurface = GhostColors.TextPrimary,
    surfaceVariant = GhostColors.WellBg,
    onSurfaceVariant = GhostColors.TextSecondary,
    outline = GhostColors.HairlineSoft,
    error = GhostColors.Danger,
)

@Composable
fun GhostDpiTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = GhostColorScheme,
        typography = GhostTypography,
        content = content,
    )
}
