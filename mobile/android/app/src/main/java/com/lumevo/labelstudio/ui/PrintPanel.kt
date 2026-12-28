package com.lumevo.labelstudio.ui

import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.LabelInfo
import org.json.JSONObject
import kotlin.math.roundToInt

/** How dark a darkness level prints, in words. */
private fun darknessWord(v: Int) = when {
    v <= 4 -> "Light"
    v <= 8 -> "Normal"
    v <= 12 -> "Dark"
    else -> "Darkest"
}

private fun mm(v: Float) = Units.length(v)

/** A titled group of print settings; `summary` shows while it is folded. */
@Composable
private fun PrintCard(
    title: String,
    icon: Int,
    summary: String? = null,
    open: Boolean = true,
    onToggle: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(pal.panel).border(1.dp, pal.border, RoundedCornerShape(12.dp)),
    ) {
        Row(
            Modifier.fillMaxWidth()
                .then(if (onToggle != null) Modifier.clickable(onClickLabel = if (open) "Fold" else "Show", onClick = onToggle) else Modifier)
                .padding(start = 12.dp, end = 8.dp, top = 8.dp, bottom = if (open) 2.dp else 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Ic(icon, null, Modifier.size(16.dp), tint = pal.accent)
            Spacer(Modifier.width(8.dp))
            Text(T(title), fontWeight = FontWeight.SemiBold, style = MaterialTheme.typography.titleSmall)
            Spacer(Modifier.width(8.dp))
            if (!open && summary != null) {
                Text(summary, color = pal.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            } else {
                Spacer(Modifier.weight(1f))
            }
            if (onToggle != null) Ic(if (open) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down, null, Modifier.size(18.dp), tint = pal.muted)
        }
        AnimatedVisibility(open) {
            Column(Modifier.padding(start = 12.dp, end = 8.dp, bottom = 8.dp), content = content)
        }
    }
}

/** One setting: its name and a short explanation, the control on the right. */
@Composable
private fun SettingRow(title: String, hint: String?, modifier: Modifier = Modifier, control: @Composable () -> Unit) {
    Row(modifier.fillMaxWidth().padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(T(title), style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
            if (hint != null) Text(hint, color = pal.muted, style = MaterialTheme.typography.bodySmall)
        }
        control()
    }
}

/**
 * − value + with any text for the value ("10 · Dark", "Auto", "3 mm"); tapping the value
 * types one when `typed` is given.
 */
@Composable
private fun ValueStepper(
    text: String,
    label: String,
    canLess: Boolean,
    canMore: Boolean,
    onLess: () -> Unit,
    onMore: () -> Unit,
    typed: Pair<String, (String) -> Boolean>? = null,
) {
    var typing by remember { mutableStateOf(false) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconAction(R.drawable.ic_minus, "Less $label", enabled = canLess, onClick = onLess)
        Text(
            text,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
            maxLines = 1,
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.widthIn(min = 76.dp).clip(RoundedCornerShape(8.dp)).border(1.dp, pal.border, RoundedCornerShape(8.dp))
                .clickable(enabled = typed != null, onClickLabel = "Type the $label") { typing = true }
                .padding(horizontal = 6.dp, vertical = 6.dp),
        )
        IconAction(R.drawable.ic_plus, "More $label", enabled = canMore, onClick = onMore)
    }
    if (typing && typed != null) {
        var value by remember { mutableStateOf(typed.first) }
        AlertDialog(
            onDismissRequest = { typing = false },
            title = { Text(label.replaceFirstChar { it.uppercase() }) },
            text = { OutlinedTextField(value, { value = it }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal)) },
            confirmButton = { TextButton({ if (typed.second(value)) typing = false }) { Text(T("Set")) } },
            dismissButton = { TextButton({ typing = false }) { Text(T("Cancel")) } },
        )
    }
}

/**
 * The print screen's settings, all on the page (no hidden sheet): what to print and how
 * many copies, how dark and fast, and the paper and position. The Print button stays in
 * view below them and says the total.
 */
@Composable
fun PrintPanel(s: AppState, info: LabelInfo, beside: Boolean = false) {
    // On a roll with labels side by side a page is a row of them.
    val unit = if (info.columns * info.rows > 1) "row" else if (info.dataName != null) "record" else "label"
    val p = s.printer
    // The settings scroll; the label stays in view above them.
    val tall = LocalConfiguration.current.screenHeightDp
    var paperOpen by rememberSaveable { mutableStateOf(false) }
    var exportOpen by rememberSaveable { mutableStateOf(false) }
    // `beside` the label (a phone lying down) it has the whole height.
    Column(Modifier.fillMaxWidth().then(if (beside) Modifier.fillMaxHeight() else Modifier).background(pal.raised)) {
        Column(
            Modifier.fillMaxWidth().then(if (beside) Modifier.weight(1f) else Modifier.heightIn(max = (tall * 0.42f).dp)).verticalScroll(rememberScrollState())
                .padding(horizontal = 10.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // ---------------- printer ----------------
            Row(
                Modifier.fillMaxWidth().tour(s, "printer").clip(RoundedCornerShape(12.dp)).background(pal.panel).border(1.dp, pal.border, RoundedCornerShape(12.dp))
                    .padding(start = 4.dp, end = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Tip("Choose or set up the printer") {
                    TextButton({ s.screen = Screen.Printers }, contentPadding = PaddingValues(horizontal = 8.dp)) {
                        Ic(if (p?.remote == true) R.drawable.ic_monitor else R.drawable.ic_printer, null, tint = if (p == null) pal.danger else pal.accent)
                        Spacer(Modifier.width(6.dp))
                        Text(p?.let { it.name + (it.via?.let { v -> " · via $v" } ?: "") } ?: T("Add a printer"), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                Spacer(Modifier.weight(1f))
                LinkStatus(s)
            }

            // ---------------- what to print ----------------
            PrintCard("What to print", R.drawable.ic_list_ordered) {
                if (info.pages > 1) {
                    Text(if (unit == "row") "Which rows (${info.columns * info.rows} labels each)" else if (info.dataName != null) "Which records (rows of your data)" else "Which labels of the series", color = pal.muted, style = MaterialTheme.typography.labelMedium)
                    Spacer(Modifier.height(4.dp))
                    Segments(listOf(Range.Current to T("This one"), Range.All to T("All") + " ${info.pages}", Range.From to T("Choose range")), s.range) {
                        s.range = it
                        if (it == Range.From && s.to < s.from) s.to = info.pages
                    }
                    when (s.range) {
                        Range.From -> Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(T("From"), color = pal.muted)
                            Stepper(s.from.coerceIn(1, info.pages), 1..info.pages, "first $unit") { s.from = it; if (s.to < it) s.to = it }
                            Grow()
                            Text(T("to"), color = pal.muted)
                            Stepper(s.to.coerceIn(s.from, info.pages), s.from..info.pages, "last $unit") { s.to = it }
                        }
                        Range.Current -> SettingRow("Then move to the next $unit", "Print them one by one", Modifier.toggleable(s.advance, role = Role.Switch) { s.advance = it }) {
                            Switch(s.advance, null, Modifier.height(36.dp))
                        }
                        Range.All -> {}
                    }
                    Spacer(Modifier.height(4.dp))
                }
                SettingRow(if (info.pages > 1) "Copies of each $unit" else "Copies", "Identical prints of the same $unit") {
                    Stepper(s.copies, 1..999, "copies") { s.copies = it }
                }
            }

            // ---------------- asked at print ({{ask:Name}} fields) ----------------
            LaunchedEffect(info) { s.loadAsks() }
            if (s.asks.isNotEmpty()) {
                PrintCard("Asked at print", R.drawable.ic_type) {
                    s.asks.forEach { (name, default) ->
                        OutlinedTextField(
                            s.answers[name] ?: default, { s.answers[name] = it },
                            Modifier.fillMaxWidth(), label = { Text(name) }, singleLine = true,
                            placeholder = if (default.isNotEmpty()) ({ Text(default) }) else null,
                        )
                    }
                    Text("Printed on every label of this run", color = pal.muted, style = MaterialTheme.typography.labelMedium)
                }
            }

            // ---------------- quality ----------------
            PrintCard("Print quality", R.drawable.ic_sun) {
                val dark = info.darkness.coerceIn(1, 15)
                SettingRow("Darkness", "Print-head heat: higher is darker") {
                    ValueStepper(
                        "$dark · ${darknessWord(dark)}", "darkness", dark > 1, dark < 15,
                        { s.updateLabel(JSONObject().put("darkness", dark - 1)) },
                        { s.updateLabel(JSONObject().put("darkness", dark + 1)) },
                        "$dark" to { t -> t.trim().toIntOrNull()?.takeIf { it in 1..15 }?.let { s.updateLabel(JSONObject().put("darkness", it)); true } ?: false },
                    )
                }
                SettingRow("Speed", "Slower prints crisper") {
                    ValueStepper(
                        if (s.speed == 0) T("Auto") else "${s.speed} in/s", "speed", s.speed > 0, s.speed < 8,
                        { s.setPrintSpeed(s.speed - 1) }, { s.setPrintSpeed(s.speed + 1) },
                    )
                }
            }

            // ---------------- paper and position ----------------
            val rotation = if (s.rotate < 0) "Auto" else "${s.rotate}°"
            val offsets = " · offset ${mm(info.offsetX)}, ${mm(info.offsetY)}" + if (info.flip) " · upside down" else ""
            PrintCard(
                "Paper and position", R.drawable.ic_ruler,
                summary = "Gap ${mm(info.gap)} · $rotation$offsets",
                open = paperOpen, onToggle = { paperOpen = !paperOpen },
            ) {
                Text(T("Orientation"), color = pal.muted, style = MaterialTheme.typography.labelMedium)
                Spacer(Modifier.height(4.dp))
                Segments(listOf(-1 to T("Auto"), 0 to "0°", 90 to "90°", 180 to "180°", 270 to "270°"), s.rotate) { s.setPrintRotate(it) }
                Spacer(Modifier.height(4.dp))
                SettingRow("Gap between labels", "Blank space between labels") {
                    val g = info.gap
                    ValueStepper(
                        mm(g), "gap", g > 0f, g < 20f,
                        { s.updateLabel(JSONObject().put("gap", (g - 0.5f).coerceAtLeast(0f).toDouble())) },
                        { s.updateLabel(JSONObject().put("gap", (g + 0.5f).coerceAtMost(20f).toDouble())) },
                        Units.number(g) to { t -> Units.parse(t)?.takeIf { it in 0f..20f }?.let { s.updateLabel(JSONObject().put("gap", it.toDouble())); true } ?: false },
                    )
                }
                // Where this label sits on its stock: saved with the label, so it prints the
                // same on any printer (a printer's own correction is in its settings).
                @Composable
                fun offset(title: String, hint: String, key: String, v: Float) = SettingRow(title, hint) {
                    val set = { x: Float -> s.updateLabel(JSONObject().put(key, x.coerceIn(-10f, 10f).toDouble())) }
                    ValueStepper(
                        mm(v), title.lowercase(), v > -10f, v < 10f,
                        { set(((v - 0.5f) * 2).roundToInt() / 2f) }, { set(((v + 0.5f) * 2).roundToInt() / 2f) },
                        Units.number(v) to { t -> Units.parse(t)?.takeIf { it in -10f..10f }?.let { set(it); true } ?: false },
                    )
                }
                offset("Move right", "Shifts the print across (− is left)", "offset_x", info.offsetX)
                offset("Move down", "Shifts the print along (− is up)", "offset_y", info.offsetY)
                SettingRow("Upside down", "Stock loaded the other way round", Modifier.toggleable(info.flip, role = Role.Switch) { s.updateLabel(JSONObject().put("flip", it)) }) {
                    Switch(info.flip, null, Modifier.height(36.dp))
                }
                Text("These belong to this label and are saved with it. A printer that always prints a little off has its own correction under Settings > Printers.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                Tip("Prints a numbered ruler to check position and width") {
                    TextButton({ s.print(alignment = true) }, enabled = p != null && !s.printing, contentPadding = PaddingValues(horizontal = 0.dp)) {
                        Ic(R.drawable.ic_ruler, null, Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Print an alignment sheet")
                    }
                }
            }

            // ---------------- export ----------------
            PrintCard(
                "Export", R.drawable.ic_download,
                summary = "PDF, PNG or JPG to share or save",
                open = exportOpen, onToggle = { exportOpen = !exportOpen },
            ) {
                Text("The ${unit}s chosen above, instead of printing: a PDF at the real size, or 300 dpi pictures (one per $unit).", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((kind, label) in listOf("pdf" to "PDF", "png" to "PNG", "jpg" to "JPG")) {
                        androidx.compose.material3.OutlinedButton({ s.exportOpen(kind) }, enabled = !s.printing, modifier = Modifier.weight(1f)) {
                            Ic(if (kind == "pdf") R.drawable.ic_file_text else R.drawable.ic_image, null, Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(label)
                        }
                    }
                }
            }
        }

        // ---------------- print ----------------
        Column(Modifier.fillMaxWidth().background(pal.panel).padding(horizontal = 12.dp, vertical = 8.dp)) {
            var run by remember { mutableStateOf<Pair<Int, String?>>(1 to null) }
            LaunchedEffect(info, s.range, s.from, s.to, s.page) { run = s.labelsToPrint(info) }
            val (labels, problem) = run
            problem?.let { Text(it, color = pal.danger, modifier = Modifier.padding(bottom = 6.dp)) }
            // What may spoil the label. It never stops the print; a tap opens the object.
            var warnings by remember { mutableStateOf<List<AppState.Finding>>(emptyList()) }
            LaunchedEffect(info, s.range, s.from, s.to, s.page, s.answers.toMap(), s.printer) {
                // Not at every key of an answer being typed.
                kotlinx.coroutines.delay(250)
                warnings = s.checkLabel(info)
            }
            val stopped = warnings.any { it.stop }
            var all by remember(info.id) { mutableStateOf(false) }
            val many = warnings.size > 3 && !all
            // A long list scrolls, so the Print button stays in reach with large text too.
            Column(Modifier.heightIn(max = (tall * 0.2f).dp).verticalScroll(rememberScrollState())) { (if (many) warnings.take(2) else warnings).forEach { found ->
                val color = if (found.stop) pal.danger else pal.warning
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).clickable(onClickLabel = "Show it") { s.showObject(info, found.element, found.record) }.heightIn(min = 44.dp).padding(horizontal = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Ic(R.drawable.ic_alert, null, Modifier.size(16.dp), tint = color)
                    Spacer(Modifier.width(8.dp))
                    Text((if (found.stop) "Cannot print yet: " else "") + found.text, Modifier.weight(1f), color = color, style = MaterialTheme.typography.bodySmall)
                    Ic(R.drawable.ic_chevron_right, null, Modifier.size(16.dp), tint = color)
                }
            } }
            if (many) TextButton({ all = true }, contentPadding = PaddingValues(horizontal = 4.dp)) { Text("Show ${warnings.size - 2} more", color = pal.warning, style = MaterialTheme.typography.bodySmall) }
            val what = when {
                info.pages <= 1 -> T("Print")
                LocalLang.current != "en" -> T("Print") + " · " + when (s.range) { Range.Current -> "${s.page + 1}"; Range.All -> "${info.pages}"; else -> "${s.from}–${s.to}" }
                s.range == Range.Current -> "Print $unit ${s.page + 1}"
                s.range == Range.All -> "Print all ${info.pages} ${unit}s"
                else -> "Print ${unit}s ${s.from}–${s.to}"
            }
            // Stays until the next print, so nobody prints the same labels twice by mistake.
            s.cutShort?.let { Text(it, color = if (it.startsWith("The last print failed")) pal.danger else pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(bottom = 6.dp)) }
            val total = labels.toLong() * s.copies
            Button(
                // Without a printer this is the way to one, and says so.
                onClick = { if (p == null) s.screen = Screen.Printers else s.print() },
                enabled = !s.printing && (p == null || labels > 0 && problem == null && !stopped),
                modifier = Modifier.fillMaxWidth().tour(s, "print").heightIn(min = 56.dp),
                shape = RoundedCornerShape(12.dp),
                // The percentage stays easy to read while the button rests.
                colors = if (s.printing) ButtonDefaults.buttonColors(disabledContainerColor = pal.raised, disabledContentColor = pal.text) else ButtonDefaults.buttonColors(containerColor = pal.accentFill),
            ) {
                if (s.printing) {
                    Text(s.remoteStage ?: if (s.waitingTurn) "Waiting for another print…" else "Sending… ${(s.progress * 100).roundToInt()}%", maxLines = 1, overflow = TextOverflow.Ellipsis)
                } else {
                    Ic(R.drawable.ic_printer, null, tint = Color.White)
                    Spacer(Modifier.width(8.dp))
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(if (p == null) T("Add a printer") else if (labels == 0 && problem == null) "The quantity is 0 for this" else what, fontWeight = FontWeight.SemiBold)
                        if (p != null && (s.copies > 1 || labels > 1)) {
                            Text(
                                (if (s.copies > 1) "${s.copies} copies each · " else "") + "$total label${if (total == 1L) "" else "s"} in all",
                                style = MaterialTheme.typography.labelSmall,
                                color = Color.White.copy(alpha = 0.85f),
                            )
                        }
                    }
                }
            }
            if (s.printing) {
                Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (s.remoteStage != null) LinearProgressIndicator(Modifier.weight(1f), color = pal.accent)
                    else LinearProgressIndicator({ s.progress }, Modifier.weight(1f), color = pal.accent)
                    // A print another device has started can only be stopped there.
                    if (s.remoteStage == null || s.remoteWaits) {
                        val asked = s.stopping || s.cancelRemote
                        TextButton({ s.stopPrint() }, enabled = !asked) { Text(if (s.remoteStage == null) T(if (asked) "Stopping…" else "Stop") else if (asked) "Cancelling…" else T("Cancel")) }
                    }
                }
            }
        }
    }
}
