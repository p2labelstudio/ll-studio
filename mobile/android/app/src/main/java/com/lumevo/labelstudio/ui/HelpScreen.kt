package com.lumevo.labelstudio.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R

/** A help page: numbered steps, then notes. */
class Guide(val id: String, val icon: Int, val title: String, val summary: String, val steps: List<String>, val notes: List<Pair<String, String>> = emptyList())

val Guides = listOf(
    Guide(
        "first", R.drawable.ic_file_plus, "Print your first label", "From a blank label to paper in a few taps.",
        listOf(
            "On Home, tap New label and choose Blank label.",
            "Pick the shape and type the size of one label in millimetres, or tap a preset. Tap Create label.",
            "Tap a tool under the canvas to add text, a barcode or a picture. Drag it into place and pull the round handle to resize it.",
            "Tap the save icon, then the pencil to leave editing. Set the copies and tap Print.",
        ),
        listOf("Tip" to "Print one label and check it before a long run. If it sits a little off, adjust the offsets in the printer’s settings."),
    ),
    Guide(
        "printer", R.drawable.ic_printer, "Connect a printer", "Bluetooth, Wi-Fi, USB cable or AirPrint.",
        listOf(
            "Turn the printer on and keep it close to the phone.",
            "Tap the printer chip at the top of Home. Red means no printer is set up; green means one is ready.",
            "Tap Add printer. Bluetooth printers are found by scanning: no pairing is needed. Allow Nearby devices when the phone asks.",
            "Choose your printer. The app picks its language from its name; change it in the printer’s settings if the print is garbled.",
        ),
        listOf(
            "Which language?" to "Most label printers (TSC, Xprinter, 4BARCODE, Munbyn) speak TSPL. Zebra printers speak ZPL. Receipt and mini printers speak ESC/POS.",
            "Print is cut off" to "Set the print-head width in the printer’s settings and print the alignment sheet from the label’s ⋯ menu to see what the printer covers.",
        ),
    ),
    Guide(
        "templates", R.drawable.ic_layout_grid, "Ready-made templates", "Start from a design for your trade.",
        listOf(
            "Open the Templates tab. Pick a subject such as Shipping, Retail, Food or Jewellery, or search for a word or a size like “50x30”.",
            "Tap a template to open it as a new label. Press and hold for a quick look first.",
            "Change the sample text to your own, then save or print.",
        ),
        listOf(
            "Stars" to "Tap the star on a template to keep it under Starred.",
            "My labels" to "Labels you save are under Templates › My labels, with search across their names, text and data.",
        ),
    ),
    Guide(
        "codes", R.drawable.ic_barcode, "Barcodes and QR codes", "Add a code, fill it from data, and check it scans.",
        listOf(
            "In the editor, tap Barcode or QR code.",
            "Type what the code holds. For a barcode, choose its type: EAN-13 and UPC-A need the right number of digits; Code 128 takes any text.",
            "To fill it from a spreadsheet, tap a column name under Insert.",
            "Print one and scan it with the phone before a long run.",
        ),
        listOf("Copy a code" to "Scan on Home, or Scan in the editor’s tool bar, reads an existing barcode or QR code with the camera and puts the same value on your label."),
    ),
    Guide(
        "excel", R.drawable.ic_file_spreadsheet, "Labels from a spreadsheet", "One label per row, without typing anything twice.",
        listOf(
            "Keep the first row of the sheet for column headings, with the data in one block below it.",
            "On Home, tap Excel and pick your .xlsx, .xls, .ods or .csv file.",
            "Choose the sheet and the columns to use. To print a different number of each label, switch that on and pick the column holding the number; blank or 0 skips the row.",
            "Set the label size and tap Confirm. The label opens with one text field per column: move and style them, and add barcodes filled from a column.",
            "Use the arrows under the canvas to look at any row, then print the one shown, a range, or all.",
        ),
        listOf("Use it again" to "Every sheet you print from is kept under Settings › Data files, and syncs to your other devices when you are signed in."),
    ),
    Guide(
        "serial", R.drawable.ic_hash, "Serial labels", "001, 002, 003… as text and as a matching barcode.",
        listOf(
            "On Home, tap Serial labels. Set the size of one label and how many to print.",
            "Tap Open on canvas. The number and its barcode are already there; drag them into place.",
            "Open the number’s properties to choose the counter: Number, Decimal, Letters, Letters + numbers, Hex or your own characters; its start, step, prefix and suffix; and a minimum width (3 turns 7 into 007).",
            "Use the arrows under the canvas to check any label in the series, then print all.",
        ),
        listOf(
            "Count down" to "Give the step a minus sign.",
            "Text and barcode agree" to "Under “Same counter as”, tap the other object so both always show the same value.",
        ),
    ),
    Guide(
        "shipping", R.drawable.ic_package, "Shipping labels", "Cut the label out of an Amazon, Flipkart or Meesho PDF.",
        listOf(
            "Download the label PDF from your seller panel and use it exactly as downloaded.",
            "On Home, tap Shipping labels and pick the PDF.",
            "The app outlines the shipping label in blue. If it chose the wrong part, tap another section or drag the corners of the frame.",
            "Set the size of your roll (usually 100 × 150 mm) and tap Preview and print.",
        ),
        listOf("Several labels in one PDF" to "Use the page arrows to go through them; each page is cropped the same way."),
    ),
    Guide(
        "pdf", R.drawable.ic_file_text, "Print a PDF", "Any page, cropped, rotated and made printable.",
        listOf(
            "On Home, tap PDF and pick the document.",
            "Choose the page. Tap a section to crop to it, or drag the frame yourself.",
            "Rotate if the page lies sideways. For text and barcodes keep B & W; use Halftone only for photos.",
            "Set the label size and tap Preview and print.",
        ),
    ),
    Guide(
        "image", R.drawable.ic_image, "Pictures and clipart", "Photos, logos and line drawings that print cleanly.",
        listOf(
            "To print a photo by itself, tap Image on Home. To add one to a label, tap Image in the editor.",
            "Choose how it turns black and white: B & W for logos and text, Photo for photos, Dots for gradients. What the canvas shows is what prints.",
            "Clipart in the editor has hundreds of line drawings by subject. Signature lets you sign with a finger.",
        ),
        listOf("Too dark or too light" to "Open the picture’s properties and move Level, Brightness or Contrast."),
    ),
    Guide(
        "text", R.drawable.ic_scan_text, "Scan text and voice", "Put words on a label without typing them.",
        listOf(
            "In the editor’s tool bar, tap Scan text and take a photo of the text, or choose a picture.",
            "Check what was read, correct it if needed, and tap Add to label.",
            "Voice lets you say the text instead.",
        ),
        listOf("Best results" to "A flat, straight, well-lit photo reads best."),
    ),
    Guide(
        "share", R.drawable.ic_share_2, "Share and import labels", "Send a finished label to another phone or to your PC.",
        listOf(
            "Under Templates › My labels, open a label’s ⋯ menu and tap Share.",
            "Choose As a label file to send the whole label, or As a picture for a PNG of how it prints.",
            "To open a label someone sent, tap Import on Home, or open the file from your chat or mail app.",
        ),
        listOf("Other programs" to "Import also opens BarTender (.btw) and Weida (.wdfx) labels."),
    ),
    Guide(
        "sync", R.drawable.ic_cloud, "Sync with your PC", "The same labels, printers and history everywhere.",
        listOf(
            "Open Settings and tap the account card. Create an account, or sign in.",
            "Sign in with the same email in LL Studio for Windows.",
            "Printers, data files, print history and settings sync by themselves.",
            "For each label you want on your other devices, open its ⋯ menu under Templates › My labels and choose Keep in the cloud.",
        ),
        listOf(
            "In a team" to "Labels, saved printers and data files are shared with everyone. Owners and admins choose who can use each under Settings › Team › Shared items, and can restore what was deleted for 30 days.",
            "Which copy wins" to "If a label was changed in two places, the newer change is kept.",
            "Without an account" to "Everything works on this phone; nothing is sent anywhere.",
        ),
    ),
)

@Composable
fun HelpTab(s: AppState) {
    var query by rememberSaveable { mutableStateOf("") }
    val words = query.lowercase().split(' ').filter { it.isNotBlank() }
    val shown = Guides.filter { g -> words.all { w -> (g.title + " " + g.summary + " " + g.steps.joinToString(" ") + g.notes.joinToString(" ") { it.first + " " + it.second }).lowercase().contains(w) } }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 24.dp)) {
        Text(T("Help"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold, modifier = Modifier.padding(start = 16.dp, top = 10.dp))
        OutlinedTextField(
            query, { query = it }, placeholder = { Text("Search the guides: “barcode”, “Excel”…") }, singleLine = true,
            leadingIcon = { Ic(R.drawable.ic_search, null) }, modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
        )
        if (shown.isEmpty()) {
            Text("Nothing found for “$query”. Try a shorter word, such as “print”.", color = pal.muted, modifier = Modifier.padding(16.dp))
        }
        Panel(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
            Column {
                shown.forEach { g ->
                    ChoiceRow(g.icon, g.title, g.summary, trailing = { Ic(R.drawable.ic_chevron_right, null, tint = pal.muted) }) { s.topic = g.id; s.screen = Screen.HelpTopic }
                }
            }
        }
        Text("Still stuck? Send us a note from Settings › Suggestions and problems.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(16.dp))
    }
}

@Composable
fun HelpTopicScreen(s: AppState) {
    val g = Guides.firstOrNull { it.id == s.topic } ?: Guides.first()
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar(g.title, s::back)
        Column(Modifier.verticalScroll(rememberScrollState()).navigationBarsPadding().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(g.summary, color = pal.muted)
            g.steps.forEachIndexed { i, step ->
                Row {
                    Box(Modifier.size(26.dp).clip(CircleShape).background(pal.accentSoft), contentAlignment = Alignment.Center) {
                        Text("${i + 1}", color = pal.accent, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.labelLarge)
                    }
                    Spacer(Modifier.width(12.dp))
                    Text(step, Modifier.weight(1f))
                }
            }
            g.notes.forEach { (title, text) ->
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(pal.panel).padding(12.dp)) {
                    Text(title, fontWeight = FontWeight.SemiBold)
                    Text(text, color = pal.muted)
                }
            }
        }
    }
}

private val Tour = listOf(
    "Choose a printer" to "Tap the printer at the top of Home. Pick a saved printer or add one. You can design a label before connecting.",
    "Make your first label" to "Tap New label and match the size on your roll. Add text or a barcode, then save the label to Templates.",
    "Print one copy" to "Open the label. Check the preview and printer, set copies to 1, then tap Print. Check the test label before printing a batch.",
    "Use another device" to "Sign in with the same account on both devices. In Templates, turn on cloud storage for the label. Save to send changes to the other device.",
)

@Composable
fun Walkthrough(s: AppState) {
    var step by androidx.compose.runtime.saveable.rememberSaveable { mutableIntStateOf(0) }
    val (title, text) = Tour[step]
    androidx.compose.runtime.LaunchedEffect(step) { s.usage.event("guide_step", count = step + 1) }
    fun finish(skipped: Boolean) {
        s.usage.event(if (skipped) "guide_skipped" else "guide_finished", count = step + 1)
        s.finishTour()
    }
    AlertDialog(
        onDismissRequest = { finish(true) },
        title = { Text(title) },
        text = {
            Column {
                Text("Step " + (step + 1) + " of 4", color = pal.muted, modifier = Modifier.padding(bottom = 8.dp))
                Text(text)
                Row(Modifier.padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Tour.indices.forEach { i -> Box(Modifier.size(7.dp).clip(CircleShape).background(if (i == step) pal.accent else pal.border)) }
                }
            }
        },
        confirmButton = { TextButton({ if (step + 1 < Tour.size) step++ else finish(false) }) { Text(if (step + 1 < Tour.size) T("Next") else T("Done")) } },
        dismissButton = {
            Row {
                if (step > 0) TextButton({ step-- }) { Text(T("Back")) }
                if (step + 1 < Tour.size) TextButton({ finish(true) }) { Text("Skip guide", color = Color.Unspecified) }
            }
        },
    )
}
