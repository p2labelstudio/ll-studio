package com.lumevo.labelstudio.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

@Composable
fun Ic(@DrawableRes id: Int, contentDescription: String?, modifier: Modifier = Modifier, tint: Color = Color.Unspecified) {
    Icon(
        painterResource(id),
        contentDescription,
        modifier.size(20.dp),
        tint = if (tint == Color.Unspecified) androidx.compose.material3.LocalContentColor.current else tint,
    )
}

/** Wraps any control with a tooltip shown on long-press (and mouse hover). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Tip(text: String, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(text) } },
        state = rememberTooltipState(),
        content = content,
    )
}

/** Icon button with a tooltip; [on] shows it highlighted. */
@Composable
fun IconAction(
    @DrawableRes icon: Int,
    label: String,
    enabled: Boolean = true,
    on: Boolean = false,
    tint: Color = Color.Unspecified,
    onClick: () -> Unit,
) {
    Tip(label) {
        IconButton(
            onClick = onClick,
            enabled = enabled,
            colors = if (on) {
                IconButtonDefaults.iconButtonColors(containerColor = pal.accentSoft, contentColor = pal.accent)
            } else {
                IconButtonDefaults.iconButtonColors()
            },
        ) { Ic(icon, label, tint = tint) }
    }
}

@Composable
fun Chip(text: String, color: Color, modifier: Modifier = Modifier) {
    Text(
        text,
        color = color,
        fontSize = 11.sp,
        fontWeight = FontWeight.Medium,
        modifier = modifier
            .clip(RoundedCornerShape(50))
            .background(color.copy(alpha = 0.13f))
            .padding(horizontal = 8.dp, vertical = 2.dp),
    )
}

@Composable
fun SectionTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        T(text).uppercase(),
        style = MaterialTheme.typography.labelSmall,
        color = pal.muted,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.6.sp,
        modifier = modifier.padding(top = 14.dp, bottom = 6.dp),
    )
}

/** A rounded panel in the raised colour, like the desktop's cards. */
@Composable
fun Panel(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Box(
        modifier
            .clip(RoundedCornerShape(12.dp))
            .background(pal.panel)
            .border(1.dp, pal.border, RoundedCornerShape(12.dp)),
    ) { content() }
}

/** A text size in points, as on the PC; labels keep it in millimetres. */
@Composable
fun PointStepper(mm: Float, most: Int, onChange: (Float) -> Unit) =
    Stepper((mm * 72f / 25.4f * 2).roundToInt().coerceAtLeast(3), 3..most * 2, "text size", halves = true) { onChange(it / 2f * 25.4f / 72f) }

/** A − value + stepper. */
@Composable
fun Stepper(
    value: Int,
    range: IntRange,
    label: String,
    suffix: String = "",
    /** The value counts half points: 17 reads and is typed as 8.5 pt. */
    halves: Boolean = false,
    /** The value counts tenths of a millimetre: 5 reads and is typed as 0.5 mm. */
    tenths: Boolean = false,
    onChange: (Int) -> Unit,
) {
    val parts = if (halves) 2 else if (tenths) 10 else 1
    val unit = if (halves) " pt" else if (tenths) " mm" else suffix
    fun shown(v: Int) = if (parts == 1) "$v" else num(v / parts.toFloat())
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        IconAction(com.lumevo.labelstudio.R.drawable.ic_minus, "Less $label", enabled = value > range.first) {
            onChange((value - 1).coerceIn(range))
        }
        // Tap the number to type one (500 is a long way by plus).
        var typing by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(false) }
        Text(
            shown(value) + unit,
            fontWeight = FontWeight.SemiBold,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            modifier = Modifier.minimumInteractiveComponentSize().widthIn(min = if (parts > 1) 72.dp else 52.dp).clip(RoundedCornerShape(8.dp)).border(1.dp, pal.border, RoundedCornerShape(8.dp))
                .clickable(onClickLabel = "Type the $label") { typing = true }.padding(vertical = 6.dp),
        )
        if (typing) {
            var text by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(shown(value)) }
            val typed = (if (parts > 1) text.trim().replace(',', '.').toFloatOrNull()?.let { (it * parts).roundToInt() } else text.trim().toIntOrNull())?.takeIf { it in range }
            androidx.compose.material3.AlertDialog(
                onDismissRequest = { typing = false },
                title = { Text(label.replaceFirstChar { it.uppercase() }) },
                text = {
                    androidx.compose.material3.OutlinedTextField(
                        text, { text = it }, singleLine = true, isError = typed == null,
                        supportingText = { Text("${shown(range.first)} – ${shown(range.last)}" + if (parts > 1) unit else "") },
                        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = if (parts > 1) androidx.compose.ui.text.input.KeyboardType.Decimal else androidx.compose.ui.text.input.KeyboardType.Number),
                    )
                },
                confirmButton = { androidx.compose.material3.TextButton({ typed?.let(onChange); typing = false }, enabled = typed != null) { Text(T("Set")) } },
                dismissButton = { androidx.compose.material3.TextButton({ typing = false }) { Text(T("Cancel")) } },
            )
        }
        IconAction(com.lumevo.labelstudio.R.drawable.ic_plus, "More $label", enabled = value < range.last) {
            onChange((value + 1).coerceIn(range))
        }
    }
}

@Composable
fun RowScope.Grow() = Spacer(Modifier.weight(1f))
