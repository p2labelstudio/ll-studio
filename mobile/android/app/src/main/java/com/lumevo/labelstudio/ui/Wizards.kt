package com.lumevo.labelstudio.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color as AColor
import android.graphics.Matrix
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.Canvas
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.OutlinedButton
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.Engine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.math.roundToInt

private val MmSizes = listOf(50f to 25f, 50f to 30f, 50f to 50f, 50f to 75f, 50f to 15f, 40f to 30f, 60f to 40f, 100f to 100f, 100f to 150f)
/** Stock sold in inches: 4 × 6, 2 × 1, 3 × 2, 4 × 2 and 2.25 × 1.25. */
private val InchSizes = listOf(101.6f to 152.4f, 50.8f to 25.4f, 76.2f to 50.8f, 101.6f to 50.8f, 57.15f to 31.75f)

internal fun num(v: Float) = if (v % 1f == 0f) v.toInt().toString() else "%.1f".format(v)

@Composable
private fun <T> Choice(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit) {
    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
        options.forEachIndexed { i, (value, label) ->
            SegmentedButton(value == selected, { onSelect(value) }, SegmentedButtonDefaults.itemShape(i, options.size)) { Text(label, maxLines = 1) }
        }
    }
}

@Composable
private fun NumberBox(label: String, value: String, modifier: Modifier = Modifier, error: Boolean = false, onChange: (String) -> Unit) {
    OutlinedTextField(
        value,
        { onChange(it.replace(',', '.').filter { c -> c.isDigit() || c == '.' }.take(7)) },
        label = { Text(label) },
        singleLine = true,
        isError = error,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
        modifier = modifier,
    )
}

/** The size part every wizard shares: width, height, presets. */
class SizeState(w: Float = if (Units.inches) 50.8f else 50f, h: Float = if (Units.inches) 25.4f else 30f) {
    /** As typed, in the unit shown; [width] and [height] are millimetres. */
    var w by mutableStateOf(Units.number(w))
    var h by mutableStateOf(Units.number(h))
    val width get() = Units.parse(w)
    val height get() = Units.parse(h)
    fun set(mmW: Float, mmH: Float) { w = Units.number(mmW); h = Units.number(mmH) }
    private var shownIn = Units.inches
    /** The same size again after the unit was changed. */
    fun follow() {
        if (shownIn == Units.inches) return
        val k = if (Units.inches) 1f else 25.4f
        val (a, b) = listOf(w, h).map { t -> (t.toFloatOrNull() ?: 0f) * k }
        shownIn = Units.inches
        set(a, b)
    }
    val valid get() = (width ?: 0f) in 8f..310f && (height ?: 0f) in 8f..1000f
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SizeFields(size: SizeState, round: Boolean = false) {
    LaunchedEffect(Units.inches) { size.follow() }
    // The unit is the last word in every language.
    fun label(mm: String) = if (Units.inches) mm.substringBeforeLast(' ') + " in" else mm
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        NumberBox(label(T(if (round) "Diameter mm" else "Width mm")), size.w, Modifier.weight(1f), error = (size.width ?: 0f) !in 8f..310f) { size.w = it; if (round) size.h = it }
        if (!round) NumberBox(label(T("Height mm")), size.h, Modifier.weight(1f), error = (size.height ?: 0f) !in 8f..1000f) { size.h = it }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        if (round) (if (Units.inches) listOf(25.4f, 38.1f, 50.8f, 76.2f) else listOf(20f, 25f, 30f, 40f, 50f, 60f)).forEach { d ->
            FilterChip(size.width?.let { kotlin.math.abs(it - d) < 0.05f } == true, { size.set(d, d) }, { Text("⌀ ${Units.number(d)}") })
        } else (if (Units.inches) InchSizes else MmSizes + InchSizes.take(2)).forEach { (w, h) ->
            val on = size.width?.let { kotlin.math.abs(it - w) < 0.05f } == true && size.height?.let { kotlin.math.abs(it - h) < 0.05f } == true
            // Stock made in inches is called by its inches, also where people use millimetres.
            val inch = (w to h) in InchSizes
            FilterChip(on, { size.set(w, h) }, { Text(if (inch && !Units.inches) "${num(w / 25.4f)} × ${num(h / 25.4f)} in" else Units.size(w, h).substringBeforeLast(' ')) })
        }
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(T("Lengths in"), Modifier.weight(1f), color = pal.muted, style = MaterialTheme.typography.bodySmall)
        UnitChips()
    }
}

/** A drawing of the stock being set up, to scale. */
@Composable
private fun StockPreview(w: Float, h: Float, round: Boolean, columns: Int, gap: Float) {
    Column(Modifier.fillMaxWidth().heightIn(min = 160.dp).clip(RoundedCornerShape(12.dp)).background(pal.canvas).padding(12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Canvas(Modifier.fillMaxWidth().height(116.dp).padding(horizontal = 6.dp)) {
            val total = w * columns + gap * (columns - 1)
            val k = minOf(size.width / total, size.height / h)
            val left = (size.width - total * k) / 2
            val top = (size.height - h * k) / 2
            for (c in 0 until columns) {
                val x = left + c * (w + gap) * k
                if (round) drawOval(Color.White, Offset(x, top), Size(w * k, h * k))
                else drawRoundRect(Color.White, Offset(x, top), Size(w * k, h * k), androidx.compose.ui.geometry.CornerRadius(3f))
            }
        }
        Text(
            if (columns > 1) "$columns × ${Units.number(w)} + ${columns - 1} × ${Units.number(gap)} = ${Units.length(w * columns + gap * (columns - 1))} wide" else if (round) "⌀ ${Units.length(w)}" else Units.size(w, h),
            color = pal.muted,
            style = MaterialTheme.typography.labelMedium,
            modifier = Modifier.padding(top = 8.dp),
        )
    }
}

/** Sets up a blank label or a numbered series, then opens the editor. */
@Composable
fun NewLabelScreen(s: AppState) {
    val serial = s.start == Start.Serial
    val size = remember { SizeState() }
    var round by remember { mutableStateOf(false) }
    var across by remember { mutableStateOf(false) }
    var columns by remember { mutableIntStateOf(2) }
    var gap by remember(Units.inches) { mutableStateOf(Units.number(3f)) }
    val gapMm = Units.parse(gap) ?: 0f
    var name by remember { mutableStateOf("") }
    var count by remember { mutableStateOf("10") }
    var withBarcode by remember { mutableStateOf(true) }
    var each by remember { mutableStateOf(true) }
    val cols = if (across && !round) columns else 1
    val limit = s.printer?.headWidthMm?.takeIf { it > 0 }
    val total = (size.width ?: 0f) * cols + gapMm * (cols - 1)
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar(if (serial) T("Serial labels") else T("New label"), s::back)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            StockPreview(size.width ?: 50f, (if (round) size.width else size.height) ?: 30f, round, cols, gapMm)
            SectionTitle("Shape")
            Choice(listOf(false to T("Rectangle"), true to T("Circle")), round) { round = it; if (it) size.h = size.w }
            SectionTitle("Size of one label")
            Column(Modifier.tour(s, "sizes")) { SizeFields(size, round) }
            if (!round) {
                Row(Modifier.toggleable(across, role = Role.Switch) { across = it }.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("Labels across", fontWeight = FontWeight.Medium)
                        Text("For rolls with two or more labels side by side", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                    Switch(across, null)
                }
                if (across) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(T("Columns"), Modifier.weight(1f))
                        Stepper(columns, 2..6, "columns") { columns = it }
                    }
                    NumberBox("Gap between them (${Units.suffix})", gap, Modifier.fillMaxWidth()) { gap = it }
                    SectionTitle("How do you want to edit them?")
                    listOf(
                        Triple(true, "Edit each label separately", "Design one label at a time, swapping between them. Each can be different."),
                        Triple(false, "Edit all together", "One wide canvas with every label on it. Place things across the whole row."),
                    ).forEach { (value, title, hint) ->
                        Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).clickable { each = value }.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                            androidx.compose.material3.RadioButton(each == value, { each = value })
                            Column {
                                Text(title, fontWeight = FontWeight.Medium)
                                Text(hint, color = pal.muted, style = MaterialTheme.typography.bodySmall)
                            }
                        }
                    }
                    Text("Either way, “Copy the first label to all” in the editor’s ⋯ menu repeats one design across.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                }
            }
            if (serial) {
                SectionTitle("Series")
                NumberBox("How many labels (1 – 5000)", count, Modifier.fillMaxWidth(), error = (count.toIntOrNull() ?: 0) !in 1..5000) { count = it.filter(Char::isDigit) }
                Row(Modifier.toggleable(withBarcode, role = Role.Switch) { withBarcode = it }.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("Add a matching barcode", fontWeight = FontWeight.Medium)
                        Text("The number as text and as a barcode that always agree", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                    Switch(withBarcode, null)
                }
            }
            SectionTitle("Name")
            OutlinedTextField(name, { name = it.take(60) }, placeholder = { Text(if (serial) "Serial labels" else "New label") }, singleLine = true, modifier = Modifier.fillMaxWidth(), supportingText = { Text("Only to find it again. It is never printed.") })
            if (limit != null && total > limit + 0.5f) {
                Text("Wider than ${s.printer?.name} prints (${Units.length(limit)}): the edges will be cut off.", color = pal.warning, style = MaterialTheme.typography.bodySmall)
            }
        }
        val ready = size.valid && (!serial || (count.toIntOrNull() ?: 0) in 1..5000)
        val create = {
                val args = JSONObject().put("width", size.width!!.toDouble()).put("height", (if (round) size.width!! else size.height!!).toDouble())
                    .put("round", round).put("columns", cols).put("gap_x", gapMm.toDouble())
                    .put("edit_each", cols > 1 && each)
                    .put("name", name.trim().ifEmpty { if (serial) "Serial labels" else "New label" })
                if (serial) args.put("series", count.toIntOrNull()?.coerceIn(1, 5000) ?: 10)
                s.create(args) {
                    if (serial) {
                        // The number on top, its barcode underneath.
                        if (withBarcode) Engine.call("add", JSONObject().put("kind", "serial_barcode").put("keep_series", true)).getOrNull()?.let { i ->
                            val h = (if (round) size.width!! else size.height!!).toDouble()
                            Engine.update(i.trim().toInt(), JSONObject().put("y", h * 0.42).put("height", h * 0.5))
                        }
                        Engine.call("add", JSONObject().put("kind", "serial").put("keep_series", true)).getOrNull()?.let { i ->
                            if (withBarcode) Engine.update(i.trim().toInt(), JSONObject().put("y", 1.0))
                            s.selected = i.trim().toIntOrNull()
                        }
                        // Every label across takes the next number: an empty one would skip it.
                        if (cols > 1) Engine.call("fill_across", JSONObject())
                    } else if (!s.tour.running) {
                        // The guide adds the first text together with the user.
                        Engine.call("add", JSONObject().put("kind", "text")).getOrNull()?.let { s.selected = it.trim().toIntOrNull() }
                    }
                }
                Unit
        }
        androidx.compose.runtime.SideEffect { s.createLabel = if (ready) create else null }
        androidx.compose.runtime.DisposableEffect(Unit) { onDispose { s.createLabel = null } }
        Button(
            onClick = create,
            enabled = ready,
            modifier = Modifier.fillMaxWidth().navigationBarsPadding().padding(16.dp).height(52.dp),
            shape = RoundedCornerShape(12.dp),
            colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill),
        ) { Text(if (serial) "Open on canvas" else T("Create label"), fontWeight = FontWeight.SemiBold) }
    }
}

/** Spreadsheet to labels: sheet, columns, copies column and label size. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ExcelScreen(s: AppState) {
    val context = LocalContext.current
    val size = remember { SizeState() }
    var file by remember { mutableStateOf<File?>(null) }
    var sheets by remember { mutableStateOf<List<String>>(emptyList()) }
    var sheet by remember { mutableIntStateOf(0) }
    var headers by remember { mutableStateOf<List<String>>(emptyList()) }
    var rows by remember { mutableStateOf<List<List<String>>>(emptyList()) }
    var records by remember { mutableIntStateOf(0) }
    var chosen by remember { mutableStateOf<Set<String>>(emptySet()) }
    var perRow by remember { mutableStateOf(false) }
    var copies by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    var barcode by remember { mutableStateOf("") }

    suspend fun preview() {
        val f = file ?: return
        Engine.call("data_preview", JSONObject().put("path", f.path).put("sheet", sheet)).onSuccess { text ->
            val o = JSONObject(text)
            val h = o.getJSONArray("headers")
            headers = (0 until h.length()).map { h.getString(it) }
            val r = o.getJSONArray("rows")
            rows = (0 until r.length()).map { i -> r.getJSONArray(i).let { a -> (0 until a.length()).map { a.getString(it) } } }
            records = o.optInt("records")
            chosen = headers.toSet()
            // A column named like a quantity is offered as the copies column.
            copies = headers.firstOrNull { it.lowercase() in setOf("qty", "quantity", "copies", "count") }.orEmpty()
            // A column named like a code is offered as the barcode.
            barcode = headers.firstOrNull { h -> listOf("code", "sku", "barcode", "ean", "upc", "gtin", "item no").any { h.lowercase().contains(it) } }.orEmpty()
            problem = null
        }.onFailure { problem = it.message }
    }
    LaunchedEffect(s.pendingUri) {
        val uri = s.pendingUri ?: return@LaunchedEffect
        Engine.stageUri(context, uri, "data").onSuccess { f ->
            file = f
            Engine.call("data_sheets", JSONObject().put("path", f.path)).onSuccess { text -> sheets = JSONArray(text).let { a -> (0 until a.length()).map { a.getString(it) } } }
            preview()
        }.onFailure { problem = it.message }
    }
    LaunchedEffect(sheet) { if (file != null) preview() }

    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar("Labels from a spreadsheet", s::back)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            problem?.let { Text(it, color = pal.danger) }
            if (file == null && problem == null) CircularProgressIndicator()
            if (headers.isNotEmpty()) {
                Text("${file?.name} · $records rows", fontWeight = FontWeight.SemiBold)
                if (sheets.size > 1) {
                    SectionTitle("Sheet")
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        sheets.forEachIndexed { i, name -> FilterChip(sheet == i, { sheet = i }, { Text(name) }) }
                    }
                }
                SectionTitle("Columns to use")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    headers.forEach { h -> FilterChip(h in chosen, { chosen = if (h in chosen) chosen - h else chosen + h }, { Text(h) }) }
                }
                Panel(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(10.dp)) {
                        Text("First rows", color = pal.muted, style = MaterialTheme.typography.labelMedium)
                        rows.take(3).forEach { row ->
                            Text(headers.zip(row).filter { it.first in chosen }.joinToString("  ·  ") { it.second }, maxLines = 1, style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
                Row(Modifier.toggleable(perRow, role = Role.Switch) { perRow = it }.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("A different number of copies for each label", fontWeight = FontWeight.Medium)
                        Text("A column holds the number. Blank or 0 skips that row.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                    Switch(perRow, null)
                }
                if (perRow) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        headers.forEach { h -> FilterChip(copies == h, { copies = h }, { Text(h) }) }
                    }
                }
                SectionTitle("Print as a barcode")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilterChip(barcode.isEmpty(), { barcode = "" }, { Text(T("None")) })
                    headers.filter { it in chosen && it != copies }.forEach { h -> FilterChip(barcode == h, { barcode = if (barcode == h) "" else h }, { Text(h) }) }
                }
                SectionTitle("Label size")
                SizeFields(size)
            }
        }
        Button(
            onClick = {
                val f = file ?: return@Button
                val args = JSONObject().put("path", f.path).put("sheet", sheet).put("columns", JSONArray(chosen.toList()))
                    .put("copies_column", if (perRow) copies else "").put("name", f.name)
                s.create(JSONObject().put("width", size.width!!.toDouble()).put("height", size.height!!.toDouble()).put("name", f.nameWithoutExtension)) {
                    Engine.call("data_attach", args).onFailure { s.say(it.message ?: "Could not read the sheet", true) }.onSuccess {
                        Engine.call("data_fields", JSONObject().put("barcode", if (barcode in chosen) barcode else ""))
                        s.keepDataFile()
                    }
                    f.delete()
                    s.pendingUri = null
                }
            },
            enabled = size.valid && chosen.isNotEmpty() && (!perRow || copies.isNotEmpty()),
            modifier = Modifier.fillMaxWidth().navigationBarsPadding().padding(16.dp).height(52.dp),
            shape = RoundedCornerShape(12.dp),
            colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill),
        ) { Text(if (perRow) "Confirm" else "Confirm · $records label" + if (records == 1) "" else "s", fontWeight = FontWeight.SemiBold) }
    }
}

private val PrintModes = listOf(
    "bw" to ("Black & White" to "Plain black and white. Best for logos, text and line art."),
    "photo" to ("Photo" to "Fine dots that keep the shading. Best for photos."),
    "photo_bold" to ("Photo (Bold)" to "Like Photo with stronger contrast, for small or faded photos."),
    "dots" to ("Dots" to "A regular dot pattern, for gradients and grey fills."),
)

/** Prints a photo on a label: size and print mode, then the editor for the rest. */
@Composable
fun ImagePrintScreen(s: AppState) {
    val context = LocalContext.current
    val size = remember { SizeState() }
    var file by remember { mutableStateOf<File?>(null) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }
    var mode by remember { mutableStateOf("photo") }
    LaunchedEffect(s.pendingUri) {
        val uri = s.pendingUri ?: return@LaunchedEffect
        Engine.stageUri(context, uri, "images").onSuccess { f ->
            file = f
            bitmap = withContext(Dispatchers.IO) {
                val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeFile(f.path, o)
                o.inSampleSize = maxOf(1, maxOf(o.outWidth, o.outHeight) / 1200)
                o.inJustDecodeBounds = false
                BitmapFactory.decodeFile(f.path, o)
            }
            // A label shaped like the picture wastes the least.
            bitmap?.let { b -> size.width?.let { w -> size.set(w, (w * b.height / b.width).roundToInt().toFloat().coerceIn(10f, 300f)) } }
        }.onFailure { s.say(it.message ?: "Could not open the picture", true) }
    }
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar("Print a picture", s::back)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(Modifier.fillMaxWidth().height(200.dp).clip(RoundedCornerShape(12.dp)).background(pal.canvas), contentAlignment = Alignment.Center) {
                bitmap?.let { Image(it.asImageBitmap(), null, Modifier.fillMaxSize().padding(12.dp), contentScale = ContentScale.Fit) } ?: CircularProgressIndicator()
            }
            SectionTitle("Label size")
            SizeFields(size)
            SectionTitle("Print mode")
            PrintModes.forEach { (id, text) ->
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(if (mode == id) pal.accentSoft else pal.panel).border(1.dp, if (mode == id) pal.accent else pal.border, RoundedCornerShape(10.dp)).clickable { mode = id }.padding(12.dp),
                ) {
                    Column {
                        Text(text.first, fontWeight = FontWeight.SemiBold)
                        Text(text.second, color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
            Text("The next screen shows exactly what prints. Brightness and contrast are under the picture’s properties.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
        }
        Button(
            onClick = { file?.let { s.createFromImage(it, it.nameWithoutExtension.take(40), size.width!!, size.height!!, mode, edit = false); s.pendingUri = null } },
            enabled = size.valid && file != null,
            modifier = Modifier.fillMaxWidth().navigationBarsPadding().padding(16.dp).height(52.dp),
            shape = RoundedCornerShape(12.dp),
            colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill),
        ) { Text(T("Preview and print"), fontWeight = FontWeight.SemiBold) }
    }
}

// ---------------------------------------------------------------------------
// PDF pages and marketplace shipping labels
// ---------------------------------------------------------------------------

/** Rows and columns of a page that hold ink, for finding its printed blocks. */
private class Ink(bitmap: Bitmap) {
    val w = bitmap.width
    val h = bitmap.height
    private val pixels = IntArray(w * h).also { bitmap.getPixels(it, 0, w, 0, 0, w, h) }
    private fun dark(i: Int): Boolean {
        val p = pixels[i]
        return ((p shr 16 and 255) * 3 + (p shr 8 and 255) * 6 + (p and 255)) < 2300
    }
    fun rowInk(y: Int, x0: Int = 0, x1: Int = w): Int = (x0 until x1).count { dark(y * w + it) }
    fun colInk(x: Int, y0: Int, y1: Int): Int = (y0 until y1).count { dark(it * w + x) }

    /** The box around all ink between two rows, as fractions of the page. */
    fun bounds(y0: Int = 0, y1: Int = h): Rect? {
        val rows = (y0 until y1).filter { rowInk(it) > 0 }
        if (rows.isEmpty()) return null
        val cols = (0 until w).filter { colInk(it, rows.first(), rows.last() + 1) > 0 }
        val pad = 0.006f
        return Rect(
            (cols.first().toFloat() / w - pad).coerceAtLeast(0f), (rows.first().toFloat() / h - pad).coerceAtLeast(0f),
            ((cols.last() + 1f) / w + pad).coerceAtMost(1f), ((rows.last() + 1f) / h + pad).coerceAtMost(1f),
        )
    }

    /**
     * The page's printed blocks from top to bottom, split at blank bands. Marketplace
     * PDFs put the shipping label first and the invoice under a gap or a cut line.
     */
    fun blocks(): List<Rect> {
        val gap = (h * 0.012f).toInt().coerceAtLeast(3)
        val out = mutableListOf<Rect>()
        var start = -1
        var blank = 0
        for (y in 0 until h) {
            val ink = rowInk(y)
            // A dashed "cut here" line is thin and sparse: count it as blank.
            val empty = ink == 0 || (ink < w * 0.5f && ink > w * 0.15f && (y + 2 >= h || rowInk(y + 2) == 0) && (y < 2 || rowInk(y - 2) == 0))
            if (!empty) {
                if (start < 0) start = y
                blank = 0
            } else if (start >= 0 && ++blank >= gap) {
                bounds(start, y - blank + 1)?.let { out += it }
                start = -1
                blank = 0
            }
        }
        if (start >= 0) bounds(start, h)?.let { out += it }
        return out.filter { it.height > 0.04f && it.width > 0.1f }
    }
}

private val Platforms get() = listOfNotNull("amazon" to "Amazon", ("flipkart" to "Flipkart").takeIf { Units.india }, ("meesho" to "Meesho").takeIf { Units.india }, "other" to "Other")

/** Prints a PDF page, or the shipping label cut from a marketplace PDF, on a label. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PdfScreen(s: AppState) {
    val context = LocalContext.current
    val shipping = s.shipping
    val size = remember { if (Units.inches) SizeState(101.6f, 152.4f) else SizeState(100f, 150f) }
    var renderer by remember { mutableStateOf<PdfRenderer?>(null) }
    var name by remember { mutableStateOf("PDF") }
    var pages by remember { mutableIntStateOf(0) }
    var page by remember { mutableIntStateOf(0) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }
    var blocks by remember { mutableStateOf<List<Rect>>(emptyList()) }
    var crop by remember { mutableStateOf(Rect(0f, 0f, 1f, 1f)) }
    var turn by remember { mutableIntStateOf(0) }
    var mode by remember { mutableStateOf("bw") }
    var level by remember { mutableFloatStateOf(150f) }
    var platform by remember { mutableStateOf("amazon") }
    var problem by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var sharp by remember { mutableIntStateOf(0) }
    var mark by remember { mutableStateOf(Watermark()) }
    var marking by remember { mutableStateOf(false) }
    var which by remember { mutableStateOf("this") }
    var range by remember { mutableStateOf("") }
    var result by remember { mutableStateOf<Bitmap?>(null) }
    val markPicture = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        s.scope.launch {
            val picture = withContext(Dispatchers.IO) { runCatching { context.contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it) } }.getOrNull() }
            if (picture != null) mark = mark.copy(picture = picture, text = "") else s.say("That picture cannot be opened", true)
        }
    }

    /** One page drawn at about 200 dpi, white behind. */
    fun draw(r: PdfRenderer, n: Int): Bitmap = synchronized(r) {
        r.openPage(n).use { p ->
            val k = minOf(200f / 72f, 2600f / maxOf(p.width, p.height))
            val b = Bitmap.createBitmap((p.width * k).toInt(), (p.height * k).toInt(), Bitmap.Config.ARGB_8888)
            b.eraseColor(AColor.WHITE)
            p.render(b, null, null, PdfRenderer.Page.RENDER_MODE_FOR_PRINT)
            b
        }
    }

    /** The part of a page that prints: cropped, turned, sharpened and marked. */
    fun finish(source: Bitmap): Bitmap {
        val x = (crop.left * source.width).toInt().coerceIn(0, source.width - 2)
        val y = (crop.top * source.height).toInt().coerceIn(0, source.height - 2)
        val w = (crop.width * source.width).toInt().coerceIn(1, source.width - x)
        val h = (crop.height * source.height).toInt().coerceIn(1, source.height - y)
        val cut = Bitmap.createBitmap(source, x, y, w, h, Matrix().apply { postRotate(turn.toFloat()) }, true)
        return applyWatermark(sharpen(cut, sharp), mark)
    }

    // What will print, small, so sharpening and the watermark can be seen.
    LaunchedEffect(bitmap, crop, turn, sharp, mark) {
        val b = bitmap ?: return@LaunchedEffect
        kotlinx.coroutines.delay(150)
        result = withContext(Dispatchers.Default) {
            val k = minOf(1f, 900f / maxOf(b.width, b.height))
            finish(if (k < 1f) Bitmap.createScaledBitmap(b, (b.width * k).toInt(), (b.height * k).toInt(), true) else b)
        }
    }

    LaunchedEffect(s.pendingUri) {
        val uri = s.pendingUri ?: return@LaunchedEffect
        Engine.stageUri(context, uri, "pdf").onSuccess { f ->
            runCatching { PdfRenderer(ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)) }
                .onSuccess { renderer = it; pages = it.pageCount; name = f.nameWithoutExtension.take(40) }
                .onFailure { problem = "This PDF cannot be opened. If it has a password, remove it first." }
        }.onFailure { problem = it.message }
    }
    DisposableEffect(Unit) { onDispose { runCatching { renderer?.close() } } }
    LaunchedEffect(renderer, page) {
        val r = renderer ?: return@LaunchedEffect
        val (b, found, whole) = withContext(Dispatchers.IO) {
            // About 200 dpi: enough for barcodes on the label.
            val b = draw(r, page)
            val ink = Ink(b)
            Triple(b, ink.blocks(), ink.bounds() ?: Rect(0f, 0f, 1f, 1f))
        }
        bitmap = b
        blocks = found
        // A shipping label is the first block; any other page starts trimmed.
        crop = if (shipping) found.firstOrNull() ?: whole else whole
    }

    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar(if (shipping) T("Shipping labels") else "Print a PDF", s::back)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            problem?.let { Text(it, color = pal.danger) }
            if (shipping) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Platforms.forEach { (id, label) -> FilterChip(platform == id, { platform = id }, { Text(label) }) }
                }
                Text("Use the PDF exactly as downloaded from your seller panel. A screenshot or a re-printed PDF may not crop cleanly.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
            val shown = bitmap
            if (shown == null) {
                if (problem == null) Box(Modifier.fillMaxWidth().height(260.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            } else {
                // The page with the part that will print outlined; drag the corners to adjust.
                BoxWithConstraints(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(pal.canvas).padding(10.dp)) {
                    val k = minOf(constraints.maxWidth.toFloat() / shown.width, 1100f / shown.height)
                    val (vw, vh) = shown.width * k to shown.height * k
                    val handle = 36f
                    Box(Modifier.size(with(androidx.compose.ui.platform.LocalDensity.current) { vw.toDp() }, with(androidx.compose.ui.platform.LocalDensity.current) { vh.toDp() }).align(Alignment.Center)) {
                        Image(shown.asImageBitmap(), null, Modifier.fillMaxSize())
                        Canvas(
                            Modifier.fillMaxSize().pointerInput(vw, vh) {
                                var corner = -1
                                detectDragGestures(
                                    onDragStart = { at ->
                                        val pts = listOf(crop.topLeft, crop.topRight, crop.bottomLeft, crop.bottomRight).map { Offset(it.x * vw, it.y * vh) }
                                        corner = pts.indices.minByOrNull { (pts[it] - at).getDistance() }?.takeIf { (pts[it] - at).getDistance() < handle * 2.5f } ?: 4
                                    },
                                ) { change, drag ->
                                    change.consume()
                                    val (dx, dy) = drag.x / vw to drag.y / vh
                                    val min = 0.05f
                                    crop = when (corner) {
                                        0 -> Rect((crop.left + dx).coerceIn(0f, crop.right - min), (crop.top + dy).coerceIn(0f, crop.bottom - min), crop.right, crop.bottom)
                                        1 -> Rect(crop.left, (crop.top + dy).coerceIn(0f, crop.bottom - min), (crop.right + dx).coerceIn(crop.left + min, 1f), crop.bottom)
                                        2 -> Rect((crop.left + dx).coerceIn(0f, crop.right - min), crop.top, crop.right, (crop.bottom + dy).coerceIn(crop.top + min, 1f))
                                        3 -> Rect(crop.left, crop.top, (crop.right + dx).coerceIn(crop.left + min, 1f), (crop.bottom + dy).coerceIn(crop.top + min, 1f))
                                        else -> crop.translate(dx.coerceIn(-crop.left, 1f - crop.right), dy.coerceIn(-crop.top, 1f - crop.bottom))
                                    }
                                }
                            },
                        ) {
                            val r = Rect(crop.left * vw, crop.top * vh, crop.right * vw, crop.bottom * vh)
                            // Dim what is cut away.
                            val dim = Color.Black.copy(alpha = 0.35f)
                            drawRect(dim, Offset.Zero, Size(vw, r.top))
                            drawRect(dim, Offset(0f, r.bottom), Size(vw, vh - r.bottom))
                            drawRect(dim, Offset(0f, r.top), Size(r.left, r.height))
                            drawRect(dim, Offset(r.right, r.top), Size(vw - r.right, r.height))
                            drawRect(Color(0xFF2F6AED), r.topLeft, r.size, style = Stroke(4f))
                            listOf(r.topLeft, r.topRight, r.bottomLeft, r.bottomRight).forEach {
                                drawCircle(Color.White, handle / 2, it)
                                drawCircle(Color(0xFF2F6AED), handle / 2, it, style = Stroke(5f))
                            }
                        }
                    }
                }
                if (pages > 1) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        IconAction(R.drawable.ic_chevron_left, "Previous page", enabled = page > 0) { page-- }
                        Text("Page ${page + 1} of $pages", Modifier.weight(1f), textAlign = androidx.compose.ui.text.style.TextAlign.Center, fontWeight = FontWeight.SemiBold)
                        IconAction(R.drawable.ic_chevron_right, "Next page", enabled = page + 1 < pages) { page++ }
                    }
                }
                SectionTitle("Crop")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    blocks.take(5).forEachIndexed { i, b -> FilterChip(crop == b, { crop = b }, { Text(if (shipping && i == 0) "Shipping label" else "Section ${i + 1}") }) }
                    FilterChip(crop == Rect(0f, 0f, 1f, 1f), { crop = Rect(0f, 0f, 1f, 1f) }, { Text("Whole page") })
                }
                Text("Tap a section, or drag the corners of the blue frame.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                SectionTitle("Rotate")
                Choice(listOf(0 to "0°", 90 to "90°", 180 to "180°", 270 to "270°"), turn) { turn = it }
                SectionTitle("Sharpness")
                Choice(listOf(0 to "Off", 25 to "25", 50 to "50", 75 to "75", 100 to "100"), sharp) { sharp = it }
                Text("Higher makes thin text, lines and barcodes darker and crisper.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                SectionTitle("Watermark")
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        when {
                            mark.picture != null -> "Picture" + if (mark.tiled) ", tiled" else ", stamp"
                            mark.text.isNotBlank() -> "“${mark.text.trim()}”" + if (mark.tiled) ", tiled" else ", stamp"
                            else -> "None"
                        },
                        Modifier.weight(1f), maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                    )
                    if (mark.active) TextButton({ mark = Watermark() }) { Text("Remove") }
                    OutlinedButton({ marking = true }) { Text(if (mark.active) "Change" else "Add") }
                }
                result?.let { r ->
                    SectionTitle("What will print")
                    Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(pal.canvas).padding(10.dp), contentAlignment = Alignment.Center) {
                        Image(r.asImageBitmap(), "Preview of the printed part", Modifier.fillMaxWidth().heightIn(max = 320.dp), contentScale = androidx.compose.ui.layout.ContentScale.Fit)
                    }
                }
                if (pages > 1) {
                    SectionTitle("Pages to print")
                    Choice(listOf("this" to "This page", "all" to "All $pages", "range" to "Choose"), which) { which = it }
                    if (which == "range") {
                        OutlinedTextField(range, { range = it }, label = { Text("Pages, e.g. 1-3, 5") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    }
                    if (which != "this") Text("Every page is cropped, turned and marked the same way, and prints as its own label.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                }
                SectionTitle("Colour")
                Choice(listOf("bw" to "B & W", "photo" to "Halftone", "original" to "Original"), mode) { mode = it }
                if (mode == "bw") {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Darker", Modifier.width(64.dp))
                        Slider(level, { level = it }, valueRange = 60f..220f, modifier = Modifier.weight(1f))
                    }
                }
                SectionTitle("Label size")
                SizeFields(size)
            }
        }
        Button(
            onClick = {
                val source = bitmap ?: return@Button
                val r = renderer ?: return@Button
                val chosen = when (which) {
                    "all" -> (0 until pages).toList()
                    "range" -> parsePages(range, pages)
                    else -> listOf(page)
                }.ifEmpty { listOf(page) }
                busy = true
                s.scope.launch {
                    val label = if (shipping) "${Platforms.first { it.first == platform }.second} label" else name
                    if (chosen.size == 1) {
                        val file = withContext(Dispatchers.Default) { savePng(context, finish(if (chosen[0] == page) source else draw(r, chosen[0])), name) }
                        busy = false
                        s.pendingUri = null
                        s.createFromImage(file, label, size.width!!, size.height!!, mode, edit = false).join()
                        if (mode == "bw") Engine.update(0, JSONObject().put("image_look", JSONObject().put("level", level.roundToInt())))
                        s.reload()
                        file.delete()
                    } else {
                        // Several pages: one picture each, kept with the app, and a label with
                        // one record per page whose picture is that page.
                        val folder = java.io.File(context.filesDir, "PdfPages/${System.currentTimeMillis()}").apply { mkdirs() }
                        val files = withContext(Dispatchers.Default) {
                            chosen.map { n ->
                                val out = java.io.File(folder, "page-${n + 1}.png")
                                java.io.FileOutputStream(out).use { finish(if (n == page) source else draw(r, n)).compress(Bitmap.CompressFormat.PNG, 100, it) }
                                out
                            }
                        }
                        busy = false
                        s.pendingUri = null
                        s.createFromImage(files[0], label, size.width!!, size.height!!, mode, edit = false).join()
                        if (mode == "bw") Engine.update(0, JSONObject().put("image_look", JSONObject().put("level", level.roundToInt())))
                        val rows = org.json.JSONArray(files.map { org.json.JSONArray(listOf(it.path)) })
                        Engine.call("data_attach_value", JSONObject().put("data", JSONObject().put("name", "$name pages").put("headers", org.json.JSONArray(listOf("Page"))).put("rows", rows)))
                        Engine.update(0, JSONObject().put("content", "{{Page}}"))
                        s.reload()
                    }
                }
            },
            enabled = size.valid && bitmap != null && !busy,
            modifier = Modifier.fillMaxWidth().navigationBarsPadding().padding(16.dp).height(52.dp),
            shape = RoundedCornerShape(12.dp),
            colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill),
        ) { Text(if (busy) "Preparing…" else "Preview and print", fontWeight = FontWeight.SemiBold) }
    }
    if (marking) WatermarkDialog(mark, onPicture = { markPicture.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }, onDone = { mark = it; marking = false }) { marking = false }
}

/** Text or a picture over the page, once or repeated. */
@Composable
private fun WatermarkDialog(start: Watermark, onPicture: () -> Unit, onDone: (Watermark) -> Unit, onDismiss: () -> Unit) {
    var m by remember(start) { mutableStateOf(start) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Watermark") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedTextField(m.text, { m = m.copy(text = it, picture = null) }, label = { Text("Text, e.g. COPY or your shop name") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(if (m.picture != null) "A picture is chosen" else "Or use a picture (a logo)", Modifier.weight(1f), color = pal.muted)
                    TextButton(onPicture) { Text("Choose picture") }
                }
                Choice(listOf(false to "Stamp", true to "Tiled"), m.tiled) { m = m.copy(tiled = it) }
                if (m.tiled) {
                    Choice(listOf(true to "Brick", false to "Straight"), m.brick) { m = m.copy(brick = it) }
                } else {
                    Text("Place", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    Column {
                        for (row in 0..2) Row {
                            for (col in 0..2) {
                                val i = row * 3 + col
                                FilterChip(m.position == i, { m = m.copy(position = i) }, { Text(listOf("↖", "↑", "↗", "←", "•", "→", "↙", "↓", "↘")[i]) }, Modifier.padding(end = 4.dp))
                            }
                        }
                    }
                }
                Text(T("Size"), color = pal.muted, style = MaterialTheme.typography.bodySmall)
                Slider(m.size, { m = m.copy(size = it) }, valueRange = 0.1f..0.9f)
                Text("Strength ${(m.opacity * 100).roundToInt()}%", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                Slider(m.opacity, { m = m.copy(opacity = it) }, valueRange = 0.1f..1f)
                Text("Angle", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                Choice(listOf(0f to "0°", -30f to "30°", -45f to "45°", -90f to "90°"), m.angle) { m = m.copy(angle = it) }
                Choice(listOf(false to "Black", true to "White"), m.white) { m = m.copy(white = it) }
                Text("A thermal printer prints black only: a light watermark prints as fine dots in Halftone, and fades away in B & W below about 50%.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
        },
        confirmButton = { TextButton({ onDone(m) }, enabled = m.active) { Text(T("Use")) } },
        dismissButton = { TextButton(onDismiss) { Text(T("Cancel")) } },
    )
}
