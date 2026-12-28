package com.lumevo.labelstudio.ui

import kotlinx.coroutines.launch
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.material3.FilterChip
import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.lumevo.labelstudio.BuildConfig
import com.lumevo.labelstudio.R
import org.json.JSONObject
import java.text.DateFormat
import java.util.Date

/** The app's page in the Play Store app, where people rate it; its web page without one. */
private fun ratePlay(context: android.content.Context, openUrl: (String) -> Unit) {
    val page = Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=${context.packageName}")).setPackage("com.android.vending").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        context.startActivity(page)
    } catch (_: android.content.ActivityNotFoundException) {
        openUrl("https://play.google.com/store/apps/details?id=${context.packageName}")
    }
}

/** Where people who like LL Studio can review it. */
private const val REVIEW_URL = "https://www.g2.com/products/ll-studio/take_survey"

/** Hands a suggestion or problem report to the user's mail or chat app. */
fun sendFeedback(context: Context, subject: String, body: String) {
    val text = "$body\n\n— LL Studio ${BuildConfig.VERSION_NAME} for Android"
    val email = Intent(Intent.ACTION_SENDTO, android.net.Uri.parse("mailto:"))
        .putExtra(Intent.EXTRA_EMAIL, arrayOf(BuildConfig.SUPPORT_EMAIL))
        .putExtra(Intent.EXTRA_SUBJECT, "LL Studio: $subject")
        .putExtra(Intent.EXTRA_TEXT, text)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    // Without an email app, any app that can send text.
    runCatching { context.startActivity(email) }.onFailure {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_EMAIL, arrayOf(BuildConfig.SUPPORT_EMAIL)).putExtra(Intent.EXTRA_SUBJECT, "LL Studio: $subject").putExtra(Intent.EXTRA_TEXT, text)
        runCatching { context.startActivity(Intent.createChooser(send, "Send with").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    }
}

private fun ago(time: Long): String = if (time <= 0) "never" else DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(time))

@Composable
private fun Group(title: String, content: @Composable () -> Unit) {
    SectionTitle(title, Modifier.padding(horizontal = 16.dp))
    Panel(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) { Column { content() } }
}

@Composable
private fun Chevron() = Ic(R.drawable.ic_chevron_right, null, tint = pal.muted)

@Composable
fun SettingsTab(s: AppState) {
    val context = LocalContext.current
    var feedback by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 24.dp)) {
        Text(T("Settings"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold, modifier = Modifier.padding(start = 16.dp, top = 10.dp))
        // The account card.
        Row(
            Modifier.padding(12.dp).fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(pal.accentSoft).clickable { s.screen = Screen.Account }.padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(44.dp).clip(CircleShape).background(pal.accentFill), contentAlignment = Alignment.Center) { Ic(R.drawable.ic_user, null, tint = Color.White) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(s.email ?: "Sign in to sync", fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    if (s.signedIn) (if (s.syncing) "Syncing…" else "Last synced ${ago(s.lastSync)}") else "Keep labels, printers and history the same on your phone and PC",
                    color = pal.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            if (s.signedIn) IconAction(R.drawable.ic_refresh, "Sync now", enabled = !s.syncing) { s.sync() } else Chevron()
        }
        Group("Plan and team") {
            val p = s.plan
            ChoiceRow(R.drawable.ic_star, "Plan & usage", p.title + (p.stations?.let { "  ·  ${p.stationsUsed} of $it print station${if (it == 1) "" else "s"}" } ?: ""), trailing = { Chevron() }) { s.screen = Screen.Plan }
            ChoiceRow(R.drawable.ic_user, "Team", if (p.team) "${p.editorsUsed} editor${if (p.editorsUsed == 1) "" else "s"}, ${p.printOnly} print-only" else "Invite people, or join a team", trailing = { Chevron() }) { s.screen = Screen.Team }
            com.lumevo.labelstudio.edition.current.screens(s).forEach { e ->
                ChoiceRow(e.icon, e.title, e.hint, trailing = { Chevron() }) { s.editionScreen = e.key; s.screen = Screen.EditionPage }
            }
        }
        Group("Printing") {
            ChoiceRow(R.drawable.ic_printer, "Printers", s.printer?.name ?: "None added yet", trailing = { Chevron() }) { s.screen = Screen.Printers }
            ChoiceRow(R.drawable.ic_history, T("Print history"), "${s.history.size} jobs", trailing = { Chevron() }) { s.screen = Screen.History }
            ChoiceRow(R.drawable.ic_database, T("Data files"), "Spreadsheets you have printed from", trailing = { Chevron() }) { s.refreshDataFiles(); s.screen = Screen.DataFiles }
        }
        Group("App") {
            ChoiceRow(R.drawable.ic_type, "Fonts", "Add fonts from the library or a file", trailing = { Chevron() }) { s.screen = Screen.Fonts }
            ChoiceRow(R.drawable.ic_layout_dashboard, "Widgets", "Shortcuts on your home screen", trailing = { Chevron() }) { s.screen = Screen.Widgets }
            ChoiceRow(R.drawable.ic_languages, T("Language"), Languages.firstOrNull { it.code == s.language }?.name ?: "English", trailing = { Chevron() }) { s.screen = Screen.Language }
            Column(Modifier.padding(horizontal = 16.dp, vertical = 10.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Ic(R.drawable.ic_palette, null, tint = pal.accent)
                    Spacer(Modifier.width(14.dp))
                    Text(T("Appearance"), fontWeight = FontWeight.Medium)
                }
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(top = 8.dp)) {
                    listOf("system" to "System", "light" to "Light", "dark" to "Dark").forEachIndexed { i, (id, label) ->
                        SegmentedButton(s.theme == id, { s.setPref("theme", id) }, SegmentedButtonDefaults.itemShape(i, 3)) { Text(label) }
                    }
                }
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Ic(R.drawable.ic_ruler, null, tint = pal.accent)
                Spacer(Modifier.width(14.dp))
                Text(T("Lengths in"), Modifier.weight(1f), fontWeight = FontWeight.Medium)
                UnitChips()
            }
            ChoiceRow(R.drawable.ic_key, "App permissions", "Bluetooth, nearby devices", trailing = { Chevron() }) {
                context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
        }
        Group("Privacy") {
            Column(Modifier.padding(horizontal = 16.dp, vertical = 10.dp)) { UsageSetting(s) }
        }
        Group("Help and feedback") {
            ChoiceRow(R.drawable.ic_wand_sparkles, "Show the guide again", "A short walk through the real screens: new label, text, save, print") { s.restartTour() }
            ChoiceRow(R.drawable.ic_message_square_text, "Suggestions and problems", "Tell us what to add or fix") { feedback = true }
            if (BuildConfig.PLAY_STORE) {
                ChoiceRow(R.drawable.ic_star, "Rate LL Studio", "Give it stars on Google Play") { ratePlay(context) { s.openUrl(it) } }
            } else {
                ChoiceRow(R.drawable.ic_star, "Rate LL Studio", "Write a short review on G2") { s.openUrl(REVIEW_URL) }
            }
            ChoiceRow(R.drawable.ic_info, T("About"), "Version ${BuildConfig.VERSION_NAME}", trailing = { Chevron() }) { s.screen = Screen.About }
        }
        // What the app may use right now.
        val bluetooth = android.os.Build.VERSION.SDK_INT < 31 || ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED
        if (!bluetooth) {
            Text("Bluetooth printers need the Nearby devices permission. It is asked for when you add a printer.", color = pal.warning, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(16.dp))
        }
    }
    if (feedback) {
        var text by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { feedback = false },
            title = { Text("Suggestions and problems") },
            text = { OutlinedTextField(text, { text = it.take(2000) }, placeholder = { Text("What should we add or fix?") }, minLines = 4) },
            confirmButton = { TextButton({ feedback = false; sendFeedback(context, "Feedback", text) }, enabled = text.isNotBlank()) { Text(T("Send")) } },
            dismissButton = { TextButton({ feedback = false }) { Text(T("Cancel")) } },
        )
    }
}

/** Sign in, create an account, and what the account holds. */
@Composable
fun AccountScreen(s: AppState, gate: Boolean = false) {
    val context = LocalContext.current
    var password by remember { mutableStateOf("") }
    var summary by remember { mutableStateOf<JSONObject?>(null) }
    var deleting by remember { mutableStateOf(false) }
    var changing by remember { mutableStateOf(false) }
    var current by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    LaunchedEffect(s.signedIn, s.lastSync) { summary = if (s.signedIn) s.accountSummary() else null }
    Column(Modifier.fillMaxSize().background(pal.raised).then(if (gate) Modifier.systemBarsPadding().imePadding() else Modifier)) {
        if (!gate) TopBar(T("Account"), s::back)
        if (!s.signedIn) {
            SignInForm(s, gate, Modifier.weight(1f))
            return@Column
        }
        SyncRefresh(s, Modifier.weight(1f)) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (s.signedIn) {
                Text(s.email.orEmpty(), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                Text(if (s.plan.source == "trial") s.plan.title else "${s.plan.name} plan", color = pal.accent, fontWeight = FontWeight.Medium, modifier = Modifier.clickable { s.screen = Screen.Plan })
                Text(if (s.syncing) "Syncing…" else "Last synced ${ago(s.lastSync)}", color = pal.muted)
                Button({ s.sync() }, enabled = !s.syncing, colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill), modifier = Modifier.fillMaxWidth()) {
                    Ic(R.drawable.ic_refresh, null, tint = Color.White); Spacer(Modifier.width(8.dp)); Text(T("Sync now"))
                }
                Panel(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text("In the cloud", fontWeight = FontWeight.SemiBold)
                        val counts = summary?.optJSONObject("counts")
                        @Composable
                        fun line(kind: String, label: String, extra: String = "") {
                            Row {
                                Text(label, Modifier.weight(1f), color = pal.muted)
                                Text("${counts?.optInt(kind) ?: 0}$extra", fontWeight = FontWeight.Medium)
                            }
                        }
                        line("template", "Labels", s.plan.templates?.let { " of $it" } ?: "")
                        line("printer", "Printers")
                        line("data", "Data files")
                        line("history", "Print history")
                    }
                }
                val alone = s.templates.count { !it.cloud }
                val syncs = s.plan.inTeam || s.plan.sync
                if (syncs && s.plan.canDesign && alone > 0) Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("$alone label${if (alone == 1) " is" else "s are"} only on this phone.", color = pal.muted, modifier = Modifier.weight(1f))
                    TextButton({ s.shareAll() }, enabled = !s.syncing) { Text(if (s.plan.inTeam) "Share with the team" else "Sync them") }
                }
                if (syncs && s.plan.canDesign) SwitchRow("Keep new labels on this phone", "They stay here until you choose “Keep in the cloud” in their ⋯ menu", s.keepNewHere) { s.chooseKeepNewHere(it) }
                Text(
                    if (s.plan.inTeam) "Your team shares these labels, printers and data files. New labels are shared from the start; “Stop sharing with the team” in a label’s ⋯ menu keeps it on this phone. Print history and settings are yours."
                    else if (s.plan.sync) "Labels, printers, data files, print history and settings are on every device you sign in on. “Take out of the cloud” in a label’s ⋯ menu keeps it on this phone."
                    else "Your plan keeps labels on this phone. Solo and up sync them between your devices.",
                    color = pal.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
                if (!changing) TextButton({ changing = true }) { Text("Change password") }
                else {
                    OutlinedTextField(current, { current = it }, label = { Text("Current password") }, singleLine = true, visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth())
                    OutlinedTextField(password, { password = it }, label = { Text("New password") }, singleLine = true, visualTransformation = PasswordVisualTransformation(), supportingText = { Text(T("At least 8 characters")) }, modifier = Modifier.fillMaxWidth())
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button({ s.changePassword(current, password) { ok -> if (ok) { changing = false; current = ""; password = "" } } }, enabled = current.isNotEmpty() && password.length >= 8) { Text("Change") }
                        TextButton({ changing = false; current = ""; password = "" }) { Text(T("Cancel")) }
                    }
                }
                OutlinedButton({ s.signOut() }, Modifier.fillMaxWidth()) { Text(T("Sign out")) }
                TextButton({ deleting = true }) { Text("Delete account", color = pal.danger) }
            }
        }
        }
    }
    if (deleting) {
        AlertDialog(
            onDismissRequest = { deleting = false },
            title = { Text("Delete your account?") },
            text = { Text("The account and its cloud copies are removed for good. Labels on this phone stay. Other devices keep their copies but stop syncing.") },
            confirmButton = { TextButton({ deleting = false; s.deleteAccount() }) { Text("Delete account", color = pal.danger) } },
            dismissButton = { TextButton({ deleting = false }) { Text(T("Cancel")) } },
        )
    }
}

@Composable
fun HistoryScreen(s: AppState) {
    var clearing by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar(T("Print history"), s::back) {
            if (s.history.isNotEmpty()) IconAction(R.drawable.ic_trash, "Clear history") { clearing = true }
        }
        if (s.history.isEmpty()) {
            Column(Modifier.fillMaxSize().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Ic(R.drawable.ic_history, null, Modifier.size(40.dp), tint = pal.muted)
                Spacer(Modifier.height(10.dp))
                Text("Nothing printed yet", style = MaterialTheme.typography.titleMedium)
                Text("Every print job is listed here, from this phone and your other devices.", color = pal.muted, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
            }
        } else {
            LazyColumn(Modifier.navigationBarsPadding()) {
                items(s.history, key = { it.id }) { r ->
                    val saved = r.templateId?.takeIf { id -> s.templates.any { it.id == id } }
                    Row(
                        Modifier.fillMaxWidth().clickable(enabled = saved != null) { saved?.let { s.open(it) } }.padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text(r.name.ifBlank { "Label" }, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text("${r.labels} label${if (r.labels == 1) "" else "s"}${if (r.copies > 1) " × ${r.copies}" else ""} · ${r.printer}", color = pal.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text("${ago(r.time)} · ${r.device}", color = pal.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        if (saved != null) Tip("Open to print again") { Ic(R.drawable.ic_printer, null, tint = pal.accent) }
                    }
                    HorizontalDivider(color = pal.border)
                }
            }
        }
    }
    if (clearing) {
        AlertDialog(
            onDismissRequest = { clearing = false },
            title = { Text("Clear the print history?") },
            text = { Text("The list is emptied on all your devices. Labels are not touched.") },
            confirmButton = { TextButton({ clearing = false; s.clearHistory() }) { Text("Clear", color = pal.danger) } },
            dismissButton = { TextButton({ clearing = false }) { Text(T("Cancel")) } },
        )
    }
}

@Composable
fun DataFilesScreen(s: AppState) {
    val open = s.label
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar(T("Data files"), s::back)
        if (s.dataFiles.isEmpty()) {
            Column(Modifier.fillMaxSize().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Ic(R.drawable.ic_database, null, Modifier.size(40.dp), tint = pal.muted)
                Spacer(Modifier.height(10.dp))
                Text("No data files yet", style = MaterialTheme.typography.titleMedium)
                Text("Spreadsheets you print from (Home › Excel) are kept here so you can use them again on any of your devices.", color = pal.muted, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
            }
        } else {
            LazyColumn(Modifier.navigationBarsPadding()) {
                items(s.dataFiles, key = { it.first }) { (id, body) ->
                    val headers = body.optJSONArray("headers")
                    Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Ic(R.drawable.ic_file_spreadsheet, null, tint = pal.accent)
                        Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            Text(body.optString("name", id), fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(
                                "${body.optJSONArray("rows")?.length() ?: 0} rows · " + (0 until (headers?.length() ?: 0)).joinToString(", ") { headers!!.getString(it) },
                                color = pal.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis,
                            )
                        }
                        if (open != null) TextButton({ s.attachDataFile(body); s.back() }) { Text(T("Use")) }
                        IconAction(R.drawable.ic_trash, "Remove from the list", tint = pal.danger) { s.removeDataFile(id) }
                    }
                    HorizontalDivider(color = pal.border)
                }
            }
        }
        if (open == null && s.dataFiles.isNotEmpty()) {
            Text("Open a label, then choose “Attach a saved data file” from its ⋯ menu to use one of these.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(16.dp))
        }
    }
}

@Composable
fun LanguageScreen(s: AppState) {
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar(T("Language"), s::back)
        LazyColumn(Modifier.navigationBarsPadding()) {
            items(Languages, key = { it.code }) { lang ->
                Row(Modifier.fillMaxWidth().clickable { s.setPref("language", lang.code) }.padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    RadioButton(s.language == lang.code, { s.setPref("language", lang.code) })
                    Column {
                        Text(lang.name, fontWeight = FontWeight.Medium)
                        if (lang.code != "en") Text(lang.english, color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
            item {
                Text(
                    "The main screens and tools are translated; longer explanations stay in English for now. Labels print the letters their font has, and the app tells you when some are missing.",
                    color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(16.dp),
                )
            }
        }
    }
}

@Composable
fun AboutScreen(s: AppState) {
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar(T("About"), s::back)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("LL Studio", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
            Text("Version ${BuildConfig.VERSION_NAME}", color = pal.muted)
            Text("Design and print labels on thermal label printers over Bluetooth, USB and Wi-Fi: text, barcodes, QR codes, pictures, tables and numbered series, from a blank label, a ready-made template, a spreadsheet or a PDF.")
            Text("The same label engine runs in LL Studio for Windows, so a label looks and prints the same on both, and an account keeps them in step.")
            SectionTitle("Credits")
            Text("Icons and clipart: Lucide (ISC licence). Barcodes: rxing. Font library: Google Fonts, including Noto Emoji for Line Emoji (SIL Open Font License, Apache License). Label engine written in Rust.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
            Text("Support: ${BuildConfig.SUPPORT_EMAIL}", color = pal.muted, style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** Home-screen widgets, with a button to place each one. */
@Composable
fun WidgetsScreen(s: AppState) {
    val context = LocalContext.current
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar("Widgets", s::back)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp).navigationBarsPadding(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Put LL Studio shortcuts on your phone’s home screen, so a job is one tap away.", color = pal.muted)
            listOf(
                Triple(com.lumevo.labelstudio.widget.ToolsWidget::class.java, "LL Studio tools", "New label, PDF, Shipping, Excel and Serial labels"),
                Triple(com.lumevo.labelstudio.widget.ShippingWidget::class.java, "Shipping labels", if (Units.india) "Amazon, Flipkart and Meesho" else "Amazon and other shops"),
            ).forEach { (provider, title, hint) ->
                Panel(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(14.dp)) {
                        Text(title, fontWeight = FontWeight.SemiBold)
                        Text(hint, color = pal.muted, style = MaterialTheme.typography.bodySmall)
                        Spacer(Modifier.height(10.dp))
                        Button({
                            if (!com.lumevo.labelstudio.widget.pinWidget(context, provider)) {
                                s.say("Your launcher cannot add widgets from an app. Long-press the home screen, tap Widgets and find LL Studio.", true)
                            }
                        }) { Text("Add to home screen") }
                    }
                }
            }
            Text("You can also long-press an empty part of the home screen, tap Widgets, and drag an LL Studio widget into place.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
        }
    }
}

/**
 * Signing in (or making an account), on one screen that fits without scrolling: the logo,
 * Google (LL Studio Cloud only), email and password, and at the foot which server this is,
 * with the switch to your own server (or, in the community edition, to LL Studio Cloud).
 */
@Composable
fun SignInForm(s: AppState, gate: Boolean, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var creating by remember { mutableStateOf(false) }
    var email by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var showPassword by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }
    var company by remember { mutableStateOf("") }
    // Forgotten password: 0 no, 1 asking for a code, 2 code sent.
    var resetting by remember { mutableIntStateOf(0) }
    var code by remember { mutableStateOf("") }
    // Your own server: chosen at the foot; Google and single sign-on are LL Studio Cloud's.
    var own by remember(s.server, s.cloudServer) { mutableStateOf(!s.onCloud) }
    var address by remember(s.server) { mutableStateOf(if (s.customServer && !s.onCloud) s.server else "") }
    val field = Modifier.fillMaxWidth()
    androidx.compose.foundation.layout.BoxWithConstraints(modifier.fillMaxWidth()) {
        val screen = maxHeight
        Column(
            Modifier.fillMaxWidth().heightIn(min = screen).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                // ---------------- the logo and what this is ----------------
                // On a tall screen the form sits a little lower, so the middle is not empty.
                Spacer(Modifier.height(((screen - 680.dp) / 3).coerceIn(0.dp, 96.dp)))
                androidx.compose.foundation.Image(
                    androidx.compose.ui.res.painterResource(R.drawable.ic_logo_tile), "LL Studio",
                    Modifier.size(52.dp).border(1.dp, pal.border, RoundedCornerShape(12.dp)),
                )
                Text(
                    when { resetting > 0 -> "Reset your password"; creating -> "Create your account"; else -> "Sign in to LL Studio" },
                    style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold,
                )
                Text(
                    when {
                        resetting > 0 -> "We email you a code to set a new password."
                        creating && !own -> "Free to start, with a 14-day trial of every feature."
                        else -> "Your labels, printers and data, the same on this phone and your computer."
                    },
                    color = pal.muted,
                )
                Spacer(Modifier.height(4.dp))

                if (resetting > 0) {
                    OutlinedTextField(email, { email = it.trim() }, label = { Text(T("Email")) }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email), modifier = field)
                    if (resetting == 1) {
                        Button(
                            { scope.launch { if (s.requestReset(email)) { resetting = 2; s.say("If the address has an account, a code is on its way. It works for 30 minutes.") } } },
                            enabled = email.contains('@'), colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill), modifier = field.height(50.dp),
                        ) { Text("Email me a code", fontWeight = FontWeight.SemiBold) }
                    } else {
                        OutlinedTextField(code, { code = it.trim() }, label = { Text("Code from the email") }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), modifier = field)
                        OutlinedTextField(password, { password = it }, label = { Text("New password") }, singleLine = true, visualTransformation = PasswordVisualTransformation(), supportingText = { Text(T("At least 8 characters")) }, modifier = field)
                        Button(
                            { s.resetPassword(email, code, password) { ok -> if (ok) { resetting = 0; code = ""; password = "" } } },
                            enabled = code.length >= 6 && password.length >= 8 && !s.syncing, colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill), modifier = field.height(50.dp),
                        ) { Text("Set password and sign in", fontWeight = FontWeight.SemiBold) }
                    }
                    TextButton({ resetting = 0 }, Modifier.fillMaxWidth()) { Text("Back to sign in") }
                } else {
                    // ---------------- Google (LL Studio Cloud) or the server's address ----------------
                    if (!own) GoogleSignIn(s) else {
                        OutlinedTextField(
                            address, { address = it.trim() }, label = { Text("Your server's address") }, placeholder = { Text("192.168.1.20:3210") }, singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri), modifier = field,
                            supportingText = { Text("Your own LL Studio server (server/README.md on GitHub)") },
                        )
                    }
                    if (creating) {
                        OutlinedTextField(name, { name = it }, label = { Text(T("Your name")) }, singleLine = true, keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words), modifier = field)
                    }
                    OutlinedTextField(email, { email = it.trim() }, label = { Text(T("Email")) }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email), modifier = field)
                    OutlinedTextField(
                        password, { password = it }, label = { Text(T("Password")) }, singleLine = true,
                        visualTransformation = if (showPassword) androidx.compose.ui.text.input.VisualTransformation.None else PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password), modifier = field,
                        trailingIcon = {
                            androidx.compose.material3.IconButton({ showPassword = !showPassword }) {
                                Ic(if (showPassword) R.drawable.ic_eye_off else R.drawable.ic_eye, if (showPassword) "Hide password" else "Show password", tint = pal.muted)
                            }
                        },
                        supportingText = if (creating) ({ Text(T("At least 8 characters")) }) else null,
                    )
                    if (creating) {
                        OutlinedTextField(company, { company = it }, label = { Text(T("Company (optional)")) }, singleLine = true, keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words), modifier = field)
                    }
                    Button(
                        {
                            scope.launch {
                                // Your own server: its address is used as the sign-in starts.
                                if (own && address.trimEnd('/') != s.server.trimEnd('/')) {
                                    s.setServer(address).join()
                                    if (!s.customServer || s.onCloud) return@launch
                                }
                                s.signIn(email, password, creating, name, company) { ok, confirm ->
                                    if (ok || confirm) password = ""
                                    // A new account waits for its emailed link: sign in after opening it.
                                    if (confirm) creating = false
                                }
                            }
                        },
                        enabled = !s.syncing && (if (own) address.isNotBlank() else s.onCloud) && email.contains('@') && password.length >= (if (creating) 8 else 1) && (!creating || name.isNotBlank()),
                        colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill),
                        modifier = field.height(50.dp),
                    ) { Text(if (s.syncing) "Please wait…" else if (creating) "Create account" else T("Sign in"), fontWeight = FontWeight.SemiBold) }
                    // Why the button rests, once something was typed.
                    val needs = when {
                        name.isBlank() && email.isBlank() && password.isEmpty() -> null
                        creating && name.isBlank() -> "Type your name"
                        '@' !in email || '.' !in email.substringAfter('@') -> "Type your full email address"
                        creating && password.length < 8 -> "The password needs at least 8 characters"
                        password.isEmpty() -> "Type your password"
                        else -> null
                    }
                    needs?.let { Text(it, color = pal.muted, style = MaterialTheme.typography.bodySmall) }
                    if (creating && !own) Row(verticalAlignment = Alignment.CenterVertically) {
                        val small = MaterialTheme.typography.bodySmall
                        Text("You agree to the ", color = pal.muted, style = small)
                        Text("terms", Modifier.clickable { s.openUrl("https://p2label.com/terms") }.padding(vertical = 8.dp), color = pal.accent, style = small)
                        Text(" and the ", color = pal.muted, style = small)
                        Text("privacy policy", Modifier.clickable { s.openUrl("https://p2label.com/privacy") }.padding(vertical = 8.dp), color = pal.accent, style = small)
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        val edge = PaddingValues(horizontal = 0.dp)
                        TextButton({ creating = !creating }, contentPadding = edge) { Text(if (creating) "I have an account" else "Create account") }
                        if (!creating) TextButton({ resetting = 1 }, contentPadding = edge) { Text(T("Forgot password?")) }
                    }
                    if (!own) com.lumevo.labelstudio.edition.current.SignInExtras(s, email)
                }
            }

            // ---------------- which server, and help ----------------
            Column(Modifier.fillMaxWidth().padding(top = 16.dp).then(if (gate) Modifier else Modifier.navigationBarsPadding()), horizontalAlignment = Alignment.CenterHorizontally) {
                HorizontalDivider(color = pal.border)
                Spacer(Modifier.height(4.dp))
                val small = MaterialTheme.typography.bodySmall
                if (own) {
                    if (s.cloudServer.isNotEmpty()) {
                        Spacer(Modifier.height(6.dp))
                        OutlinedButton(
                            {
                                own = false
                                s.setServer(if (s.defaultServer.trimEnd('/') == s.cloudServer) "" else s.cloudServer)
                            },
                            Modifier.fillMaxWidth(), border = androidx.compose.foundation.BorderStroke(1.dp, pal.border),
                        ) {
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                Text("No server? Use LL Studio Cloud", fontWeight = FontWeight.SemiBold)
                                if (s.defaultServer.isEmpty()) Text("14-day trial of every feature, then free", color = pal.muted, style = small)
                            }
                        }
                    }
                } else {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Signing in to LL Studio Cloud ·", color = pal.muted, style = small)
                        TextButton({ own = true }, contentPadding = PaddingValues(horizontal = 4.dp)) {
                            Text("Use your own server", style = small, fontWeight = FontWeight.Medium)
                        }
                    }
                }
                if (gate) TextButton({ sendFeedback(context, "Help signing in", "") }, contentPadding = PaddingValues(horizontal = 4.dp)) {
                    Text("Trouble signing in? ", color = pal.muted, style = small)
                    Text(BuildConfig.SUPPORT_EMAIL, style = small, fontWeight = FontWeight.Medium)
                }
            }
        }
    }
}
