package com.artapa.ghostdpi.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.artapa.ghostdpi.ui.theme.GhostColors
import com.artapa.ghostdpi.ui.theme.OnestFamily

private val AnimSpec = tween<Color>(durationMillis = 160, easing = FastOutSlowInEasing)

@Composable
fun ObsidianCard(
    modifier: Modifier = Modifier,
    highlighted: Boolean = false,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(18.dp)
    val bg by animateColorAsState(
        targetValue = if (highlighted) GhostColors.WellActive else GhostColors.Surface2,
        animationSpec = AnimSpec,
        label = "cardBg",
    )
    val accentAlpha by animateFloatAsState(
        targetValue = if (highlighted) 1f else 0f,
        animationSpec = tween(durationMillis = 160, easing = FastOutSlowInEasing),
        label = "cardBorderAlpha",
    )
    val borderBrush: Brush = if (accentAlpha > 0.01f) {
        Brush.linearGradient(
            colors = listOf(
                Color(0xFF34D399).copy(alpha = 0.85f * accentAlpha + 0.08f * (1f - accentAlpha)),
                Color(0xFF10B981).copy(alpha = 0.60f * accentAlpha + 0.08f * (1f - accentAlpha)),
                Color(0xFF0D9488).copy(alpha = 0.35f * accentAlpha + 0.08f * (1f - accentAlpha)),
            ),
        )
    } else {
        SolidColor(GhostColors.HairlineSoft)
    }

    val baseModifier = modifier
        .fillMaxWidth()
        .clip(shape)
        .background(bg, shape)
        .border(1.dp, borderBrush, shape)
        .let { m -> if (onClick != null) m.clickable(onClick = onClick) else m }
        .padding(contentPadding)

    Column(modifier = baseModifier, content = content)
}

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
    val bgModifier = if (enabled) {
        Modifier.background(GhostColors.AccentBrush, shape)
    } else {
        Modifier.background(GhostColors.WellBg, shape)
    }
    Row(
        modifier = modifier
            .height(48.dp)
            .clip(shape)
            .then(bgModifier)
            .clickable(enabled = enabled && !loading, onClick = onClick)
            .padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        if (loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(18.dp),
                strokeWidth = 2.dp,
                color = GhostColors.OnAccent,
            )
            Spacer(Modifier.width(10.dp))
        } else if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (enabled) GhostColors.OnAccent else GhostColors.TextMuted,
                modifier = Modifier.size(18.dp),
            )
            Spacer(Modifier.width(8.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge,
            color = if (enabled) GhostColors.OnAccent else GhostColors.TextMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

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
    val shape = RoundedCornerShape(12.dp)
    val bg = if (danger) GhostColors.DangerTint else GhostColors.WellBg
    val border = if (danger) GhostColors.DangerBorder else GhostColors.HairlineSoft
    val fg = when {
        !enabled -> GhostColors.TextMuted
        danger -> GhostColors.Danger
        else -> GhostColors.TextPrimary
    }

    Row(
        modifier = modifier
            .height(44.dp)
            .clip(shape)
            .background(bg, shape)
            .border(1.dp, border, shape)
            .clickable(enabled = enabled && !loading, onClick = onClick)
            .padding(horizontal = 16.dp),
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

@Composable
fun StatusPill(
    text: String,
    tone: String = "neutral",
    modifier: Modifier = Modifier,
) {
    val (bg, border, fg, dot) = when (tone) {
        "positive" -> Quad(
            Color(0x1C10B981),
            Color(0x6634D399),
            GhostColors.Positive,
            GhostColors.Emerald1,
        )
        "warning" -> Quad(
            GhostColors.WarningTint,
            GhostColors.WarningBorder,
            GhostColors.Warning,
            GhostColors.Warning,
        )
        "danger" -> Quad(
            GhostColors.DangerTint,
            GhostColors.DangerBorder,
            GhostColors.Danger,
            GhostColors.Danger,
        )
        else -> Quad(
            GhostColors.WellBg,
            GhostColors.HairlineSoft,
            GhostColors.TextSecondary,
            GhostColors.TextMuted,
        )
    }
    Row(
        modifier = modifier
            .clip(CircleShape)
            .background(bg, CircleShape)
            .border(1.dp, border, CircleShape)
            .padding(horizontal = 10.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(6.dp)
                .clip(CircleShape)
                .background(dot),
        )
        Spacer(Modifier.width(6.dp))
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium,
            color = fg,
            maxLines = 1,
        )
    }
}

private data class Quad<A, B, C, D>(val a: A, val b: B, val c: C, val d: D)

@Composable
fun FilterPill(
    text: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val bg by animateColorAsState(
        targetValue = if (selected) GhostColors.WellActive else GhostColors.WellBg,
        animationSpec = AnimSpec,
        label = "pillBg",
    )
    val fg by animateColorAsState(
        targetValue = if (selected) GhostColors.Positive else GhostColors.TextSecondary,
        animationSpec = AnimSpec,
        label = "pillFg",
    )
    val borderBrush: Brush = if (selected) {
        GhostColors.AccentBorderBrush
    } else {
        SolidColor(GhostColors.HairlineSoft)
    }

    Box(
        modifier = modifier
            .clip(CircleShape)
            .background(bg, CircleShape)
            .border(1.dp, borderBrush, CircleShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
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
        targetValue = if (focused) GhostColors.Emerald2 else GhostColors.HairlineSoft,
        animationSpec = AnimSpec,
        label = "fieldBorder",
    )
    Box(
        modifier = modifier
            .height(44.dp)
            .clip(shape)
            .background(GhostColors.WellBg, shape)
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
    val (bg, border, titleColor) = when (tone) {
        "danger" -> Triple(GhostColors.DangerTint, GhostColors.DangerBorder, GhostColors.Danger)
        else -> Triple(GhostColors.WarningTint, GhostColors.WarningBorder, GhostColors.Warning)
    }
    Surface(
        color = bg,
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, border),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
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
}
