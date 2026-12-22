package com.lumevo.labelstudio.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.Engine
import com.lumevo.labelstudio.core.LabelInfo
import kotlinx.coroutines.delay
import org.json.JSONObject

/** One label in the record list: its number, main values and what matched. */
private data class Found(val page: Int, val cells: List<String>, val text: String, val exact: Boolean, val number: Boolean)

/**
 * Every record of the label in a list, the current one marked. Search finds records by
 * anything in their data or printed text, and the scanner finds the one whose code is
 * scanned (a label already printed, a box, a part).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RecordPicker(s: AppState, info: LabelInfo, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val unit = if (info.dataName != null) "record" else "label"
    var query by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<Found>?>(null) }
    var total by remember { mutableStateOf(0) }
    // A scanned code that is exactly one record's goes straight there.
    var scanned by remember { mutableStateOf(false) }
    val list = rememberLazyListState()

    LaunchedEffect(query) {
        if (query.isNotEmpty() && !scanned) delay(200)
        val reply = Engine.call("find_records", JSONObject().put("query", query)).getOrNull()?.let(::JSONObject) ?: return@LaunchedEffect
        val a = reply.getJSONArray("results")
        val rows = (0 until a.length()).map { i ->
            val o = a.getJSONObject(i)
            val c = o.getJSONArray("cells")
            Found(o.getInt("page"), (0 until c.length()).map(c::getString), o.optString("text"), o.optBoolean("exact"), o.optBoolean("number"))
        }
        total = reply.optInt("total")
        found = rows
        val exact = rows.filter { it.exact }
        if (scanned && exact.size == 1) {
            s.goTo(exact[0].page)
            s.say("Found ${unit} ${exact[0].page + 1}")
            onDismiss()
            return@LaunchedEffect
        }
        scanned = false
        // The list opens on the label shown now.
        if (query.isEmpty()) list.scrollToItem((s.page - 2).coerceAtLeast(0)) else list.scrollToItem(0)
    }

    ModalBottomSheet(onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = pal.panel) {
        Column(Modifier.navigationBarsPadding().fillMaxWidth().fillMaxHeight(0.85f)) {
            Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(if (unit == "record") "Find a record" else "Find a label", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                Text("${info.pages} ${unit}s · now ${s.page + 1}", color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
            Row(Modifier.padding(start = 12.dp, end = 6.dp, top = 6.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                TextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("Search data or $unit no.", maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    leadingIcon = { Ic(R.drawable.ic_search, null) },
                    trailingIcon = { if (query.isNotEmpty()) IconAction(R.drawable.ic_x, "Clear search") { query = "" } },
                    singleLine = true,
                    shape = RoundedCornerShape(12.dp),
                    colors = TextFieldDefaults.colors(
                        focusedIndicatorColor = Color.Transparent,
                        unfocusedIndicatorColor = Color.Transparent,
                        focusedContainerColor = pal.raised,
                        unfocusedContainerColor = pal.raised,
                    ),
                    modifier = Modifier.weight(1f),
                )
                IconAction(R.drawable.ic_scan_barcode, "Scan a barcode or QR code to find its $unit") {
                    // Google's scanner needs no camera permission and returns the code's text.
                    GmsBarcodeScanning.getClient(context).startScan()
                        .addOnSuccessListener { code ->
                            val value = code.rawValue.orEmpty().trim()
                            if (value.isNotEmpty()) { scanned = true; query = value }
                        }
                        .addOnFailureListener { s.say(it.message ?: "The scanner is not available on this phone", true) }
                }
            }
            val rows = found
            if (query.isNotBlank() && rows != null) {
                Text(
                    when (total) {
                        0 -> if (rows.any { it.number }) "No $unit holds “$query”; tap below to go to $unit $query" else "No $unit holds “$query”"
                        1 -> "1 $unit holds “$query”"
                        else -> "$total ${unit}s hold “$query”"
                    },
                    color = pal.muted,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 2.dp),
                )
            }
            LazyColumn(state = list, modifier = Modifier.weight(1f)) {
                items(rows.orEmpty(), key = { "${it.number}-${it.page}" }) { r ->
                    RecordRow(r, current = r.page == s.page && !r.number, unit = unit, query = query) {
                        s.goTo(r.page)
                        onDismiss()
                    }
                    HorizontalDivider(color = pal.border)
                }
            }
        }
    }
}

@Composable
private fun RecordRow(r: Found, current: Boolean, unit: String, query: String, onClick: () -> Unit) {
    val ink = if (current) Color.White else pal.text
    Row(
        Modifier.fillMaxWidth()
            .background(if (current) pal.accent else Color.Transparent)
            .clickable(onClickLabel = "Go to this $unit", onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // The record's number, always the same width so the values line up.
        Text(
            "${r.page + 1}",
            color = if (current) Color.White else pal.muted,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.End,
            style = MaterialTheme.typography.labelLarge,
            modifier = Modifier.widthIn(min = 40.dp),
        )
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            if (r.number) {
                Text("Go to $unit ${r.page + 1}", color = pal.accent, fontWeight = FontWeight.SemiBold)
                return@Column
            }
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                r.cells.forEachIndexed { i, c ->
                    Text(
                        c,
                        color = ink,
                        fontWeight = if (i == 0) FontWeight.SemiBold else FontWeight.Normal,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        style = MaterialTheme.typography.bodyMedium,
                        // Long values get more room than short ones.
                        modifier = Modifier.weight(c.length.coerceIn(4, 28).toFloat()),
                    )
                }
            }
            // What matched, when it is not already shown.
            val shown = r.cells.any { r.text.endsWith(it) }
            if (query.isNotBlank() && r.text.isNotEmpty() && !shown) {
                Text(r.text, color = if (current) Color.White else pal.muted, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall)
            }
        }
        if (r.exact) {
            Spacer(Modifier.width(8.dp))
            Box(Modifier.clip(RoundedCornerShape(50)).background(if (current) Color.White else pal.success).padding(horizontal = 8.dp, vertical = 2.dp)) {
                Text("Exact", color = if (current) pal.accent else Color.White, style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}
