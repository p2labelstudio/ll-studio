package com.lumevo.labelstudio.ui

import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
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
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.Template
import com.lumevo.labelstudio.print.Link
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

val SpreadsheetTypes = arrayOf(
    "text/*", "application/vnd.ms-excel", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.oasis.opendocument.spreadsheet", "application/octet-stream",
)

/** Top bar of a screen opened over the tabs. */
@Composable
fun TopBar(title: String, onBack: () -> Unit, actions: @Composable () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().background(pal.panel).statusBarsPadding().padding(horizontal = 4.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconAction(R.drawable.ic_arrow_left, T("Back"), onClick = onBack)
        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(start = 4.dp))
        actions()
    }
}

/** A tappable tile: icon over a caption. */
@Composable
fun Tile(icon: Int, title: String, hint: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Column(
        modifier
            .clip(RoundedCornerShape(14.dp))
            .background(pal.panel)
            .border(1.dp, pal.border, RoundedCornerShape(14.dp))
            .clickable(onClickLabel = title, onClick = onClick)
            .padding(12.dp),
    ) {
        Box(Modifier.size(36.dp).clip(RoundedCornerShape(10.dp)).background(pal.accentSoft), contentAlignment = Alignment.Center) {
            Ic(icon, null, tint = pal.accent)
        }
        Spacer(Modifier.height(8.dp))
        Text(T(title), fontWeight = FontWeight.SemiBold)
        Text(T(hint), color = pal.muted, style = MaterialTheme.typography.bodySmall)
    }
}

/** Tiles side by side, all as tall as the tallest; under each other when the text is large. */
@Composable
fun TileRow(vararg tiles: @Composable (Modifier) -> Unit) {
    val large = androidx.compose.ui.platform.LocalDensity.current.fontScale > if (tiles.size > 2) 1.15f else 1.4f
    if (large) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { tiles.forEach { it(Modifier.fillMaxWidth()) } }
    } else {
        Row(Modifier.height(androidx.compose.foundation.layout.IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            tiles.forEach { it(Modifier.weight(1f).fillMaxHeight()) }
        }
    }
}

/** A row in a list of choices: icon, title, explanation. */
@Composable
fun ChoiceRow(icon: Int, title: String, hint: String, tint: Color = Color.Unspecified, trailing: @Composable () -> Unit = {}, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClickLabel = title, onClick = onClick).padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ic(icon, null, tint = if (tint == Color.Unspecified) pal.accent else tint)
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            Text(T(title), fontWeight = FontWeight.Medium, color = if (tint == Color.Unspecified) pal.text else tint)
            if (hint.isNotEmpty()) Text(T(hint), color = pal.muted, style = MaterialTheme.typography.bodySmall)
        }
        trailing()
    }
}

/**
 * The printer in use: red when none is set up. A Bluetooth printer is green only while it is
 * connected and grey with a hollow dot when it is not (it connects when you print).
 */
@Composable
fun PrinterChip(s: AppState) {
    val p = s.printer
    val bluetooth = p != null && !p.remote && (p.link == Link.Ble || p.link == Link.Classic)
    val connected = bluetooth && s.linked.equals(p?.address, true)
    val color = when {
        p == null -> pal.danger
        connected -> pal.success
        bluetooth && s.linking -> pal.warning
        bluetooth -> pal.muted
        else -> pal.accent
    }
    val tip = when {
        p == null -> "Add a printer"
        connected -> "${p.name} is connected. Tap to change."
        bluetooth && s.linking -> "Connecting to ${p.name}…"
        bluetooth -> "${p.name} is not connected: it connects when you print. Tap to change."
        else -> "Printer: ${p.name}. Tap to change."
    }
    Tip(tip) {
        Row(
            Modifier.clip(RoundedCornerShape(50)).background(color.copy(alpha = 0.12f)).clickable { s.screen = Screen.Printers }.padding(horizontal = 12.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val dot = Modifier.size(8.dp).clip(CircleShape)
            Box(if (bluetooth && !connected) dot.border(1.5.dp, color, CircleShape) else dot.background(color))
            Spacer(Modifier.width(8.dp))
            Text(p?.name ?: T("Add printer"), color = color, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(end = 2.dp))
        }
    }
}

/** How to start a label: blank, ready-made, from a picture or from a shared file. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StartSheet(s: AppState, onDismiss: () -> Unit) {
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { s.import(it) }
    val picture = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) {
            s.pendingUri = uri
            s.screen = Screen.ImagePrint
        }
    }
    ModalBottomSheet(onDismiss, containerColor = pal.panel) {
        Column(Modifier.navigationBarsPadding().padding(bottom = 12.dp)) {
            Text(T("New label"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp))
            ChoiceRow(R.drawable.ic_file_plus, "Blank label", "Pick a size and design from scratch") {
                onDismiss(); s.start = Start.Blank; s.screen = Screen.NewLabel
            }
            ChoiceRow(R.drawable.ic_layout_grid, "Ready-made templates", "Start from a design for your trade") {
                onDismiss(); s.screen = Screen.Templates
            }
            ChoiceRow(R.drawable.ic_image_plus, "From a picture", "Turn a photo or image of a label into a label") {
                onDismiss(); picture.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            }
            ChoiceRow(R.drawable.ic_download, "Import a label file", "Open a .lsp, BarTender .btw or Weida .wdfx file") {
                onDismiss(); importer.launch(arrayOf("*/*"))
            }
        }
    }
}

@Composable
private fun ContinueCard(s: AppState, t: Template) {
    var deleting by remember { mutableStateOf(false) }
    var sharing by remember { mutableStateOf(false) }
    val bitmap by produceState<android.graphics.Bitmap?>(null, t.id, t.revision) {
        value = withContext(Dispatchers.IO) { BitmapFactory.decodeFile(t.thumb) }
    }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(pal.panel).border(1.dp, pal.border, RoundedCornerShape(14.dp))) {
        Row(Modifier.clickable { s.open(t.id) }.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(84.dp, 64.dp).clip(RoundedCornerShape(8.dp)).background(pal.canvas).padding(6.dp), contentAlignment = Alignment.Center) {
                bitmap?.let { Image(it.asImageBitmap(), null, Modifier.fillMaxSize().background(Color.White), contentScale = ContentScale.Fit) }
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(t.name, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text("%.0f × %.0f mm".format(t.width, t.height) + if (t.records > 0) " · ${t.records} records" else "", color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp).padding(bottom = 4.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
            TextButton({ s.open(t.id, edit = true) }) { Ic(R.drawable.ic_pencil, null); Spacer(Modifier.width(6.dp)); Text(T("Edit")) }
            TextButton({ s.open(t.id) }) { Ic(R.drawable.ic_printer, null); Spacer(Modifier.width(6.dp)); Text(T("Print")) }
            TextButton({ sharing = true }) { Ic(R.drawable.ic_share_2, null); Spacer(Modifier.width(6.dp)); Text(T("Share")) }
            if (s.plan.canDesign) TextButton({ deleting = true }) { Ic(R.drawable.ic_trash, T("Delete"), tint = pal.danger) }
        }
    }
    if (sharing) ShareDialog(s, t) { sharing = false }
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
fun ShareDialog(s: AppState, t: Template, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Share ${t.name}") },
        text = {
            Column {
                ChoiceRow(R.drawable.ic_file_up, "As a label file", "The whole label, for another LL Studio phone or PC") { onDismiss(); s.share(t, "lsp") }
                ChoiceRow(R.drawable.ic_image, "As a PNG picture", "How it prints, 300 dpi") { onDismiss(); s.share(t, "png") }
                ChoiceRow(R.drawable.ic_image, "As a JPG picture", "The same on white, a smaller file") { onDismiss(); s.share(t, "jpg") }
                ChoiceRow(R.drawable.ic_file_text, "As a PDF", "At the label's real size") { onDismiss(); s.share(t, "pdf") }
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onDismiss) { Text(T("Cancel")) } },
    )
}

/** Swipe down to sync with the account (or just reload the lists when signed out). */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun SyncRefresh(s: AppState, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    androidx.compose.material3.pulltorefresh.PullToRefreshBox(
        isRefreshing = s.syncing,
        onRefresh = { if (s.signedIn) s.sync() else s.refreshTemplates() },
        modifier = modifier,
    ) { content() }
}

@Composable
private fun HomeTab(s: AppState) {
    val context = LocalContext.current
    var starting by remember { mutableStateOf(false) }
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { s.import(it) }
    val sheet = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) { s.pendingUri = uri; s.screen = Screen.Excel }
    }
    val pdf = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) { s.pendingUri = uri; s.screen = Screen.Pdf }
    }
    val photo = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) { s.pendingUri = uri; s.screen = Screen.ImagePrint }
    }
    SyncRefresh(s, Modifier.fillMaxSize()) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp)) {
        Row(Modifier.fillMaxWidth().padding(top = 10.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Ic(R.drawable.ic_tag, null, tint = pal.accent)
            Spacer(Modifier.width(8.dp))
            Text("LL Studio", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            Grow()
            PrinterChip(s)
        }
        // The trial and its days left (or the Free fallback when long offline).
        PlanBanner(s)
        UpdateBanner(s)
        if (s.tour.paused != null) {
            androidx.compose.material3.AssistChip({ s.tour.begin() }, { Text(T("Continue the guide")) }, leadingIcon = { Ic(R.drawable.ic_wand_sparkles, null) })
        }
        Spacer(Modifier.height(8.dp))
        // The big way in.
        Row(
            Modifier.fillMaxWidth().tour(s, "new").clip(RoundedCornerShape(18.dp)).background(pal.accentFill).clickable(onClickLabel = "New label") {
                // In the guide straight to the sizes; else every way to start.
                if (s.tour.step == TourStep.Size) s.tour.next() else starting = true
            }.padding(18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(T("New label"), color = Color.White, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
                Text(T("Text, barcodes, QR codes, pictures, tables"), color = Color.White.copy(alpha = 0.85f), style = MaterialTheme.typography.bodyMedium)
            }
            Box(Modifier.size(44.dp).clip(CircleShape).background(Color.White.copy(alpha = 0.2f)), contentAlignment = Alignment.Center) {
                Ic(R.drawable.ic_plus, null, tint = Color.White)
            }
        }
        s.templates.firstOrNull()?.let { recent ->
            SectionTitle(T("Continue"))
            ContinueCard(s, recent)
        }
        SectionTitle(T("Print from a file"))
        TileRow(
            { m -> Tile(R.drawable.ic_file_spreadsheet, "Excel", "One label per row of a sheet", m.tour(s, "excel")) { sheet.launch(SpreadsheetTypes) } },
            { m -> Tile(R.drawable.ic_file_text, "PDF", "Any page, cropped to the label", m) { s.shipping = false; pdf.launch(arrayOf("application/pdf")) } },
            { m -> Tile(R.drawable.ic_download, "Import", "A label someone shared", m) { importer.launch(arrayOf("*/*")) } },
        )
        SectionTitle(T("More ways to create"))
        TileRow(
            { m -> Tile(R.drawable.ic_package, T("Shipping labels"), "Amazon, Flipkart, Meesho PDFs", m) { s.shipping = true; pdf.launch(arrayOf("application/pdf")) } },
            { m -> Tile(R.drawable.ic_hash, T("Serial labels"), "001, 002, 003 with barcodes", m) { s.start = Start.Serial; s.screen = Screen.NewLabel } },
        )
        Spacer(Modifier.height(10.dp))
        TileRow(
            { m -> Tile(R.drawable.ic_image, T("Image"), "Print a photo on a label", m) { photo.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) } },
            { m -> Tile(R.drawable.ic_scan_barcode, T("Scan"), "Copy a barcode or QR code", m) {
                // Google's scanner needs no camera permission and returns the code's text.
                GmsBarcodeScanning.getClient(context).startScan()
                    .addOnSuccessListener { code ->
                        val value = code.rawValue.orEmpty()
                        if (value.isEmpty()) return@addOnSuccessListener
                        val qr = code.format == com.google.mlkit.vision.barcode.common.Barcode.FORMAT_QR_CODE
                        s.create(JSONObject().put("width", 50).put("height", 30).put("name", "Scanned ${if (qr) "QR code" else "barcode"}")) {
                            com.lumevo.labelstudio.core.Engine.call("add", JSONObject().put("kind", if (qr) "qr" else "barcode").put("content", value))
                        }
                    }
                    .addOnFailureListener { s.say(it.message ?: "The scanner is not available on this phone", true) }
            } },
        )
    }
    }
    // A widget on the home screen opened the app here.
    androidx.compose.runtime.LaunchedEffect(s.shortcut) {
        val shortcut = s.shortcut ?: return@LaunchedEffect
        s.shortcut = null
        when {
            shortcut == "new" -> starting = true
            shortcut == "pdf" -> { s.shipping = false; pdf.launch(arrayOf("application/pdf")) }
            shortcut.startsWith("shipping") -> { s.shipping = true; pdf.launch(arrayOf("application/pdf")) }
            shortcut == "excel" -> sheet.launch(SpreadsheetTypes)
            shortcut == "serial" -> { s.start = Start.Serial; s.screen = Screen.NewLabel }
        }
    }
    if (starting) StartSheet(s) { starting = false }
    // The guide starts by itself once, never on top of a question or a widget's shortcut.
    val quiet = !s.toured && !s.loading && !s.usage.asking && !s.usage.feedbackDue && s.shortcut == null && !starting
    androidx.compose.runtime.LaunchedEffect(quiet) { if (quiet && !s.tour.running && s.tour.paused == null) s.tour.begin() }
}

/** The four tabs. */
@Composable
fun MainTabs(s: AppState, snackbar: SnackbarHostState) {
    val tab = s.screen
    Scaffold(
        containerColor = pal.raised,
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            NavigationBar(containerColor = pal.panel) {
                listOf(
                    Triple(Screen.Home, R.drawable.ic_house, "Home"),
                    Triple(Screen.Templates, R.drawable.ic_layout_grid, "Templates"),
                    Triple(Screen.Help, R.drawable.ic_circle_help, "Help"),
                    Triple(Screen.Settings, R.drawable.ic_settings, "Settings"),
                ).forEach { (screen, icon, label) ->
                    NavigationBarItem(
                        selected = tab == screen,
                        onClick = { s.screen = screen },
                        icon = { Ic(icon, null) },
                        label = { Text(T(label), maxLines = 1, textAlign = TextAlign.Center) },
                        colors = NavigationBarItemDefaults.colors(selectedIconColor = pal.accent, selectedTextColor = pal.accent, indicatorColor = pal.accentSoft),
                    )
                }
            }
        },
    ) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            when (tab) {
                Screen.Templates -> TemplatesTab(s)
                Screen.Help -> HelpTab(s)
                Screen.Settings -> SettingsTab(s)
                else -> HomeTab(s)
            }
        }
    }
}
