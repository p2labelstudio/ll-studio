package com.lumevo.labelstudio.core

import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.provider.OpenableColumns
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.nio.ByteBuffer

data class Template(
    val id: String,
    val name: String,
    val tag: String,
    val width: Float,
    val height: Float,
    val format: String,
    val records: Int,
    val objects: Int,
    val revision: Long,
    val thumb: String,
    val favourite: Boolean = false,
    /** Kept in the cloud, and whether the cloud has the current version. */
    val cloud: Boolean = false,
    val synced: Boolean = false,
    val modified: Long = 0,
) {
    val source: String
        get() = when (format) {
            "btw" -> "BarTender"
            "wdfx" -> "Weida"
            else -> "LL Studio"
        }
}

/** One object on the label, as the engine describes it. */
data class Obj(val json: JSONObject) {
    val index get() = json.getInt("index")
    val kind: String get() = json.getString("kind")
    val kindLabel: String get() = json.optString("kind_label", kind)
    val display: String get() = json.optString("display", kindLabel)
    val content: String get() = json.optString("content")
    val x get() = json.getDouble("x").toFloat()
    val y get() = json.getDouble("y").toFloat()
    val width get() = json.getDouble("width").toFloat()
    val height get() = json.getDouble("height").toFloat()
    val fontMm get() = json.optDouble("font_mm", 3.0).toFloat()
    val rotation get() = json.optInt("rotation")
    val locked get() = json.optBoolean("locked")
    val visible get() = json.optBoolean("visible", true)
    val printable get() = json.optBoolean("printable", true)
    val barcodeFormat: String get() = json.optString("barcode_format", "Code128")
    val humanReadable get() = json.optBoolean("human_readable")
    val qrEcc: String get() = json.optString("qr_ecc", "M")
    val shape: String get() = json.optString("shape", "Rectangle")
    /** The style id of a border object, else empty. */
    val border: String get() = json.optString("border")
    val fill get() = json.optBoolean("fill")
    val strokeMm get() = json.optDouble("stroke_mm", 0.2).toFloat()
    /** Only its line shows (a border, an empty frame): what lies inside is seen through it. */
    val outline get() = kind == "Rectangle" && (!fill || border.isNotEmpty())
    private val style get() = json.optJSONObject("style") ?: JSONObject()
    val bold get() = style.optBoolean("bold")
    val italic get() = style.optBoolean("italic")
    val align: String get() = style.optString("align", "Left")
    val wrap get() = style.optBoolean("wrap")
    val family: String get() = style.optString("family")

    private val look get() = json.optJSONObject("image_look") ?: JSONObject()
    val imageMode: String get() = look.optString("mode", "Original")
    val imageLevel get() = look.optInt("level", 128)
    val imageBrightness get() = look.optInt("brightness")
    val imageContrast get() = look.optInt("contrast")
    val imageInvert get() = look.optBoolean("invert")
    val isImage get() = kind == "Image" || kind == "Logo"

    val valign: String get() = style.optString("valign", "Top")
    val inverse get() = style.optBoolean("inverse")
    val arcDegrees get() = json.optDouble("arc_degrees", 120.0).toFloat()
    val qrMargin get() = json.optInt("qr_margin", 4)
    val name: String get() = json.optString("name")
    /** What is wrong with its letters (the font lacks some), in words to show. */
    val letters: String? get() = json.optString("letters").takeIf { it.isNotEmpty() }

    val isText get() = kind == "Text" || kind == "Time" || kind == "ArcText"
    val isCode get() = kind == "Barcode" || kind == "Qr"
}

data class LabelInfo(
    val id: String?,
    val name: String,
    val tag: String,
    val width: Float,
    val height: Float,
    val columns: Int,
    val rows: Int,
    val darkness: Int,
    val speed: Int,
    val gap: Float,
    val pages: Int,
    /** Gap between labels across the roll (mm). */
    val gapX: Float = 0f,
    /** Where this label sits on its stock, upside down, and its turn (-1 automatic): the label's own. */
    val offsetX: Float = 0f,
    val offsetY: Float = 0f,
    val flip: Boolean = false,
    val rotate: Int = -1,
    val round: Boolean = false,
    /** Labels in a numbered series (0 or 1: a single label). */
    val series: Int = 0,
    val copiesColumn: String? = null,
    /** Labels across are edited one at a time. */
    val editEach: Boolean = false,
    val dataName: String?,
    val dataHeaders: List<String>,
    val records: Int,
    val objects: List<Obj>,
    val dirty: Boolean,
    val canUndo: Boolean,
    val canRedo: Boolean,
    /** A name to offer: the label was never saved and still has the one every new label gets. */
    val nameIdea: String? = null,
)

class Rendered(val bitmap: Bitmap, val dpi: Float)

/**
 * Runs engine calls on one background thread (the engine holds one open label) and
 * parses the results.
 */
@OptIn(ExperimentalCoroutinesApi::class)
object Engine {
    private val thread = Dispatchers.Default.limitedParallelism(1)
    @Volatile var startError: String? = null
        private set
    @Volatile var started = false
        private set

    internal suspend fun <T> run(block: () -> T): Result<T> = withContext(thread) { runCatching(block) }

    /** A newer engine feature by name (mobile/core/src/api.rs); the JSON result as text. */
    suspend fun call(method: String, args: JSONObject = JSONObject()): Result<String> = run { Core.call(method, args.toString()) }

    /** Account and sync calls; these run beside engine calls, not in their queue. */
    suspend fun cloud(method: String, args: JSONObject = JSONObject()): Result<String> =
        withContext(Dispatchers.IO) { runCatching { Core.cloud(method, args.toString()) } }

    /** Copies a picked document into the cache under its own name; the caller deletes it. */
    suspend fun stageUri(context: Context, uri: Uri, folder: String): Result<File> = withContext(Dispatchers.IO) { runCatching { stage(context, uri, folder) } }

    suspend fun start(context: Context): Result<Unit> = run {
        if (started) return@run
        val error = Core.start(context.filesDir.path, context.cacheDir.path, "")
        startError = error
        if (error != null) error(error)
        started = true
    }

    fun parseTemplates(json: String): List<Template> {
        val a = JSONArray(json)
        return (0 until a.length()).map { i ->
            val o = a.getJSONObject(i)
            Template(
                id = o.getString("id"),
                name = o.getString("name"),
                tag = o.optString("tag"),
                width = o.getDouble("width").toFloat(),
                height = o.getDouble("height").toFloat(),
                format = o.optString("format"),
                records = o.optInt("records"),
                objects = o.optInt("objects"),
                revision = o.optLong("revision"),
                thumb = o.optString("thumb"),
                favourite = o.optBoolean("favourite"),
                cloud = o.optBoolean("cloud"),
                synced = o.optBoolean("synced"),
                modified = o.optLong("modified"),
            )
        }
    }

    fun parseInfo(json: String): LabelInfo {
        val o = JSONObject(json)
        val data = o.optJSONObject("data")
        val headers = data?.optJSONArray("headers")
        val elements = o.getJSONArray("elements")
        return LabelInfo(
            id = o.optString("id").takeIf { !o.isNull("id") && it.isNotEmpty() },
            name = o.optString("name"),
            tag = o.optString("tag"),
            width = o.getDouble("width").toFloat(),
            height = o.getDouble("height").toFloat(),
            columns = o.optInt("columns", 1),
            rows = o.optInt("rows", 1),
            darkness = o.optInt("darkness", 8),
            speed = o.optInt("speed"),
            gap = o.optDouble("gap", 3.0).toFloat(),
            pages = o.optInt("pages", 1),
            gapX = o.optDouble("gap_x", 0.0).toFloat(),
            offsetX = o.optDouble("offset_x", 0.0).toFloat(),
            offsetY = o.optDouble("offset_y", 0.0).toFloat(),
            flip = o.optBoolean("flip"),
            rotate = o.optInt("rotate", -1),
            round = o.optBoolean("round"),
            series = o.optInt("series"),
            copiesColumn = o.optString("copies_column").takeIf { !o.isNull("copies_column") && it.isNotEmpty() },
            editEach = o.optBoolean("edit_each"),
            dataName = data?.optString("name"),
            dataHeaders = headers?.let { h -> (0 until h.length()).map { h.getString(it) } } ?: emptyList(),
            records = data?.optInt("records") ?: 0,
            objects = (0 until elements.length()).map { Obj(elements.getJSONObject(it)) },
            dirty = o.optBoolean("dirty"),
            canUndo = o.optBoolean("can_undo"),
            canRedo = o.optBoolean("can_redo"),
            nameIdea = o.optString("name_idea").takeIf { !o.isNull("name_idea") && it.isNotEmpty() },
        )
    }

    suspend fun templates(query: String) = run { parseTemplates(Core.list(query)) }
    suspend fun open(id: String) = run { parseInfo(Core.open(id)) }
    suspend fun create(w: Float, h: Float, name: String) = run { parseInfo(Core.create(w, h, name)) }
    suspend fun info() = run { parseInfo(Core.info()) }
    suspend fun rename(id: String, name: String, tag: String) = run { Core.rename(id, name, tag) }
    suspend fun duplicateTemplate(id: String) = run { Core.duplicateTemplate(id) }
    suspend fun deleteTemplate(id: String) = run { Core.deleteTemplate(id) }
    suspend fun update(index: Int, patch: JSONObject) = run { Core.update(index, patch.toString()) }
    suspend fun updateLabel(patch: JSONObject) = run { Core.updateLabel(patch.toString()) }
    suspend fun add(kind: String) = run { Core.add(kind) }
    suspend fun remove(index: Int) = run { Core.remove(index) }
    suspend fun duplicate(index: Int) = run { Core.duplicate(index) }
    suspend fun arrange(index: Int, front: Boolean) = run { Core.arrange(index, front) }
    suspend fun undo() = run { Core.undo() }
    suspend fun redo() = run { Core.redo() }
    suspend fun save() = run { Core.save() }
    suspend fun clearData() = run { Core.clearData() }
    suspend fun encode(options: JSONObject) = run { Core.encode(options.toString()) }

    val barcodeFormats: List<Pair<String, String>> by lazy {
        runCatching {
            val a = JSONArray(Core.barcodeFormats())
            (0 until a.length()).map { a.getJSONObject(it).let { o -> o.getString("value") to o.getString("label") } }
        }.getOrDefault(emptyList())
    }

    /** Renders a page as a bitmap (opaque, white stock). */
    suspend fun render(page: Int, dpi: Float): Result<Rendered> = run {
        val bytes = Core.render(page, dpi)
        val buf = ByteBuffer.wrap(bytes)
        val w = buf.int
        val h = buf.int
        val bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        // Android's ARGB_8888 memory layout is R, G, B, A bytes, as the engine sends.
        bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(bytes, 8, bytes.size - 8))
        Rendered(bitmap, dpi)
    }

    /** Copies a picked document into app storage under its own name, then imports it. */
    suspend fun importUri(context: Context, uri: Uri): Result<String> = run {
        val file = stage(context, uri, "import")
        try {
            Core.importFile(file.path)
        } finally {
            file.delete()
        }
    }

    /** Adds a picture from the gallery or files to the open label; returns its index. */
    suspend fun addImage(context: Context, uri: Uri, section: Int = 0): Result<Int> = run {
        val file = stage(context, uri, "images")
        try {
            Core.call("add_image", JSONObject().put("path", file.path).put("name", file.name).put("section", section).toString()).trim().toInt()
        } finally {
            file.delete()
        }
    }

    suspend fun importData(context: Context, uri: Uri): Result<Int> = run {
        val file = stage(context, uri, "data")
        try {
            Core.importData(file.path)
        } finally {
            file.delete()
        }
    }

    private fun stage(context: Context, uri: Uri, folder: String): File {
        val name = displayName(context, uri) ?: "file"
        val dir = File(context.cacheDir, folder).apply { mkdirs() }
        val safe = name.replace(Regex("[\\\\/:*?\"<>|]"), "_")
        val file = File(dir, safe)
        context.contentResolver.openInputStream(uri).use { input ->
            requireNotNull(input) { "Cannot read $name" }
            file.outputStream().use { input.copyTo(it) }
        }
        return file
    }

    suspend fun importKind(context: Context, uri: Uri): String = withContext(Dispatchers.IO) {
        when (runCatching { displayName(context, uri) }.getOrNull()?.substringAfterLast('.')?.lowercase()) {
            "btw" -> "bartender"
            "wdfx" -> "weprint"
            "csv" -> "csv"
            "xls", "xlsx" -> "excel"
            else -> "other"
        }
    }

    private fun displayName(context: Context, uri: Uri): String? {
        if (uri.scheme == "file") return uri.lastPathSegment
        return context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
    }
}
