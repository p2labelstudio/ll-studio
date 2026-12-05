package com.lumevo.labelstudio.ui

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.net.Uri
import androidx.core.content.FileProvider
import androidx.core.graphics.PathParser
import com.lumevo.labelstudio.R
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** Opens the system share sheet for a file the app made. */
fun shareFile(context: Context, file: File, mime: String) {
    val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
    val send = Intent(Intent.ACTION_SEND).setType(mime).putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    context.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

/** Opens the share sheet for several files of one type (pictures of many labels). */
fun shareFiles(context: Context, files: List<File>, mime: String) {
    val uris = ArrayList(files.map { FileProvider.getUriForFile(context, "${context.packageName}.files", it) })
    val send = Intent(Intent.ACTION_SEND_MULTIPLE).setType(mime).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    context.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

fun openLink(context: Context, url: String) {
    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
}

/** Icon for a catalogue category or tool, by its name in the shared icon set. */
fun iconOf(name: String): Int = when (name) {
    "star" -> R.drawable.ic_star
    "tag" -> R.drawable.ic_tag
    "truck" -> R.drawable.ic_truck
    "store" -> R.drawable.ic_store
    "utensils" -> R.drawable.ic_utensils
    "gem" -> R.drawable.ic_gem
    "shirt" -> R.drawable.ic_shirt
    "cable" -> R.drawable.ic_cable
    "box" -> R.drawable.ic_box
    "folder" -> R.drawable.ic_folder
    "shield" -> R.drawable.ic_shield
    "warehouse" -> R.drawable.ic_warehouse
    "zap" -> R.drawable.ic_zap
    "flask" -> R.drawable.ic_flask_conical
    "school" -> R.drawable.ic_school
    "circle" -> R.drawable.ic_circle
    else -> R.drawable.ic_tag
}

/** One drawing in the clipart library: SVG path data on a 24-unit square. */
class Clip(val id: String, val paths: List<String>)

class ClipGroup(val name: String, val items: List<Clip>)

private var clipart: List<ClipGroup>? = null

/** The clipart library shipped in the app's assets (built by mobile/tools/clipart.py). */
fun clipart(context: Context): List<ClipGroup> = clipart ?: run {
    val root = JSONObject(context.assets.open("clipart.json").bufferedReader().use { it.readText() })
    val groups = root.getJSONArray("groups")
    (0 until groups.length()).map { g ->
        val group = groups.getJSONObject(g)
        val items = group.getJSONArray("items")
        ClipGroup(group.getString("name"), (0 until items.length()).map { i ->
            val item = items.getJSONObject(i)
            val d: JSONArray = item.getJSONArray("d")
            Clip(item.getString("id"), (0 until d.length()).map { d.getString(it) })
        })
    }.also { clipart = it }
}

/** Draws a clipart drawing in black on a transparent square bitmap. */
fun Clip.bitmap(size: Int, color: Int = Color.BLACK): Bitmap {
    val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    val k = size / 24f
    canvas.scale(k, k)
    val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 2f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        this.color = color
    }
    val fill = Paint(stroke).apply { style = Paint.Style.FILL_AND_STROKE }
    for (d in paths) {
        val filled = d.startsWith("F")
        runCatching { PathParser.createPathFromPathData(if (filled) d.substring(1) else d) }.getOrNull()?.let { canvas.drawPath(it, if (filled) fill else stroke) }
    }
    return bitmap
}

/** Writes a bitmap as a PNG in the cache, on white so it prints as drawn. */
fun savePng(context: Context, bitmap: Bitmap, name: String, onWhite: Boolean = true): File {
    val out = if (onWhite) {
        Bitmap.createBitmap(bitmap.width, bitmap.height, Bitmap.Config.ARGB_8888).also {
            val c = Canvas(it)
            c.drawColor(Color.WHITE)
            c.drawBitmap(bitmap, 0f, 0f, null)
        }
    } else bitmap
    val dir = File(context.cacheDir, "drawings").apply { mkdirs() }
    val file = File(dir, "${name.replace(Regex("[^A-Za-z0-9_-]"), "_")}-${System.nanoTime()}.png")
    file.outputStream().use { out.compress(Bitmap.CompressFormat.PNG, 100, it) }
    return file
}
