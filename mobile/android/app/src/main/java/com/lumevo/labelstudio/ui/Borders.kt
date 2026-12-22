package com.lumevo.labelstudio.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.core.Engine
import com.lumevo.labelstudio.core.LabelInfo
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

data class BorderStyle(val id: String, val name: String, val category: String)

private val borderThumbs = LruCache<String, Bitmap>(64)

/**
 * The border gallery. Adds the chosen border, or with [replace] changes the style of
 * that border object.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BorderSheet(s: AppState, info: LabelInfo, replace: Int? = null, onDismiss: () -> Unit) {
    val list by produceState<Pair<List<String>, List<BorderStyle>>?>(null) {
        value = Engine.call("borders").getOrNull()?.let { text ->
            val o = JSONObject(text)
            val cats = o.getJSONArray("categories").let { a -> List(a.length()) { a.getString(it) } }
            val styles = o.getJSONArray("styles").let { a ->
                List(a.length()) { i -> a.getJSONObject(i).let { BorderStyle(it.getString("id"), it.getString("name"), it.getString("category")) } }
            }
            cats to styles
        }
    }
    var category by remember { mutableStateOf("All") }
    var asking by remember { mutableStateOf<BorderStyle?>(null) }
    val multi = info.columns * info.rows > 1
    fun pick(style: BorderStyle) {
        when {
            replace != null -> { onDismiss(); s.update(replace, JSONObject().put("border", style.id)) }
            multi -> asking = style
            else -> { onDismiss(); s.add("border", JSONObject().put("style", style.id)) }
        }
    }
    ModalBottomSheet(onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = pal.panel) {
        Column(Modifier.navigationBarsPadding().fillMaxWidth().height(560.dp)) {
            Text(if (replace != null) "Change border" else T("Border"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(horizontal = 16.dp))
            val (cats, styles) = list ?: (emptyList<String>() to emptyList())
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                (listOf("All") + cats).forEach { c ->
                    Text(
                        c,
                        color = if (c == category) Color.White else pal.text,
                        style = MaterialTheme.typography.labelLarge,
                        modifier = Modifier.clip(RoundedCornerShape(50)).background(if (c == category) pal.accent else pal.raised).clickable { category = c }.padding(horizontal = 12.dp, vertical = 7.dp),
                    )
                }
            }
            val shown = if (category == "All") styles else styles.filter { it.category == category }
            LazyVerticalGrid(GridCells.Adaptive(150.dp), contentPadding = PaddingValues(12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(shown, key = { it.id }) { style ->
                    Column(
                        Modifier.clip(RoundedCornerShape(12.dp)).background(pal.raised).border(1.dp, pal.border, RoundedCornerShape(12.dp)).clickable { pick(style) }.padding(10.dp),
                    ) {
                        val bitmap by produceState(borderThumbs.get(style.id), style.id) {
                            if (value == null) {
                                value = Engine.call("border_thumb", JSONObject().put("id", style.id)).getOrNull()
                                    ?.let { JSONObject(it).optString("path") }
                                    ?.let { path -> withContext(Dispatchers.IO) { BitmapFactory.decodeFile(path) } }
                                    ?.also { borderThumbs.put(style.id, it) }
                            }
                        }
                        Box(Modifier.fillMaxWidth().aspectRatio(5f / 3f).clip(RoundedCornerShape(8.dp)).background(Color.White), contentAlignment = Alignment.Center) {
                            bitmap?.let { Image(it.asImageBitmap(), style.name, Modifier.fillMaxWidth()) }
                        }
                        Text(style.name, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 6.dp))
                        Text(style.category, color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
        }
    }
    asking?.let { style ->
        AlertDialog(
            onDismissRequest = { asking = null },
            title = { Text(T("Border")) },
            text = { Text("One border on each label, or one around all of them?") },
            confirmButton = {
                TextButton({ asking = null; onDismiss(); s.add("border", JSONObject().put("style", style.id).put("scope", "each")) }) { Text("Each label") }
            },
            dismissButton = {
                TextButton({ asking = null; onDismiss(); s.add("border", JSONObject().put("style", style.id).put("scope", "all")) }) { Text("Around all") }
            },
        )
    }
}
