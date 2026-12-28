package com.lumevo.labelstudio.ui

import android.content.SharedPreferences
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.core.Engine
import java.util.Currency
import java.util.Locale
import org.json.JSONObject

/**
 * Lengths as the person reads and types them. Labels always keep millimetres; inches are a
 * way of showing them (as `units.rs` does on the PC). "4 in" and "10 cm" work in either.
 */
object Units {
    private const val INCH = 25.4f
    private var prefs: SharedPreferences? = null
    var inches by mutableStateOf(false)
        private set

    val suffix get() = if (inches) "in" else "mm"

    /** The choice made here, else what the phone's region uses. */
    fun start(store: SharedPreferences) {
        prefs = store
        inches = if (store.contains("inches")) store.getBoolean("inches", false) else Locale.getDefault().country in setOf("US", "LR", "MM")
    }

    /** Ready-made labels and the print check speak of this country's prices and this unit. */
    suspend fun tellEngine() {
        Engine.call("region", JSONObject().put("country", Locale.getDefault().country).put("currency", currency()).put("inches", inches))
    }

    fun choose(on: Boolean) {
        inches = on
        prefs?.edit()?.putBoolean("inches", on)?.apply()
    }

    private fun short(v: Float, places: Int) = "%.${places}f".format(Locale.ROOT, v).trimEnd('0').trimEnd('.').ifEmpty { "0" }.let { if (it == "-0") "0" else it }

    /** The number alone, in the unit shown. */
    fun number(mm: Float) = if (inches) short(mm / INCH, 3) else if (mm % 1f == 0f) mm.toInt().toString() else short(mm, 2)

    fun length(mm: Float) = "${number(mm)} $suffix"

    /** "60 × 40 mm", "4 × 6 in". */
    fun size(w: Float, h: Float) = if (inches) "${short(w / INCH, 2)} × ${short(h / INCH, 2)} in" else "${num(w)} × ${num(h)} mm"

    /** What was typed, in millimetres. */
    fun parse(text: String): Float? {
        val t = text.trim().lowercase().replace(',', '.')
        val end = t.indexOfFirst { !(it.isDigit() || it in ".-+ ") }.let { if (it < 0) t.length else it }
        val value = t.substring(0, end).replace(" ", "").toFloatOrNull() ?: return null
        return when (t.substring(end).trim()) {
            "" -> if (inches) value * INCH else value
            "mm" -> value
            "cm" -> value * 10
            "in", "inch", "inches", "\"", "”", "″" -> value * INCH
            else -> null
        }
    }

    /** India's shops and rules are named first in India only. */
    val india get() = Locale.getDefault().country.let { it == "IN" || it.isEmpty() }

    /** This region's currency sign, for prices on ready-made labels. */
    fun currency(): String = runCatching { Currency.getInstance(Locale.getDefault()).getSymbol(Locale.getDefault()) }.getOrDefault("$")
}

/** Millimetres or inches, for every length in the app. */
@Composable
fun UnitChips() = Row {
    FilterChip(!Units.inches, { Units.choose(false) }, { Text("mm") })
    Spacer(Modifier.width(6.dp))
    FilterChip(Units.inches, { Units.choose(true) }, { Text("in") })
}
