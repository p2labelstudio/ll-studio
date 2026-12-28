package com.lumevo.labelstudio.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.Template
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private val thumbs = LruCache<String, Bitmap>(160)

/** A label picture fitted inside a grey box, as paper on a desk. */
@Composable
private fun Paper(bitmap: Bitmap?, width: Float, height: Float, round: Boolean, modifier: Modifier) {
    BoxWithConstraints(modifier.clip(RoundedCornerShape(8.dp)).background(pal.canvas).padding(10.dp), contentAlignment = Alignment.Center) {
        val ratio = (width / height).coerceIn(0.2f, 12f)
        val wide = ratio >= maxWidth / maxHeight
        Box(
            Modifier
                .then(if (wide) Modifier.fillMaxWidth() else Modifier.fillMaxHeight())
                .aspectRatio(ratio, matchHeightConstraintsFirst = !wide)
                .clip(if (round) RoundedCornerShape(50) else RoundedCornerShape(2.dp))
                .background(Color.White),
            contentAlignment = Alignment.Center,
        ) {
            bitmap?.let { Image(it.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit) }
        }
    }
}

@Composable
internal fun SearchBox(value: String, hint: String, onChange: (String) -> Unit) {
    TextField(
        value = value,
        onValueChange = onChange,
        placeholder = { Text(hint, maxLines = 1) },
        leadingIcon = { Ic(R.drawable.ic_search, null) },
        trailingIcon = { if (value.isNotEmpty()) IconAction(R.drawable.ic_x, "Clear search") { onChange("") } },
        singleLine = true,
        shape = RoundedCornerShape(12.dp),
        colors = TextFieldDefaults.colors(
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
            focusedContainerColor = pal.panel,
            unfocusedContainerColor = pal.panel,
        ),
        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
    )
}

@Composable
internal fun CategoryChip(icon: Int, text: String, on: Boolean, onClick: () -> Unit) {
    Row(
        Modifier
            .clip(RoundedCornerShape(50))
            .background(if (on) pal.accent else pal.panel)
            .border(1.dp, if (on) pal.accent else pal.border, RoundedCornerShape(50))
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ic(icon, null, Modifier.size(16.dp), tint = if (on) Color.White else pal.muted)
        Spacer(Modifier.width(6.dp))
        Text(text, color = if (on) Color.White else pal.text, style = MaterialTheme.typography.labelLarge, maxLines = 1)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun CatalogCard(s: AppState, e: CatalogEntry, onLook: () -> Unit) {
    val bitmap by produceState(thumbs.get(e.id), e.id) {
        if (value == null) {
            value = s.catalogThumb(e.id)?.let { path -> withContext(Dispatchers.IO) { BitmapFactory.decodeFile(path) } }?.also { thumbs.put(e.id, it) }
        }
    }
    Column(
        Modifier
            .clip(RoundedCornerShape(12.dp))
            .background(pal.panel)
            .border(1.dp, pal.border, RoundedCornerShape(12.dp))
            .combinedClickable(onClickLabel = "Open in the editor", onLongClickLabel = "Quick look", onLongClick = onLook) { s.openCatalog(e.id) }
            .padding(8.dp),
    ) {
        Paper(bitmap, e.width, e.height, e.round, Modifier.fillMaxWidth().height(104.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(start = 2.dp, top = 6.dp)) {
                Text(e.name, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(e.size, color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
            val on = e.id in s.starred
            IconAction(R.drawable.ic_star, if (on) "Remove star" else "Star to find it quickly", on = on) { s.toggleStar(e.id) }
        }
    }
}

@Composable
private fun QuickLook(s: AppState, e: CatalogEntry, onDismiss: () -> Unit) {
    val bitmap = thumbs.get(e.id)
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(e.name) },
        text = {
            Column {
                Paper(bitmap, e.width, e.height, e.round, Modifier.fillMaxWidth().height(220.dp))
                Text("${e.size} · ${s.categories.firstOrNull { it.id == e.category }?.name.orEmpty()}", color = pal.muted, modifier = Modifier.padding(top = 8.dp))
                Text("Opens as a new label. Change the text, then save or print.", style = MaterialTheme.typography.bodySmall, color = pal.muted)
            }
        },
        confirmButton = { TextButton({ onDismiss(); s.openCatalog(e.id) }) { Text("Use this template") } },
        dismissButton = { TextButton(onDismiss) { Text(T("Cancel")) } },
    )
}

@Composable
private fun CatalogPane(s: AppState) {
    val context = LocalContext.current
    var look by remember { mutableStateOf<CatalogEntry?>(null) }
    var asking by remember { mutableStateOf(false) }
    SearchBox(s.catalogQuery, "Search templates: “price 50x30”, “cable”…", s::searchCatalog)
    if (s.catalogQuery.isBlank()) {
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            s.categories.firstOrNull { it.id == "popular" }?.let { CategoryChip(iconOf(it.icon), it.name, s.category == it.id) { s.pickCategory(it.id) } }
            CategoryChip(R.drawable.ic_heart, "Starred", s.category == "starred") { s.pickCategory("starred") }
            s.categories.filter { it.id != "popular" }.forEach { c -> CategoryChip(iconOf(c.icon), c.name, s.category == c.id) { s.pickCategory(c.id) } }
        }
    }
    if (s.catalog.isEmpty()) {
        Column(Modifier.fillMaxSize().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Ic(R.drawable.ic_layout_grid, null, Modifier.size(40.dp), tint = pal.muted)
            Spacer(Modifier.height(10.dp))
            Text(if (s.category == "starred" && s.catalogQuery.isBlank()) "No starred templates yet" else "No template matches", style = MaterialTheme.typography.titleMedium)
            Text(
                if (s.category == "starred" && s.catalogQuery.isBlank()) "Tap the star on a template to keep it here." else "Try a shorter word, or a size such as 50x30.",
                color = pal.muted,
                textAlign = TextAlign.Center,
            )
            TextButton({ asking = true }) { Text("Request a template") }
        }
    } else {
        LazyVerticalGrid(
            columns = GridCells.Adaptive(160.dp),
            contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 6.dp, bottom = 24.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(s.catalog, key = { it.id }) { e -> CatalogCard(s, e) { look = e } }
            item(span = { androidx.compose.foundation.lazy.grid.GridItemSpan(maxLineSpan) }) {
                TextButton({ asking = true }, Modifier.fillMaxWidth()) { Text("Missing a label? Request a template") }
            }
        }
    }
    look?.let { QuickLook(s, it) { look = null } }
    if (asking) {
        var what by remember { mutableStateOf("") }
        var size by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { asking = false },
            title = { Text("Request a template") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Tell us what label you need and we will add it.", color = pal.muted)
                    OutlinedTextField(what, { what = it.take(400) }, label = { Text("What is the label for?") }, minLines = 2)
                    OutlinedTextField(size, { size = it.take(40) }, label = { Text("Size in mm (optional)") }, singleLine = true)
                }
            },
            confirmButton = {
                TextButton({
                    asking = false
                    sendFeedback(context, "Template request", "$what\nSize: $size")
                }, enabled = what.isNotBlank()) { Text(T("Send")) }
            },
            dismissButton = { TextButton({ asking = false }) { Text(T("Cancel")) } },
        )
    }
}

@Composable
private fun Thumb(t: Template, modifier: Modifier = Modifier) {
    val key = "${t.id}-${t.revision}"
    val bitmap by produceState(thumbs.get(key), key) {
        if (value == null) {
            value = withContext(Dispatchers.IO) { BitmapFactory.decodeFile(t.thumb)?.also { thumbs.put(key, it) } }
        }
    }
    Paper(bitmap, t.width, t.height, false, modifier)
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Card(t: Template, s: AppState) {
    var menu by remember { mutableStateOf(false) }
    var renaming by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    var sharing by remember { mutableStateOf(false) }
    var access by remember { mutableStateOf(false) }
    Column(
        Modifier
            .clip(RoundedCornerShape(12.dp))
            .background(pal.panel)
            .border(1.dp, pal.border, RoundedCornerShape(12.dp))
            .combinedClickable(onClickLabel = T("Open"), onLongClickLabel = "More", onLongClick = { menu = true }) { s.open(t.id) }
            .padding(8.dp),
    ) {
        Box {
            Thumb(t, Modifier.fillMaxWidth().height(100.dp))
            // Where it lives, at a glance.
            Row(
                Modifier.padding(4.dp).clip(RoundedCornerShape(50)).background(if (t.cloud) pal.accent else pal.raised)
                    .border(1.dp, if (t.cloud) pal.accent else pal.border, RoundedCornerShape(50)).padding(horizontal = 7.dp, vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val tint = if (t.cloud) Color.White else pal.muted
                Ic(if (t.cloud) R.drawable.ic_cloud else R.drawable.ic_smartphone, null, Modifier.size(12.dp), tint = tint)
                Spacer(Modifier.width(4.dp))
                Text(if (!t.cloud) "This phone" else (if (s.plan.inTeam) "Team" else "Cloud") + if (t.synced) "" else " · syncing", color = tint, style = MaterialTheme.typography.labelSmall)
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(start = 2.dp, top = 6.dp)) {
                Text(t.name, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(Units.size(t.width, t.height), color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
            Box {
                IconAction(R.drawable.ic_more, "More actions") { menu = true }
                DropdownMenu(menu, { menu = false }) {
                    DropdownMenuItem({ Text(T("Edit")) }, { menu = false; s.open(t.id, edit = true) }, leadingIcon = { Ic(R.drawable.ic_pencil, null) })
                    DropdownMenuItem({ Text(if (t.favourite) "Remove star" else "Star") }, { menu = false; s.favourite(t) }, leadingIcon = { Ic(R.drawable.ic_star, null) })
                    if (s.plan.canDesign) DropdownMenuItem(
                        { Text(if (s.plan.inTeam) { if (t.cloud) "Stop sharing with the team" else "Share with the team" } else if (t.cloud) "Take out of the cloud" else "Keep in the cloud") },
                        { menu = false; s.setCloud(t, !t.cloud) },
                        leadingIcon = { Ic(if (t.cloud) R.drawable.ic_cloud_off else R.drawable.ic_cloud_upload, null) },
                    )
                    if (t.cloud && s.plan.canRestrict) DropdownMenuItem({ Text("Who can use this") }, { menu = false; access = true }, leadingIcon = { Ic(R.drawable.ic_lock, null) })
                    DropdownMenuItem({ Text(if (s.plan.inTeam) "Send a copy" else T("Share")) }, { menu = false; sharing = true }, leadingIcon = { Ic(R.drawable.ic_share_2, null) })
                    // Print-only members use the team's labels as they are.
                    if (s.plan.canDesign) {
                    HorizontalDivider()
                    DropdownMenuItem({ Text("Rename or tag") }, { menu = false; renaming = true }, leadingIcon = { Ic(R.drawable.ic_tag, null) })
                    DropdownMenuItem({ Text(T("Duplicate")) }, { menu = false; s.duplicate(t) }, leadingIcon = { Ic(R.drawable.ic_copy, null) })
                    DropdownMenuItem({ Text(T("Delete"), color = pal.danger) }, { menu = false; deleting = true }, leadingIcon = { Ic(R.drawable.ic_trash, null, tint = pal.danger) })
                    }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            if (t.favourite) Ic(R.drawable.ic_star, "Starred", Modifier.size(14.dp), tint = pal.warning)
            if (t.format != "lsp") Chip(t.source, pal.accent)
            if (t.records > 0) Chip("${t.records} records", pal.muted)
            if (t.tag.isNotBlank()) Chip(t.tag, pal.success)
        }
    }
    if (sharing) ShareDialog(s, t) { sharing = false }
    if (access) LabelAccessSheet(s, t.id) { access = false }
    if (renaming) {
        var name by remember { mutableStateOf(t.name) }
        var tag by remember { mutableStateOf(t.tag) }
        AlertDialog(
            onDismissRequest = { renaming = false },
            title = { Text(T("Rename")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(name, { name = it }, label = { Text(T("Name")) }, singleLine = true)
                    OutlinedTextField(tag, { tag = it }, label = { Text("Tag") }, singleLine = true)
                }
            },
            confirmButton = { TextButton({ renaming = false; s.rename(t, name.trim(), tag.trim()) }) { Text(T("Save")) } },
            dismissButton = { TextButton({ renaming = false }) { Text(T("Cancel")) } },
        )
    }
    if (deleting) {
        AlertDialog(
            onDismissRequest = { deleting = false },
            title = { Text("Delete ${t.name}?") },
            text = { Text(if (t.cloud && s.plan.inTeam) "It is removed for the whole team. An owner or admin can restore it for 30 days." else if (t.cloud) "It is removed from this phone and from your other devices." else "It is removed from this phone.") },
            confirmButton = { TextButton({ deleting = false; s.delete(t) }) { Text(T("Delete"), color = pal.danger) } },
            dismissButton = { TextButton({ deleting = false }) { Text("Keep") } },
        )
    }
}

@Composable
private fun LibraryPane(s: AppState) {
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { s.import(it) }
    var starredOnly by rememberSaveable { mutableStateOf(false) }
    // Null: all labels. The choice shows when some are only on this phone and some are not.
    var place by rememberSaveable { mutableStateOf<Boolean?>(null) }
    SearchBox(s.query, "Search your labels, their text and data", s::search)
    Row(Modifier.padding(horizontal = 12.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        val personal = s.templates.count { !it.cloud }
        val cloud = s.templates.size - personal
        if (personal > 0 && cloud > 0) Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            CategoryChip(R.drawable.ic_templates, "All", place == null) { place = null }
            Tip(if (s.plan.inTeam) "Labels your team shares" else "Labels on all your signed-in devices") { CategoryChip(R.drawable.ic_cloud, "${if (s.plan.inTeam) "Team" else "Synced"} ($cloud)", place == true) { place = true } }
            Tip("Labels kept only on this phone") { CategoryChip(R.drawable.ic_smartphone, "This phone ($personal)", place == false) { place = false } }
        } else {
            Grow()
        }
        IconAction(R.drawable.ic_star, if (starredOnly) "Showing starred labels (tap for all)" else "Show starred labels only", on = starredOnly) { starredOnly = !starredOnly }
        IconAction(R.drawable.ic_download, "Import a label file (.lsp, BarTender .btw, Weida .wdfx, ZPL .zpl or .prn)") { importer.launch(arrayOf("*/*")) }
    }
    val where = place.takeIf { s.templates.any { it.cloud } && s.templates.any { !it.cloud } }
    val shown = s.templates.filter { (where == null || it.cloud == where) && (!starredOnly || it.favourite) }
    SyncRefresh(s, Modifier.fillMaxSize()) {
    if (!s.loading && shown.isEmpty()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Ic(R.drawable.ic_templates, null, Modifier.size(40.dp), tint = pal.muted)
            Spacer(Modifier.height(10.dp))
            Text(if (s.query.isBlank()) "No labels here yet" else "No label matches", style = MaterialTheme.typography.titleMedium)
            Text(
                when {
                    s.query.isNotBlank() -> "Every word must appear in the name, tag, label text or data."
                    starredOnly -> "Star a label from its ⋯ menu to keep it here."
                    s.signedIn && s.plan.inTeam -> "Labels you or your team save appear here, on every device."
                    s.signedIn && s.plan.sync && !s.keepNewHere -> "Labels you save appear here, on every device you sign in on. Start from New label or a ready-made template, or import a .lsp, BarTender (.btw) or Weida (.wdfx) file."
                    else -> "Labels you save stay on this phone. Start from New label or a ready-made template, or import a .lsp, BarTender (.btw) or Weida (.wdfx) file."
                },
                color = pal.muted,
                textAlign = TextAlign.Center,
            )
        }
    } else {
        LazyVerticalGrid(
            columns = GridCells.Adaptive(160.dp),
            contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 6.dp, bottom = 24.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(shown, key = { it.id }) { t -> Card(t, s) }
        }
    }
    }
}

/** Ready-made templates and the user's saved labels. */
@Composable
fun TemplatesTab(s: AppState) {
    // Your own labels first; the ready-made ones are a tap away.
    var mine by rememberSaveable { mutableStateOf(true) }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 12.dp, top = 10.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(T("Templates"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            Grow()
            PrinterChip(s)
        }
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
            SegmentedButton(mine, { mine = true }, SegmentedButtonDefaults.itemShape(0, 2)) { Text("My labels (${s.templates.size})") }
            SegmentedButton(!mine, { mine = false }, SegmentedButtonDefaults.itemShape(1, 2)) { Text(T("Ready-made")) }
        }
        if (mine) LibraryPane(s) else CatalogPane(s)
    }
}
