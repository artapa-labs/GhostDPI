package com.artapa.ghostdpi.ui.components

import android.graphics.BlurMaskFilter
import android.graphics.Matrix
import android.graphics.Paint as AndroidPaint
import android.graphics.SweepGradient
import android.provider.Settings
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shader
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.artapa.ghostdpi.ui.theme.GhostColors
import com.artapa.ghostdpi.ui.theme.OnestFamily
import kotlin.math.PI
import kotlin.math.sin

private val ColorAnimSpec = tween<Color>(durationMillis = 160, easing = FastOutSlowInEasing)
private val PressAnimSpec = tween<Float>(durationMillis = 110, easing = FastOutSlowInEasing)

@Stable
class MotionClockState(
    val orbitDeg: State<Float>,
    val pulseLinear: State<Float>,
)

private val StaticMotionClock = MotionClockState(
    orbitDeg = mutableFloatStateOf(322f),
    pulseLinear = mutableFloatStateOf(0.22f),
)

val LocalMotionClock = compositionLocalOf { StaticMotionClock }

/**
 * Single synchronized animation clock shared by every orbiting emerald comet rim and breathing
 * LED dot. Exposes stable `State<Float>` holders read strictly inside Compose's Draw phase
 * (`Canvas` / `drawWithContent`), producing ZERO recompositions per frame while animating.
 */
@Composable
fun ProvideMotionClock(content: @Composable () -> Unit) {
    val context = LocalContext.current
    val animationsEnabled = remember(context) {
        runCatching {
            Settings.Global.getFloat(
                context.contentResolver,
                Settings.Global.ANIMATOR_DURATION_SCALE,
                1f,
            ) > 0.01f
        }.getOrDefault(true)
    }

    if (!animationsEnabled) {
        CompositionLocalProvider(LocalMotionClock provides StaticMotionClock, content = content)
        return
    }

    val infinite = rememberInfiniteTransition(label = "ghostMotionClock")
    val orbitState = infinite.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 4800, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "orbitDeg",
    )
    val pulseState = infinite.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 2400, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "pulseLinear",
    )
    val clock = remember(orbitState, pulseState) { MotionClockState(orbitState, pulseState) }
    CompositionLocalProvider(LocalMotionClock provides clock, content = content)
}

private val BrightCometColors = intArrayOf(
    Color(0x3810B981).toArgb(),
    Color(0x520D9488).toArgb(),
    Color(0xA610B981).toArgb(),
    Color(0xF234D399).toArgb(),
    Color(0xFFF2FFF9).toArgb(),
    Color(0xCC34D399).toArgb(),
    Color(0x4710B981).toArgb(),
    Color(0x3810B981).toArgb(),
)

private val SubtleCometColors = intArrayOf(
    Color(0x2410B981).toArgb(),
    Color(0x380D9488).toArgb(),
    Color(0x7A10B981).toArgb(),
    Color(0xCC34D399).toArgb(),
    Color(0xE8A7F3D0).toArgb(),
    Color(0x8A34D399).toArgb(),
    Color(0x3010B981).toArgb(),
    Color(0x2410B981).toArgb(),
)

private val CometStops = floatArrayOf(0.0f, 0.42f, 0.64f, 0.78f, 0.85f, 0.91f, 0.96f, 1.0f)

private fun createOrbitBrush(angleDeg: Float, bright: Boolean): Brush {
    val colors = if (bright) BrightCometColors else SubtleCometColors
    return object : ShaderBrush() {
        override fun createShader(size: Size): Shader {
            val cx = size.width * 0.5f
            val cy = size.height * 0.5f
            val shader = SweepGradient(cx, cy, colors, CometStops)
            val matrix = Matrix()
            matrix.setRotate(angleDeg, cx, cy)
            shader.setLocalMatrix(matrix)
            return shader
        }
    }
}

/**
 * Draws an orbiting emerald-to-teal comet stroke around a rounded rectangle or pill directly in
 * Compose's Draw phase (zero recompositions per frame).
 */
fun Modifier.orbitingEmeraldBorder(
    clock: MotionClockState,
    cornerRadius: Dp,
    strokeWidth: Dp = 1.25.dp,
    bright: Boolean = true,
    enabled: Boolean = true,
    fallbackColor: Color = GhostColors.HairlineSoft,
): Modifier = drawWithContent {
    drawContent()
    val sw = strokeWidth.toPx()
    val half = sw * 0.5f
    val cr = (cornerRadius.toPx() - half).coerceAtLeast(0f)
    val rectSize = Size((size.width - sw).coerceAtLeast(0f), (size.height - sw).coerceAtLeast(0f))
    if (enabled) {
        val brush = createOrbitBrush(clock.orbitDeg.value, bright)
        drawRoundRect(
            brush = brush,
            topLeft = Offset(half, half),
            size = rectSize,
            cornerRadius = CornerRadius(cr, cr),
            style = Stroke(width = sw),
        )
    } else {
        drawRoundRect(
            color = fallbackColor,
            topLeft = Offset(half, half),
            size = rectSize,
            cornerRadius = CornerRadius(cr, cr),
            style = Stroke(width = sw),
        )
    }
}

/**
 * Draws an orbiting emerald-to-teal comet ring around a circular medallion directly in Draw phase.
 */
fun Modifier.orbitingEmeraldCircleBorder(
    clock: MotionClockState,
    strokeWidth: Dp = 2.dp,
    enabled: Boolean = true,
): Modifier = drawWithContent {
    drawContent()
    val sw = strokeWidth.toPx()
    val radius = (size.minDimension - sw) * 0.5f
    val center = Offset(size.width * 0.5f, size.height * 0.5f)
    if (enabled) {
        drawCircle(
            brush = createOrbitBrush(clock.orbitDeg.value, bright = true),
            radius = radius,
            center = center,
            style = Stroke(width = sw),
        )
    } else {
        drawCircle(
            brush = Brush.linearGradient(
                colors = listOf(Color(0x52FFFFFF), Color(0x1EFFFFFF), Color(0x38FFFFFF)),
            ),
            radius = radius,
            center = center,
            style = Stroke(width = sw),
        )
    }
}

/**
 * Serene 2.4s breathing LED dot with soft concentric halo (draw-phase only, zero recompositions).
 */
@Composable
fun PulsingDot(
    color: Color,
    animated: Boolean = true,
    size: Dp = 8.dp,
    modifier: Modifier = Modifier,
) {
    val clock = LocalMotionClock.current
    Canvas(modifier = modifier.size(size + 4.dp)) {
        val pulse = if (animated) {
            (0.5 + 0.5 * sin(clock.pulseLinear.value * 2.0 * PI)).toFloat()
        } else {
            0.72f
        }
        val center = Offset(this.size.width * 0.5f, this.size.height * 0.5f)
        val coreR = size.toPx() * 0.42f
        val haloR = coreR * (1.45f + 0.55f * pulse)
        val haloAlpha = (0.14f + 0.24f * pulse).coerceIn(0f, 0.42f)
        val coreAlpha = (0.68f + 0.32f * pulse).coerceIn(0f, 1f)
        drawCircle(color = color.copy(alpha = haloAlpha), radius = haloR, center = center)
        drawCircle(color = color.copy(alpha = coreAlpha), radius = coreR, center = center)
    }
}

/**
 * Artapa translucent obsidian liquid-glass card:
 * lets the dotted world map and emerald ambient glow breathe softly behind the surface,
 * with a diffused full-height glass top sheen, crisp hairline rim, and centered bottom shimmer.
 */
@Composable
fun ObsidianCard(
    modifier: Modifier = Modifier,
    highlighted: Boolean = false,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(18.dp)
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (onClick != null && pressed) 0.985f else 1f,
        animationSpec = PressAnimSpec,
        label = "cardPressScale",
    )

    val bg by animateColorAsState(
        targetValue = if (highlighted) GhostColors.GlassCardActive else GhostColors.GlassCard,
        animationSpec = ColorAnimSpec,
        label = "cardBg",
    )
    val accentAlpha by animateFloatAsState(
        targetValue = if (highlighted) 1f else 0f,
        animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
        label = "cardBorderAlpha",
    )
    val borderBrush: Brush = if (accentAlpha > 0.01f) {
        Brush.linearGradient(
            colors = listOf(
                Color(0xFF6EE7B7).copy(alpha = 0.62f * accentAlpha + 0.11f * (1f - accentAlpha)),
                Color(0xFF10B981).copy(alpha = 0.45f * accentAlpha + 0.11f * (1f - accentAlpha)),
                Color(0xFF0D9488).copy(alpha = 0.36f * accentAlpha + 0.11f * (1f - accentAlpha)),
            ),
        )
    } else {
        Brush.verticalGradient(
            colors = listOf(
                Color(0x28FFFFFF),
                Color(0x14FFFFFF),
                Color(0x1CFFFFFF),
            ),
        )
    }
    val sheenBrush = if (highlighted) GhostColors.GlassCardActiveSheen else GhostColors.GlassCardSheen

    val baseModifier = modifier
        .fillMaxWidth()
        .graphicsLayer {
            scaleX = scale
            scaleY = scale
        }
        .clip(shape)
        .background(bg, shape)
        .background(sheenBrush, shape)
        .drawWithContent {
            drawContent()
            val lineW = size.width * 0.46f
            val left = (size.width - lineW) * 0.5f
            val y = size.height - 1.dp.toPx()
            drawLine(
                brush = Brush.horizontalGradient(
                    colors = listOf(
                        Color.Transparent,
                        if (highlighted) Color(0x5234D399) else Color(0x24FFFFFF),
                        Color.Transparent,
                    ),
                    startX = left,
                    endX = left + lineW,
                ),
                start = Offset(left, y),
                end = Offset(left + lineW, y),
                strokeWidth = 1.dp.toPx(),
            )
        }
        .border(1.dp, borderBrush, shape)
        .let { m ->
            if (onClick != null) {
                m.clickable(
                    interactionSource = interactionSource,
                    indication = null,
                    onClick = onClick,
                )
            } else {
                m
            }
        }
        .padding(contentPadding)

    Column(modifier = baseModifier, content = content)
}

/**
 * Artapa `.btn-silver` + `.btn-comet` dark liquid-glass primary button:
 * obsidian-glass fill, smoothly orbiting emerald-to-teal comet border, layered outer ambient halo,
 * crisp white label, and instant tactile press response (`scale(0.97f)`).
 */
@Composable
fun EmeraldPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    loading: Boolean = false,
    icon: ImageVector? = null,
) {
    val shape = RoundedCornerShape(14.dp)
    val clock = LocalMotionClock.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (enabled && pressed) 0.97f else 1f,
        animationSpec = PressAnimSpec,
        label = "primaryBtnScale",
    )

    val haloPaint = remember {
        AndroidPaint(AndroidPaint.ANTI_ALIAS_FLAG).apply {
            color = Color(0x4210B981).toArgb()
            style = AndroidPaint.Style.FILL
        }
    }

    Row(
        modifier = modifier
            .height(48.dp)
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .drawBehind {
                if (enabled) {
                    val blurPx = 11.dp.toPx()
                    haloPaint.maskFilter = BlurMaskFilter(blurPx, BlurMaskFilter.Blur.NORMAL)
                    val r = 14.dp.toPx()
                    drawIntoCanvas { canvas ->
                        canvas.nativeCanvas.drawRoundRect(
                            1.dp.toPx(),
                            2.dp.toPx(),
                            size.width - 1.dp.toPx(),
                            size.height + 2.dp.toPx(),
                            r,
                            r,
                            haloPaint,
                        )
                    }
                }
            }
            .clip(shape)
            .background(if (enabled) GhostColors.KeyBtnBrush else SolidColor(GhostColors.WellBg), shape)
            .background(
                brush = Brush.verticalGradient(
                    colors = listOf(
                        Color(if (enabled) 0x16FFFFFF else 0x06FFFFFF),
                        Color.Transparent,
                    ),
                ),
                shape = shape,
            )
            .orbitingEmeraldBorder(
                clock = clock,
                cornerRadius = 14.dp,
                strokeWidth = 1.25.dp,
                bright = true,
                enabled = enabled,
            )
            .clickable(
                enabled = enabled && !loading,
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        if (loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(18.dp),
                strokeWidth = 2.dp,
                color = GhostColors.Emerald1,
            )
            Spacer(Modifier.width(10.dp))
        } else if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (enabled) GhostColors.Emerald1 else GhostColors.TextMuted,
                modifier = Modifier.size(18.dp),
            )
            Spacer(Modifier.width(8.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge,
            color = if (enabled) Color.White else GhostColors.TextMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Translucent obsidian liquid-glass secondary / danger action button with instant tactile press.
 */
@Composable
fun QuietActionButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    danger: Boolean = false,
    loading: Boolean = false,
    icon: ImageVector? = null,
) {
    val shape = RoundedCornerShape(13.dp)
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (enabled && pressed) 0.97f else 1f,
        animationSpec = PressAnimSpec,
        label = "quietBtnScale",
    )

    val bg = when {
        danger -> Brush.verticalGradient(listOf(Color(0xEB221012), Color(0xE614090B)))
        pressed -> Brush.verticalGradient(listOf(GhostColors.WellHover, GhostColors.WellBg))
        else -> Brush.verticalGradient(listOf(Color(0xDC171D1B), Color(0xD40E1211)))
    }
    val borderBrush: Brush = if (danger) {
        SolidColor(GhostColors.DangerBorder)
    } else {
        Brush.verticalGradient(listOf(Color(0x2CFFFFFF), Color(0x14FFFFFF)))
    }
    val fg = when {
        !enabled -> GhostColors.TextMuted
        danger -> GhostColors.Danger
        else -> GhostColors.TextPrimary
    }

    Row(
        modifier = modifier
            .height(44.dp)
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .clip(shape)
            .background(bg, shape)
            .border(1.dp, borderBrush, shape)
            .clickable(
                enabled = enabled && !loading,
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        if (loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(16.dp),
                strokeWidth = 2.dp,
                color = fg,
            )
            Spacer(Modifier.width(8.dp))
        } else if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = fg,
                modifier = Modifier.size(17.dp),
            )
            Spacer(Modifier.width(8.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium),
            color = fg,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Translucent liquid-glass status pill with a serene breathing LED dot.
 */
@Composable
fun StatusPill(
    text: String,
    tone: String = "neutral",
    modifier: Modifier = Modifier,
) {
    val (bgBrush, border, fg, dot, pulseDot) = when (tone) {
        "positive" -> Quint(
            Brush.verticalGradient(listOf(GhostColors.PillPositiveTop, GhostColors.PillPositiveBot)),
            GhostColors.PillPositiveBorder,
            GhostColors.Positive,
            GhostColors.Emerald1,
            true,
        )
        "warning" -> Quint(
            Brush.verticalGradient(listOf(Color(0x2CF4C983), Color(0x16F4C983))),
            GhostColors.WarningBorder,
            GhostColors.Warning,
            GhostColors.Warning,
            true,
        )
        "danger" -> Quint(
            Brush.verticalGradient(listOf(Color(0x2CFF5A5A), Color(0x16FF5A5A))),
            GhostColors.DangerBorder,
            GhostColors.Danger,
            GhostColors.Danger,
            true,
        )
        else -> Quint(
            Brush.verticalGradient(listOf(Color(0xCC161B19), Color(0xC40D1110))),
            GhostColors.HairlineSoft,
            GhostColors.TextSecondary,
            GhostColors.TextMuted,
            false,
        )
    }
    Row(
        modifier = modifier
            .clip(CircleShape)
            .background(bgBrush, CircleShape)
            .border(1.dp, border, CircleShape)
            .padding(horizontal = 11.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        PulsingDot(color = dot, animated = pulseDot, size = 6.5.dp)
        Spacer(Modifier.width(5.dp))
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium,
            color = fg,
            maxLines = 1,
        )
    }
}

private data class Quint<A, B, C, D, E>(val a: A, val b: B, val c: C, val d: D, val e: E)

/**
 * Liquid-glass emerald summary banner with pulsing LED dot (matching Desktop's DNS race banner).
 */
@Composable
fun GlassStatusBanner(
    text: String,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(
                Brush.verticalGradient(listOf(GhostColors.PillPositiveTop, GhostColors.PillPositiveBot)),
                shape,
            )
            .border(1.dp, GhostColors.PillPositiveBorder, shape)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        PulsingDot(color = GhostColors.Emerald1, animated = true, size = 7.dp)
        Spacer(Modifier.width(8.dp))
        Text(
            text = text,
            style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.Medium),
            color = GhostColors.Positive,
        )
    }
}

/**
 * Zero-shift liquid-glass filter pill:
 * reserves exact SemiBold width via an invisible sizer so toggling active state never shifts
 * neighboring pills, framed with an orbiting emerald comet rim when selected.
 */
@Composable
fun FilterPill(
    text: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val clock = LocalMotionClock.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (pressed) 0.96f else 1f,
        animationSpec = PressAnimSpec,
        label = "filterPillScale",
    )

    val bg by animateColorAsState(
        targetValue = if (selected) GhostColors.WellActive else Color(0xBA111514),
        animationSpec = ColorAnimSpec,
        label = "pillBg",
    )
    val fg by animateColorAsState(
        targetValue = if (selected) Color.White else GhostColors.TextSecondary,
        animationSpec = ColorAnimSpec,
        label = "pillFg",
    )

    Box(
        modifier = modifier
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .clip(CircleShape)
            .background(bg, CircleShape)
            .orbitingEmeraldBorder(
                clock = clock,
                cornerRadius = 50.dp,
                strokeWidth = 1.1.dp,
                bright = false,
                enabled = selected,
                fallbackColor = GhostColors.HairlineSoft,
            )
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 14.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
            maxLines = 1,
            modifier = Modifier.alpha(0f),
        )
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            ),
            color = fg,
            maxLines = 1,
        )
    }
}

@Composable
fun ObsidianTextField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    mono: Boolean = false,
) {
    val shape = RoundedCornerShape(12.dp)
    var focused by remember { mutableStateOf(false) }
    val borderColor by animateColorAsState(
        targetValue = if (focused) GhostColors.Emerald1 else GhostColors.HairlineSoft,
        animationSpec = ColorAnimSpec,
        label = "fieldBorder",
    )
    Box(
        modifier = modifier
            .height(46.dp)
            .clip(shape)
            .background(Color(0xCC0D1110), shape)
            .border(1.dp, borderColor, shape)
            .padding(horizontal = 14.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        if (value.isEmpty()) {
            Text(
                text = placeholder,
                style = TextStyle(
                    fontFamily = if (mono) FontFamily.Monospace else OnestFamily,
                    fontSize = 13.5.sp,
                    color = GhostColors.TextMuted,
                ),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            cursorBrush = SolidColor(GhostColors.Emerald1),
            textStyle = TextStyle(
                fontFamily = if (mono) FontFamily.Monospace else OnestFamily,
                fontSize = 13.5.sp,
                color = GhostColors.TextPrimary,
            ),
            modifier = Modifier
                .fillMaxWidth()
                .onFocusChanged { focused = it.isFocused },
        )
    }
}

@Composable
fun ToggleSettingRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall,
                color = GhostColors.TextPrimary,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = GhostColors.TextSecondary,
            )
        }
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(
                checkedThumbColor = GhostColors.OnAccent,
                checkedTrackColor = GhostColors.Emerald2,
                uncheckedThumbColor = GhostColors.TextSecondary,
                uncheckedTrackColor = GhostColors.WellBg,
                uncheckedBorderColor = GhostColors.HairlineStrong,
            ),
        )
    }
}

@Composable
fun BannerAlert(
    title: String,
    body: String,
    tone: String = "warning",
    actionText: String? = null,
    onAction: (() -> Unit)? = null,
) {
    val shape = RoundedCornerShape(16.dp)
    val (bgBrush, border, titleColor) = when (tone) {
        "danger" -> Triple(
            Brush.verticalGradient(listOf(Color(0x28FF5A5A), Color(0x16140909))),
            GhostColors.DangerBorder,
            GhostColors.Danger,
        )
        else -> Triple(
            Brush.verticalGradient(listOf(Color(0x2AF4C983), Color(0x18141008))),
            GhostColors.WarningBorder,
            GhostColors.Warning,
        )
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(bgBrush, shape)
            .border(1.dp, border, shape)
            .padding(14.dp),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
            color = titleColor,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = body,
            style = MaterialTheme.typography.bodySmall,
            color = GhostColors.TextPrimary,
        )
        if (actionText != null && onAction != null) {
            Spacer(Modifier.height(10.dp))
            QuietActionButton(
                text = actionText,
                onClick = onAction,
            )
        }
    }
}
