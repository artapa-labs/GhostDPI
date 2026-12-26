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
 * Artapa dark obsidian liquid-glass + GhostDPI emerald-to-teal design tokens (`DESIGN.md` v2.1),
 * aligned across Windows Desktop (Slint), ghostdpi.artapa.com, and Native Android (Compose).
 */
object GhostColors {
    val CanvasBg = Color(0xFF060606)
    val Surface1 = Color(0xE60A0C0B)
    val Surface2 = Color(0xC60D100E)
    val GlassCard = Color(0xC60D100E)
    val GlassCardActive = Color(0xD80F1D17)
    val GlassFloat = Color(0xE0090C0B)
    val WellBg = Color(0xC4111514)
    val WellHover = Color(0xDC1C2320)
    val WellActive = Color(0xD80F211A)

    // Artapa .btn-silver obsidian-glass key button fill
    val KeyBtnTop = Color(0xFF161E1B)
    val KeyBtnMid = Color(0xFF0F1513)
    val KeyBtnBot = Color(0xFF0A0E0D)

    val HairlineSoft = Color(0x1CFFFFFF)
    val HairlineStrong = Color(0x36FFFFFF)
    val HairlineEmerald = Color(0x7A10B981)

    val TextPrimary = Color(0xFFF5F5F5)
    val TextSubtitle = Color(0xFFC2CBC7)
    val TextSecondary = Color(0xFFA6A6A6)
    val TextMuted = Color(0xFF868686)

    val EmeraldBright = Color(0xFF6EE7B7)
    val Emerald1 = Color(0xFF34D399)
    val Emerald2 = Color(0xFF10B981)
    val Emerald3 = Color(0xFF0D9488)
    val EmeraldGlow = Color(0x3610B981)
    val OnAccent = Color(0xFF06150F)

    val Positive = Color(0xFF86E3B5)
    val PillPositiveTop = Color(0xDC183227)
    val PillPositiveBot = Color(0xD20B1913)
    val PillPositiveBorder = Color(0x6634D399)

    val Warning = Color(0xFFF4C983)
    val WarningTint = Color(0x22F4C983)
    val WarningBorder = Color(0x5CF4C983)

    val Danger = Color(0xFFFF8585)
    val DangerTint = Color(0x1AFF5A5A)
    val DangerBorder = Color(0x5CFF5A5A)

    val AccentBrush = Brush.linearGradient(
        colors = listOf(Emerald1, Emerald2, Emerald3),
    )

    val KeyBtnBrush = Brush.verticalGradient(
        colors = listOf(KeyBtnTop, KeyBtnMid, KeyBtnBot),
    )

    val GlassCardSheen = Brush.verticalGradient(
        colors = listOf(
            Color(0x12FFFFFF),
            Color(0x04FFFFFF),
            Color.Transparent,
        ),
    )

    val GlassCardActiveSheen = Brush.verticalGradient(
        colors = listOf(
            Color(0x1C34D399),
            Color(0x0710B981),
            Color.Transparent,
        ),
    )

    val AccentBorderBrush = Brush.linearGradient(
        colors = listOf(
            Color(0xCC6EE7B7),
            Color(0x9910B981),
            Color(0x660D9488),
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
        fontSize = 23.sp,
        lineHeight = 29.sp,
        letterSpacing = (-0.45).sp,
        color = GhostColors.TextPrimary,
    ),
    titleMedium = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
        letterSpacing = (-0.15).sp,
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
        fontSize = 13.5.sp,
        lineHeight = 20.sp,
        color = GhostColors.TextSubtitle,
    ),
    bodySmall = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.Normal,
        fontSize = 12.5.sp,
        lineHeight = 18.sp,
        color = GhostColors.TextSecondary,
    ),
    labelLarge = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.SemiBold,
        fontSize = 13.5.sp,
        lineHeight = 18.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = OnestFamily,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.1.sp,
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
