package com.lumevo.labelstudio.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/** The desktop app's palette (src/app/theme.rs), so both apps look the same. */
@Immutable
data class Palette(
    val panel: Color,
    val raised: Color,
    val border: Color,
    val text: Color,
    val muted: Color,
    val accent: Color,
    /** Behind white text: dark enough to read it, in both themes. */
    val accentFill: Color,
    val accentSoft: Color,
    val canvas: Color,
    val canvasDot: Color,
    val danger: Color,
    val success: Color,
    val warning: Color,
)

val Light = Palette(
    panel = Color(0xFFFFFFFF),
    raised = Color(0xFFF7F8FA),
    border = Color(0xFFE2E5EA),
    text = Color(0xFF1C2129),
    muted = Color(0xFF68707C),
    accent = Color(0xFF2F6AED),
    accentFill = Color(0xFF2F6AED),
    accentSoft = Color(0xFFE4ECFD),
    canvas = Color(0xFFE8EAEE),
    canvasDot = Color(0xFFD0D4DB),
    danger = Color(0xFFD63333),
    success = Color(0xFF188C54),
    warning = Color(0xFFC47A08),
)

val Dark = Palette(
    panel = Color(0xFF212429),
    raised = Color(0xFF292D33),
    border = Color(0xFF343941),
    text = Color(0xFFE6E9ED),
    muted = Color(0xFF969DA7),
    accent = Color(0xFF5C8CFF),
    accentFill = Color(0xFF3B6EE8),
    accentSoft = Color(0xFF263452),
    canvas = Color(0xFF131518),
    canvasDot = Color(0xFF2C3037),
    danger = Color(0xFFFF6B6B),
    success = Color(0xFF4CC884),
    warning = Color(0xFFF0AC3C),
)

val LocalPalette = staticCompositionLocalOf { Light }

val pal: Palette
    @Composable get() = LocalPalette.current

@Composable
fun LabelStudioTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val p = if (dark) Dark else Light
    val base = if (dark) darkColorScheme() else lightColorScheme()
    val scheme = base.copy(
        primary = p.accent,
        onPrimary = Color.White,
        primaryContainer = p.accentSoft,
        onPrimaryContainer = p.accent,
        secondary = p.accent,
        secondaryContainer = p.accentSoft,
        onSecondaryContainer = p.accent,
        background = p.raised,
        onBackground = p.text,
        surface = p.panel,
        onSurface = p.text,
        surfaceVariant = p.raised,
        onSurfaceVariant = p.muted,
        surfaceContainerLowest = p.panel,
        surfaceContainerLow = p.panel,
        surfaceContainer = p.panel,
        surfaceContainerHigh = p.raised,
        surfaceContainerHighest = p.raised,
        surfaceTint = Color.Transparent,
        outline = p.border,
        outlineVariant = p.border,
        error = p.danger,
    )
    val shapes = Shapes(
        extraSmall = RoundedCornerShape(6.dp),
        small = RoundedCornerShape(8.dp),
        medium = RoundedCornerShape(10.dp),
        large = RoundedCornerShape(14.dp),
        extraLarge = RoundedCornerShape(20.dp),
    )
    CompositionLocalProvider(LocalPalette provides p) {
        MaterialTheme(colorScheme = scheme, shapes = shapes, content = content)
    }
}
