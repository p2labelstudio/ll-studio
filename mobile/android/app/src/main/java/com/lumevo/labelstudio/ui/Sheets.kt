package com.lumevo.labelstudio.ui

import kotlinx.coroutines.launch
import androidx.compose.foundation.layout.heightIn
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.Engine
import com.lumevo.labelstudio.core.LabelInfo
import com.lumevo.labelstudio.core.Obj
import kotlinx.coroutines.delay
import org.json.JSONObject
import kotlin.math.roundToInt

@Composable
fun SwitchRow(text: String, tip: String, checked: Boolean, modifier: Modifier = Modifier, hint: String? = null, onChange: (Boolean) -> Unit) {
    Tip(tip) {
        // The whole row is the switch, so it has a name and a large target.
        Row(modifier.fillMaxWidth().toggleable(checked, role = Role.Switch, onValueChange = onChange).heightIn(min = 48.dp).padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(text)
                if (hint != null) Text(hint, color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
            Switch(checked, null)
        }
    }
}


/** A number field: keeps what is typed ("1." stays) and applies it after a short pause. */
@Composable
private fun MmField(label: String, value: Float, modifier: Modifier = Modifier, count: Boolean = false, onChange: (Float) -> Unit) {
    // A count is a plain number; everything else is a length in the unit shown.
    fun fmt(v: Float) = if (count) num(v) else Units.number(v)
    var text by remember(Units.inches) { mutableStateOf(fmt(value)) }
    val parsed = if (count) text.trim().toFloatOrNull() else Units.parse(text)
    val same = parsed != null && kotlin.math.abs(parsed - value) < 0.02f
    // Follow changes made elsewhere (dragging on the canvas, undo).
    LaunchedEffect(value) { if (!same) text = fmt(value) }
    LaunchedEffect(text) {
        if (parsed != null && !same) {
            delay(300)
            onChange(parsed)
        }
    }
    OutlinedTextField(
        text,
        { text = it },
        label = { Text(label) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
        modifier = modifier,
    )
}

@Composable
fun <T> Segments(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit) {
    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
        options.forEachIndexed { i, (value, label) ->
            SegmentedButton(
                selected = value == selected,
                onClick = { onSelect(value) },
                shape = SegmentedButtonDefaults.itemShape(i, options.size),
            ) { Text(label, maxLines = 1) }
        }
    }
}

/** What a new object holds until somebody writes something else. */
private val SAMPLES = setOf("Text", "123456789012", "https://example.com", "CURVED TEXT")

/** Properties of the selected object. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun Inspector(s: AppState, info: LabelInfo, o: Obj) {
    // On a phone held sideways half a sheet shows one line: it opens in full there.
    val low = androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp < 520
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = low)
    fun patch(vararg pairs: Pair<String, Any>) {
        val j = JSONObject()
        pairs.forEach { (k, v) -> j.put(k, if (v is Float) v.toDouble() else v) }
        s.update(o.index, j)
    }
    fun style(key: String, v: Any) = s.update(o.index, JSONObject().put("style", JSONObject().put(key, v)))
    // Words typed but not applied yet: closing the sheet right after typing keeps them.
    var waiting by remember(o.index) { mutableStateOf<String?>(null) }
    ModalBottomSheet({ waiting?.let { patch("content" to it) }; s.showInspector = false }, sheetState = state, containerColor = pal.panel) {
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 24.dp).navigationBarsPadding(),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(T(o.kindLabel), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                IconAction(R.drawable.ic_copy, "Duplicate") { s.duplicateSelected() }
                IconAction(R.drawable.ic_trash, "Delete", tint = pal.danger) { s.showInspector = false; s.removeSelected() }
            }
            val guided = s.tour.step == TourStep.Content && o.isText
            if (o.kind == "Table") TableEditor(o) { patch("content" to it) }
            if ((o.isText || o.isCode) && o.kind != "Time" && o.content.contains("{{count:")) {
                // While one is being typed there is no kind of counter to set yet.
                if (counterType(o.content) != null) CounterEditor(s, info, o) { patch("content" to it) }
                else Text("This counter is not complete. Write it like {{count:n,001}}, or remove it: the Counter button comes back below.", color = pal.warning, style = MaterialTheme.typography.bodySmall)
            }
            if (o.kind == "Time") {
                SectionTitle("Show")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("%d-%m-%Y" to "31-12-2026", "%d/%m/%y" to "31/12/26", "%d %b %Y" to "31 Dec 2026", "%b %Y" to "Dec 2026", "%Y-%m-%d" to "2026-12-31", "%H:%M" to "14:05", "%I:%M %p" to "02:05 PM", "%d-%m-%Y %H:%M" to "Date and time", "%A" to "Weekday")
                        .forEach { (format, sample) -> FilterChip(o.content == format, { patch("content" to format) }, { Text(sample) }) }
                }
            }
            if (o.isText || o.isCode) {
                SectionTitle(if (o.kind == "Time") "Another format" else "Content")
                // Typing is applied after a short pause so each key does not re-render.
                var content by remember(o.index) { mutableStateOf(o.content) }
                LaunchedEffect(content) {
                    waiting = content.takeIf { it != o.content }
                    if (content != o.content) {
                        delay(350)
                        patch("content" to content)
                        waiting = null
                    }
                }
                // In the guide the words are ready to be typed over.
                val focus = remember { FocusRequester() }
                var field by remember(o.index) { mutableStateOf(TextFieldValue(o.content, TextRange(0, o.content.length))) }
                if (field.text != content) field = TextFieldValue(content, TextRange(content.length))
                LaunchedEffect(guided) { if (guided) focus.requestFocus() }
                // A field takes the place of a sample. A code holds one value, so there it also
                // takes the place of another field and of a value that is still marked. Anything
                // else stays, and the field goes where the cursor is.
                fun insert(token: String) {
                    val old = field.text
                    val sample = old in SAMPLES
                    val whole = old.startsWith("{{") && old.endsWith("}}") && old.indexOf("}}") == old.length - 2
                    field = if (old.isBlank() || sample || o.isCode && (whole || field.selection.length == old.length)) {
                        TextFieldValue(token, TextRange(token.length))
                    } else {
                        val at = if (field.selection.length == old.length) TextRange(old.length) else field.selection
                        TextFieldValue(old.replaceRange(at.min, at.max, token), TextRange(at.min + token.length))
                    }
                    content = field.text
                }
                OutlinedTextField(
                    field,
                    { field = it; content = it.text },
                    modifier = Modifier.fillMaxWidth().focusRequester(focus),
                    minLines = if (o.isText) 2 else 1,
                    isError = o.letters != null,
                    supportingText = {
                        Text(
                            o.letters ?: when (o.kind) {
                                "Time" -> "%d day, %m month, %Y year, %b month name, %H:%M time"
                                else -> if (info.dataHeaders.isEmpty()) T("Type what the label says") else "Tap a column below to fill it from your data"
                            },
                        )
                    },
                )
                if (guided) Button(
                    { if (content != o.content) patch("content" to content); s.showInspector = false },
                    Modifier.fillMaxWidth().padding(vertical = 8.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill),
                ) { Text(T("Done")) }
                if (o.kind != "Time") {
                    Text(T("Insert"), color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        info.dataHeaders.filter { it != info.copiesColumn }.forEach { h -> AssistChip({ insert("{{$h}}") }, { Text(h) }, leadingIcon = { Ic(R.drawable.ic_database, null) }) }
                        if (!o.content.contains("{{count:")) AssistChip({ insert("{{count:n,001}}") }, { Text(T("Counter")) }, leadingIcon = { Ic(R.drawable.ic_hash, null) })
                        AssistChip({ insert("{{date:%d-%m-%Y}}") }, { Text(T("Today")) }, leadingIcon = { Ic(R.drawable.ic_calendar_days, null) })
                        AssistChip({ insert("{{date+6m:%d-%m-%Y}}") }, { Text("Date + 6 months") })
                    }
                }
            }
            if (o.isText) {
                SectionTitle("Text")
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(T("Size"), Modifier.weight(1f))
                    PointStepper(o.fontMm, 113) { patch("font_mm" to it) }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(o.bold, { style("bold", !o.bold) }, { Text(T("Bold")) }, leadingIcon = { Ic(R.drawable.ic_bold, null) })
                    FilterChip(o.italic, { style("italic", !o.italic) }, { Text(T("Italic")) }, leadingIcon = { Ic(R.drawable.ic_italic, null) })
                    FilterChip(o.wrap, { style("wrap", !o.wrap) }, { Text(T("Wrap")) })
                }
                Spacer(Modifier.height(6.dp))
                Segments(listOf("Left" to "Left", "Center" to "Centre", "Right" to "Right"), o.align) { style("align", it) }
                if (o.kind != "ArcText") {
                    Spacer(Modifier.height(6.dp))
                    Segments(listOf("Top" to "Top", "Middle" to "Middle", "Bottom" to "Bottom"), o.valign) { style("valign", it) }
                    SwitchRow("White on black", "A black band with white letters", o.inverse) { style("inverse", it) }
                }
                FontPicker(s, o.family) { style("family", it) }
                if (o.kind == "ArcText") {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Curve", Modifier.weight(1f))
                        Stepper(o.arcDegrees.roundToInt() / 10, 2..30, "curve") { patch("arc_degrees" to it * 10f) }
                        Text("×10°", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
            if (o.kind == "Table") {
                SectionTitle("Table text")
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(T("Size"), Modifier.weight(1f))
                    PointStepper(o.fontMm, 42) { patch("font_mm" to it) }
                }
                Segments(listOf("Left" to "Left", "Center" to "Centre", "Right" to "Right"), o.align) { style("align", it) }
            }
            if (o.isImage) {
                SectionTitle("Black and white")
                fun look(key: String, v: Any) = s.update(o.index, JSONObject().put("image_look", JSONObject().put(key, v)))
                Segments(listOf("Original" to "Original", "Threshold" to "B & W", "Dither" to "Photo", "Dots" to "Dots"), o.imageMode) { look("mode", it) }
                Text(
                    when (o.imageMode) {
                        "Threshold" -> "Clean black and white: best for logos, text and line art"
                        "Dither" -> "Fine dots that keep the shades: best for photos"
                        "Dots" -> "A regular dot pattern: best for gradients and grey fills"
                        else -> "As drawn; the printer rounds greys itself"
                    },
                    color = pal.muted,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(top = 4.dp),
                )
                if (o.imageMode != "Original") {
                    @Composable
                    fun slider(label: String, tip: String, value: Int, range: IntRange, key: String) {
                        var v by remember(o.index, key, value) { mutableStateOf(value.toFloat()) }
                        Tip(tip) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(label, Modifier.width(88.dp))
                                Slider(v, { v = it }, valueRange = range.first.toFloat()..range.last.toFloat(), onValueChangeFinished = { look(key, v.roundToInt()) }, modifier = Modifier.weight(1f))
                                Text("${v.roundToInt()}", Modifier.width(40.dp), fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }
                    slider("Level", "Higher prints more black", o.imageLevel, 1..254, "level")
                    slider("Brightness", "Lighter or darker before converting", o.imageBrightness, -100..100, "brightness")
                    slider("Contrast", "Separate light and dark more strongly", o.imageContrast, -100..100, "contrast")
                    SwitchRow("Invert", "Swap black and white", o.imageInvert) { look("invert", it) }
                }
            }
            if (o.kind == "Barcode") {
                SectionTitle("Barcode")
                var open by remember { mutableStateOf(false) }
                val formats = Engine.barcodeFormats
                Tip("Symbology") {
                    OutlinedButton({ open = true }, Modifier.fillMaxWidth()) {
                        Text(formats.firstOrNull { it.first == o.barcodeFormat }?.second ?: o.barcodeFormat)
                    }
                }
                DropdownMenu(open, { open = false }) {
                    formats.forEach { (value, label) -> DropdownMenuItem({ Text(label) }, { open = false; patch("barcode_format" to value) }) }
                }
                SwitchRow("Show readable text", "Print the value under the bars", o.humanReadable) { patch("human_readable" to it) }
                if (o.humanReadable) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Text size", Modifier.weight(1f))
                        PointStepper(o.fontMm, 28) { patch("font_mm" to it) }
                    }
                }
            }
            if (o.kind == "Qr") {
                var building by remember { mutableStateOf(false) }
                OutlinedButton({ building = true }) { Text("Build the content (Wi-Fi, contact, link…)") }
                if (building) QrBuilder(s, { building = false }) { text -> patch("content" to text) }
                SectionTitle("Error correction")
                Segments(listOf("L" to "L 7%", "M" to "M 15%", "Q" to "Q 25%", "H" to "H 30%"), o.qrEcc) { patch("qr_ecc" to it) }
                SwitchRow("Show readable text", "Print the QR code's text under it", o.humanReadable) { patch("human_readable" to it) }
                if (o.humanReadable) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Text size", Modifier.weight(1f))
                        PointStepper(o.fontMm, 28) { patch("font_mm" to it) }
                    }
                }
            }
            if (o.border.isNotEmpty()) {
                var restyle by remember { mutableStateOf(false) }
                SectionTitle(T("Border"))
                OutlinedButton({ restyle = true }) { Text("Change border style") }
                if (restyle) BorderSheet(s, info, replace = o.index) { restyle = false }
            } else if (o.kind == "Rectangle") {
                SectionTitle("Shape")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("Rectangle" to "Box", "RoundedRectangle" to "Rounded", "Ellipse" to "Ellipse", "Triangle" to "Triangle", "Arrow" to "Arrow", "Chevron" to "Chevron")
                        .forEach { (shape, label) -> FilterChip(o.shape == shape, { patch("shape" to shape) }, { Text(label) }) }
                }
                SwitchRow("Filled", "Fill the shape with black", o.fill) { patch("fill" to it) }
            }
            if (o.kind == "Rectangle" || o.kind == "Line" || o.kind == "Table") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(T("Line width"), Modifier.weight(1f))
                    Stepper((o.strokeMm * 10).roundToInt(), 1..50, "line width", tenths = true) { patch("stroke_mm" to it / 10f) }
                }
            }
            SectionTitle("Position and size (${Units.suffix})")
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MmField("X", o.x, Modifier.weight(1f)) { patch("x" to it) }
                MmField("Y", o.y, Modifier.weight(1f)) { patch("y" to it) }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MmField("Width", o.width, Modifier.weight(1f)) { if (it > 0) patch("width" to it) }
                MmField("Height", o.height, Modifier.weight(1f)) { if (it > 0) patch("height" to it) }
            }
            Spacer(Modifier.height(6.dp))
            Text(T("Rotation"), color = pal.muted, style = MaterialTheme.typography.bodySmall)
            Segments(listOf(0 to "0°", 90 to "90°", 180 to "180°", 270 to "270°"), o.rotation) { patch("rotation" to it) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 8.dp)) {
                Tip("Move it to the middle, left to right, of the label it is on") {
                    OutlinedButton({ s.call("align", JSONObject().put("index", o.index).put("to", "hcentre")) }, Modifier.weight(1f), enabled = !o.locked) {
                        Ic(R.drawable.ic_align_hcenter, null); Spacer(Modifier.width(6.dp)); Text("Centre across")
                    }
                }
                Tip("Move it to the middle, top to bottom, of the label it is on") {
                    OutlinedButton({ s.call("align", JSONObject().put("index", o.index).put("to", "vcentre")) }, Modifier.weight(1f), enabled = !o.locked) {
                        Ic(R.drawable.ic_align_vcenter, null); Spacer(Modifier.width(6.dp)); Text("Centre down")
                    }
                }
            }
            SectionTitle("Output")
            SwitchRow("Print this object", "Unticked objects show here only", o.printable) { patch("printable" to it) }
            SwitchRow("Visible", "Hidden objects neither show nor print", o.visible) { patch("visible" to it) }
            SwitchRow("Locked", "Locked objects cannot be moved by dragging", o.locked) { patch("locked" to it) }
        }
    }
}

/** Label size, multi-up layout and printing defaults. */
@Composable
fun LabelSettings(s: AppState, info: LabelInfo, onDismiss: () -> Unit) {
    var name by remember { mutableStateOf(info.name) }
    var w by remember { mutableStateOf(info.width) }
    var h by remember { mutableStateOf(info.height) }
    var cols by remember { mutableStateOf(info.columns) }
    var rows by remember { mutableStateOf(info.rows) }
    var gap by remember { mutableStateOf(info.gap) }
    var gapX by remember { mutableStateOf(info.gapX) }
    var series by remember { mutableStateOf(info.series.coerceAtLeast(1)) }
    var round by remember { mutableStateOf(info.round) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(T("Label settings")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(name, { name = it }, label = { Text(T("Name")) }, singleLine = true)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MmField("Width ${Units.suffix}", w, Modifier.weight(1f)) { w = it }
                    MmField("Height ${Units.suffix}", h, Modifier.weight(1f)) { h = it }
                }
                Text("Labels across and down (multi-up rolls)", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Across", Modifier.width(60.dp))
                    Stepper(cols, 1..10, "labels across") { cols = it }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Down", Modifier.width(60.dp))
                    Stepper(rows, 1..10, "labels down") { rows = it }
                }
                if (cols > 1) MmField("Gap between labels across (${Units.suffix})", gapX) { gapX = it }
                MmField("Gap between labels along the roll (${Units.suffix})", gap) { gap = it }
                SwitchRow("Round label", "A circle; the height follows the width", round) { round = it }
                if (info.dataName == null) {
                    Text("Numbered series: labels to print (counters go up on each)", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    MmField("Labels in the series", series.toFloat(), count = true) { series = it.roundToInt().coerceIn(1, 5000) }
                }
            }
        },
        confirmButton = {
            TextButton({
                onDismiss()
                s.updateLabel(
                    JSONObject().put("name", name.trim()).put("width", w.toDouble()).put("height", h.toDouble())
                        .put("columns", cols).put("rows", rows).put("gap", gap.toDouble()).put("gap_x", gapX.toDouble())
                        .put("series", if (series > 1 || info.series > 0) series else 0).put("round", round)
                        .apply { if (round) put("height", w.toDouble()) },
                )
            }) { Text("Apply") }
        },
        dismissButton = { TextButton(onDismiss) { Text(T("Cancel")) } },
    )
}


/** Cells of a table as a grid of fields. */
@Composable
private fun TableEditor(o: Obj, onChange: (String) -> Unit) {
    val rows = o.content.split("\n").map { it.split("\t") }
    val columns = rows.maxOf { it.size }
    var cells by remember(o.index) { mutableStateOf(rows.map { r -> List(columns) { r.getOrElse(it) { "" } } }) }
    LaunchedEffect(cells) {
        val text = cells.joinToString("\n") { it.joinToString("\t") }
        if (text != o.content) {
            delay(350)
            onChange(text)
        }
    }
    fun resize(r: Int, c: Int) {
        cells = List(r) { y -> List(c) { x -> cells.getOrNull(y)?.getOrNull(x).orEmpty() } }
    }
    SectionTitle("Cells")
    cells.forEachIndexed { y, row ->
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            row.forEachIndexed { x, cell ->
                OutlinedTextField(
                    cell,
                    { v -> cells = cells.mapIndexed { yy, r -> if (yy == y) r.mapIndexed { xx, old -> if (xx == x) v.replace("\t", " ").replace("\n", " ") else old } else r } },
                    singleLine = true,
                    textStyle = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f).padding(vertical = 2.dp),
                )
            }
        }
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(T("Rows"), Modifier.weight(1f))
        Stepper(cells.size, 1..20, "rows") { resize(it, columns) }
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(T("Columns"), Modifier.weight(1f))
        Stepper(columns, 1..10, "columns") { resize(cells.size, it) }
    }
}

private val CounterTypes = listOf(
    "n" to ("Number" to "1, 2, 3"),
    "d" to ("Decimal" to "0.5, 1.0, 1.5"),
    "a" to ("Letters" to "A … Z, AA, AB"),
    "m" to ("Letters + numbers" to "00A, 00B"),
    "x" to ("Hex" to "9, A, B … F, 10"),
    "c" to ("Custom" to "Your own characters"),
)

/** The kind of the counter in `content`, null while it is not one the app knows. */
private fun counterType(content: String): String? {
    val type = content.substringAfter("{{count:", "").substringBefore("}}", "").substringBefore(',')
    return type.takeIf { t -> CounterTypes.any { it.first == t } }
}

/** Settings of the `{{count:…}}` counter inside an object's content. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CounterEditor(s: AppState, info: LabelInfo, o: Obj, onChange: (String) -> Unit) {
    val start = o.content.indexOf("{{count:")
    val end = o.content.indexOf("}}", start).let { if (it < 0) o.content.length else it }
    val parts = o.content.substring(start + 8, end).split(",", limit = 6)
    val prefix0 = o.content.substring(0, start)
    val suffix0 = o.content.substring((end + 2).coerceAtMost(o.content.length))
    var type by remember(o.index) { mutableStateOf(parts.getOrElse(0) { "n" }) }
    var first by remember(o.index) { mutableStateOf(parts.getOrElse(1) { "1" }) }
    var step by remember(o.index) { mutableStateOf(parts.getOrElse(2) { "1" }.ifEmpty { "1" }) }
    var width by remember(o.index) { mutableStateOf(parts.getOrElse(3) { "0" }.toIntOrNull() ?: 0) }
    var pad by remember(o.index) { mutableStateOf(parts.getOrElse(4) { "0" }.ifEmpty { "0" }) }
    var chars by remember(o.index) { mutableStateOf(parts.getOrElse(5) { "" }) }
    var prefix by remember(o.index) { mutableStateOf(prefix0) }
    var suffix by remember(o.index) { mutableStateOf(suffix0) }
    val built = prefix + "{{count:" + listOf(type, first, step, width.toString(), pad.take(1), chars).joinToString(",").trimEnd(',') + "}}" + suffix
    LaunchedEffect(built) {
        if (built != o.content) {
            delay(400)
            onChange(built)
        }
    }
    SectionTitle("Counter")
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        CounterTypes.forEach { (id, text) ->
            FilterChip(type == id, {
                type = id
                // A start value that suits the new type.
                first = when (id) { "d" -> "0.5"; "a" -> "A"; "m" -> "00A"; "x" -> "1"; "c" -> chars.take(1).ifEmpty { "a" }; else -> "001" }
                if (id == "d") step = "0.5" else if (step.contains('.')) step = "1"
                if (id == "c" && chars.length < 2) chars = "abc"
            }, { Text(text.first) })
        }
    }
    Text(CounterTypes.firstOrNull { it.first == type }?.second?.second.orEmpty(), color = pal.muted, style = MaterialTheme.typography.bodySmall)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedTextField(first, { first = it.take(20) }, label = { Text(T("Start")) }, singleLine = true, modifier = Modifier.weight(1f))
        OutlinedTextField(step, { step = it.take(8) }, label = { Text(T("Step")) }, singleLine = true, modifier = Modifier.weight(1f), supportingText = { Text("−1 counts down") })
    }
    if (type == "c") OutlinedTextField(chars, { chars = it.filter { c -> c != ',' && c != '}' }.take(40) }, label = { Text("Characters to count with, in order") }, singleLine = true, modifier = Modifier.fillMaxWidth())
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedTextField(prefix, { prefix = it }, label = { Text(T("Prefix")) }, singleLine = true, modifier = Modifier.weight(1f))
        OutlinedTextField(suffix, { suffix = it }, label = { Text(T("Suffix")) }, singleLine = true, modifier = Modifier.weight(1f))
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("Minimum width")
            Text("3 turns 7 into 007", color = pal.muted, style = MaterialTheme.typography.bodySmall)
        }
        Stepper(width, 0..20, "minimum width") { width = it }
        OutlinedTextField(pad, { pad = it.takeLast(1).ifEmpty { "0" } }, label = { Text("Pad") }, singleLine = true, modifier = Modifier.width(72.dp))
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(T("How many labels"))
            Text("Shared by every counter on the label", color = pal.muted, style = MaterialTheme.typography.bodySmall)
        }
        MmField("Count", info.series.coerceAtLeast(1).toFloat(), Modifier.width(110.dp), count = true) { s.updateLabel(JSONObject().put("series", it.roundToInt().coerceIn(1, 5000))) }
    }
    // Another object can show exactly the same value.
    val others = info.objects.filter { it.index != o.index && (it.isText || it.isCode) && it.kind != "Time" && it.content.contains("{{count:") && it.content != o.content }
    if (others.isNotEmpty()) {
        Text("Same counter as", color = pal.muted, style = MaterialTheme.typography.bodySmall)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            others.forEach { other -> AssistChip({ onChange(other.content) }, { Text(other.display, maxLines = 1) }) }
        }
    }
}

/** Typeface for text: the app's default or one installed on the phone. */
@Composable
private fun FontPicker(s: AppState, current: String, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val fonts = remember(s.myFonts) { runCatching { org.json.JSONArray(com.lumevo.labelstudio.core.Core.fonts()).let { a -> (0 until a.length()).map { a.getString(it) } } }.getOrDefault(emptyList()) }
    val mine = s.myFonts.map { it.family }.filter { it != EmojiFont }
    androidx.compose.runtime.LaunchedEffect(Unit) { s.loadFonts() }
    Box(Modifier.padding(top = 6.dp)) {
        OutlinedButton({ open = true }, Modifier.fillMaxWidth()) { Text("Font: ${current.ifEmpty { "Default" }}", maxLines = 1) }
        DropdownMenu(open, { open = false }) {
            DropdownMenuItem({ Text(T("Get more fonts…")) }, { open = false; s.screen = Screen.Fonts })
            DropdownMenuItem({ Text(T("Default")) }, { open = false; onPick("") })
            mine.forEach { f -> DropdownMenuItem({ Text(f, fontWeight = FontWeight.SemiBold) }, { open = false; onPick(f) }) }
            fonts.filter { it !in mine && it != EmojiFont }.forEach { f -> DropdownMenuItem({ Text(f) }, { open = false; onPick(f) }) }
        }
    }
}

/**
 * What a QR code does when scanned: a web address, Wi-Fi network, contact card, email, text,
 * phone call or map location. The shared core writes the content (label_studio::qr_content).
 */
@Composable
fun QrBuilder(s: AppState, onDismiss: () -> Unit, onUse: (String) -> Unit) {
    val kinds = listOf("url" to "Web address", "wifi" to "Wi-Fi", "contact" to "Contact", "email" to "Email", "sms" to "Text message", "phone" to "Phone call", "location" to "Location")
    var kind by remember { mutableStateOf("url") }
    val f = remember { androidx.compose.runtime.mutableStateMapOf<String, String>() }
    var hidden by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    @Composable
    fun field(key: String, label: String) =
        OutlinedTextField(f[key] ?: "", { f[key] = it }, label = { Text(label) }, singleLine = key != "body" && key != "message", modifier = Modifier.fillMaxWidth())
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("What should the code do?") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    kinds.forEach { (k, l) -> FilterChip(kind == k, { kind = k; error = null }, { Text(l) }) }
                }
                when (kind) {
                    "url" -> field("url", "Web address")
                    "wifi" -> {
                        field("ssid", "Network name"); field("password", "Password")
                        Segments(listOf("WPA" to "WPA", "WEP" to "WEP", "None" to "None"), f["security"] ?: "WPA") { f["security"] = it }
                        SwitchRow("Hidden network", "The network does not broadcast its name", hidden) { hidden = it }
                    }
                    "contact" -> { field("name", "Name"); field("company", "Company"); field("phone", "Phone"); field("email", "Email"); field("website", "Website"); field("address", "Address") }
                    "email" -> { field("to", "To"); field("subject", "Subject"); field("body", "Message") }
                    "sms" -> { field("number", "Phone number"); field("message", "Message") }
                    "phone" -> field("number", "Phone number")
                    "location" -> { field("latitude", "Latitude"); field("longitude", "Longitude") }
                }
                error?.let { Text(it, color = pal.danger, style = MaterialTheme.typography.bodySmall) }
            }
        },
        confirmButton = {
            TextButton({
                val g = { k: String -> f[k] ?: "" }
                val args = JSONObject().put("kind", kind)
                when (kind) {
                    "url" -> args.put("url", g("url"))
                    "wifi" -> args.put("ssid", g("ssid")).put("password", g("password")).put("security", f["security"] ?: "WPA").put("hidden", hidden)
                    "contact" -> listOf("name", "company", "phone", "email", "website", "address").forEach { args.put(it, g(it)) }
                    "email" -> args.put("to", g("to")).put("subject", g("subject")).put("body", g("body"))
                    "sms" -> args.put("number", g("number")).put("message", g("message"))
                    "phone" -> args.put("number", g("number"))
                    "location" -> args.put("latitude", g("latitude").replace(',', '.').toDoubleOrNull() ?: 999.0).put("longitude", g("longitude").replace(',', '.').toDoubleOrNull() ?: 999.0)
                }
                scope.launch {
                    com.lumevo.labelstudio.core.Engine.call("qr_content", args)
                        .onSuccess { onUse(JSONObject(it).getString("text")); onDismiss() }
                        .onFailure { error = it.message }
                }
            }) { Text(T("Use")) }
        },
        dismissButton = { TextButton(onDismiss) { Text(T("Cancel")) } },
    )
}
