package com.lumevo.labelstudio.print

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

enum class Link(val label: String) {
    Ble("Bluetooth LE"),
    Classic("Bluetooth"),
    Tcp("Wi-Fi / network"),
    Usb("USB (OTG)"),
    Ipp("AirPrint / IPP"),
    /** A printer of another device on the account; that device prints. */
    Remote("Through another device"),
}

enum class Language(val code: String, val label: String) {
    Tspl("tspl", "TSPL (TSC, Xprinter, 4BARCODE, Munbyn…)"),
    Zpl("zpl", "ZPL (Zebra)"),
    EscPos("escpos", "ESC/POS (receipt / mini printers)"),
    Dothan("dothan", "Dothantech (WePrint / Weida, Detonger: DP, LD series)"),
    Niimbot("niimbot", "Niimbot (D11, B21, B1…) – experimental"),
    PhomemoMini("phomemo_mini", "Phomemo mini (M02, T02…) – experimental"),
    PhomemoLabel("phomemo_label", "Phomemo labels (M110, M220…) – experimental"),
    Cat("cat", "Cat printer (GB01, MX05…) – experimental"),
    ;

    /** Small-buffer Bluetooth printers that need paced writes. */
    val paced get() = this == Dothan || this == Niimbot || this == PhomemoMini || this == PhomemoLabel || this == Cat

    companion object {
        fun of(code: String) = entries.firstOrNull { it.code == code } ?: Tspl

        /** Best guess from the printer's advertised name, as the desktop does for drivers. */
        fun guess(name: String): Language {
            val n = name.lowercase().trim()
            // A model prefix followed by a digit, separator or the end ("M110", "D11_H-…").
            fun model(vararg p: String) = p.any { n.startsWith(it) && n.removePrefix(it).let { r -> r.isEmpty() || !r[0].isLetter() } }
            return when {
                listOf("niimbot").any { it in n } || model("d11", "d110", "d101", "b21", "b1", "b18", "b203", "b3s") -> Niimbot
                model("m110", "m120", "m200", "m220", "m221", "q30") -> PhomemoLabel
                "phomemo" in n || model("m02", "m03", "m04", "t02") -> PhomemoMini
                model("gb0", "mx0", "mx1", "gt0", "yt0") || "cat printer" in n -> Cat
                // Dothantech printers advertise as LD…, DP…, WP… (WePrint / Weida app).
                Regex("^(ld|dp|wp|dt|lp)\\d").containsMatchIn(n) || listOf("dothan", "detonger", "weida", "weprint").any { it in n } -> Dothan
                listOf("zebra", "zd4", "zd6", "zq", "zt2", "zt4", "gk420", "gx420").any { it in n } -> Zpl
                listOf("pos", "mtp", "pt-210", "pt210", "receipt", "58mm", "80mm", "rpp", "goojprt", "peripage")
                    .any { it in n } -> EscPos
                else -> Tspl
            }
        }
    }
}

/** A printer the user has added, with its settings. */
data class Printer(
    val id: String = UUID.randomUUID().toString(),
    val name: String,
    val link: Link,
    /** MAC address, or host[:port] for network printers. */
    val address: String,
    val language: Language,
    val dpi: Int = 203,
    /** Print-head width in mm (0 = no limit); wider labels are cropped around the centre. */
    val headWidthMm: Float = 0f,
    val offsetX: Float = 0f,
    val offsetY: Float = 0f,
    val flip: Boolean = false,
    /** Send in small acknowledged packets, for printers that drop data. */
    val safeMode: Boolean = false,
    /** Darkness levels the printer reports (Dothantech); 0 = not asked yet. */
    val darknessLevels: Int = 0,
    /** After printing: Tear, Peel, Cut, CutAtEnd or Rewind (names as in the shared core). */
    val finish: String = "Tear",
    /** With a cutter: labels between cuts. */
    val cutEvery: Int = 1,
    /** How the printer finds a label's end: Gap, Mark (black mark) or Continuous. */
    val sensing: String = "Gap",
    val markMm: Float = 3f,
    /** Zebra media: Printer (its own setting), Direct or Transfer. */
    val mediaType: String = "Printer",
    /** For a printer of another device: that device's session, and its name. */
    val host: String? = null,
    val via: String? = null,
) {
    val remote get() = host != null

    /** How this phone offers it to the account's other devices. */
    val kind get() = when (link) {
        Link.Ble, Link.Classic -> "bluetooth"
        Link.Tcp, Link.Ipp -> "network"
        Link.Usb -> "usb"
        Link.Remote -> "remote"
    }

    /** The shared core's `print::Output`: cutter, peeler, sensing, media type. */
    fun outputJson(): JSONObject = JSONObject().put("finish", finish).put("cut_every", cutEvery.coerceAtLeast(1))
        .put("sensing", sensing).put("mark_mm", markMm.toDouble()).put("media_type", mediaType)
        // Reliable sending also keeps Zebra pictures in the long form every copy of ZPL reads.
        .put("plain", safeMode)

    fun toJson(): JSONObject = JSONObject()
        .put("id", id).put("name", name).put("link", link.name).put("address", address)
        .put("language", language.code).put("dpi", dpi).put("head", headWidthMm.toDouble())
        .put("ox", offsetX.toDouble()).put("oy", offsetY.toDouble()).put("flip", flip).put("safe", safeMode).put("v2", true).put("levels", darknessLevels)
        .put("finish", finish).put("cut", cutEvery).put("sensing", sensing).put("mark", markMm.toDouble()).put("media", mediaType)

    companion object {
        fun fromJson(o: JSONObject) = Printer(
            id = o.getString("id"),
            name = o.getString("name"),
            link = runCatching { Link.valueOf(o.getString("link")) }.getOrDefault(Link.Ble),
            address = o.getString("address"),
            // Printers added before Dothantech support were guessed as TSPL.
            // A printer saved without a language (the desktop app's copy) is guessed from its name.
            language = if (o.optString("language").isEmpty()) Language.guess(o.getString("name")) else Language.of(o.optString("language")).let {
                if (!o.has("v2") && it == Language.Tspl && Language.guess(o.getString("name")) == Language.Dothan) Language.Dothan else it
            },
            dpi = o.optInt("dpi", 203),
            headWidthMm = o.optDouble("head", 0.0).toFloat(),
            offsetX = o.optDouble("ox", 0.0).toFloat(),
            offsetY = o.optDouble("oy", 0.0).toFloat(),
            flip = o.optBoolean("flip"),
            safeMode = o.optBoolean("safe"),
            darknessLevels = o.optInt("levels"),
            finish = o.optString("finish", "Tear"),
            cutEvery = o.optInt("cut", 1),
            sensing = o.optString("sensing", "Gap"),
            markMm = o.optDouble("mark", 3.0).toFloat(),
            mediaType = o.optString("media", "Printer"),
        )
    }
}

/** Saved printers and the one in use, kept in app preferences. */
class PrinterStore(context: Context) {
    private val prefs = context.getSharedPreferences("printers", Context.MODE_PRIVATE)

    fun all(): List<Printer> = runCatching {
        val a = JSONArray(prefs.getString("list", "[]"))
        (0 until a.length()).map { Printer.fromJson(a.getJSONObject(it)) }
    }.getOrDefault(emptyList())

    fun save(list: List<Printer>) {
        prefs.edit().putString("list", JSONArray(list.map { it.toJson() }).toString()).apply()
    }

    fun upsert(p: Printer) {
        val list = all().toMutableList()
        val i = list.indexOfFirst { it.id == p.id || (it.address == p.address && it.link == p.link) }
        if (i >= 0) list[i] = p.copy(id = list[i].id) else list += p
        save(list)
        if (current() == null) select(list.first { it.address == p.address }.id)
    }

    fun remove(id: String) {
        save(all().filter { it.id != id })
        if (prefs.getString("current", null) == id) prefs.edit().remove("current").apply()
    }

    fun current(): Printer? {
        val id = prefs.getString("current", null)
        return all().firstOrNull { it.id == id } ?: all().firstOrNull()
    }

    fun select(id: String) = prefs.edit().putString("current", id).apply()
}
