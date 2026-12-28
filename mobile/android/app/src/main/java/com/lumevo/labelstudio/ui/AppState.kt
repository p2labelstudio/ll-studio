package com.lumevo.labelstudio.ui

import android.content.Context
import android.net.Uri
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.lumevo.labelstudio.core.Engine
import com.lumevo.labelstudio.core.LabelInfo
import com.lumevo.labelstudio.core.Rendered
import com.lumevo.labelstudio.core.Template
import com.lumevo.labelstudio.print.Language
import com.lumevo.labelstudio.print.Link
import com.lumevo.labelstudio.print.Printer
import com.lumevo.labelstudio.print.PrinterStore
import com.lumevo.labelstudio.print.Spooler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** Full screens. The first four are the bottom tabs; the rest open over them. */
enum class Screen {
    Home, Templates, Help, Settings,
    Label, Printers, NewLabel, Excel, ImagePrint, Pdf, History, Account, DataFiles, Language, HelpTopic, About, Fonts, Widgets,
    Plan, Team, Shared,
    /** A screen the edition adds (`editionScreen` says which). */
    EditionPage,
}

/**
 * The plan as the shared core reports it (sync::account::Plan): limits, features and what
 * is used. Free when unknown or when the offline grace ran out.
 */
class PlanInfo(val json: JSONObject) {
    private fun limit(key: String): Int? = if (!json.has(key) || json.isNull(key)) null else json.optInt(key)
    val id: String get() = json.optString("id", "free")
    val name: String get() = json.optString("name", "Free")
    val title: String get() = json.optString("title", name)
    /** internal, subscription, trial, free, offline, none. */
    val source: String get() = json.optString("source", "free")
    val trialDaysLeft: Int get() = json.optInt("trialDaysLeft")
    val role: String get() = json.optString("role", "owner")
    val org: String get() = json.optString("org")
    /** Whether more stations can be bought for this plan, rather than a bigger one. */
    val takesStations: Boolean get() = source == "subscription" && (id == "team" || id == "business")
    /** Computers and phones that may print on printers of their own; null is unlimited. */
    val stations: Int? get() = limit("stations")
    val editors: Int? get() = limit("editors")
    val templates: Int? get() = limit("templates")
    val historyDays: Int get() = json.optInt("historyDays")
    val sync: Boolean get() = json.optBoolean("sync")
    val remotePrinting: Boolean get() = json.optBoolean("remotePrinting")
    val sharedLibrary: Boolean get() = json.optBoolean("sharedLibrary")
    val audit: Boolean get() = json.optBoolean("audit")
    val team: Boolean get() = json.optBoolean("team")
    val canDesign: Boolean get() = json.optBoolean("canDesign", true)
    val canManage: Boolean get() = json.optBoolean("canManage")
    val canBill: Boolean get() = json.optBoolean("canBill")
    val stationsUsed: Int get() = json.optInt("stationsUsed")
    val editorsUsed: Int get() = json.optInt("editorsUsed", 1)
    val printOnly: Int get() = json.optInt("printOnly")
    /** Whether other people work in this organization, sharing its labels, printers and data. */
    val inTeam: Boolean get() = sharedLibrary && editorsUsed + printOnly > 1
    /** May choose who uses a shared item. */
    val canRestrict: Boolean get() = inTeam && (json.optString("role") == "owner" || json.optString("role") == "admin")
    val devicesFlagged: Boolean get() = json.optBoolean("devicesFlagged")
    val offline: Boolean get() = json.optBoolean("offline")
    val checked: Long get() = json.optLong("checked")
    val details: JSONObject? get() = json.optJSONObject("details")

    /** Labels beyond the plan's limit (least recently changed) open and print but cannot be saved. */
    fun templateEditable(index: Int) = canDesign && (templates == null || index < templates!!)
    fun mayAddTemplate(count: Int) = canDesign && (templates == null || count < templates!!)

    companion object {
        fun of(used: Int, limit: Int?) = if (limit == null) "$used (unlimited)" else "$used of $limit"
    }
}

val Tabs = listOf(Screen.Home, Screen.Templates, Screen.Help, Screen.Settings)

enum class Range { Current, All, From }

/** Another device on the account and the printers it offers (see sync/convex/relay.ts). */
data class RemoteDevice(val host: String, val device: String, val platform: String, val online: Boolean, val printers: List<Printer>, val kinds: List<String>)

/** A ready-made template from the catalogue. */
data class CatalogEntry(val id: String, val name: String, val category: String, val width: Float, val height: Float, val size: String, val round: Boolean)

data class CatalogCategory(val id: String, val name: String, val icon: String, val count: Int)

/** One print job, as kept in the history. */
data class PrintRecord(val id: String, val name: String, val printer: String, val labels: Int, val copies: Int, val time: Long, val device: String, val templateId: String?)

/** What the new-label screen is setting up. */
enum class Start { Blank, Serial, Excel }

/** Everything the screens show, and the actions on it. Lives as long as the activity. */
class AppState(private val context: Context, val scope: CoroutineScope) {
    private val prefs = context.getSharedPreferences("app", Context.MODE_PRIVATE)

    // ---------------- navigation ----------------
    private val stack = mutableStateListOf(Screen.Home)

    /** The screen in front. Setting a tab replaces the stack; anything else opens over it. */
    var screen: Screen
        get() = stack.last()
        set(value) {
            if (value in Tabs) {
                stack.clear()
                stack.add(value)
            } else if (stack.last() != value) {
                stack.remove(value)
                stack.add(value)
            }
        }
    val canGoBack get() = stack.size > 1

    fun back() {
        if (stack.size > 1) stack.removeAt(stack.lastIndex)
    }

    var message by mutableStateOf<Pair<String, Boolean>?>(null)

    fun say(text: String, error: Boolean = false) {
        message = text to error
    }

    /** New versions of the app (outside an app store). */
    val usage = Usage(this)
    val updater = com.lumevo.labelstudio.core.Updater(context, scope, { usage.event("update_result", it) }) { text, error -> say(text, error) }

    private fun <T> Result<T>.orSay(): T? = onFailure { say(it.message ?: "Something went wrong", true) }.getOrNull()

    // ---------------- preferences ----------------
    /** "system", "light" or "dark". */
    var theme by mutableStateOf(prefs.getString("theme", "system")!!)
    var language by mutableStateOf(prefs.getString("language", "en")!!)
    var toured by mutableStateOf(prefs.getBoolean("toured", false))

    private fun settingsJson() = JSONObject().put("theme", theme).put("language", language)

    fun setPref(key: String, value: String) {
        when (key) {
            "theme" -> theme = value
            "language" -> language = value
        }
        prefs.edit().putString(key, value).apply()
        scope.launch { Engine.cloud("put", JSONObject().put("kind", "settings").put("id", "app").put("body", settingsJson())) }
    }

    /** The first-run guide (Tour.kt), left at this step last time. */
    val tour = Tour(this, prefs.getInt("tour_step", 0))
    /** Prints finished while the app is open: the guide's last step waits for one. */
    var tourPrints by mutableStateOf(0)
        private set
    /** What "Create label" does on the New label screen, so the guide's Next can do it too. */
    var createLabel by mutableStateOf<(() -> Unit)?>(null)
    /** The label screen should ask whether to save before leaving. */
    var askLeave by mutableStateOf(false)

    fun keepTourStep(step: Int) = prefs.edit().putInt("tour_step", step).apply()

    fun finishTour() {
        toured = true
        prefs.edit().putBoolean("toured", true).putInt("tour_step", 0).apply()
    }

    fun restartTour() {
        if (label?.dirty == true) {
            screen = Screen.Label
        } else {
            if (label != null) closeLabel()
            screen = Screen.Home
        }
        tour.restart()
    }

    // ---------------- library and catalogue ----------------
    var query by mutableStateOf("")
    var templates by mutableStateOf<List<Template>>(emptyList())
    var loading by mutableStateOf(true)
    var categories by mutableStateOf<List<CatalogCategory>>(emptyList())
    var catalog by mutableStateOf<List<CatalogEntry>>(emptyList())
    var category by mutableStateOf("popular")
    var catalogQuery by mutableStateOf("")
    /** Ids of starred ready-made templates. */
    var starred by mutableStateOf(prefs.getStringSet("starred", emptySet())!!.toSet())

    // Open label
    var label by mutableStateOf<LabelInfo?>(null)
    /** The open label's {{ask:Name=default}} fields, and the values typed for them at print. */
    var asks by mutableStateOf<List<Pair<String, String>>>(emptyList())
    val answers = mutableStateMapOf<String, String>()

    /** Reads which values the open label asks for at print. */
    suspend fun loadAsks() {
        val list = Engine.call("asks").getOrNull()?.let(::JSONArray) ?: return
        asks = (0 until list.length()).map { list.getJSONObject(it).let { o -> o.getString("name") to o.optString("default") } }
    }

    /** The typed values for the open label's asked fields (a blank one keeps its default). */
    private fun answersJson(): JSONObject = JSONObject().also { o ->
        asks.forEach { (name, default) -> o.put(name, answers[name]?.takeIf { it.isNotBlank() } ?: default) }
    }
    var page by mutableIntStateOf(0)
    var selected by mutableStateOf<Int?>(null)
    var editing by mutableStateOf(false)
    var showInspector by mutableStateOf(false)
    var rendered by mutableStateOf<Rendered?>(null)
    /** Objects the picture on screen had to leave out (a wrong barcode number), and why. */
    var unseen by mutableStateOf<List<Pair<Int, String>>>(emptyList())
    /** Pixels per mm the canvas wants; renders follow it. */
    var renderDensity by mutableFloatStateOf(8f)
    /** How the new-label screen was opened. */
    var start by mutableStateOf(Start.Blank)
    /** A home-screen widget button that opened the app ("pdf", "shipping:amazon", …); Home acts on it. */
    var shortcut by mutableStateOf<String?>(null)

    /** The PDF screen is cropping a marketplace shipping label. */
    var shipping by mutableStateOf(false)
    /** A picked file waiting for its wizard screen (spreadsheet, picture or PDF). */
    var pendingUri by mutableStateOf<Uri?>(null)
    /** Help page being read. */
    var topic by mutableStateOf("")

    // Printing
    val printers = PrinterStore(context)
    /** A printer of another device, chosen instead of one of this phone's. */
    private var remoteChoice: Printer? = runCatching {
        prefs.getString("remote_printer", null)?.let { Printer.fromJson(JSONObject(it)).copy(link = Link.Remote, host = JSONObject(it).getString("host"), via = JSONObject(it).getString("via")) }
    }.getOrNull()
    var printer by mutableStateOf(remoteChoice ?: printers.current())
    var printerList by mutableStateOf(printers.all())
    /** The account's other devices and the printers they offer. */
    var remoteDevices by mutableStateOf<List<RemoteDevice>>(emptyList())
    /** What the print to another device is doing ("Waiting for …"). */
    var remoteStage by mutableStateOf<String?>(null)
    /** Whether this phone's printers are offered to the account's other devices. */
    var sharePrinters by mutableStateOf(prefs.getBoolean("share_printers", true))
    var copies by mutableIntStateOf(1)
    var range by mutableStateOf(Range.Current)
    var from by mutableIntStateOf(1)
    var to by mutableIntStateOf(1)
    var advance by mutableStateOf(true)
    var printing by mutableStateOf(false)
    var progress by mutableFloatStateOf(0f)
    var lastPrinted by mutableStateOf<String?>(null)
    /** Print speed (0 = the printer's own) and orientation: the label's own, saved with it. */
    val speed: Int get() = label?.speed ?: 0
    val rotate: Int get() = label?.rotate ?: -1

    fun setPrintSpeed(v: Int) = updateLabel(JSONObject().put("speed", v.coerceIn(0, 8)))

    fun setPrintRotate(v: Int) = updateLabel(JSONObject().put("rotate", v))

    // Account
    var signedIn by mutableStateOf(false)
    /** The sign-in state has been read (until then the app shows nothing, not the sign-in screen). */
    var accountKnown by mutableStateOf(false)
    var email by mutableStateOf<String?>(null)
    var lastSync by mutableStateOf(0L)
    var syncing by mutableStateOf(false)
    /** The server in use, whether it is a self-hosted one, and the build's own ("" in the community edition). */
    var server by mutableStateOf("")
    var customServer by mutableStateOf(false)
    /** New labels stay on this phone, by the person's choice; otherwise they sync. */
    var keepNewHere by mutableStateOf(false)
    var defaultServer by mutableStateOf("")
    /** LL Studio Cloud's address (the official builds' default; a choice in the community edition). */
    var cloudServer by mutableStateOf("")
    /** Signing in to LL Studio Cloud (its Google sign-in and trial), not a server of your own. */
    val onCloud get() = cloudServer.isNotEmpty() && server.trimEnd('/') == cloudServer
    /** Which edition screen [Screen.EditionPage] shows. */
    var editionScreen by mutableStateOf("")
    var history by mutableStateOf<List<PrintRecord>>(emptyList())
    var dataFiles by mutableStateOf<List<Pair<String, JSONObject>>>(emptyList())

    private var renderJob: Job? = null
    val deviceName: String get() = "${Build.MANUFACTURER.replaceFirstChar { it.uppercase() }} ${Build.MODEL}"

    /** The Bluetooth printer this phone is connected to now (its address), if any. */
    var linked by mutableStateOf<String?>(null)
    /** Connecting on request (the print bar's status). */
    var linking by mutableStateOf(false)
    /** The printer being connected on request (its id), for the Printers screen. */
    var linkingId by mutableStateOf<String?>(null)

    /** Follows the printer link, so a dropped Bluetooth printer shows (and is said). */
    private fun watchLink() {
        Spooler.onChange = { up, down ->
            scope.launch(kotlinx.coroutines.Dispatchers.Main) {
                linked = up
                if (down != null) {
                    val name = printers.all().firstOrNull { it.address.equals(down, true) }?.name ?: "The printer"
                    say("$name disconnected: switched off, out of range or Bluetooth off. It reconnects when you print.", true)
                }
            }
        }
        // The system knows first when a paired printer goes away or Bluetooth is turned off.
        val receiver = object : android.content.BroadcastReceiver() {
            override fun onReceive(c: Context, intent: android.content.Intent) {
                when (intent.action) {
                    android.bluetooth.BluetoothDevice.ACTION_ACL_DISCONNECTED -> {
                        @Suppress("DEPRECATION")
                        val device = intent.getParcelableExtra<android.bluetooth.BluetoothDevice>(android.bluetooth.BluetoothDevice.EXTRA_DEVICE)
                        device?.address?.let(Spooler::dropped)
                    }
                    android.bluetooth.BluetoothAdapter.ACTION_STATE_CHANGED ->
                        if (intent.getIntExtra(android.bluetooth.BluetoothAdapter.EXTRA_STATE, 0) != android.bluetooth.BluetoothAdapter.STATE_ON) Spooler.bluetoothOff()
                }
            }
        }
        val filter = android.content.IntentFilter().apply {
            addAction(android.bluetooth.BluetoothDevice.ACTION_ACL_DISCONNECTED)
            addAction(android.bluetooth.BluetoothAdapter.ACTION_STATE_CHANGED)
        }
        runCatching { androidx.core.content.ContextCompat.registerReceiver(context.applicationContext, receiver, filter, androidx.core.content.ContextCompat.RECEIVER_EXPORTED) }
    }

    /**
     * Connects to a printer of this phone now (the chosen one by default), so it is ready
     * before printing. The phone keeps one printer connected; connecting another closes it.
     */
    fun connectPrinter(p: Printer? = printer) {
        p ?: return
        if (linking || printing || p.remote) return
        linking = true
        linkingId = p.id
        scope.launch {
            runCatching { Spooler.connect(context, p) }
                .onSuccess { markReached(p); say("Connected to ${p.name}") }
                .onFailure { say(it.message ?: "Could not connect", true) }
            linking = false
            linkingId = null
        }
    }

    /** Closes the kept-open link to a printer of this phone. */
    fun disconnectPrinter(p: Printer) {
        if (printing || !linked.equals(p.address, ignoreCase = true)) return
        scope.launch(kotlinx.coroutines.Dispatchers.IO) { Spooler.closeAll() }
        say("Disconnected from ${p.name}")
    }

    // ---------------- plan and team (sync/convex/plan.ts, team.ts) ----------------

    var plan by mutableStateOf(PlanInfo(JSONObject()))
        private set
    /** A print stopped at the plan's station limit: (in use, limit). */
    var stationLimit by mutableStateOf<Pair<Int, Int>?>(null)

    /** The cached plan, or a fresh one from the service (`refresh`). */
    suspend fun loadPlan(refresh: Boolean) {
        val text = (if (refresh && signedIn) Engine.cloud("plan_refresh").getOrNull() else null) ?: Engine.cloud("plan").getOrNull()
        text?.let { plan = PlanInfo(JSONObject(it)) }
    }

    fun refreshPlan() = scope.launch { loadPlan(true) }

    /** The plan is checked on start and every three hours while the app runs. */
    private fun planLoop() = scope.launch {
        while (true) {
            loadPlan(refresh = true)
            delay(3 * 3600_000L)
        }
    }

    /** How the shared core identifies a printer: the same physical printer counts once. */
    private fun addressOf(p: Printer) = when (p.link) {
        Link.Ble, Link.Classic -> "ble://${p.address}"
        Link.Tcp -> "tcp://${p.address}"
        Link.Ipp -> "ipp://${p.address}"
        Link.Usb -> "usb://${p.address}"
        Link.Remote -> p.address
    }

    /**
     * Before a print: may this phone print on the plan? It is a station once it prints, and the
     * print goes into the team's log. Offline the cached plan decides. Null, or why not in words
     * for whoever sent it from another device; this phone says it itself.
     */
    private suspend fun refusedPrint(p: Printer, label: String, labels: Int, copies: Int, via: String? = null): String? {
        val args = JSONObject().put("address", addressOf(p)).put("name", p.name).put("kind", p.kind)
            .put("label", label.ifBlank { "Label" }).put("labels", labels).put("copies", copies.coerceAtLeast(1))
        if (via != null) args.put("via", via)
        val reply = Engine.cloud("check_print", args).getOrNull()?.let(::JSONObject) ?: return null
        if (reply.optBoolean("ok", true)) return null
        if (reply.optBoolean("removed")) {
            val day = java.text.DateFormat.getDateInstance(java.text.DateFormat.MEDIUM).format(java.util.Date(reply.optLong("until")))
            say("This phone was removed from your plan lately, so it cannot print on it until $day.", true)
            return "$deviceName was removed from the plan lately, so it cannot print on it until $day."
        }
        stationLimit = reply.optInt("used") to reply.optInt("limit")
        return "All print stations on the plan are in use, so $deviceName cannot print. The plan's owner can add a station in LL Studio > Settings > Plan."
    }

    /** Opens a web page in the browser. */
    fun openUrl(url: String) = openLink(context, url)

    /** Opens billing (upgrade, manage, printer or editor) when this edition has it. */
    fun openBilling(purpose: String, planId: String? = null) {
        if (!com.lumevo.labelstudio.edition.current.openBilling(this, purpose, planId)) say("Plans are not sold in this edition of LL Studio.", true)
    }

    suspend fun team(): JSONObject? = Engine.cloud("team").orSay()?.takeIf { it != "null" }?.let(::JSONObject)

    /** A team change (invite, revoke, join, setRole, remove, leave, transfer, switchTo, rename). */
    suspend fun teamChange(what: String, args: JSONObject = JSONObject()): JSONObject? {
        val reply = Engine.cloud("team_change", JSONObject().put("what", what).put("args", args)).orSay() ?: return null
        loadPlan(false)
        if (what == "join" || what == "leave" || what == "switchTo") sync(quiet = true)
        return runCatching { JSONObject(reply) }.getOrDefault(JSONObject())
    }

    suspend fun releaseStation(key: String) {
        Engine.cloud("release_station", JSONObject().put("key", key)).orSay()?.let { plan = PlanInfo(JSONObject(it)); say("Removed from the plan. Another computer or phone can print in its place.") }
    }

    /** Whether the open label may be saved on the plan; says why not and opens the plan. */
    private fun maySave(id: String?): Boolean {
        val p = plan
        if (!p.canDesign) {
            say("Print-only members print labels and fill in their data, but do not change designs. Ask an editor.", true)
            return false
        }
        val order = templates.sortedByDescending { it.modified }
        val index = id?.let { i -> order.indexOfFirst { it.id == i } }?.takeIf { it >= 0 }
        val ok = if (index != null) p.templateEditable(index) else p.mayAddTemplate(order.size)
        if (!ok) {
            say("The ${p.name} plan keeps ${p.templates} editable labels; this one opens and prints but cannot be saved.", true)
            screen = Screen.Plan
        }
        return ok
    }

    fun start() = scope.launch {
        watchLink()
        Engine.start(context).orSay()
        Engine.call("short_date", JSONObject().put("pattern", shortDate()))
        Units.start(prefs)
        Units.tellEngine()
        scope.launch { androidx.compose.runtime.snapshotFlow { Units.inches }.drop(1).collect { Units.tellEngine() } }
        resume()
        refreshTemplates()
        Engine.call("library_status").getOrNull()?.let { status ->
            (JSONObject(status).opt("warning") as? String)?.let { say(it, true) }
        }
        loadCatalog()
        refreshAccount()
        usage.start(context)
        accountKnown = true
        // A printer listed twice (saved here and by the PC) is kept once.
        printers.all().let { all -> merged(all).takeIf { it.size != all.size }?.let { printers.save(it); printerList = it; printer = remoteChoice ?: printers.current() } }
        // Printers saved before sync existed join the synced list.
        printers.all().forEach { pushPrinter(it) }
        refreshHistory()
        planLoop()
        hostLoop()
        lanLoop()
    }

    /** Day, month and year in this phone's order. */
    private fun shortDate() = String(android.text.format.DateFormat.getDateFormatOrder(context)).map {
        when (it) { 'd' -> "dd"; 'M' -> "mm"; else -> "yyyy" }
    }.let { it.joinToString(if (it.first() == "yyyy") "-" else "/") }

    /** Opens the label that was open when the screen or the app was closed by the system. */
    private suspend fun resume() {
        val o = Engine.call("resume").getOrNull()?.takeIf { it != "null" }?.let(::JSONObject) ?: return
        val place = o.optJSONObject("place") ?: JSONObject()
        opened(Engine.parseInfo(o.getJSONObject("info").toString()), place.optBoolean("editing"))
        goTo(place.optInt("page"))
        if (o.optBoolean("restored")) say("Your unsaved label is back")
    }

    private var draftJob: Job? = null

    /** Writes unsaved changes down, so nothing is lost when the system closes the app. */
    fun keepDraft(soon: Boolean = false) {
        if (label == null) return
        draftJob?.cancel()
        draftJob = scope.launch {
            if (soon) delay(400)
            writeDraft()
        }
    }

    /** Before the screen goes away: written when this returns, since the app may be closed right after. */
    fun keepDraftNow() {
        if (label == null) return
        draftJob?.cancel()
        // If the engine is busy for longer, the write still follows as soon as it is free.
        val place = place()
        val write = scope.launch(kotlinx.coroutines.Dispatchers.Default) { writeDraft(place) }
        kotlinx.coroutines.runBlocking { kotlinx.coroutines.withTimeoutOrNull(1500) { write.join() } }
    }

    /** Where the person is in the open label. */
    private fun place() = JSONObject().put("editing", editing).put("page", page)

    private suspend fun writeDraft(place: JSONObject = place()) = Engine.call("keep_draft", JSONObject().put("place", place))

    fun refreshTemplates() = scope.launch {
        Engine.templates(query).orSay()?.let { templates = it }
        loading = false
    }

    fun search(q: String) {
        query = q
        refreshTemplates()
    }

    fun loadCatalog() = scope.launch {
        val args = JSONObject().put("query", catalogQuery).put("category", if (category == "starred" || catalogQuery.isNotBlank()) "" else category)
        Engine.call("catalog", args).orSay()?.let { text ->
            val o = JSONObject(text)
            val c = o.getJSONArray("categories")
            categories = (0 until c.length()).map { c.getJSONObject(it) }.map { CatalogCategory(it.getString("id"), it.getString("name"), it.getString("icon"), it.getInt("count")) }
            val t = o.getJSONArray("templates")
            val all = (0 until t.length()).map { t.getJSONObject(it) }.map {
                CatalogEntry(it.getString("id"), it.getString("name"), it.getString("category"), it.getDouble("width").toFloat(), it.getDouble("height").toFloat(), it.getString("size"), it.getBoolean("round"))
            }
            catalog = if (category == "starred" && catalogQuery.isBlank()) all.filter { it.id in starred } else all
        }
    }

    fun pickCategory(id: String) {
        category = id
        loadCatalog()
    }

    fun searchCatalog(q: String) {
        catalogQuery = q
        loadCatalog()
    }

    fun toggleStar(id: String) {
        starred = if (id in starred) starred - id else starred + id
        prefs.edit().putStringSet("starred", starred).apply()
        if (category == "starred") loadCatalog()
    }

    suspend fun catalogThumb(id: String): String? =
        Engine.call("catalog_thumb", JSONObject().put("id", id)).getOrNull()?.let { JSONObject(it).optString("path") }

    // ---------------- templates ----------------

    /**
     * A file opened with or shared to the app: PDFs, spreadsheets and pictures go to
     * their own screens; anything else is taken as a label file.
     */
    fun receive(uris: List<Uri>) {
        if (label?.dirty == true) {
            screen = Screen.Label
            say("Save or close this label first, then open the file again", true)
            return
        }
        val uri = uris.singleOrNull() ?: return run { import(uris) }
        val type = context.contentResolver.getType(uri).orEmpty()
        val name = runCatching {
            context.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
        }.getOrNull().orEmpty().lowercase()
        val target = when {
            type == "application/pdf" || name.endsWith(".pdf") -> Screen.Pdf
            type.startsWith("image/") -> Screen.ImagePrint
            listOf(".csv", ".xlsx", ".xls", ".ods").any(name::endsWith) || type == "text/csv" || type == "text/comma-separated-values" || "spreadsheet" in type || type == "application/vnd.ms-excel" -> Screen.Excel
            else -> return run { import(uris) }
        }
        shipping = false
        pendingUri = uri
        screen = target
    }

    fun import(uris: List<Uri>, openFirst: Boolean = true) = scope.launch {
        if (uris.isEmpty()) return@launch
        var first: String? = null
        var ok = 0
        val failed = mutableListOf<String>()
        for (uri in uris) {
            Engine.importUri(context, uri)
                .onSuccess {
                    usage.event("imported", Engine.importKind(context, uri))
                    ok++
                    if (first == null) first = it
                }
                .onFailure { failed += (it.message ?: "unknown error") }
        }
        refreshTemplates().join()
        if (failed.isEmpty()) {
            say(if (ok == 1) "Imported" else "Imported $ok labels")
        } else {
            say("Imported $ok; failed: ${failed.joinToString("; ")}", true)
        }
        if (openFirst && ok == 1) first?.let { open(it) }
    }

    /** Counts the labels opened, so a print knows whether its own is still the one on screen. */
    private var opened = 0

    private fun opened(info: LabelInfo, edit: Boolean) {
        opened++
        label = info
        page = 0
        selected = null
        editing = edit
        rendered = null
        unseen = emptyList()
        from = 1
        to = info.pages
        // Copies belong to one job, not to the next label.
        copies = 1
        cutShort = null
        range = if (info.pages > 1 && (info.series > 1 || info.copiesColumn != null)) Range.All else Range.Current
        screen = Screen.Label
        render(immediate = true)
    }

    fun open(id: String, edit: Boolean = false) = scope.launch {
        Engine.open(id).orSay()?.let { opened(it, edit) }
    }

    fun openCatalog(id: String) = scope.launch {
        Engine.call("catalog_open", JSONObject().put("id", id)).orSay()?.let { opened(Engine.parseInfo(it), true) }
    }

    /** Starts a label: `args` are the engine's `create` arguments. */
    fun create(args: JSONObject, then: suspend () -> Unit = {}) = scope.launch {
        Engine.call("create", args).orSay()?.let {
            usage.event("label_created")
            opened(Engine.parseInfo(it), true)
            then()
            // A sheet joined meanwhile, perhaps with its own number of copies: print all of it.
            reload()
            label?.let { l -> if (l.pages > 1 && l.copiesColumn != null) { range = Range.All; to = l.pages } }
        }
    }

    fun create(width: Float, height: Float, name: String) = create(JSONObject().put("width", width.toDouble()).put("height", height.toDouble()).put("name", name)) {
        Engine.call("add", JSONObject().put("kind", "text")).orSay()?.let { selected = it.trim().toIntOrNull() }
    }

    /** A label that is one picture: a photo, a PDF page or a cropped shipping label. */
    fun createFromImage(file: File, name: String, width: Float, height: Float, mode: String, edit: Boolean) = scope.launch {
        val args = JSONObject().put("path", file.path).put("name", name).put("width", width.toDouble()).put("height", height.toDouble()).put("mode", mode)
        Engine.call("create_from_image", args).orSay()?.let { usage.event("label_created"); opened(Engine.parseInfo(it), edit) }
    }

    fun rename(t: Template, name: String, tag: String) = scope.launch {
        Engine.rename(t.id, name, tag).orSay() ?: return@launch
        refreshTemplates()
        sync(quiet = true, labelId = t.id)
    }

    fun duplicate(t: Template) = scope.launch {
        if (!maySave(null)) return@launch
        Engine.duplicateTemplate(t.id).orSay()?.let { say("Duplicated ${t.name}") }
        refreshTemplates()
    }

    fun delete(t: Template) = scope.launch {
        Engine.deleteTemplate(t.id).orSay()?.let { say("Deleted ${t.name}") }
        if (label?.id == t.id) label = null
        refreshTemplates()
        autoSync()
    }

    fun favourite(t: Template) = scope.launch {
        Engine.call("favourite", JSONObject().put("id", t.id).put("on", !t.favourite)).orSay()
        refreshTemplates()
    }

    fun setCloud(t: Template, on: Boolean) = scope.launch {
        if (on && !signedIn) {
            say("Sign in to keep labels in the cloud", true)
            screen = Screen.Account
            return@launch
        }
        Engine.call("cloud", JSONObject().put("id", t.id).put("on", on)).orSay()
        refreshTemplates().join()
        sync(quiet = true)
    }

    fun chooseKeepNewHere(on: Boolean) = scope.launch {
        Engine.cloud("keep_new_here", JSONObject().put("on", on)).orSay()?.let { keepNewHere = on }
    }

    /** Puts every label kept only on this phone in the cloud (a team's labels are shared there). */
    fun shareAll() = scope.launch {
        templates.filter { !it.cloud }.forEach { Engine.call("cloud", JSONObject().put("id", it.id).put("on", true)).orSay() }
        refreshTemplates().join()
        sync()
    }

    /** Shares a saved label as its file ("lsp") or as a picture ("png"). */
    fun share(t: Template, kind: String) = scope.launch {
        Engine.call("export", JSONObject().put("id", t.id).put("kind", kind)).orSay()?.let { text ->
            shareFile(context, File(JSONObject(text).getString("path")), mimeOf(kind))
        }
    }

    /** The open label's chosen pages (as for printing) as a PDF or pictures, to the share sheet. */
    fun exportOpen(kind: String) = scope.launch {
        val info = label ?: return@launch
        val pages = org.json.JSONArray(pagesToPrint(info))
        Engine.call("export_open", JSONObject().put("kind", kind).put("pages", pages)).orSay()?.let { text ->
            val list = JSONObject(text).getJSONArray("paths")
            val files = (0 until list.length()).map { File(list.getString(it)) }
            if (files.size == 1) shareFile(context, files[0], mimeOf(kind)) else shareFiles(context, files, mimeOf(kind))
        }
    }

    private fun mimeOf(kind: String) = when (kind) {
        "png" -> "image/png"
        "jpg" -> "image/jpeg"
        "pdf" -> "application/pdf"
        else -> "application/octet-stream"
    }

    // ---------------- the open label ----------------

    /** Re-reads the label after an edit and redraws it. */
    suspend fun reload() {
        Engine.info().orSay()?.let { info ->
            label = info
            if (page >= info.pages) page = info.pages - 1
            if (selected != null && selected!! >= info.objects.size) selected = null
            if (to > info.pages || range != Range.From) to = info.pages
            keepDraft(soon = true)
        }
        render(immediate = true)
    }

    fun render(immediate: Boolean = false) {
        renderJob?.cancel()
        renderJob = scope.launch {
            if (!immediate) delay(120)
            val dpi = (renderDensity * 25.4f).coerceIn(60f, 400f)
            val shown = page
            Engine.render(shown, dpi).fold(
                {
                    rendered = it
                    unseen = Engine.call("page_problems").getOrNull()?.let { text ->
                        val found = JSONArray(text)
                        (0 until found.length()).map { n -> found.getJSONObject(n) }.map { o -> o.getInt("element") to o.getString("text") }
                    } ?: emptyList()
                },
                {
                    // Never the picture of another record under this one's number.
                    if (it is kotlinx.coroutines.CancellationException) throw it
                    rendered = null
                    unseen = listOf(-1 to (it.message ?: "This label cannot be drawn"))
                },
            )
        }
    }

    fun goTo(p: Int) {
        val pages = label?.pages ?: 1
        val clamped = p.coerceIn(0, pages - 1)
        if (clamped != page) {
            page = clamped
            render(immediate = true)
        }
    }

    fun edit(block: suspend () -> Result<*>) = scope.launch {
        block().orSay()
        reload()
    }

    fun update(index: Int, patch: JSONObject) = edit { Engine.update(index, patch) }

    fun move(index: Int, x: Float, y: Float) = update(index, JSONObject().put("x", x.toDouble()).put("y", y.toDouble()))

    fun resize(index: Int, w: Float, h: Float) =
        update(index, JSONObject().put("width", w.toDouble()).put("height", h.toDouble()))

    /** The label new objects go on: the one being edited on a roll with several across. */
    private fun addsTo() = if (label?.let { it.editEach && it.columns * it.rows > 1 } == true) section else 0

    /** Adds an object; `args` may carry content, rows, columns. Opens its properties when `inspect`. */
    /** The label being edited when labels across are edited one at a time. */
    var section by mutableIntStateOf(0)

    fun add(kind: String, args: JSONObject = JSONObject(), inspect: Boolean = false) = scope.launch {
        if (!args.has("section")) args.put("section", addsTo())
        Engine.call("add", args.put("kind", kind)).orSay()?.let {
            // The object is on the page before its properties open, or they would close again.
            reload()
            selected = it.trim().toIntOrNull()
            // The guide lights up the button that opens them.
            if (inspect && !tour.running) showInspector = true
        }
    }

    fun addImage(uri: Uri) = scope.launch {
        Engine.addImage(context, uri, addsTo()).orSay()?.let {
            reload()
            selected = it
            showInspector = true
        }
    }

    /** Adds a drawing made in the app (clipart, a signature) as a clean black-and-white picture. */
    fun addDrawing(file: File, name: String) = scope.launch {
        // A drawing starts small, in free space on the label being edited.
        Engine.call("add_image", JSONObject().put("path", file.path).put("name", name).put("section", addsTo()).put("size", 0.3)).orSay()?.let {
            val i = it.trim().toInt()
            selected = i
            Engine.update(i, JSONObject().put("image_look", JSONObject().put("mode", "Threshold").put("level", 128)).put("name", name))
        }
        file.delete()
        reload()
    }

    fun call(method: String, args: JSONObject = JSONObject()) = edit { Engine.call(method, args) }

    fun removeSelected() {
        val i = selected ?: return
        selected = null
        edit { Engine.remove(i) }
    }

    fun duplicateSelected() = scope.launch {
        val i = selected ?: return@launch
        Engine.duplicate(i).orSay()?.let { selected = it }
        reload()
    }

    fun arrange(front: Boolean) = scope.launch {
        val i = selected ?: return@launch
        Engine.arrange(i, front).orSay()?.let { selected = it }
        reload()
    }

    fun undo() = edit { Engine.undo() }
    fun redo() = edit { Engine.redo() }

    fun updateLabel(patch: JSONObject) = edit { Engine.updateLabel(patch) }

    /** The first save of a label: with the name typed for it. */
    fun saveAs(name: String, close: Boolean) = scope.launch {
        if (name.isNotBlank()) Engine.updateLabel(JSONObject().put("name", name.trim())).orSay() ?: return@launch
        if (close) saveAndClose() else save()
    }

    fun save() = scope.launch {
        if (!maySave(label?.id)) return@launch
        val before = label?.id
        val id = Engine.save().orSay() ?: return@launch
        usage.event("label_saved")
        say(if (before == null || before == id) "Saved" else "This label was changed on another device meanwhile. Yours is saved beside it, marked “(this phone)”.")
        sync(quiet = true, labelId = id)
        reload()
        refreshTemplates()
    }

    fun saveAndClose() = scope.launch {
        if (!maySave(label?.id)) return@launch
        val before = label?.id
        val id = Engine.save().orSay() ?: return@launch
        usage.event("label_saved")
        say(if (before == null || before == id) "Saved" else "This label was changed on another device meanwhile. Yours is saved beside it, marked “(this phone)”.")
        closeLabel()
        sync(quiet = true, labelId = id)
    }

    fun attachData(uri: Uri) = scope.launch {
        Engine.importData(context, uri).orSay()?.let { n ->
            usage.event("imported", Engine.importKind(context, uri))
            say("$n records attached. Use {{Column}} in text to fill them in.")
            page = 0
            reload()
            to = label?.pages ?: 1
            keepDataFile()
        }
    }

    /** Remembers the open label's data in the data-file list (and the cloud). */
    suspend fun keepDataFile() {
        val text = Engine.call("data_export").getOrNull() ?: return
        if (text == "null") return
        val body = JSONObject(text)
        val id = body.optString("name").ifBlank { "data" }.replace(Regex("[^A-Za-z0-9._-]"), "_").take(80)
        Engine.cloud("put", JSONObject().put("kind", "data").put("id", id).put("body", body))
        refreshDataFiles()
    }

    fun refreshDataFiles() = scope.launch { dataFiles = cloudList("data") }

    fun attachDataFile(body: JSONObject) = scope.launch {
        Engine.call("data_attach_value", JSONObject().put("data", body)).orSay()?.let {
            say("${body.optString("name")} attached")
            page = 0
            reload()
        }
    }

    fun removeDataFile(id: String) = scope.launch {
        Engine.cloud("remove", JSONObject().put("kind", "data").put("id", id))
        refreshDataFiles()
        autoSync()
    }

    fun clearData() = edit { Engine.clearData() }

    fun closeLabel() {
        draftJob?.cancel()
        scope.launch { Engine.call("close") }
        label = null
        rendered = null
        selected = null
        stack.removeAll { it == Screen.Label || it == Screen.NewLabel || it == Screen.Excel || it == Screen.ImagePrint || it == Screen.Pdf }
        if (stack.isEmpty()) stack.add(Screen.Home)
        refreshTemplates()
    }

    // ---------------- printers ----------------

    private fun pushPrinter(p: Printer) = scope.launch {
        Engine.cloud("put", JSONObject().put("kind", "printer").put("id", p.id).put("body", p.toJson()))
    }

    fun selectPrinter(p: Printer) {
        if (p.remote) {
            remoteChoice = p
            prefs.edit().putString("remote_printer", p.toJson().put("host", p.host).put("via", p.via).toString()).apply()
        } else {
            remoteChoice = null
            prefs.edit().remove("remote_printer").apply()
            printers.select(p.id)
        }
        printer = p
    }

    /**
     * Printers this phone has really reached (added or printed to here). Printer lists
     * sync between phones, but only these are offered to other devices: a synced
     * Bluetooth printer may be in another room.
     */
    private fun reachedHere(): Set<String> = prefs.getStringSet("reached_here", emptySet()) ?: emptySet()
    private fun markReached(p: Printer) {
        if (!p.remote && p.id !in reachedHere()) prefs.edit().putStringSet("reached_here", reachedHere() + p.id).apply()
    }

    fun shareMyPrinters(on: Boolean) {
        sharePrinters = on
        prefs.edit().putBoolean("share_printers", on).apply()
    }

    /** Fetches the other devices' printers (the Printers screen and print bar ask). */
    fun refreshRemote() = scope.launch {
        if (!signedIn) { remoteDevices = emptyList(); return@launch }
        Engine.cloud("relay_printers").getOrNull()?.let { text ->
            val a = JSONArray(text)
            remoteDevices = (0 until a.length()).map { i ->
                val d = a.getJSONObject(i)
                val ps = d.getJSONArray("printers")
                RemoteDevice(
                    host = d.getString("host"), device = d.getString("device"), platform = d.optString("platform"), online = d.optBoolean("online"),
                    printers = (0 until ps.length()).map { j ->
                        val p = ps.getJSONObject(j)
                        Printer(id = "${d.getString("host")}/${p.getString("id")}", name = p.getString("name"), link = Link.Remote, address = p.getString("id"),
                            language = Language.Tspl, dpi = p.optInt("dpi", 203), host = d.getString("host"), via = d.getString("device"))
                    },
                    kinds = (0 until ps.length()).map { j -> ps.getJSONObject(j).optString("kind") },
                )
            }
        }
    }

    /**
     * While the app runs: offers this phone's printers to the account's other devices
     * and prints what they send (with this phone's printer settings).
     */
    private fun hostLoop() = scope.launch {
        // True at first so a stale offer from an earlier run is withdrawn.
        var offering = true
        while (true) {
            val reached = reachedHere()
            // Only plans with printing through other devices offer printers (no idle check-ins on Free and Solo).
            val mine = if (signedIn && sharePrinters && plan.remotePrinting) printers.all().filter { it.id in reached } else emptyList()
            if (!signedIn || (mine.isEmpty() && !offering)) { delay(10_000); continue }
            val list = JSONArray(mine.map { JSONObject().put("id", it.id).put("name", it.name).put("kind", it.kind).put("dpi", it.dpi) })
            val reply = Engine.cloud("relay_publish", JSONObject().put("printers", list)).getOrNull()?.let(::JSONObject)
            if (reply == null) { delay(20_000); continue }
            offering = mine.isNotEmpty()
            val jobs = reply.optJSONArray("jobs") ?: JSONArray()
            for (i in 0 until jobs.length()) printForAnother(jobs.getJSONObject(i).getString("id"))
            delay(reply.optLong("every_ms", 15_000))
        }
    }

    private suspend fun printForAnother(id: String) {
        val job = Engine.cloud("relay_claim", JSONObject().put("id", id)).getOrNull()?.takeIf { it != "null" }?.let(::JSONObject) ?: return
        printSent(job) { ok, message -> Engine.cloud("relay_finish", JSONObject().put("id", id).put("ok", ok).put("message", message)) }
    }

    /**
     * Jobs from the account's devices on this network: listened for while this phone shares
     * its printers, and printed like jobs through the cloud. The other device waits for the
     * answer. (Android drops multicast without a lock, and mDNS needs it.)
     */
    private fun lanLoop() = scope.launch {
        val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? android.net.wifi.WifiManager
        val lock = wifi?.createMulticastLock("ll-studio-lan")?.apply { setReferenceCounted(false) }
        while (true) {
            val on = signedIn && sharePrinters && plan.remotePrinting && reachedHere().isNotEmpty()
            if (on) lock?.acquire() else lock?.release()
            Engine.cloud("lan_host", JSONObject().put("on", on))
            if (on) {
                val job = Engine.cloud("lan_take").getOrNull()?.takeIf { it != "null" }?.let(::JSONObject)
                if (job != null) {
                    val lan = job.getLong("lan")
                    printSent(job) { ok, message -> Engine.cloud("lan_finish", JSONObject().put("lan", lan).put("ok", ok).put("message", message)) }
                    continue
                }
            }
            delay(if (on) 700 else 10_000)
        }
    }

    /** Prints a job another device sent (through the cloud or the network) and answers it. */
    private suspend fun printSent(job: JSONObject, finish: suspend (Boolean, String) -> Unit) {
        val p = printers.all().firstOrNull { it.id == job.getString("printer") }?.let { knowHead(it) }
        val from = job.optString("from")
        // What the label really makes: its copies column and the empty places on the last sheet count.
        val pages = job.getJSONArray("pages")
        val labels = if (job.optBoolean("alignment")) 1 else Engine.call("print_totals", JSONObject().put("project", job.getString("project")).put("pages", pages))
            .getOrNull()?.let { JSONObject(it).optInt("labels") } ?: pages.length()
        val refused = if (p == null) null else refusedPrint(p, job.optString("name"), labels, job.optInt("copies", 1), via = from)
        var part = 0
        val result: Result<String> = if (p == null) Result.failure(Exception("That printer is no longer set up on $deviceName"))
        else if (refused != null) Result.failure(Exception(refused))
        else runCatching {
            // Exactly as a print from this phone: same printer settings, same head check.
            val options = jobOptions(p, job.getJSONArray("pages"), job.optInt("copies", 1), job.optBoolean("alignment"))
                .put("project", job.getString("project"))
            val n = labels * job.optInt("copies", 1)
            var begun = false
            sendInParts(p, options, mayStop = false, begun = { begun = true }) { part += it }.onFailure { e ->
                // Whoever sent it must know that some of it may be out already.
                if (begun) throw Exception("${e.message?.trimEnd('.') ?: "Printing failed"}. " +
                    if (part > 0) "At least $part of $n labels were sent. Check the printer before you print again." else "Check whether labels came out before you print again.")
            }.getOrThrow()
            "Printed $n label${if (n == 1) "" else "s"} on ${p.name} ($deviceName)"
        }
        finish(result.isSuccess, result.fold({ it }, { it.message ?: "Printing failed" }))
        // What went out is written down, also when the rest did not.
        if (p != null && (result.isSuccess || part > 0)) {
            val (n, times) = if (result.isSuccess) labels to job.optInt("copies", 1) else counted(part, job.optInt("copies", 1))
            val body = JSONObject().put("name", job.optString("name")).put("printer", "${p.name} (sent from $from)").put("labels", n)
                .put("copies", times).put("time", System.currentTimeMillis()).put("device", deviceName).put("template", "")
            Engine.cloud("put", JSONObject().put("kind", "history").put("id", "h${System.currentTimeMillis()}").put("body", body))
            refreshHistory()
        }
        result.onSuccess { say("Printed “${job.optString("name")}” sent from $from") }
            .onFailure { say("A print from $from failed here: ${it.message}", true) }
    }

    /** Sends the open label to another device's printer and follows it to the end. */
    private suspend fun printRemote(info: LabelInfo, p: Printer, project: String, pages: List<Int>, count: Int, copies: Int, alignment: Boolean): Result<String> = runCatching<String> {
        val labels = if (alignment) 1 else count * copies
        val options = JSONObject().put("pages", JSONArray(pages)).put("copies", copies).put("alignment", alignment)
        // From here on only the other device can take it back.
        if (cancelRemote) throw Exception("Cancelled; nothing was printed")
        remoteWaits = false
        remoteStage = "Sending to ${p.via}…"
        // On the same network: straight there, sealed with the account's key; else the cloud.
        val direct = Engine.cloud("lan_send", JSONObject().put("host", p.host).put("printer", p.address).put("project", project)
            .put("name", info.name.ifBlank { "Label" }).put("labels", labels).put("options", options).put("from", deviceName)).getOrNull()?.let(::JSONObject)
        if (direct?.optBoolean("sent") == true) {
            if (direct.optBoolean("ok")) return@runCatching "${direct.optString("message").ifBlank { "Printed" }} (on ${p.via}, over the local network)"
            remoteUnsure = true
            throw Exception("${p.via}: ${direct.optString("message").ifBlank { "printing failed" }}")
        }
        val sent = JSONObject(Engine.cloud("relay_send", JSONObject().put("host", p.host).put("printer", p.address).put("project", project)
            .put("name", info.name.ifBlank { "Label" }).put("labels", labels).put("options", options)).getOrThrow())
        val id = sent.getString("id")
        val started = System.currentTimeMillis()
        while (true) {
            val st = Engine.cloud("relay_status", JSONObject().put("id", id)).getOrNull()?.takeIf { it != "null" }?.let(::JSONObject)
            if (st != null) {
                remoteWaits = st.optString("state") == "queued"
                when (st.optString("state")) {
                    "queued" -> remoteStage = if (st.optBoolean("online")) "Waiting for ${p.via}…" else "${p.via} is offline: open LL Studio on it to print"
                    "printing" -> remoteStage = "Printing on ${p.via}…"
                    "done" -> return@runCatching st.optString("message").ifBlank { "Printed on ${p.via}" }
                    "cancelled" -> throw Exception("Cancelled; nothing was printed")
                    else -> {
                        remoteUnsure = true
                        throw Exception("${p.via}: ${st.optString("message").ifBlank { "printing failed" }}")
                    }
                }
            }
            if (cancelRemote) {
                Engine.cloud("relay_cancel", JSONObject().put("id", id))
            }
            if (System.currentTimeMillis() - started > 30 * 60_000) {
                remoteUnsure = true
                throw Exception("${p.via} did not print it in 30 minutes")
            }
            delay(1500)
        }
        @Suppress("UNREACHABLE_CODE")
        throw IllegalStateException("unreachable")
    }.also { remoteStage = null; cancelRemote = false; remoteWaits = false }

    /** The other device had the print when it failed, so some of it may be out. */
    private var remoteUnsure = false

    /** Asks a print waiting on another device to be taken back. */
    var cancelRemote by mutableStateOf(false)

    /** It still waits there. Once the other device has started, only that device can stop it. */
    var remoteWaits by mutableStateOf(false)

    fun savePrinter(p: Printer) {
        printers.upsert(p)
        printers.all().firstOrNull { it.address == p.address && it.link == p.link }?.let(::markReached)
        printerList = printers.all()
        // A printer of another device stays chosen.
        printer = remoteChoice ?: printerList.firstOrNull { it.id == printer?.id } ?: printers.current()
        if (printer == null || (remoteChoice == null && printerList.size == 1)) printer = printers.current()
        printerList.firstOrNull { it.address == p.address && it.link == p.link }?.let { pushPrinter(it) }
        autoSync()
    }

    fun removePrinter(p: Printer) {
        printers.remove(p.id)
        printerList = printers.all()
        printer = remoteChoice ?: printers.current()
        Spooler.closeAll()
        scope.launch {
            Engine.cloud("remove", JSONObject().put("kind", "printer").put("id", p.id))
            autoSync()
        }
    }

    /**
     * The same printer saved by several devices (this phone's copy and the PC's) shows once:
     * the one in use here, else one this phone set up, else the most complete.
     */
    private fun merged(list: List<Printer>): List<Printer> {
        val inUse = printers.current()?.id
        return list.groupBy { it.link to it.address.uppercase() }.values.map { same ->
            same.firstOrNull { it.id == inUse }
                ?: same.firstOrNull { !it.id.startsWith("pc-") }
                ?: same.maxBy { (if (it.darknessLevels > 0) 2 else 0) + (if (it.headWidthMm > 0f) 1 else 0) }
        }
    }

    /** Printers changed on another device: this phone's list follows the account's. */
    private suspend fun adoptPrinters() {
        val remote = merged(cloudList("printer").mapNotNull { (_, body) -> runCatching { Printer.fromJson(body) }.getOrNull() })
        printers.save(remote)
        printerList = remote
        printer = remoteChoice ?: printers.current()
    }

    // ---------------- fonts ----------------

    var fontLibrary by mutableStateOf<List<LibFont>>(emptyList())
    var myFonts by mutableStateOf<List<MyFont>>(emptyList())
    var fontBusy by mutableStateOf<Set<String>>(emptySet())
    var fontError by mutableStateOf<String?>(null)

    private suspend fun refreshMyFonts() {
        myFonts = Engine.call("fonts_installed").getOrNull()?.let { text ->
            val a = JSONArray(text)
            (0 until a.length()).map { i ->
                val o = a.getJSONObject(i)
                val files = o.getJSONArray("files")
                MyFont(o.getString("family"), (0 until files.length()).map { files.getString(it) })
            }
        } ?: emptyList()
    }

    /** Fonts on this phone, then the online library. */
    fun loadFonts() = scope.launch {
        refreshMyFonts()
        Engine.cloud("font_library")
            .onSuccess { text ->
                fontError = null
                val a = JSONArray(text)
                fontLibrary = (0 until a.length()).map { i ->
                    val o = a.getJSONObject(i)
                    val files = o.getJSONArray("files")
                    val kb = (0 until files.length()).sumOf { files.getJSONObject(it).optLong("size") } / 1024
                    LibFont(o.getString("family"), o.optString("group"), kb.toInt(), o.optBoolean("installed"))
                }
            }
            .onFailure { fontError = it.message ?: "The font library is not available right now. Try again later." }
    }

    fun installFont(family: String) = scope.launch {
        fontBusy = fontBusy + family
        Engine.cloud("font_install", JSONObject().put("family", family))
            .onSuccess { fontError = null; say("$family added") }
            .onFailure { fontError = it.message; say(it.message ?: "Could not add $family", true) }
        fontBusy = fontBusy - family
        loadFonts()
    }

    fun removeFont(family: String) = scope.launch {
        Engine.call("font_remove", JSONObject().put("family", family)).orSay()
        loadFonts()
    }

    fun importFont(uri: Uri) = scope.launch {
        val file = Engine.stageUri(context, uri, "fonts").orSay() ?: return@launch
        Engine.call("font_import", JSONObject().put("path", file.path)).orSay()?.let { say("${it.trim('"')} added") }
        file.delete()
        loadFonts()
    }

    // ---------------- account and sync ----------------

    private suspend fun cloudList(kind: String): List<Pair<String, JSONObject>> =
        Engine.cloud("list", JSONObject().put("kind", kind)).getOrNull()?.let { text ->
            val a = JSONArray(text)
            (0 until a.length()).mapNotNull { i -> a.getJSONObject(i).let { o -> o.optJSONObject("body")?.let { o.getString("id") to it } } }
        } ?: emptyList()

    private fun applyStatus(text: String) {
        val o = JSONObject(text)
        val previous = email
        signedIn = o.optBoolean("signed_in")
        email = o.optString("email").takeIf { signedIn && it.isNotEmpty() }
        if (accountKnown && email != previous) {
            if (previous != null) usage.event("signed_out", account = previous)
            if (email != null) usage.event("signed_in")
            pendingUploads.clear()
            lastFullSync = 0
            retryAfter = 0
        }
        lastSync = o.optLong("last_sync")
        server = o.optString("server")
        customServer = o.optBoolean("custom_server")
        keepNewHere = o.optBoolean("keep_new_here")
        defaultServer = o.optString("default_server")
        cloudServer = o.optString("cloud_server").trimEnd('/')
    }

    /** Chooses the server (signed out only): "" is the build's own, else a self-hosted address. */
    fun setServer(address: String) = scope.launch {
        Engine.cloud("set_server", JSONObject().put("server", address)).orSay()?.let(::applyStatus)
    }

    /** Emails a password reset code; true when the server took the request. */
    suspend fun requestReset(email: String): Boolean =
        Engine.cloud("request_reset", JSONObject().put("email", email.trim())).orSay() != null

    fun resetPassword(email: String, code: String, password: String, done: (Boolean) -> Unit) = scope.launch {
        syncing = true
        val args = JSONObject().put("email", email.trim()).put("code", code.trim()).put("password", password).put("device", deviceName)
        val reply = Engine.cloud("reset_password", args).orSay()
        syncing = false
        reply?.let { applyStatus(it); say("Password changed. Signed in."); loadPlan(true); sync() }
        done(reply != null)
    }

    fun changePassword(current: String, password: String, done: (Boolean) -> Unit) = scope.launch {
        val reply = Engine.cloud("change_password", JSONObject().put("current", current).put("password", password)).orSay()
        if (reply != null) say("Password changed. Your other devices sign in again.")
        done(reply != null)
    }

    /** Uses a session made in the browser (single sign-on). */
    suspend fun adoptSession(token: String, email: String) {
        Engine.cloud("adopt_session", JSONObject().put("token", token).put("email", email)).orSay()?.let {
            applyStatus(it)
            say("Signed in as $email")
            loadPlan(true)
            sync()
        }
    }

    /** Any function of the service: as this account, or one that needs no account. */
    suspend fun call(kind: String, path: String, args: JSONObject = JSONObject(), signedIn: Boolean = true): String? =
        Engine.cloud(if (signedIn) "call" else "call_public", JSONObject().put("kind", kind).put("path", path).put("args", args)).orSay()

    suspend fun refreshAccount() {
        Engine.cloud("status").getOrNull()?.let(::applyStatus)
    }

    /** Signs in, or makes the account (`create`). `done(ok, confirm)`: `confirm` when the new account waits for its emailed link. */
    fun signIn(email: String, password: String, create: Boolean, name: String = "", company: String = "", done: (Boolean, Boolean) -> Unit) = scope.launch {
        syncing = true
        val args = JSONObject().put("email", email.trim()).put("password", password).put("device", deviceName)
        if (create) args.put("name", name.trim()).put("company", company.trim())
        val result = Engine.cloud(if (create) "sign_up" else "sign_in", args)
        syncing = false
        result.onSuccess {
            applyStatus(it)
            if (create) usage.event("signed_up")
            say(if (create) "Account created" else "Signed in")
            done(true, false)
            // The plan of this account (a new one starts its trial): before the first print.
            loadPlan(true)
            sync()
        }.onFailure {
            val confirm = it.message?.startsWith("Check your inbox") == true
            if (create && confirm) usage.event("signed_up")
            say(it.message ?: "Could not sign in", !confirm)
            done(false, confirm)
        }
    }

    fun signOut() = scope.launch {
        Engine.cloud("sign_out").orSay()?.let(::applyStatus)
        loadPlan(false)
        say("Signed out. Your labels stay on this phone.")
    }

    fun deleteAccount() = scope.launch {
        Engine.cloud("delete_account").orSay()?.let {
            applyStatus(it)
            say("Account deleted. Your labels stay on this phone.")
        }
    }

    suspend fun accountSummary(): JSONObject? = Engine.cloud("summary").getOrNull()?.let { JSONObject(it) }

    // Serialize rather than dropping a save while a previous request is in flight.
    private val syncLock = Mutex()
    private var retryAfter = 0L
    private var lastFullSync = 0L
    private val pendingUploads = linkedSetOf<String>()

    private suspend fun uploadLabel(id: String): Result<String> {
        val owner = email
        val result = Engine.cloud("sync_label", JSONObject().put("id", id))
        if (owner == email && signedIn) {
            if (result.isSuccess) pendingUploads.remove(id) else pendingUploads.add(id)
        }
        return result
    }

    fun sync(quiet: Boolean = false, labelId: String? = null) = scope.launch {
        syncLock.withLock {
            if (!signedIn) return@withLock
            syncing = true
            try {
                val result = if (labelId == null) Engine.cloud("sync")
                    else uploadLabel(labelId)
                if (labelId != null && result.isFailure) say("Saved on this device. Sync will retry.", true)
                if (labelId == null && result.isSuccess) lastFullSync = android.os.SystemClock.elapsedRealtime()
                applySync(result, quiet)
            } finally {
                syncing = false
            }
        }
    }

    /** Runs only while the activity is visible. A periodic full sync retries unsent edits. */
    suspend fun receiveLoop() {
        while (signedIn) {
            if (!syncLock.isLocked && !syncing) {
                val full = lastFullSync == 0L || android.os.SystemClock.elapsedRealtime() - lastFullSync >= 300_000L
                syncLock.withLock {
                    if (!signedIn) return
                    val pending = pendingUploads.firstOrNull()
                    val result = when {
                        full -> Engine.cloud("sync")
                        pending != null -> uploadLabel(pending)
                        else -> Engine.cloud("receive_changes")
                    }
                    if (full && result.isSuccess) lastFullSync = android.os.SystemClock.elapsedRealtime()
                    applySync(result, true)
                    retryAfter = if (result.isSuccess) 0L else (retryAfter * 2).coerceIn(16_000L, 120_000L)
                }
            }
            delay(maxOf(8_000L, retryAfter))
        }
    }

    private suspend fun applySync(result: Result<String>, quiet: Boolean) {
        result.onSuccess { text ->
            val o = JSONObject(text)
            lastSync = o.optLong("last_sync")
            val changed = o.optJSONArray("changed")?.let { a -> (0 until a.length()).map { a.getString(it) } } ?: emptyList()
            if (o.optBoolean("teamChanged")) loadPlan(true)
            if ("template" in changed) {
                refreshTemplates()
                val updated = o.optJSONArray("updatedLabels")
                val current = label
                val id = current?.id
                if (updated != null && id != null && (0 until updated.length()).any { updated.optString(it) == id }) {
                    if (editing || printing || current.dirty || screen != Screen.Label) {
                        say("This label changed on another device. Reopen it from Templates for the new version.")
                    } else {
                        val info = Engine.call("refresh_open", JSONObject().put("id", id)).getOrNull()
                        if (info != null && info != "null" && label?.id == id && screen == Screen.Label) {
                            opened(Engine.parseInfo(info), editing)
                            say("Label updated from another device")
                        }
                    }
                }
            }
            if ("printer" in changed) adoptPrinters()
            if ("history" in changed) refreshHistory()
            if ("data" in changed) refreshDataFiles()
            if ("settings" in changed) Engine.cloud("get", JSONObject().put("kind", "settings").put("id", "app")).getOrNull()?.takeIf { it != "null" }?.let {
                val body = JSONObject(it)
                body.optString("theme").takeIf { v -> v.isNotEmpty() }?.let { v -> theme = v; prefs.edit().putString("theme", v).apply() }
                body.optString("language").takeIf { v -> v.isNotEmpty() }?.let { v -> language = v; prefs.edit().putString("language", v).apply() }
            }
            val problems = o.optJSONArray("problems")?.let { a -> (0 until a.length()).map { a.getString(it) } } ?: emptyList()
            if (problems.isNotEmpty()) usage.event("sync_failed")
            when {
                problems.isNotEmpty() -> say(problems.first(), true)
                !quiet -> {
                    val here = templates.count { !it.cloud }
                    // "Synced" alone would hide that some labels are on no other device.
                    val only = if (here == 0) "" else if (here == 1) ". 1 label is only on this phone" else ". $here labels are only on this phone"
                    val moved = o.optInt("sent") + o.optInt("received")
                    say((if (moved == 0) "Everything is up to date" else "Synced: ${o.optInt("sent")} sent, ${o.optInt("received")} received") + only)
                }
            }
            // Refresh the cloud marks on the cards.
            if (!quiet || o.optInt("sent") > 0) refreshTemplates()
        }.onFailure {
            if (retryAfter == 0L) usage.event("sync_failed")
            if (it.message?.contains("signed out", true) == true) refreshAccount()
            if (!quiet) say(it.message ?: "Sync failed", true)
        }
    }

    private fun autoSync() {
        if (signedIn) sync(quiet = true)
    }

    // ---------------- history ----------------

    fun refreshHistory() = scope.launch {
        history = cloudList("history").map { (id, o) ->
            PrintRecord(id, o.optString("name"), o.optString("printer"), o.optInt("labels", 1), o.optInt("copies", 1), o.optLong("time"), o.optString("device"), o.optString("template").takeIf { it.isNotEmpty() })
        }.sortedByDescending { it.time }
    }

    private suspend fun record(info: LabelInfo, printerName: String, labels: Int, kind: String, copies: Int = this.copies) {
        usage.event("printed", kind, labels * copies)
        tourPrints++
        val now = System.currentTimeMillis()
        val body = JSONObject().put("name", info.name).put("printer", printerName).put("labels", labels).put("copies", copies)
            .put("time", now).put("device", deviceName).put("template", info.id ?: "")
        Engine.cloud("put", JSONObject().put("kind", "history").put("id", "h$now").put("body", body))
        refreshHistory()
        autoSync()
    }

    fun clearHistory() = scope.launch {
        history.forEach { Engine.cloud("remove", JSONObject().put("kind", "history").put("id", it.id)) }
        refreshHistory()
        autoSync()
    }

    // ---------------- printing ----------------

    /** How many labels the chosen pages make, and what stops them (a quantity nobody can read). */
    suspend fun labelsToPrint(info: LabelInfo): Pair<Int, String?> =
        Engine.call("print_totals", JSONObject().put("pages", JSONArray(pagesToPrint(info)))).getOrNull()
            ?.let(::JSONObject)?.let { it.optInt("labels") to (if (it.isNull("problem")) null else it.optString("problem")) } ?: (1 to null)

    private fun pagesToPrint(info: LabelInfo): List<Int> = when (range) {
        Range.Current -> listOf(page)
        Range.All -> (0 until info.pages).toList()
        Range.From -> {
            val a = from.coerceIn(1, info.pages)
            val b = to.coerceIn(a, info.pages)
            (a - 1 until b).toList()
        }
    }

    /**
     * Dothantech printers report their head width and darkness levels; label makers need
     * the head to turn the label, and the levels to set the darkness asked for (without
     * them the printer gets one of the lightest levels).
     */
    private suspend fun knowHead(p: Printer): Printer {
        if (p.language != Language.Dothan || p.link != Link.Ble || (p.headWidthMm > 0f && p.darknessLevels > 0)) return p
        return runCatching { Spooler.headInfo(context, p) }.getOrNull()?.let { (dots, dpi, levels) ->
            p.copy(headWidthMm = dots * 25.4f / dpi, dpi = dpi, darknessLevels = levels).also { savePrinter(it) }
        } ?: p
    }

    /** The encoder options for this phone's printer `p` (its settings and calibration). */
    private fun jobOptions(p: Printer, pages: JSONArray, copies: Int, alignment: Boolean): JSONObject {
        val options = JSONObject()
            .put("language", if (p.link == Link.Ipp) "ipp" else p.language.code)
            .put("uri", p.address)
            .put("dpi", p.dpi)
            .put("copies", copies)
            .put("pages", pages)
            .put("flip", p.flip)
            .put("output", p.outputJson())
            .put("offset_x", p.offsetX.toDouble())
            .put("offset_y", p.offsetY.toDouble())
            .put("max_width_mm", p.headWidthMm.toDouble())
            .put("darkness_levels", p.darknessLevels)
            .put("alignment", alignment)
        return options
    }

    /** Stop was tapped: the part on its way is finished, nothing more is sent. */
    var stopping by mutableStateOf(false)

    fun stopPrint() {
        if (remoteStage != null) cancelRemote = true else stopping = true
    }

    /** The runs of each printer take turns: one that arrives never lands in the middle of another. */
    private val lanes = java.util.concurrent.ConcurrentHashMap<String, Mutex>()

    /** Another print is going to the same printer; this one goes after it. */
    var waitingTurn by mutableStateOf(false)

    /** How the last print was cut short, and what to do, shown until the next one. */
    var cutShort by mutableStateOf<String?>(null)

    /**
     * Sends a job part by part, so a long run never fills the memory and can be stopped
     * between parts. False when it was stopped before the end; `sent` gets the labels of each
     * part that went out, copies included; `begun` is called once data reaches the printer.
     */
    private suspend fun sendInParts(p: Printer, options: JSONObject, mayStop: Boolean = true, begun: () -> Unit = {}, sent: (Int) -> Unit): Result<Boolean> = runCatching {
        val lane = lanes.getOrPut("${p.link}:${p.address}") { Mutex() }
        while (!lane.tryLock()) {
            if (mayStop && stopping) return@runCatching false
            if (mayStop) waitingTurn = true
            delay(200)
        }
        if (mayStop) waitingTurn = false
        var run: Long? = null
        try {
            // The run is kept as it was at the start: editing meanwhile changes nothing to come.
            val started = JSONObject(Engine.call("print_start", options).getOrThrow())
            run = started.getLong("run")
            val labels = started.getJSONArray("labels").let { a -> List(a.length()) { a.getInt(it) } }
            val all = labels.sum().coerceAtLeast(1).toFloat()
            options.put("run", started.getLong("run")).remove("project")
            var before = 0
            for ((part, count) in labels.withIndex()) {
                if (mayStop && stopping) return@runCatching false
                if (p.link == Link.Ipp) begun()
                val bytes = Engine.encode(options.put("part", part)).getOrThrow()
                // AirPrint jobs were sent by the engine itself, so they count already.
                if (p.link != Link.Ipp) {
                    if (mayStop && stopping) return@runCatching false
                    val done = before
                    Spooler.send(context, p, bytes) {
                        begun()
                        if (mayStop) progress = (done + it * count) / all
                    }
                } else if (mayStop) progress = (before + count) / all
                before += count
                sent(count)
            }
            true
        } finally {
            withContext(NonCancellable) { run?.let { Engine.call("print_end", JSONObject().put("run", it)) } }
            if (mayStop) waitingTurn = false
            lane.unlock()
        }
    }

    /** Writes down what of a print went out: whole copies when it comes out even. */
    private fun counted(sent: Int, copies: Int) = if (sent % copies.coerceAtLeast(1) == 0) sent / copies.coerceAtLeast(1) to copies.coerceAtLeast(1) else sent to 1

    /** Something a print would run into: the object, the record of the sheet, and why. `stop`: it cannot print. */
    data class Finding(val element: Int, val text: String, val record: Int?, val stop: Boolean)

    /** What may spoil the labels of the run, or stops it. */
    suspend fun checkLabel(info: LabelInfo): List<Finding> =
        Engine.call("print_check", JSONObject().put("pages", JSONArray(pagesToPrint(info))).put("answers", answersJson())
            .put("dpi", printer?.dpi ?: 203).put("offset_x", printer?.offsetX?.toDouble() ?: 0.0).put("offset_y", printer?.offsetY?.toDouble() ?: 0.0)).getOrNull()?.let { text ->
            val found = JSONArray(text)
            (0 until found.length()).map { found.getJSONObject(it) }.map { Finding(it.getInt("element"), it.getString("text"), if (it.isNull("record")) null else it.getInt("record"), it.optBoolean("stop")) }
        } ?: emptyList()

    /** Opens the object a warning is about, on its own label of the sheet. */
    fun showObject(info: LabelInfo, element: Int, record: Int? = null) {
        record?.let { goTo(it / (info.columns * info.rows)) }
        info.objects.getOrNull(element)?.let { o ->
            val column = ((o.x + o.width / 2) / (info.width / info.columns)).toInt().coerceIn(0, info.columns - 1)
            val row = ((o.y + o.height / 2) / (info.height / info.rows)).toInt().coerceIn(0, info.rows - 1)
            section = row * info.columns + column
        }
        selected = element
        editing = true
    }

    /** Prints with the chosen printer; `alignment` prints the numbered ruler instead. */
    fun print(alignment: Boolean = false) {
        val info = label ?: return
        val chosen = printer ?: run {
            screen = Screen.Printers
            say("Add a printer first", true)
            return
        }
        if (printing) return
        // Fields asked at print that are still empty stop the print.
        val missing = asks.filter { (name, default) -> (answers[name] ?: default).isBlank() }.map { it.first }
        if (!alignment && missing.isNotEmpty()) {
            say("Fill in ${missing.joinToString(", ")} to print", true)
            return
        }
        printing = true
        stopping = false
        cutShort = null
        progress = 0f
        // As they are now: both may be changed for the next print while this one goes out.
        val copies = this.copies
        val pages = if (alignment) listOf(0) else pagesToPrint(info)
        val single = range == Range.Current
        val here = opened
        val asked = answersJson()
        if (chosen.remote) {
            // Set at the tap: Cancel works from the first moment.
            remoteStage = "Sending to ${chosen.via}…"
            remoteWaits = true
            cancelRemote = false
            remoteUnsure = false
            scope.launch {
                // The label is taken before anything that takes time, like a print from here.
                val project = Engine.call("project_json", JSONObject().put("answers", asked)).map { org.json.JSONTokener(it).nextValue() as String }.getOrElse {
                    say(it.message ?: "Printing failed", true)
                    remoteStage = null
                    remoteWaits = false
                    printing = false
                    return@launch
                }
                val labels = if (alignment) 1 else Engine.call("print_totals", JSONObject().put("project", project).put("pages", JSONArray(pages))).getOrNull()
                    ?.let { JSONObject(it).optInt("labels") } ?: pages.size
                printRemote(info, chosen, project, pages, labels, copies, alignment)
                    .onSuccess {
                        lastPrinted = it
                        say(it)
                        if (!alignment) record(info, "${chosen.name} on ${chosen.via}", labels, "remote", copies)
                        if (!alignment && single && advance && opened == here && page == pages[0] && page + 1 < info.pages) goTo(page + 1)
                    }
                    .onFailure {
                        say(it.message ?: "Printing failed", true)
                        if (remoteUnsure && opened == here) {
                            val why = it.message?.trimEnd('.') ?: "The other device did not say why"
                            // The other device may have said it already.
                            cutShort = "The last print failed. $why." + if ("before you print again" in why) "" else " Check the printer before you print again."
                        }
                    }
                printing = false
            }
            return
        }
        val wanted = JSONObject().put("pages", JSONArray(pages)).put("copies", copies).put("alignment", alignment).put("answers", asked)
        scope.launch {
            // Kept before anything that takes time: another label may be open when the printer answers.
            val kept = Engine.call("print_freeze", wanted).mapCatching(::JSONObject).getOrElse {
                printing = false
                say(it.message ?: "Printing failed", true)
                return@launch
            }
            val run = kept.getLong("run")
            val labels = kept.getInt("labels")
            val p = knowHead(chosen)
            if (refusedPrint(p, info.name, labels, copies) != null) {
                Engine.call("print_end", JSONObject().put("run", run))
                printing = false
                return@launch
            }
            val options = jobOptions(p, JSONArray(pages), copies, alignment).put("darkness", info.darkness).put("run", run)
            var part = 0
            var begun = false
            val result = sendInParts(p, options, begun = { begun = true }) { part += it }
            // Stopped before its turn came, it was never started.
            Engine.call("print_end", JSONObject().put("run", run))
            printing = false
            // Cut short: only what went out is written down as printed.
            if (part > 0) markReached(p)
            val gone = "$part of ${labels * copies} labels were sent"
            // Data went out and then it failed: the printer may have printed more than is known.
            val unsure = result.isFailure && begun && !(part == 0 && result.exceptionOrNull()?.message?.startsWith("No printer answered") == true)
            val check = if (part > 0) "At least $gone. Check the printer before you print again." else "Check whether labels came out before you print again."
            if (opened == here) cutShort = when {
                unsure -> "The last print failed. $check"
                result.getOrNull() == false && part > 0 -> "Last print: $gone."
                else -> null
            }
            if (result.getOrNull() != true && part > 0) {
                if (!alignment) counted(part, copies).let { (n, times) -> record(info, p.name, n, p.link.name.lowercase(), times) }
            }
            result.onSuccess { complete ->
                if (!complete) {
                    say(if (part == 0) "Stopped. Nothing was sent" else "Stopped. $gone; those still print")
                    return@onSuccess
                }
                val what = when {
                    alignment -> "Alignment sheet"
                    pages.size == 1 && info.pages > 1 -> "Label ${pages[0] + 1}"
                    labels * copies > 1 -> "${labels * copies} labels"
                    else -> "Label"
                }
                lastPrinted = "$what sent to ${p.name}"
                say(lastPrinted!!)
                if (!alignment) record(info, p.name, labels, p.link.name.lowercase(), copies)
                // One by one: move to the next record after printing the current one.
                if (!alignment && single && advance && opened == here && page == pages[0] && page + 1 < info.pages) goTo(page + 1)
            }.onFailure { say((it.message ?: "Printing failed") + if (unsure) ". $check" else "", true) }
        }
    }
}
