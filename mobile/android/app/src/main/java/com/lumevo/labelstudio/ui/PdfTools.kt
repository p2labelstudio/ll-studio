package com.lumevo.labelstudio.ui

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect as ARect
import android.graphics.RectF
import android.graphics.Typeface
import kotlin.math.roundToInt

/** A mark printed over a PDF page: text or a picture, once or repeated. */
data class Watermark(
    val text: String = "",
    val picture: Bitmap? = null,
    /** Repeated over the whole page rather than one stamp. */
    val tiled: Boolean = false,
    /** Tiled rows offset by half a step, like bricks. */
    val brick: Boolean = true,
    /** Stamp position in a 3 × 3 grid, 0 = top left, 4 = centre. */
    val position: Int = 4,
    /** Width of one mark as a share of the page width. */
    val size: Float = 0.5f,
    val opacity: Float = 0.35f,
    /** White marks show on dark areas. */
    val white: Boolean = false,
    /** Turned like a stamp, in degrees. */
    val angle: Float = -30f,
) {
    val active get() = text.isNotBlank() || picture != null
}

/**
 * Makes thin text and lines darker and crisper: an unsharp mask with a little extra
 * contrast. `amount` is 0 (off) to 100.
 */
fun sharpen(source: Bitmap, amount: Int): Bitmap {
    if (amount <= 0) return source
    val w = source.width
    val h = source.height
    val px = IntArray(w * h)
    source.getPixels(px, 0, w, 0, 0, w, h)
    val k = amount / 100f * 1.6f
    val contrast = 1f + amount / 100f * 0.35f
    val out = IntArray(w * h)
    for (y in 0 until h) {
        val y0 = (y - 1).coerceAtLeast(0) * w
        val y1 = y * w
        val y2 = (y + 1).coerceAtMost(h - 1) * w
        for (x in 0 until w) {
            val x0 = (x - 1).coerceAtLeast(0)
            val x2 = (x + 1).coerceAtMost(w - 1)
            val c = px[y1 + x]
            var r = 0; var g = 0; var b = 0
            for (n in intArrayOf(px[y0 + x0], px[y0 + x], px[y0 + x2], px[y1 + x0], c, px[y1 + x2], px[y2 + x0], px[y2 + x], px[y2 + x2])) {
                r += (n shr 16) and 255; g += (n shr 8) and 255; b += n and 255
            }
            fun ch(v: Int, blur: Int): Int {
                val sharp = v + k * (v - blur / 9f)
                return ((sharp - 128f) * contrast + 128f).roundToInt().coerceIn(0, 255)
            }
            out[y1 + x] = (0xFF shl 24) or (ch((c shr 16) and 255, r) shl 16) or (ch((c shr 8) and 255, g) shl 8) or ch(c and 255, b)
        }
    }
    return Bitmap.createBitmap(out, w, h, Bitmap.Config.ARGB_8888)
}

/** Draws the watermark over a copy of the page. */
fun applyWatermark(source: Bitmap, mark: Watermark): Bitmap {
    if (!mark.active) return source
    val page = source.copy(Bitmap.Config.ARGB_8888, true)
    val canvas = Canvas(page)
    val alpha = (mark.opacity.coerceIn(0.05f, 1f) * 255).roundToInt()
    val markWidth = page.width * mark.size.coerceIn(0.05f, 1f)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply {
        color = if (mark.white) android.graphics.Color.WHITE else android.graphics.Color.BLACK
        this.alpha = alpha
        typeface = Typeface.DEFAULT_BOLD
        textAlign = Paint.Align.CENTER
    }
    // One mark centred on (0, 0): its height, and how to draw it.
    val picture = mark.picture
    val markHeight: Float
    val draw: (Canvas) -> Unit
    if (picture != null) {
        markHeight = markWidth * picture.height / picture.width.coerceAtLeast(1)
        val dst = RectF(-markWidth / 2, -markHeight / 2, markWidth / 2, markHeight / 2)
        val ink = if (mark.white) inverted(picture) else picture
        draw = { c -> c.drawBitmap(ink, ARect(0, 0, ink.width, ink.height), dst, paint) }
    } else {
        paint.textSize = 100f
        val measured = paint.measureText(mark.text.trim()).coerceAtLeast(1f)
        paint.textSize = 100f * markWidth / measured
        markHeight = paint.textSize
        val base = -(paint.ascent() + paint.descent()) / 2
        draw = { c -> c.drawText(mark.text.trim(), 0f, base, paint) }
    }
    fun at(x: Float, y: Float) {
        canvas.save()
        canvas.translate(x, y)
        canvas.rotate(mark.angle)
        draw(canvas)
        canvas.restore()
    }
    if (mark.tiled) {
        val stepX = markWidth * 1.35f
        val stepY = markHeight * 2.6f + markWidth * 0.15f
        var row = 0
        var y = -stepY / 2
        while (y < page.height + stepY) {
            var x = if (mark.brick && row % 2 == 1) stepX / 2 else 0f
            while (x < page.width + stepX) { at(x, y); x += stepX }
            y += stepY
            row++
        }
    } else {
        val col = mark.position % 3
        val row = mark.position / 3
        val margin = 0.06f
        val fx = listOf(margin + mark.size / 2, 0.5f, 1f - margin - mark.size / 2)[col].coerceIn(0f, 1f)
        val fy = listOf(0.12f, 0.5f, 0.88f)[row]
        at(page.width * fx, page.height * fy)
    }
    return page
}

private fun inverted(b: Bitmap): Bitmap {
    val px = IntArray(b.width * b.height)
    b.getPixels(px, 0, b.width, 0, 0, b.width, b.height)
    for (i in px.indices) {
        val a = (px[i] ushr 24) and 255
        val l = ((px[i] shr 16 and 255) * 3 + (px[i] shr 8 and 255) * 6 + (px[i] and 255)) / 10
        // Dark parts of the picture become white ink; light parts become clear.
        px[i] = ((a * (255 - l) / 255) shl 24) or 0xFFFFFF
    }
    return Bitmap.createBitmap(px, b.width, b.height, Bitmap.Config.ARGB_8888)
}

/** Page numbers from text such as "1-3, 5" (1-based in, 0-based out), within `count`. */
fun parsePages(text: String, count: Int): List<Int> {
    val out = sortedSetOf<Int>()
    for (part in text.split(',', ';', ' ').map { it.trim() }.filter { it.isNotEmpty() }) {
        val bounds = part.split('-').map { it.trim().toIntOrNull() }
        when {
            bounds.size == 1 && bounds[0] != null -> out.add(bounds[0]!!)
            bounds.size == 2 && bounds[0] != null && bounds[1] != null -> (minOf(bounds[0]!!, bounds[1]!!)..maxOf(bounds[0]!!, bounds[1]!!)).forEach { out.add(it) }
        }
    }
    return out.filter { it in 1..count }.map { it - 1 }
}
