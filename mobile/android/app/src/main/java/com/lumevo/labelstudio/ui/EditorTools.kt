package com.lumevo.labelstudio.ui

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AColor
import android.graphics.Paint
import android.graphics.Path
import android.net.Uri
import android.speech.RecognizerIntent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.latin.TextRecognizerOptions
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.LabelInfo
import org.json.JSONObject
import java.io.File

/** Clipart library: a sheet of black line drawings, by subject. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ClipartSheet(s: AppState, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val groups = remember { clipart(context) }
    var group by remember { mutableIntStateOf(0) }
    var query by remember { mutableStateOf("") }
    val ink = if (pal.panel.red < 0.5f) AColor.WHITE else AColor.BLACK
    val shown = if (query.isBlank()) groups[group].items else groups.flatMap { it.items }.filter { query.trim().lowercase() in it.id.replace('-', ' ') }.distinctBy { it.id }
    ModalBottomSheet(onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = pal.panel) {
        Column(Modifier.fillMaxWidth().height(520.dp)) {
            OutlinedTextField(query, { query = it }, placeholder = { Text("Search clipart: “arrow”, “fragile”, “leaf”…") }, singleLine = true, leadingIcon = { Ic(R.drawable.ic_search, null) }, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp))
            if (query.isBlank()) {
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    groups.forEachIndexed { i, g ->
                        Text(
                            g.name,
                            color = if (i == group) Color.White else pal.text,
                            style = MaterialTheme.typography.labelLarge,
                            modifier = Modifier.clip(RoundedCornerShape(50)).background(if (i == group) pal.accent else pal.raised).clickable { group = i }.padding(horizontal = 12.dp, vertical = 7.dp),
                        )
                    }
                }
            }
            LazyVerticalGrid(GridCells.Adaptive(64.dp), contentPadding = PaddingValues(12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(shown, key = { it.id }) { clip ->
                    val preview = remember(clip.id, ink) { clip.bitmap(96, ink).asImageBitmap() }
                    Tip(clip.id.replace('-', ' ')) {
                        Box(
                            Modifier.size(64.dp).clip(RoundedCornerShape(10.dp)).background(pal.raised).clickable {
                                onDismiss()
                                // Drawn large so it stays crisp at any size on the label.
                                s.addDrawing(savePng(context, clip.bitmap(480), clip.id), clip.id.replace('-', ' '))
                            },
                            contentAlignment = Alignment.Center,
                        ) { Image(preview, clip.id, Modifier.size(36.dp)) }
                    }
                }
            }
        }
    }
}

/** A pad to sign on; the signature becomes a picture on the label. */
@Composable
fun SignatureDialog(s: AppState, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val strokes = remember { mutableStateListOf<List<Offset>>() }
    var current by remember { mutableStateOf<List<Offset>>(emptyList()) }
    var area by remember { mutableStateOf(IntSize.Zero) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(T("Signature")) },
        text = {
            Column {
                Canvas(
                    Modifier.fillMaxWidth().height(180.dp).clip(RoundedCornerShape(10.dp)).background(Color.White).border(1.dp, pal.border, RoundedCornerShape(10.dp))
                        .pointerInput(Unit) {
                            detectDragGestures(
                                onDragStart = { current = listOf(it) },
                                onDragEnd = { strokes.add(current); current = emptyList() },
                            ) { change, _ -> change.consume(); current = current + change.position }
                        },
                ) {
                    area = IntSize(size.width.toInt(), size.height.toInt())
                    (strokes + listOf(current)).forEach { line ->
                        line.zipWithNext().forEach { (a, b) -> drawLine(Color.Black, a, b, 6f, StrokeCap.Round) }
                    }
                }
                Text("Sign with your finger.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(top = 6.dp))
            }
        },
        confirmButton = {
            TextButton({
                val all = strokes.flatten()
                // Cropped to the ink, so the picture is only the signature.
                val (l, t) = all.minOf { it.x } - 10 to all.minOf { it.y } - 10
                val (r, b) = all.maxOf { it.x } + 10 to all.maxOf { it.y } + 10
                val bitmap = Bitmap.createBitmap((r - l).toInt().coerceAtLeast(8), (b - t).toInt().coerceAtLeast(8), Bitmap.Config.ARGB_8888)
                val canvas = Canvas(bitmap)
                val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = 6f; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND; color = AColor.BLACK }
                strokes.forEach { line ->
                    val path = Path()
                    line.forEachIndexed { i, p -> if (i == 0) path.moveTo(p.x - l, p.y - t) else path.lineTo(p.x - l, p.y - t) }
                    canvas.drawPath(path, paint)
                }
                onDismiss()
                s.addDrawing(savePng(context, bitmap, "signature"), "Signature")
            }, enabled = strokes.isNotEmpty()) { Text("Add to label") }
        },
        dismissButton = {
            Row {
                TextButton({ strokes.clear() }, enabled = strokes.isNotEmpty()) { Text("Clear") }
                TextButton(onDismiss) { Text(T("Cancel")) }
            }
        },
    )
}

@Composable
private fun TableDialog(onDismiss: () -> Unit, onAdd: (Int, Int) -> Unit) {
    var rows by remember { mutableIntStateOf(3) }
    var columns by remember { mutableIntStateOf(2) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(T("Table")) },
        text = {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) { Text("Rows", Modifier.weight(1f)); Stepper(rows, 1..20, "rows") { rows = it } }
                Row(verticalAlignment = Alignment.CenterVertically) { Text("Columns", Modifier.weight(1f)); Stepper(columns, 1..10, "columns") { columns = it } }
                Text("Type the cells in the table’s properties.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
        },
        confirmButton = { TextButton({ onDismiss(); onAdd(rows, columns) }) { Text("Add") } },
        dismissButton = { TextButton(onDismiss) { Text(T("Cancel")) } },
    )
}

/** Reads the text in a photo and offers it for the label. */
@Composable
private fun OcrDialog(s: AppState, uri: Uri, onDismiss: () -> Unit) {
    val context = LocalContext.current
    var text by remember { mutableStateOf<String?>(null) }
    var failed by remember { mutableStateOf<String?>(null) }
    androidx.compose.runtime.LaunchedEffect(uri) {
        runCatching { InputImage.fromFilePath(context, uri) }
            .onSuccess { image ->
                TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS).process(image)
                    .addOnSuccessListener { text = it.text }
                    .addOnFailureListener { failed = it.message ?: "Could not read the picture" }
            }
            .onFailure { failed = it.message ?: "Could not open the picture" }
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Text in the picture") },
        text = {
            when {
                failed != null -> Text(failed!!, color = pal.danger)
                text == null -> Text("Reading…")
                text!!.isBlank() -> Text("No text was found. A flat, well-lit, straight photo works best.")
                else -> OutlinedTextField(text!!, { text = it }, minLines = 3, maxLines = 8, supportingText = { Text("Check it, correct it if needed, then add it.") })
            }
        },
        confirmButton = {
            TextButton({ onDismiss(); s.add("text", JSONObject().put("content", text!!.trim()), inspect = true) }, enabled = !text.isNullOrBlank()) { Text("Add to label") }
        },
        dismissButton = { TextButton(onDismiss) { Text(T("Cancel")) } },
    )
}

/** The tool bar under the canvas while editing: everything that can be added. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
fun EditBar(s: AppState, info: LabelInfo) {
    val context = LocalContext.current
    val sel = s.selected?.let { info.objects.getOrNull(it) }
    var clipart by remember { mutableStateOf(false) }
    var signing by remember { mutableStateOf(false) }
    var table by remember { mutableStateOf(false) }
    var shapes by remember { mutableStateOf(false) }
    var borders by remember { mutableStateOf(false) }
    var emoji by remember { mutableStateOf(false) }
    var reading by remember { mutableStateOf(false) }
    var ocr by remember { mutableStateOf<Uri?>(null) }
    var shot by remember { mutableStateOf<Uri?>(null) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri -> uri?.let(s::addImage) }
    val ocrPicker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri -> ocr = uri }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok -> if (ok) ocr = shot }
    val voice = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        if (result.resultCode == Activity.RESULT_OK) {
            result.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)?.firstOrNull()?.let { s.add("text", JSONObject().put("content", it), inspect = true) }
        }
    }
    Column(Modifier.fillMaxWidth().background(pal.panel)) {
        if (sel != null) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(sel.display, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(start = 8.dp))
                Box(Modifier.tour(s, "properties")) { IconAction(R.drawable.ic_sliders, "Edit properties") { s.showInspector = true } }
                IconAction(R.drawable.ic_copy, "Duplicate") { s.duplicateSelected() }
                IconAction(R.drawable.ic_bring_front, "Bring to front") { s.arrange(true) }
                IconAction(R.drawable.ic_send_back, "Send to back") { s.arrange(false) }
                IconAction(R.drawable.ic_trash, T("Delete"), tint = pal.danger) { s.removeSelected() }
            }
            QuickSettings(s, sel)
            HorizontalDivider(color = pal.border)
        }
        // Every tool in view at once, six to a row (no sideways scrolling).
        androidx.compose.foundation.layout.FlowRow(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 4.dp), maxItemsInEachRow = 6) {
            @Composable
            fun tool(icon: Int, label: String, tip: String, menu: @Composable () -> Unit = {}, mark: Modifier = Modifier, onClick: () -> Unit) {
                Box(Modifier.weight(1f).then(mark)) {
                    Tip(tip) {
                        TextButton(onClick, Modifier.fillMaxWidth(), contentPadding = PaddingValues(horizontal = 2.dp, vertical = 4.dp)) {
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                Ic(icon, null)
                                Text(label, style = MaterialTheme.typography.labelSmall, color = pal.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                    menu()
                }
            }
            tool(R.drawable.ic_type, T("Text"), "Add text", mark = Modifier.tour(s, "text")) { s.add("text", inspect = true) }
            tool(R.drawable.ic_barcode, T("Barcode"), "Add a barcode") { s.add("barcode", inspect = true) }
            tool(R.drawable.ic_qr_code, T("QR code"), "Add a QR code") { s.add("qr", inspect = true) }
            tool(R.drawable.ic_image, T("Image"), "Add a picture from the gallery") { picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }
            tool(R.drawable.ic_sticker, T("Clipart"), "Add a drawing from the clipart library") { clipart = true }
            tool(R.drawable.ic_shapes, T("Shapes"), "Add a shape", menu = {
                DropdownMenu(shapes, { shapes = false }) {
                    listOf("rect" to "Rectangle", "rounded" to "Rounded rectangle", "ellipse" to "Circle / ellipse", "triangle" to "Triangle", "arrow" to "Arrow", "chevron" to "Chevron").forEach { (kind, label) ->
                        DropdownMenuItem({ Text(label) }, { shapes = false; s.add(kind) })
                    }
                }
            }) { shapes = true }
            tool(R.drawable.ic_minus, T("Line"), "Add a line") { s.add("line") }
            tool(R.drawable.ic_table, T("Table"), "Add a table") { table = true }
            tool(R.drawable.ic_frame, T("Border"), "Add a border around the label") { borders = true }
            tool(R.drawable.ic_smile, T("Line Emoji"), "Add a black-and-white emoji") { emoji = true }
            tool(R.drawable.ic_calendar_days, T("Date"), "Add today’s date") { s.add("date", inspect = true) }
            tool(R.drawable.ic_clock, T("Time"), "Add the current time") { s.add("time", inspect = true) }
            tool(R.drawable.ic_spline, T("Arc text"), "Add text on a curve") { s.add("arc", inspect = true) }
            tool(R.drawable.ic_hash, T("Counter"), "Add a number that counts up on each label") { s.add("serial", inspect = true) }
            tool(R.drawable.ic_signature, T("Signature"), "Draw your signature") { signing = true }
            tool(R.drawable.ic_scan_barcode, T("Scan"), "Copy a barcode or QR code with the camera") {
                GmsBarcodeScanning.getClient(context).startScan()
                    .addOnSuccessListener { code ->
                        val qr = code.format == com.google.mlkit.vision.barcode.common.Barcode.FORMAT_QR_CODE
                        code.rawValue?.takeIf { it.isNotEmpty() }?.let { s.add(if (qr) "qr" else "barcode", JSONObject().put("content", it), inspect = true) }
                    }
                    .addOnFailureListener { s.say(it.message ?: "The scanner is not available on this phone", true) }
            }
            tool(R.drawable.ic_scan_text, T("Scan text"), "Read text from a photo", menu = {
                DropdownMenu(reading, { reading = false }) {
                    DropdownMenuItem({ Text("Take a photo") }, {
                        reading = false
                        val file = File(File(context.cacheDir, "drawings").apply { mkdirs() }, "ocr.jpg")
                        shot = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
                        camera.launch(shot!!)
                    }, leadingIcon = { Ic(R.drawable.ic_camera, null) })
                    DropdownMenuItem({ Text("Choose a picture") }, { reading = false; ocrPicker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }, leadingIcon = { Ic(R.drawable.ic_image, null) })
                }
            }) { reading = true }
            tool(R.drawable.ic_mic, T("Voice"), "Say the text instead of typing it") {
                val ask = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                runCatching { voice.launch(ask) }.onFailure { s.say("Voice typing is not available on this phone", true) }
            }
        }
    }
    if (clipart) ClipartSheet(s) { clipart = false }
    if (borders) BorderSheet(s, info) { borders = false }
    if (emoji) LineEmojiSheet(s) { emoji = false }
    if (signing) SignatureDialog(s) { signing = false }
    if (table) TableDialog({ table = false }) { rows, columns -> s.add("table", JSONObject().put("rows", rows).put("columns", columns), inspect = true) }
    ocr?.let { OcrDialog(s, it) { ocr = null } }
}

private fun mm(v: Float) = if (v % 1f == 0f) v.toInt().toString() else "%.2f".format(v).trimEnd('0').trimEnd('.')

/**
 * The most used settings of the selected object as buttons (long-press for what each
 * does): position and size, rotation, centring, and whether it prints, shows or moves.
 */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun QuickSettings(s: AppState, o: com.lumevo.labelstudio.core.Obj) {
    var editing by remember(o.index) { mutableStateOf<Pair<String, String>?>(null) }
    fun patch(key: String, v: Any) = s.update(o.index, JSONObject().put(key, if (v is Float) v.toDouble() else v))
    Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp).padding(bottom = 4.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf(
                Triple("x", "X", "Distance from the left edge (mm)") to o.x,
                Triple("y", "Y", "Distance from the top edge (mm)") to o.y,
                Triple("width", "W", "Width (mm)") to o.width,
                Triple("height", "H", "Height (mm)") to o.height,
            ).forEach { (what, value) ->
                val (key, short, tip) = what
                Box(Modifier.weight(1f)) { Tip(tip) {
                    androidx.compose.material3.OutlinedButton(
                        { editing = key to tip },
                        Modifier.fillMaxWidth().height(36.dp),
                        enabled = !(o.locked && (key == "x" || key == "y")),
                        contentPadding = PaddingValues(horizontal = 4.dp),
                        shape = RoundedCornerShape(8.dp),
                    ) {
                        Text(short, color = pal.muted, style = MaterialTheme.typography.labelSmall)
                        Spacer(Modifier.width(4.dp))
                        Text(mm(value), fontWeight = FontWeight.SemiBold, maxLines = 1, style = MaterialTheme.typography.labelLarge)
                    }
                } }
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            IconAction(R.drawable.ic_rotate_cw, "Rotate 90° (now ${o.rotation}°)", on = o.rotation != 0) { patch("rotation", (o.rotation + 90) % 360) }
            IconAction(R.drawable.ic_align_hcenter, "Centre across the label", enabled = !o.locked) { s.call("align", JSONObject().put("index", o.index).put("to", "hcentre")) }
            IconAction(R.drawable.ic_align_vcenter, "Centre down the label", enabled = !o.locked) { s.call("align", JSONObject().put("index", o.index).put("to", "vcentre")) }
            IconAction(R.drawable.ic_printer, if (o.printable) "Prints (tap to show here only)" else "Shows here only (tap to print it)", on = o.printable) { patch("printable", !o.printable) }
            IconAction(if (o.visible) R.drawable.ic_eye else R.drawable.ic_eye_off, if (o.visible) "Visible (tap to hide)" else "Hidden: neither shows nor prints (tap to show)", on = o.visible) { patch("visible", !o.visible) }
            IconAction(if (o.locked) R.drawable.ic_lock else R.drawable.ic_unlock, if (o.locked) "Locked: dragging cannot move it (tap to unlock)" else "Unlocked (tap to lock in place)", on = o.locked) { patch("locked", !o.locked) }
        }
    }
    editing?.let { (key, title) ->
        val start = when (key) { "x" -> o.x; "y" -> o.y; "width" -> o.width; else -> o.height }
        var text by remember(key) { mutableStateOf(mm(start)) }
        val value = text.replace(',', '.').toFloatOrNull()?.takeIf { it >= 0f && (it > 0f || key == "x" || key == "y") }
        AlertDialog(
            onDismissRequest = { editing = null },
            title = { Text(title) },
            text = {
                OutlinedTextField(
                    text, { text = it }, singleLine = true, isError = value == null,
                    keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Decimal),
                )
            },
            confirmButton = { TextButton({ value?.let { patch(key, it) }; editing = null }, enabled = value != null) { Text("Set") } },
            dismissButton = { TextButton({ editing = null }) { Text(T("Cancel")) } },
        )
    }
}
