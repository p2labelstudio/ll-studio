package com.lumevo.labelstudio.ui

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.print.Ble
import com.lumevo.labelstudio.print.Found
import com.lumevo.labelstudio.print.Language
import com.lumevo.labelstudio.print.Link
import com.lumevo.labelstudio.print.Printer
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.launch

private fun btPermissions(): Array<String> =
    if (Build.VERSION.SDK_INT >= 31) {
        arrayOf(Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_CONNECT)
    } else {
        arrayOf(Manifest.permission.ACCESS_FINE_LOCATION)
    }

fun hasBtPermissions(context: Context) = btPermissions().all {
    ContextCompat.checkSelfPermission(context, it) == PackageManager.PERMISSION_GRANTED
}

@Composable
private fun PrinterRow(
    p: Printer,
    current: Boolean,
    connected: Boolean,
    connecting: Boolean,
    busy: Boolean,
    onSelect: () -> Unit,
    onConnect: () -> Unit,
    onDisconnect: () -> Unit,
    onEdit: () -> Unit,
) {
    // Bluetooth and USB links stay open between prints; AirPrint and network printers are
    // reached when printing, so there is nothing to connect ahead.
    val keepsLink = p.link == Link.Ble || p.link == Link.Classic || p.link == Link.Usb
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(pal.panel)
            .border(if (current) 1.5.dp else 1.dp, if (current) pal.accent else pal.border, RoundedCornerShape(12.dp))
            .clickable(onClickLabel = "Use this printer", onClick = onSelect)
            .padding(start = 4.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(current, onSelect)
        Column(Modifier.weight(1f)) {
            Text(p.name, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (connected) {
                    Box(Modifier.size(7.dp).clip(RoundedCornerShape(50)).background(pal.success))
                    Spacer(Modifier.width(5.dp))
                    Text("Connected · ", color = pal.success, style = MaterialTheme.typography.bodySmall, maxLines = 1)
                }
                Text(
                    "${p.link.label} · ${p.language.name.uppercase()} · ${p.dpi} dpi",
                    color = pal.muted,
                    style = MaterialTheme.typography.bodySmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        when {
            !keepsLink -> {}
            connecting -> Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
            }
            connected -> TextButton(onDisconnect, enabled = !busy) { Text("Disconnect", color = pal.muted) }
            else -> TextButton(onConnect, enabled = !busy) { Text("Connect") }
        }
        IconAction(R.drawable.ic_sliders, "Printer settings", onClick = onEdit)
    }
}

@Composable
private fun FoundRow(name: String, detail: String, icon: Int, highlight: Boolean, onAdd: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClickLabel = "Add this printer", onClick = onAdd).padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ic(icon, null, tint = if (highlight) pal.accent else pal.muted)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(name, fontWeight = if (highlight) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(detail, color = pal.muted, style = MaterialTheme.typography.bodySmall)
        }
        if (highlight) Chip("Printer", pal.accent)
        Spacer(Modifier.width(4.dp))
        Ic(R.drawable.ic_plus, "Add", tint = pal.accent)
    }
}

@SuppressLint("MissingPermission")
@Composable
private fun Nearby(onAdd: (Printer) -> Unit) {
    val context = LocalContext.current
    val found = remember { mutableStateListOf<Found>() }
    var scanning by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var showAll by remember { mutableStateOf(false) }
    var allowed by remember { mutableStateOf(hasBtPermissions(context)) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { r ->
        allowed = r.values.all { it }
        if (!allowed) error = "Bluetooth permission is needed to find printers"
    }
    val enable = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { scanning = true }
    LaunchedEffect(Unit) { if (!allowed) ask.launch(btPermissions()) else scanning = true }
    LaunchedEffect(allowed) { if (allowed) scanning = true }
    if (scanning && allowed) {
        LaunchedEffect(Unit) {
            val adapter = Ble.adapter(context)
            if (adapter == null || !adapter.isEnabled) {
                scanning = false
                error = "Bluetooth is off"
                enable.launch(Intent(BluetoothAdapter.ACTION_REQUEST_ENABLE))
                return@LaunchedEffect
            }
            error = null
            kotlinx.coroutines.withTimeoutOrNull(20_000) {
                Ble.scan(context).catch { error = it.message; scanning = false }.collect { f ->
                    val i = found.indexOfFirst { it.address == f.address }
                    val keep = if (i >= 0) f.copy(name = f.name ?: found[i].name, printerLike = f.printerLike || found[i].printerLike) else f
                    if (i >= 0) found[i] = keep else found += keep
                }
            }
            scanning = false
        }
    }
    val shown = found
        .filter { showAll || it.name != null }
        .sortedWith(compareByDescending<Found> { it.printerLike }.thenByDescending { it.rssi })
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            if (scanning) CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp) else Ic(R.drawable.ic_radar, null, tint = pal.muted)
            Spacer(Modifier.width(10.dp))
            Text(
                if (scanning) "Looking for Bluetooth LE printers… (no pairing needed)" else "Turn the printer on and keep it close",
                color = pal.muted,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.weight(1f),
            )
            if (!scanning) {
                Tip("Scan again") { TextButton({ if (allowed) scanning = true else ask.launch(btPermissions()) }) { Text("Scan") } }
            }
        }
        Tip("Also list devices that do not advertise a name") {
            Row(Modifier.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("Show unnamed devices", Modifier.weight(1f), style = MaterialTheme.typography.bodySmall)
                Switch(showAll, { showAll = it })
            }
        }
        error?.let { Text(it, color = pal.danger, modifier = Modifier.padding(12.dp)) }
        shown.forEach { f ->
            val name = f.name ?: f.address
            FoundRow(name, "${f.address} · signal ${f.rssi} dBm", R.drawable.ic_bluetooth, f.printerLike) {
                onAdd(Printer(name = name, link = Link.Ble, address = f.address, language = Language.guess(name)))
            }
        }
    }
}

@SuppressLint("MissingPermission")
@Composable
private fun Paired(onAdd: (Printer) -> Unit) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(hasBtPermissions(context)) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { allowed = it.values.all { v -> v } }
    LaunchedEffect(Unit) { if (!allowed) ask.launch(btPermissions()) }
    val devices = remember(allowed) {
        if (!allowed) emptyList() else runCatching { Ble.adapter(context)?.bondedDevices?.toList().orEmpty() }.getOrDefault(emptyList())
    }
    Column {
        Text(
            "Printers paired in Android's Bluetooth settings (classic Bluetooth).",
            color = pal.muted,
            style = MaterialTheme.typography.bodySmall,
            modifier = Modifier.padding(12.dp),
        )
        if (devices.isEmpty()) {
            Text("No paired devices.", Modifier.padding(horizontal = 12.dp))
        }
        devices.forEach { d ->
            val name = d.name ?: d.address
            FoundRow(name, d.address, R.drawable.ic_bluetooth, false) {
                onAdd(Printer(name = name, link = Link.Classic, address = d.address, language = Language.guess(name)))
            }
        }
    }
}

@Composable
private fun UsbTab(onAdd: (Printer) -> Unit) {
    val context = LocalContext.current
    var devices by remember { mutableStateOf(com.lumevo.labelstudio.print.UsbPrinters.list(context)) }
    Column {
        Row(Modifier.fillMaxWidth().padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Printers on a USB OTG cable. No driver needed.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
            Tip("Look for USB devices again") { TextButton({ devices = com.lumevo.labelstudio.print.UsbPrinters.list(context) }) { Text("Refresh") } }
        }
        if (devices.isEmpty()) Text("No USB printer found. Connect it with an OTG cable and switch it on.", Modifier.padding(horizontal = 12.dp))
        devices.forEach { d ->
            FoundRow(d.name, if (d.printerClass) "USB printer · ${d.address}" else "USB device · ${d.address}", R.drawable.ic_printer, d.printerClass) {
                onAdd(Printer(name = d.name, link = Link.Usb, address = d.address, language = Language.guess(d.name)))
            }
        }
    }
}

@Composable
private fun AirPrintTab(onAdd: (Printer) -> Unit) {
    val context = LocalContext.current
    val found = remember { mutableStateListOf<com.lumevo.labelstudio.print.IppFound>() }
    var manual by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) {
        kotlinx.coroutines.withTimeoutOrNull(20_000) {
            com.lumevo.labelstudio.print.AirPrint.discover(context).catch { error = it.message }.collect { f ->
                if (found.none { it.uri == f.uri }) found += f
            }
        }
    }
    Column(Modifier.padding(bottom = 4.dp)) {
        Text("AirPrint and IPP Everywhere printers on this Wi-Fi network.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(12.dp))
        error?.let { Text(it, color = pal.danger, modifier = Modifier.padding(horizontal = 12.dp)) }
        found.forEach { f ->
            FoundRow(f.name, f.uri, R.drawable.ic_wifi, true) {
                onAdd(Printer(name = f.name, link = Link.Ipp, address = f.uri, language = Language.Tspl, dpi = 300))
            }
        }
        Row(Modifier.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(manual, { manual = it.trim() }, label = { Text("ipp:// address") }, singleLine = true, modifier = Modifier.weight(1f))
            Tip("Add this IPP printer") {
                OutlinedButton({ onAdd(Printer(name = "IPP printer", link = Link.Ipp, address = if (manual.contains("://")) manual else "ipp://$manual/ipp/print", language = Language.Tspl, dpi = 300)) }, enabled = manual.isNotBlank()) {
                    Text("Add")
                }
            }
        }
    }
}

@Composable
private fun Network(onAdd: (Printer) -> Unit) {
    var host by remember { mutableStateOf("") }
    var port by remember { mutableStateOf("9100") }
    Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Printers on the same Wi-Fi network that accept raw jobs (port 9100).", color = pal.muted, style = MaterialTheme.typography.bodySmall)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(host, { host = it.trim() }, label = { Text("IP address") }, singleLine = true, modifier = Modifier.weight(1f))
            OutlinedTextField(port, { port = it.trim() }, label = { Text("Port") }, singleLine = true, modifier = Modifier.width(96.dp))
        }
        Tip("Add this network printer") {
            OutlinedButton({ onAdd(Printer(name = "Printer at $host", link = Link.Tcp, address = "$host:$port", language = Language.Tspl)) }, enabled = host.isNotBlank()) {
                Text("Add")
            }
        }
    }
}

@Composable
fun PrinterSettings(p: Printer, isNew: Boolean, onSave: (Printer) -> Unit, onRemove: () -> Unit, onTest: ((Printer) -> Unit)?, sharing: Pair<Boolean, (Boolean) -> Unit>? = null, onDismiss: () -> Unit) {
    var share by remember { mutableStateOf(sharing?.first ?: false) }
    var name by remember { mutableStateOf(p.name) }
    var language by remember { mutableStateOf(p.language) }
    var dpi by remember { mutableStateOf(p.dpi) }
    var head by remember { mutableStateOf(if (p.headWidthMm > 0) p.headWidthMm.toString() else "") }
    var ox by remember { mutableStateOf(p.offsetX.toString()) }
    var oy by remember { mutableStateOf(p.offsetY.toString()) }
    var flip by remember { mutableStateOf(p.flip) }
    var safe by remember { mutableStateOf(p.safeMode) }
    var finish by remember { mutableStateOf(p.finish) }
    var cutEvery by remember { mutableStateOf(p.cutEvery.toString()) }
    var sensing by remember { mutableStateOf(p.sensing) }
    var mark by remember { mutableStateOf(p.markMm.toString()) }
    var mediaType by remember { mutableStateOf(p.mediaType) }
    var inspecting by remember { mutableStateOf(false) }
    var report by remember { mutableStateOf<String?>(null) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val context = LocalContext.current
    fun build() = p.copy(
        name = name.trim().ifBlank { p.name },
        language = language,
        dpi = dpi,
        headWidthMm = head.replace(',', '.').toFloatOrNull() ?: 0f,
        offsetX = ox.replace(',', '.').toFloatOrNull() ?: 0f,
        offsetY = oy.replace(',', '.').toFloatOrNull() ?: 0f,
        flip = flip,
        safeMode = safe,
        finish = finish,
        cutEvery = cutEvery.toIntOrNull()?.coerceIn(1, 999) ?: 1,
        sensing = sensing,
        markMm = mark.replace(',', '.').toFloatOrNull()?.coerceIn(1f, 10f) ?: 3f,
        mediaType = mediaType,
    )
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (isNew) "Add printer" else "Printer settings") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedTextField(name, { name = it }, label = { Text("Name") }, singleLine = true)
                Text("${p.link.label} · ${p.address}", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                if (sharing != null) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("Let my other devices print here")
                            Text("While LL Studio is open on this phone", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                        }
                        Switch(share, { share = it })
                    }
                }
                SectionTitle("Printer language")
                Language.entries.forEach { l ->
                    Row(Modifier.fillMaxWidth().clickable { language = l }, verticalAlignment = Alignment.CenterVertically) {
                        RadioButton(language == l, { language = l })
                        Text(l.label, style = MaterialTheme.typography.bodyMedium)
                    }
                }
                SectionTitle("Resolution")
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(203, 300).forEach { d ->
                        Row(Modifier.clickable { dpi = d }, verticalAlignment = Alignment.CenterVertically) {
                            RadioButton(dpi == d, { dpi = d })
                            Text("$d dpi")
                        }
                    }
                }
                OutlinedTextField(head, { head = it }, label = { Text("Print-head width mm (optional)") }, singleLine = true,
                    supportingText = { Text("e.g. 108 for 4-inch, 72 for 3-inch, 48 for 58 mm receipt printers") })
                SectionTitle("Printer correction")
                Text("For this printer only, added to every label's own position: when it always prints a little off.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(ox, { ox = it }, label = { Text("Nudge right mm") }, singleLine = true, modifier = Modifier.weight(1f))
                    OutlinedTextField(oy, { oy = it }, label = { Text("Nudge down mm") }, singleLine = true, modifier = Modifier.weight(1f))
                }
                if (language == Language.Tspl || language == Language.Zpl || language == Language.EscPos) {
                    SectionTitle("Paper and finishing")
                    Text("After printing", style = MaterialTheme.typography.bodyMedium)
                    listOf("Tear" to "Tear off", "Peel" to "Peel off (dispenser)", "Cut" to "Cut (cutter)", "CutAtEnd" to "Cut at the end of the job", "Rewind" to "Rewind").forEach { (v, l) ->
                        Row(Modifier.fillMaxWidth().clickable { finish = v }, verticalAlignment = Alignment.CenterVertically) {
                            RadioButton(finish == v, { finish = v })
                            Text(l, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                    if (finish == "Cut") {
                        OutlinedTextField(cutEvery, { cutEvery = it.filter(Char::isDigit) }, label = { Text("Cut every … labels") }, singleLine = true)
                    }
                    Text("Label sensing", style = MaterialTheme.typography.bodyMedium)
                    listOf("Gap" to "Gap between labels", "Mark" to "Black mark on the back", "Continuous" to "Continuous roll").forEach { (v, l) ->
                        Row(Modifier.fillMaxWidth().clickable { sensing = v }, verticalAlignment = Alignment.CenterVertically) {
                            RadioButton(sensing == v, { sensing = v })
                            Text(l, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                    if (sensing == "Mark") {
                        OutlinedTextField(mark, { mark = it }, label = { Text("Black mark height mm") }, singleLine = true)
                    }
                    if (language == Language.Zpl) {
                        Text("Media", style = MaterialTheme.typography.bodyMedium)
                        listOf("Printer" to "As set on the printer", "Direct" to "Direct thermal (no ribbon)", "Transfer" to "Thermal transfer (ribbon)").forEach { (v, l) ->
                            Row(Modifier.fillMaxWidth().clickable { mediaType = v }, verticalAlignment = Alignment.CenterVertically) {
                                RadioButton(mediaType == v, { mediaType = v })
                                Text(l, style = MaterialTheme.typography.bodyMedium)
                            }
                        }
                    }
                }
                Tip("Turns every label 180° on this printer; a label set to upside down then prints the right way") {
                    Row(verticalAlignment = Alignment.CenterVertically) { Text("Feeds labels upside down", Modifier.weight(1f)); Switch(flip, { flip = it }) }
                }
                Tip("Smaller, slower packets for printers that skip or garble data") {
                    Row(verticalAlignment = Alignment.CenterVertically) { Text("Reliable sending (slower)", Modifier.weight(1f)); Switch(safe, { safe = it }) }
                }
                if (onTest != null) {
                    Tip("Print a numbered ruler on the open label to check settings") {
                        TextButton({ sharing?.second?.invoke(share); onTest(build()) }) { Text("Print alignment sheet") }
                    }
                }
                if (p.link == Link.Ble) {
                    Tip("Connect and list the printer's Bluetooth channels (for troubleshooting)") {
                        TextButton({
                            inspecting = true
                            scope.launch {
                                report = runCatching { Ble.inspect(context, p.address, language == Language.Dothan) }.getOrElse { "Could not connect: ${it.message}" }
                                inspecting = false
                            }
                        }, enabled = !inspecting) { Text(if (inspecting) "Connecting…" else "Inspect Bluetooth channels") }
                    }
                }
                if (!isNew) {
                    TextButton(onRemove) { Text("Remove printer", color = pal.danger) }
                }
            }
        },
        confirmButton = { TextButton({ sharing?.second?.invoke(share); onSave(build()) }) { Text(if (isNew) "Add" else "Save") } },
        dismissButton = { TextButton(onDismiss) { Text("Cancel") } },
    )
    report?.let { text ->
        AlertDialog(
            onDismissRequest = { report = null },
            title = { Text("Bluetooth channels") },
            text = {
                androidx.compose.foundation.text.selection.SelectionContainer {
                    Text(text, style = MaterialTheme.typography.bodySmall, fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, modifier = Modifier.verticalScroll(rememberScrollState()))
                }
            },
            confirmButton = { TextButton({ report = null }) { Text("Close") } },
        )
    }
}

/** A printer of another device: picked like one of this phone's. */
@Composable
private fun RemoteRow(p: Printer, kind: String, online: Boolean, current: Boolean, onSelect: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .border(if (current) 1.5.dp else 0.dp, if (current) pal.accent else Color.Transparent, RoundedCornerShape(10.dp))
            .clickable(onClickLabel = "Print through this device", onClick = onSelect)
            .padding(end = 8.dp, top = 2.dp, bottom = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(current, onSelect)
        Column(Modifier.weight(1f)) {
            Text(p.name, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (online) pal.text else pal.muted)
            Text(
                when (kind) {
                    "windows" -> "Windows printer"
                    "bluetooth" -> "Bluetooth"
                    "network" -> "Wi-Fi / network"
                    "usb" -> "USB"
                    "serial" -> "Serial port"
                    else -> kind
                } + " · ${p.dpi} dpi",
                color = pal.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

/** Another device on the account, with its printers. */
@Composable
private fun DeviceCard(s: AppState, d: RemoteDevice) {
    Column(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp)
            .clip(RoundedCornerShape(12.dp)).background(pal.panel).border(1.dp, pal.border, RoundedCornerShape(12.dp))
            .padding(horizontal = 4.dp, vertical = 6.dp),
    ) {
        Row(Modifier.padding(horizontal = 10.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Ic(if (d.platform == "windows") R.drawable.ic_monitor else R.drawable.ic_smartphone, null, tint = if (d.online) pal.accent else pal.muted)
            Spacer(Modifier.width(10.dp))
            Text(d.device, Modifier.weight(1f), fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Chip(if (d.online) "Online" else "Offline", if (d.online) pal.success else pal.muted)
        }
        if (!d.online) {
            Text(
                "Open LL Studio on ${d.device} to print here. A print sent now waits for it (up to 30 minutes).",
                color = pal.muted,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.padding(horizontal = 10.dp),
            )
        }
        d.printers.forEachIndexed { i, p ->
            RemoteRow(p, d.kinds.getOrElse(i) { "" }, d.online, s.printer?.id == p.id) { s.selectPrinter(p) }
        }
    }
}

@Composable
fun PrintersScreen(s: AppState, snackbar: SnackbarHostState) {
    var tab by remember { mutableStateOf(0) }
    var editing by remember { mutableStateOf<Pair<Printer, Boolean>?>(null) }
    var showOffline by remember(s.signedIn) { mutableStateOf(false) }
    val saved = s.printerList.sortedByDescending { s.linked.equals(it.address, ignoreCase = true) }
    val (online, offline) = s.remoteDevices.filter { it.printers.isNotEmpty() }.partition { it.online }
    val back = { s.back() }
    BackHandler { back() }
    // The other devices' printers, kept fresh while this screen is open.
    androidx.compose.runtime.LaunchedEffect(s.signedIn) {
        while (s.signedIn) {
            s.refreshRemote()
            kotlinx.coroutines.delay(8000)
        }
    }
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        Surface(color = pal.panel, shadowElevation = 1.dp) {
            Row(Modifier.fillMaxWidth().statusBarsPadding().padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
                IconAction(R.drawable.ic_arrow_left, "Back") { back() }
                Text("Printers", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            }
        }
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(bottom = 24.dp)) {
            item { SectionTitle("On this phone", Modifier.padding(horizontal = 16.dp)) }
            if (saved.isEmpty()) {
                item {
                    Text("No printers on this phone yet. Add one below, or use one on your other devices.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 16.dp))
                }
            }
            items(saved, key = { it.id }) { p ->
                Column(Modifier.padding(horizontal = 12.dp, vertical = 4.dp)) {
                    PrinterRow(
                        p,
                        current = s.printer?.id == p.id,
                        connected = s.linked.equals(p.address, ignoreCase = true),
                        connecting = s.linkingId == p.id,
                        busy = s.linking || s.printing,
                        onSelect = { s.selectPrinter(p) },
                        onConnect = { s.connectPrinter(p) },
                        onDisconnect = { s.disconnectPrinter(p) },
                        onEdit = { editing = p to false },
                    )
                }
            }
            item {
                Row(Modifier.padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    SectionTitle(if (s.plan.inTeam) "On your team's devices" else "On your other devices", Modifier.weight(1f))
                    if (s.signedIn) IconAction(R.drawable.ic_refresh, "Look again") { s.refreshRemote() }
                }
            }
            if (!s.signedIn) {
                item { Text("Sign in to use the printers of your PC or other phones.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 16.dp)) }
            } else if (!s.plan.remotePrinting) {
                item {
                    Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                        Ic(R.drawable.ic_lock, null, tint = pal.muted)
                        Spacer(Modifier.width(10.dp))
                        Text("Print on the printers of your PC or other phones: part of the Team plan and up.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
                        if (s.plan.canBill) TextButton({ s.openBilling("upgrade", "team") }) { Text("Upgrade to Team") }
                        else TextButton({ s.screen = Screen.Plan }) { Text("See plans") }
                    }
                }
            } else if (online.isEmpty() && offline.isEmpty()) {
                item {
                    Text(
                        if (s.plan.inTeam) "None yet. Printers connected to your own and your team’s PCs and phones appear here while LL Studio is open on them." else "None yet. Printers connected to your PC or another phone appear here while LL Studio is open on it and signed in to this account.",
                        color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 16.dp),
                    )
                }
            }
            if (s.signedIn && s.plan.remotePrinting) {
                items(online, key = { "device:${it.host}" }) { d -> DeviceCard(s, d) }
                if (offline.isNotEmpty()) {
                    item {
                        TextButton(onClick = { showOffline = !showOffline }, modifier = Modifier.padding(horizontal = 8.dp)) {
                            val count = offline.sumOf { it.printers.size }
                            Text(if (showOffline) "Show less" else "Show more ($count offline)")
                        }
                    }
                    if (showOffline) {
                        items(offline, key = { "device:${it.host}" }) { d -> DeviceCard(s, d) }
                    }
                }
            }
            if (s.signedIn && saved.isNotEmpty()) {
                item {
                    Tip("While LL Studio is open here, your PC and other phones on this account can print on this phone's printers") {
                        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text("Share this phone's printers")
                                Text(if (s.plan.inTeam) "With your team, while LL Studio is open here" else "With your other devices, while LL Studio is open here", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                            }
                            androidx.compose.material3.Switch(s.sharePrinters, { s.shareMyPrinters(it) })
                        }
                    }
                }
            }
            item { SectionTitle("Add a printer", Modifier.padding(horizontal = 16.dp)) }
            item {
                Column(Modifier.padding(horizontal = 12.dp).clip(RoundedCornerShape(12.dp)).background(pal.panel).border(1.dp, pal.border, RoundedCornerShape(12.dp))) {
                    androidx.compose.material3.ScrollableTabRow(tab, containerColor = pal.panel, edgePadding = 4.dp) {
                        Tab(tab == 0, { tab = 0 }, text = { Text("Nearby") }, icon = { Ic(R.drawable.ic_bluetooth, null) })
                        Tab(tab == 1, { tab = 1 }, text = { Text("Paired") }, icon = { Ic(R.drawable.ic_link, null) })
                        Tab(tab == 2, { tab = 2 }, text = { Text("Wi-Fi") }, icon = { Ic(R.drawable.ic_wifi, null) })
                        Tab(tab == 3, { tab = 3 }, text = { Text("USB") }, icon = { Ic(R.drawable.ic_printer, null) })
                        Tab(tab == 4, { tab = 4 }, text = { Text("AirPrint") }, icon = { Ic(R.drawable.ic_radar, null) })
                    }
                    val add: (Printer) -> Unit = { editing = it to true }
                    when (tab) {
                        0 -> Nearby(add)
                        1 -> Paired(add)
                        2 -> Network(add)
                        3 -> UsbTab(add)
                        else -> AirPrintTab(add)
                    }
                    Spacer(Modifier.height(8.dp))
                }
            }
        }
        Box(Modifier.navigationBarsPadding()) { SnackbarHost(snackbar) }
    }
    editing?.let { (p, isNew) ->
        PrinterSettings(
            p,
            isNew,
            onSave = {
                s.savePrinter(it)
                if (isNew) s.selectPrinter(s.printers.all().first { x -> x.address == it.address && x.link == it.link })
                editing = null
                s.say(if (isNew) "${it.name} added" else "Saved")
            },
            onRemove = {
                s.removePrinter(p)
                editing = null
            },
            onTest = if (s.label != null) { t ->
                s.savePrinter(t)
                s.selectPrinter(s.printers.all().first { x -> x.address == t.address && x.link == t.link })
                editing = null
                s.print(alignment = true)
            } else null,
            // Asked with the first printer; the switch in the list changes it later.
            sharing = if (isNew && s.signedIn && saved.isEmpty()) s.sharePrinters to s::shareMyPrinters else null,
            onDismiss = { editing = null },
        )
    }
}
