package com.lumevo.labelstudio.ui

import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.ColumnScope
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitTouchSlopOrCancellation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.Engine
import com.lumevo.labelstudio.core.LabelInfo
import com.lumevo.labelstudio.core.Obj
import com.lumevo.labelstudio.print.Language
import com.lumevo.labelstudio.print.Link
import com.lumevo.labelstudio.print.Printer
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.launch
import org.json.JSONObject

private fun snap(v: Float) = (v * 2f).roundToInt() / 2f

@Composable
private fun ObjectPicker(objects: List<Obj>, selectedIndex: Int?, onDismiss: () -> Unit, onEdit: (Int) -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(T("Select object")) },
        text = {
            if (objects.isEmpty()) {
                Text("No objects on this label.")
            } else LazyColumn {
                items(objects, key = { it.index }) { obj ->
                    val current = obj.index == selectedIndex
                    var focused by remember { mutableStateOf(false) }
                    Column(
                        Modifier.fillMaxWidth().heightIn(min = 48.dp)
                            .background(if (current) pal.accentSoft else Color.Transparent)
                            .border(if (focused) 2.dp else 1.dp, if (focused) pal.accent else pal.border)
                            .onFocusChanged { focused = it.isFocused }
                            .semantics { selected = current }
                            .clickable(role = Role.Button, onClickLabel = "Edit properties") { onEdit(obj.index) }
                            .padding(12.dp),
                    ) {
                        val title = listOf(T(obj.kindLabel), obj.name).filter { it.isNotBlank() }.distinct().joinToString(" · ")
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("${obj.index + 1}. $title", Modifier.weight(1f), color = pal.text, fontWeight = FontWeight.SemiBold)
                            Ic(R.drawable.ic_chevron_right, null, Modifier.size(20.dp), tint = pal.text)
                        }
                        if ((obj.isText || obj.isCode) && obj.content.isNotBlank()) {
                            Text(obj.content.take(80), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        }
                        Text(
                            buildString {
                                append("X ${Units.length(obj.x)}, Y ${Units.length(obj.y)}")
                                append(if (obj.locked) " · Locked" else " · Unlocked")
                                if (!obj.visible) append(" · Hidden")
                                if (!obj.visible || !obj.printable) append(" · Will not print")
                            },
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }
            }
        },
        confirmButton = { TextButton(onDismiss) { Text(T("Cancel")) } },
    )
}

/** The label on a canvas: pinch to zoom, drag to pan; in edit mode tap selects and drag moves. */
@Composable
private fun LabelCanvas(s: AppState, info: LabelInfo, modifier: Modifier, objectsOpen: Boolean, onObjectsOpenChange: (Boolean) -> Unit) {
    // One label of a row is shown on its own when labels across are edited separately.
    val sections = info.columns * info.rows
    val focus = s.editing && info.editEach && sections > 1
    val section = s.section.coerceIn(0, sections - 1)
    val cellW = (info.width - (info.columns - 1) * info.gapX) / info.columns
    val cellH = info.height / info.rows
    val cell = if (focus) Rect(Offset((section % info.columns) * (cellW + info.gapX), (section / info.columns) * cellH), Size(cellW, cellH)) else Rect(0f, 0f, info.width, info.height)
    fun inSection(o: Obj) = !focus || cell.contains(Offset(o.x + o.width / 2, o.y + o.height / 2))
    if (s.editing && objectsOpen) {
        // Include hidden objects so they can be made visible again.
        ObjectPicker(info.objects.filter(::inSection), s.selected, { onObjectsOpenChange(false) }) { index ->
            onObjectsOpenChange(false)
            s.selected = index
            s.showInspector = true
        }
    }
    var zoom by remember(info.id, info.width, info.height, focus, section) { mutableFloatStateOf(1f) }
    var pan by remember(info.id, info.width, info.height, focus, section) { mutableStateOf(Offset.Zero) }
    // Live drag of the selected object (mm) and resize (mm).
    var moveBy by remember { mutableStateOf(Offset.Zero) }
    var growBy by remember { mutableStateOf(Offset.Zero) }
    val p = pal
    val handleRadius = with(LocalDensity.current) { 11.dp.toPx() }

    BoxWithConstraints(modifier.background(p.canvas)) {
        val w = constraints.maxWidth.toFloat()
        val h = constraints.maxHeight.toFloat()
        val margin = with(LocalDensity.current) { 28.dp.toPx() }
        val fit = minOf((w - 2 * margin) / cell.width, (h - 2 * margin) / cell.height).coerceAtLeast(0.5f)
        val ppm = fit * zoom
        val origin = Offset(w / 2f - cell.center.x * ppm, h / 2f - cell.center.y * ppm) + pan
        fun toMm(o: Offset) = Offset((o.x - origin.x) / ppm, (o.y - origin.y) / ppm)
        fun rectOf(o: Obj) = Rect(origin.x + o.x * ppm, origin.y + o.y * ppm, origin.x + (o.x + o.width) * ppm, origin.y + (o.y + o.height) * ppm)
        fun hit(at: Offset): Obj? {
            val mm = toMm(at)
            val slack = 2f / zoom
            fun within(o: Obj, grow: Float) = mm.x >= o.x - grow && mm.x <= o.x + o.width + grow && mm.y >= o.y - grow && mm.y <= o.y + o.height + grow
            // As on the PC (`hit` in src/model.rs): inside a border or an empty frame, the object
            // seen through it, or the innermost frame when there is none.
            var frame: Obj? = null
            for (o in info.objects.asReversed()) {
                if (!o.visible || !inSection(o) || !within(o, slack)) continue
                if (frame != null && o.width * o.height >= frame.width * frame.height) continue
                if (!o.outline || !within(o, -(slack + o.strokeMm))) return o
                frame = o
            }
            return frame
        }
        val selected = s.selected?.let { i -> info.objects.getOrNull(i) }

        // Ask for a sharper render when zoomed in (renders follow with a short delay).
        LaunchedEffect(ppm) {
            if (abs(s.renderDensity - ppm * 1.5f) / s.renderDensity > 0.25f || s.rendered == null) {
                s.renderDensity = (ppm * 1.5f).coerceIn(4f, 16f)
                s.render(immediate = s.rendered == null)
            }
        }

        Canvas(
            Modifier
                .fillMaxSize()
                .then(if (s.editing) Modifier.semantics {
                    contentDescription = "Label canvas"
                    // Read out: what is selected, or how much there is to select.
                    stateDescription = info.objects.firstOrNull { it.index == s.selected }?.let { "${it.kindLabel} selected: ${it.content.take(60)}" }
                        ?: "${info.objects.size} objects"
                    onClick(label = "Select object") { onObjectsOpenChange(true); true }
                } else Modifier)
                .pointerInput(info.id, info.width, info.height) {
                    detectTransformGestures { centroid, panChange, zoomChange, _ ->
                        val newZoom = (zoom * zoomChange).coerceIn(0.5f, 12f)
                        val k = newZoom / zoom
                        // Keep the point under the fingers still while zooming.
                        val c = Offset(w / 2f, h / 2f)
                        pan = (pan + c - centroid) * k - c + centroid + panChange
                        zoom = newZoom
                    }
                }
                .pointerInput(s.editing, info, s.selected, ppm, origin) {
                    if (!s.editing) return@pointerInput
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val sel = s.selected?.let { info.objects.getOrNull(it) } ?: return@awaitEachGesture
                        if (sel.locked) return@awaitEachGesture
                        val r = rectOf(sel)
                        val onHandle = (down.position - r.bottomRight).getDistance() <= handleRadius * 1.6f
                        val onBody = r.inflate(8f).contains(down.position)
                        if (!onHandle && !onBody) return@awaitEachGesture
                        down.consume()
                        val slop = awaitTouchSlopOrCancellation(down.id) { c, _ -> c.consume() } ?: return@awaitEachGesture
                        var total = slop.position - down.position
                        drag(slop.id) { c ->
                            total += c.positionChange()
                            c.consume()
                            val mm = Offset(total.x / ppm, total.y / ppm)
                            if (onHandle) growBy = mm else moveBy = mm
                        }
                        if (onHandle) {
                            val nw = snap((sel.width + growBy.x).coerceAtLeast(1f))
                            val nh = snap((sel.height + growBy.y).coerceAtLeast(0.5f))
                            growBy = Offset.Zero
                            s.resize(sel.index, nw, nh)
                        } else {
                            var nx = snap(sel.x + moveBy.x)
                            var ny = snap(sel.y + moveBy.y)
                            // Snap the object's centre to the label's centre lines.
                            if (abs(nx + sel.width / 2 - cell.center.x) < 1f) nx = cell.center.x - sel.width / 2
                            if (abs(ny + sel.height / 2 - cell.center.y) < 1f) ny = cell.center.y - sel.height / 2
                            moveBy = Offset.Zero
                            s.move(sel.index, nx, ny)
                        }
                    }
                }
                .pointerInput(s.editing, info, ppm, origin) {
                    detectTapGestures(
                        onTap = { at ->
                            if (s.editing) s.selected = hit(at)?.index
                        },
                        onDoubleTap = { at ->
                            if (s.editing) {
                                hit(at)?.let { s.selected = it.index; s.showInspector = true }
                            } else {
                                zoom = if (zoom > 1.5f) 1f else 2.5f
                                if (zoom == 1f) pan = Offset.Zero
                            }
                        },
                    )
                },
        ) {
            val labelRect = Rect(origin, Size(info.width * ppm, info.height * ppm))
            // Paper with a soft shadow.
            drawRoundRect(Color.Black.copy(alpha = 0.10f), labelRect.topLeft + Offset(0f, 3f), labelRect.size, CornerRadius(4f))
            drawRect(Color.White, labelRect.topLeft, labelRect.size)
            s.rendered?.let { r ->
                val img = r.bitmap.asImageBitmap()
                drawImage(
                    img,
                    dstOffset = IntOffset(labelRect.left.roundToInt(), labelRect.top.roundToInt()),
                    dstSize = IntSize(labelRect.width.roundToInt(), labelRect.height.roundToInt()),
                )
                // While dragging, lift the object's pixels and draw them at the new spot.
                if (selected != null && moveBy != Offset.Zero) {
                    val k = img.width / info.width
                    val src = IntOffset((selected.x * k).roundToInt().coerceAtLeast(0), (selected.y * k).roundToInt().coerceAtLeast(0))
                    val srcSize = IntSize(
                        (selected.width * k).roundToInt().coerceIn(1, img.width - src.x),
                        (selected.height * k).roundToInt().coerceIn(1, img.height - src.y),
                    )
                    val from = rectOf(selected)
                    drawRect(Color.White, from.topLeft, from.size)
                    val to = from.translate(moveBy * ppm)
                    drawImage(img, src, srcSize, IntOffset(to.left.roundToInt(), to.top.roundToInt()), IntSize(to.width.roundToInt(), to.height.roundToInt()), alpha = 0.9f)
                }
            }
            // The other labels of the row, faded, while one is edited on its own.
            if (focus) {
                val c = Rect(origin.x + cell.left * ppm, origin.y + cell.top * ppm, origin.x + cell.right * ppm, origin.y + cell.bottom * ppm)
                val veil = p.canvas.copy(alpha = 0.8f)
                drawRect(veil, labelRect.topLeft, Size(c.left - labelRect.left, labelRect.height))
                drawRect(veil, Offset(c.right, labelRect.top), Size(labelRect.right - c.right, labelRect.height))
                drawRect(p.accent, c.topLeft, c.size, style = Stroke(2f))
            }
            // Multi-up section guides.
            if (!focus && (info.columns > 1 || info.rows > 1)) {
                val cw = labelRect.width / info.columns
                val rh = labelRect.height / info.rows
                val dash = PathEffect.dashPathEffect(floatArrayOf(8f, 6f))
                for (c in 1 until info.columns) drawLine(p.accent.copy(alpha = 0.35f), Offset(labelRect.left + c * cw, labelRect.top), Offset(labelRect.left + c * cw, labelRect.bottom), 1.5f, pathEffect = dash)
                for (r in 1 until info.rows) drawLine(p.accent.copy(alpha = 0.35f), Offset(labelRect.left, labelRect.top + r * rh), Offset(labelRect.right, labelRect.top + r * rh), 1.5f, pathEffect = dash)
            }
            if (s.editing) {
                // Faint outlines show where objects are.
                info.objects.filter { it.visible && inSection(it) }.forEach { o ->
                    val r = rectOf(o)
                    drawRect(p.accent.copy(alpha = 0.18f), r.topLeft, r.size, style = Stroke(1f))
                }
            }
            // An object that cannot be drawn keeps its place, crossed out, so it is not forgotten.
            s.unseen.mapNotNull { (i, _) -> info.objects.getOrNull(i) }.filter { inSection(it) }.forEach { o ->
                val r = rectOf(o)
                drawRect(p.danger.copy(alpha = 0.08f), r.topLeft, r.size)
                drawRect(p.danger, r.topLeft, r.size, style = Stroke(2.5f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f))))
                drawLine(p.danger, r.topLeft, r.bottomRight, 2f)
                drawLine(p.danger, r.bottomLeft, r.topRight, 2f)
            }
            if (s.editing) {
                if (selected != null) {
                    val r = rectOf(selected).translate(moveBy * ppm).let {
                        Rect(it.left, it.top, it.right + growBy.x * ppm, it.bottom + growBy.y * ppm)
                    }
                    drawRect(p.accent, r.topLeft, r.size, style = Stroke(2.5f))
                    if (!selected.locked) {
                        drawCircle(Color.White, handleRadius, r.bottomRight)
                        drawCircle(p.accent, handleRadius, r.bottomRight, style = Stroke(3f))
                    }
                }
            }
        }
        // View controls: folded into one small pill in the corner (showing the zoom) so
        // they never cover the label; tap it for zoom, fit and centre.
        var tools by rememberSaveable { mutableStateOf(false) }
        Row(
            Modifier
                .align(Alignment.BottomEnd)
                .padding(8.dp)
                .clip(RoundedCornerShape(50))
                .background(p.panel.copy(alpha = 0.94f))
                .border(1.dp, p.border, RoundedCornerShape(50)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            androidx.compose.animation.AnimatedVisibility(tools) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconAction(R.drawable.ic_zoom_out, "Zoom out") { zoom = (zoom / 1.4f).coerceAtLeast(0.5f) }
                    IconAction(R.drawable.ic_zoom_in, "Zoom in") { zoom = (zoom * 1.4f).coerceAtMost(12f) }
                    IconAction(R.drawable.ic_fit, "Fit the whole label on screen") { zoom = 1f; pan = Offset.Zero }
                    IconAction(R.drawable.ic_locate, "Centre the label, keeping the zoom") { pan = Offset.Zero }
                    if (selected != null) {
                        IconAction(R.drawable.ic_scan, "Zoom to the selected object") {
                            // Zoom so the object fills about half the view, centred.
                            val k = minOf(w * 0.5f / (selected.width * fit), h * 0.5f / (selected.height * fit)).coerceIn(0.5f, 12f)
                            zoom = k
                            val c = Offset((selected.x + selected.width / 2) - info.width / 2, (selected.y + selected.height / 2) - info.height / 2)
                            pan = -c * fit * k
                        }
                    }
                }
            }
            Tip(if (tools) "Hide the view controls" else "View: zoom, fit and centre (pinch and drag work too)") {
                Row(
                    Modifier.clickable(onClickLabel = if (tools) "Hide view controls" else "Show view controls") { tools = !tools }
                        .padding(start = 10.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (!tools) {
                        Ic(R.drawable.ic_zoom_in, null, Modifier.size(18.dp), tint = p.accent)
                        Spacer(Modifier.width(4.dp))
                    }
                    Text("${(zoom * 100).roundToInt()}%", style = MaterialTheme.typography.labelMedium, color = p.text)
                    Ic(if (tools) R.drawable.ic_chevron_right else R.drawable.ic_chevron_left, null, Modifier.size(16.dp), tint = p.muted)
                }
            }
        }
        // The label was scrolled or zoomed out of sight: offer the way back.
        val labelBox = Rect(origin, Size(info.width * ppm, info.height * ppm))
        val onScreen = labelBox.intersect(Rect(0f, 0f, w, h))
        val lost = onScreen.width <= 0f || onScreen.height <= 0f ||
            onScreen.width * onScreen.height < minOf(labelBox.width * labelBox.height, w * h) * 0.05f
        if (lost) {
            Button(
                onClick = { zoom = 1f; pan = Offset.Zero },
                modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 16.dp),
                colors = ButtonDefaults.buttonColors(containerColor = p.accent),
                shape = RoundedCornerShape(50),
            ) {
                Ic(R.drawable.ic_locate, null, tint = Color.White)
                Spacer(Modifier.width(8.dp))
                Text(T("Back to label"))
            }
        }
    }
}

/** Labels across: edit one at a time (with a switcher) or all together. */
@Composable
private fun SectionBar(s: AppState, info: LabelInfo) {
    val count = info.columns * info.rows
    val section = s.section.coerceIn(0, count - 1)
    Row(
        Modifier.fillMaxWidth().background(pal.panel).horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FilterChip(info.editEach, { s.updateLabel(JSONObject().put("edit_each", true)) }, { Text(T("Each label")) })
        Spacer(Modifier.width(6.dp))
        FilterChip(!info.editEach, { s.updateLabel(JSONObject().put("edit_each", false)) }, { Text(T("All together")) })
        if (info.editEach) {
            Spacer(Modifier.width(10.dp))
            IconAction(R.drawable.ic_chevron_left, "Previous label", enabled = section > 0) { s.section = section - 1; s.selected = null }
            (0 until count).forEach { i ->
                Text(
                    "${i + 1}",
                    color = if (i == section) Color.White else pal.text,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 2.dp).clip(RoundedCornerShape(50)).background(if (i == section) pal.accent else pal.raised)
                        .clickable(onClickLabel = "Label ${i + 1} of $count") { s.section = i; s.selected = null }.padding(horizontal = 12.dp, vertical = 6.dp),
                )
            }
            IconAction(R.drawable.ic_chevron_right, "Next label", enabled = section + 1 < count) { s.section = section + 1; s.selected = null }
        }
    }
}

/** Why an object of the label on screen is not drawn. It stays until that is put right; a tap opens the object. */
@Composable
private fun UnseenBar(s: AppState, info: LabelInfo) {
    val (element, why) = s.unseen.firstOrNull() ?: return
    val more = s.unseen.size - 1
    Row(
        Modifier.fillMaxWidth().background(pal.danger.copy(alpha = 0.10f).compositeOver(pal.panel))
            .then(if (element >= 0) Modifier.clickable(onClickLabel = "Show it") { s.showObject(info, element) } else Modifier)
            .heightIn(min = 44.dp).padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ic(R.drawable.ic_alert, null, Modifier.size(18.dp), tint = pal.danger)
        Spacer(Modifier.width(8.dp))
        Text(why + if (more > 0) " (and $more more)" else "", Modifier.weight(1f), color = pal.danger, style = MaterialTheme.typography.bodySmall)
        if (element >= 0) Ic(R.drawable.ic_chevron_right, null, Modifier.size(16.dp), tint = pal.danger)
    }
}

@Composable
private fun RecordBar(s: AppState, info: LabelInfo) {
    if (info.pages <= 1) return
    var jump by remember { mutableStateOf(false) }
    // Data labels have records; a numbered series has labels; several across make rows.
    val unit = if (info.columns * info.rows > 1) "Row" else if (info.dataName != null) "Record" else "Label"
    Row(
        Modifier.fillMaxWidth().background(pal.panel).padding(horizontal = 8.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconAction(R.drawable.ic_chevrons_left, "First ${unit.lowercase()}", enabled = s.page > 0) { s.goTo(0) }
        IconAction(R.drawable.ic_chevron_left, "Previous ${unit.lowercase()}", enabled = s.page > 0) { s.goTo(s.page - 1) }
        Grow()
        Tip("Tap to see every ${unit.lowercase()}: search its data, scan its code or type its number") {
            androidx.compose.material3.OutlinedButton({ jump = true }, shape = RoundedCornerShape(50), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 14.dp, vertical = 4.dp)) {
                Text("$unit ${s.page + 1} of ${info.pages}", fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.width(6.dp))
                Ic(R.drawable.ic_search, null, Modifier.size(16.dp))
            }
        }
        Grow()
        IconAction(R.drawable.ic_chevron_right, "Next ${unit.lowercase()}", enabled = s.page + 1 < info.pages) { s.goTo(s.page + 1) }
        IconAction(R.drawable.ic_chevrons_right, "Last ${unit.lowercase()}", enabled = s.page + 1 < info.pages) { s.goTo(info.pages - 1) }
    }
    if (jump) RecordPicker(s, info) { jump = false }
}

/**
 * Whether the chosen printer can be reached now: a Bluetooth printer's link (tap to
 * connect), or whether the device of a remote printer is online.
 */
@Composable
fun LinkStatus(s: AppState) {
    val p = s.printer ?: return
    if (p.remote) {
        // Keep the other device's online state fresh while its printer is chosen.
        androidx.compose.runtime.LaunchedEffect(p.host) {
            while (true) { s.refreshRemote(); kotlinx.coroutines.delay(15_000) }
        }
    }
    val (text, color, tip) = when {
        p.remote -> {
            val online = s.remoteDevices.firstOrNull { it.host == p.host }?.online
            when (online) {
                true -> Triple("Online", pal.success, "${p.via} is open and can print")
                false -> Triple("Offline", pal.muted, "Open LL Studio on ${p.via}; prints sent now wait for it")
                null -> return
            }
        }
        p.link == Link.Tcp && (p.language == Language.Zpl || p.language == Language.Tspl) -> {
            NetworkStatus(s, p)
            return
        }
        p.link != Link.Ble && p.link != Link.Classic -> return
        s.linking -> Triple("Connecting…", pal.muted, "Connecting to ${p.name}")
        s.linked.equals(p.address, ignoreCase = true) -> Triple("Connected", pal.success, "${p.name} is connected")
        else -> Triple("Not connected", pal.muted, "Tap to connect now. Printing connects by itself.")
    }
    Tip(tip) {
        Row(
            Modifier.clip(RoundedCornerShape(50))
                .clickable(enabled = !p.remote && text == "Not connected", onClickLabel = "Connect") { s.connectPrinter() }
                .padding(horizontal = 6.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(8.dp).clip(RoundedCornerShape(50)).background(color))
            Spacer(Modifier.width(5.dp))
            Text(text, color = color, style = MaterialTheme.typography.labelMedium, maxLines = 1)
        }
    }
}

/**
 * What a network Zebra or TSPL printer says about itself (ready, out of paper, head open…),
 * asked every 15 seconds while the print panel is open and never while a job is sending.
 */
@Composable
private fun NetworkStatus(s: AppState, p: Printer) {
    var status by remember(p.address) { mutableStateOf<Pair<Boolean, String>?>(null) }
    var problem by remember(p.address) { mutableStateOf<String?>(null) }
    androidx.compose.runtime.LaunchedEffect(p.address, p.language, s.printing) {
        while (!s.printing) {
            Engine.cloud("printer_status", JSONObject().put("address", p.address).put("language", p.language.code))
                .onSuccess { r -> JSONObject(r).let { status = it.optBoolean("ready") to it.optString("text"); problem = null } }
                .onFailure { problem = it.message ?: "No answer"; status = null }
            kotlinx.coroutines.delay(15_000)
        }
    }
    val (text, color, tip) = when {
        status != null -> Triple(status!!.second, if (status!!.first) pal.success else pal.danger, "What ${p.name} reports about itself")
        problem != null -> Triple("No status", pal.muted, problem!!)
        else -> return
    }
    Tip(tip) {
        Row(Modifier.padding(horizontal = 6.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(8.dp).clip(RoundedCornerShape(50)).background(color))
            Spacer(Modifier.width(5.dp))
            Text(text, color = color, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
fun LabelScreen(s: AppState, snackbar: SnackbarHostState) {
    val info = s.label ?: return
    val context = androidx.compose.ui.platform.LocalContext.current
    var menu by remember { mutableStateOf(false) }
    var settings by remember { mutableStateOf(false) }
    var objectsOpen by remember(info.id, s.editing) { mutableStateOf(false) }
    var leaving by remember { mutableStateOf(false) }
    var naming by remember(info.id) { mutableStateOf(false) }
    LaunchedEffect(s.askLeave) { if (s.askLeave) leaving = true }
    LaunchedEffect(leaving) { if (!leaving) s.askLeave = false }
    val dataPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let(s::attachData) }
    BackHandler {
        when {
            s.selected != null && s.editing -> s.selected = null
            s.editing -> s.editing = false
            info.dirty -> leaving = true
            else -> s.closeLabel()
        }
    }
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        Surface(color = pal.panel, shadowElevation = 1.dp) {
            Row(Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 4.dp, vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                IconAction(R.drawable.ic_arrow_left, T("Back")) { if (info.dirty) leaving = true else s.closeLabel() }
                Column(Modifier.weight(1f)) {
                    Text(info.name.ifBlank { "Untitled label" } + if (info.dirty) " •" else "", fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(Units.size(info.width, info.height) + (info.dataName?.let { " · $it" } ?: ""), color = pal.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                // Undo and redo only while editing, leaving room for the name.
                if (s.editing) {
                    IconAction(R.drawable.ic_undo, "Undo", enabled = info.canUndo) { s.undo() }
                    IconAction(R.drawable.ic_redo, "Redo", enabled = info.canRedo) { s.redo() }
                    // The print bar sits where the tools are; this goes straight to it.
                    IconAction(R.drawable.ic_printer, T("Print")) { s.editing = false; s.selected = null }
                } else {
                    IconAction(R.drawable.ic_pencil, "Edit label") { s.editing = true }
                }
                if (info.dirty || info.id == null) {
                    Box(Modifier.tour(s, "save")) { IconAction(R.drawable.ic_save, T("Save")) { if (info.nameIdea != null) naming = true else s.save() } }
                }
                Box {
                    IconAction(R.drawable.ic_more, "More") { menu = true }
                    DropdownMenu(menu, { menu = false }) {
                        if (s.editing) {
                            DropdownMenuItem({ Text(T("Select object")) }, { menu = false; objectsOpen = true }, leadingIcon = { Ic(R.drawable.ic_layers, null) })
                        }
                        DropdownMenuItem({ Text("Label size & settings") }, { menu = false; settings = true }, leadingIcon = { Ic(R.drawable.ic_sliders, null) })
                        if (info.columns > 1 || info.rows > 1) {
                            DropdownMenuItem({ Text("Copy the first label to all") }, { menu = false; s.call("fill_across") }, leadingIcon = { Ic(R.drawable.ic_columns_2, null) })
                        }
                        if (s.dataFiles.isNotEmpty()) {
                            DropdownMenuItem({ Text("Attach a saved data file") }, { menu = false; s.screen = Screen.DataFiles }, leadingIcon = { Ic(R.drawable.ic_folder, null) })
                        }
                        DropdownMenuItem({ Text("Share as a picture") }, {
                            menu = false
                            s.scope.launch {
                                com.lumevo.labelstudio.core.Engine.call("snapshot", org.json.JSONObject().put("dpi", 300).put("page", s.page))
                                    .onSuccess { shareFile(context, java.io.File(org.json.JSONObject(it).getString("path")), "image/png") }
                                    .onFailure { s.say(it.message ?: "Could not make the picture", true) }
                            }
                        }, leadingIcon = { Ic(R.drawable.ic_share_2, null) })
                        DropdownMenuItem(
                            { Text(if (info.dataName == null) "Attach CSV or Excel data" else "Replace data") },
                            { menu = false; dataPicker.launch(arrayOf("text/*", "application/vnd.ms-excel", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "application/octet-stream")) },
                            leadingIcon = { Ic(R.drawable.ic_database, null) },
                        )
                        if (info.dataName != null) {
                            DropdownMenuItem({ Text("Remove data") }, { menu = false; s.clearData() }, leadingIcon = { Ic(R.drawable.ic_x, null) })
                        }
                        DropdownMenuItem({ Text("Print alignment sheet") }, { menu = false; s.print(alignment = true) }, leadingIcon = { Ic(R.drawable.ic_fit, null) })
                        DropdownMenuItem({ Text(T("Printers")) }, { menu = false; s.screen = Screen.Printers }, leadingIcon = { Ic(R.drawable.ic_printer, null) })
                    }
                }
            }
        }
        @Composable
        fun ColumnScope.label() {
            if (s.editing && info.columns * info.rows > 1) SectionBar(s, info)
            Box(Modifier.weight(1f)) {
                LabelCanvas(s, info, Modifier.fillMaxSize(), objectsOpen) { objectsOpen = it }
                ContinueGuide(s, Modifier.align(Alignment.TopCenter).padding(top = 4.dp))
                SnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter))
            }
            UnseenBar(s, info)
            RecordBar(s, info)
        }
        // Lying down, the tools stand beside the label: under it they would leave a thin strip.
        val screen = androidx.compose.ui.platform.LocalConfiguration.current
        if (screen.screenWidthDp >= 560 && screen.screenHeightDp < 520) {
            Row(Modifier.weight(1f).navigationBarsPadding()) {
                Column(Modifier.weight(1f)) { label() }
                androidx.compose.material3.VerticalDivider(color = pal.border)
                Box(Modifier.width((screen.screenWidthDp * 0.46f).coerceIn(300f, 400f).dp).fillMaxHeight().background(pal.panel)) {
                    if (s.editing) Column(Modifier.verticalScroll(rememberScrollState())) { EditBar(s, info) } else PrintPanel(s, info, beside = true)
                }
            }
        } else {
            label()
            HorizontalDivider(color = pal.border)
            Box(Modifier.navigationBarsPadding()) {
                if (s.editing) EditBar(s, info) else PrintPanel(s, info)
            }
        }
    }
    if (s.showInspector) s.selected?.let { i -> info.objects.getOrNull(i) }?.let { Inspector(s, info, it) } ?: run { s.showInspector = false }
    if (settings) LabelSettings(s, info) { settings = false }
    // A label without a name of its own gets one when it is first saved.
    var name by remember(info.nameIdea) { mutableStateOf(TextFieldValue(info.nameIdea.orEmpty(), TextRange(0, info.nameIdea.orEmpty().length))) }
    @Composable
    fun nameField() = OutlinedTextField(name, { name = it.copy(text = it.text.take(60)) }, label = { Text(T("Name")) }, singleLine = true, modifier = Modifier.fillMaxWidth())
    if (naming && !leaving) {
        AlertDialog(
            onDismissRequest = { naming = false },
            title = { Text(T("Name this label")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("To find it again under Templates. It is not printed.", color = pal.muted)
                    nameField()
                }
            },
            confirmButton = { TextButton({ naming = false; s.saveAs(name.text, close = false) }) { Text(T("Save")) } },
            dismissButton = { TextButton({ naming = false }) { Text(T("Cancel")) } },
        )
    }
    if (leaving) {
        AlertDialog(
            onDismissRequest = { leaving = false },
            title = { Text(T("Save changes?")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Save this label before leaving? Saved labels are under Templates › My labels.")
                    if (info.nameIdea != null) nameField()
                }
            },
            confirmButton = { TextButton({ leaving = false; s.saveAs(if (info.nameIdea != null) name.text else "", close = true) }) { Text(T("Save")) } },
            dismissButton = {
                Row {
                    TextButton({ leaving = false; s.closeLabel() }) { Text(T("Don't save"), color = pal.danger) }
                    TextButton({ leaving = false }) { Text(T("Cancel")) }
                }
            },
        )
    }
}
