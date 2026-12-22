package com.lumevo.labelstudio.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R
import com.lumevo.labelstudio.core.Engine
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

/** The kinds of shared item: filter name, name of one, icon. */
private val Kinds = listOf(
    Triple("template", "Labels" to "Label", R.drawable.ic_tag),
    Triple("printer", "Printers" to "Printer", R.drawable.ic_printer),
    Triple("device", "On devices" to "Printer on a device", R.drawable.ic_monitor),
    Triple("data", "Data files" to "Data file", R.drawable.ic_file_spreadsheet),
)

private fun strings(a: JSONArray?) = a?.let { (0 until it.length()).map { i -> it.optString(i) } }

/** Who may use an item: null is everyone, else these people besides the owner and admins. */
private fun accessOf(item: JSONObject): List<String>? = if (item.isNull("access")) null else strings(item.optJSONArray("access"))

private fun whoText(access: List<String>?) = when (access?.size) {
    null -> "Everyone"
    0 -> "Owner and admins"
    1 -> "1 chosen person"
    else -> "${access.size} chosen people"
}

/** Everything the team shares (owners and admins), or null with the problem said. */
private suspend fun AppState.sharedItems(): JSONObject? =
    Engine.cloud("call", JSONObject().put("kind", "query").put("path", "workspace:items").put("args", JSONObject()))
        .onFailure { e ->
            say(if (e.message?.contains("Could not find public function") == true) "This server needs an update to share items with a team." else e.message ?: "Could not load the shared items", true)
        }
        .getOrNull()?.let(::JSONObject)

private suspend fun AppState.changeShared(path: String, args: JSONObject): Boolean =
    Engine.cloud("call", JSONObject().put("kind", "mutation").put("path", path).put("args", args))
        .onFailure { say(it.message ?: "That did not work", true) }.isSuccess

/** Settings > Team > Shared items: who may use what, and what was deleted lately. */
@Composable
fun SharedScreen(s: AppState) {
    val scope = rememberCoroutineScope()
    var list by remember { mutableStateOf<JSONObject?>(null) }
    var loading by remember { mutableStateOf(true) }
    var query by remember { mutableStateOf("") }
    var kind by remember { mutableStateOf("") }
    var editing by remember { mutableStateOf<JSONObject?>(null) }
    suspend fun load() {
        loading = true
        s.sharedItems()?.let { list = it }
        loading = false
    }
    LaunchedEffect(Unit) { load() }
    fun shown(name: String) = list?.optJSONArray(name).objects().filter {
        (kind.isEmpty() || it.optString("kind") == kind) && it.optString("name").contains(query.trim(), ignoreCase = true)
    }
    val items = shown("items")
    val deleted = shown("deleted")
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar("Shared items", s::back) {
            if (loading) CircularProgressIndicator(Modifier.padding(end = 14.dp).size(20.dp), strokeWidth = 2.dp)
            else IconAction(R.drawable.ic_refresh, "Refresh") { scope.launch { load() } }
        }
        SearchBox(query, "Search names") { query = it }
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            CategoryChip(R.drawable.ic_layers, "All", kind.isEmpty()) { kind = "" }
            Kinds.forEach { (k, names, icon) -> CategoryChip(icon, names.first, kind == k) { kind = k } }
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(16.dp, 8.dp, 16.dp, 40.dp)) {
            item {
                Text("Everything here is shared with the whole team unless you restrict it. Owners and admins always have access.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(top = 6.dp, bottom = 8.dp))
            }
            if (items.isEmpty() && list != null) item {
                Text(if (query.isBlank()) "Nothing here yet. Labels kept in the cloud, saved printers and data files appear here." else "Nothing matches.", color = pal.muted, modifier = Modifier.padding(vertical = 16.dp))
            }
            items(items, key = { "${it.optString("kind")}/${it.optString("id")}" }) { item ->
                val access = accessOf(item)
                ItemRow(item, item.optString("by"), Modifier.clickable(onClickLabel = "Who can use this", role = Role.Button) { editing = item }) {
                    if (access != null) Ic(R.drawable.ic_lock, null, Modifier.size(14.dp), tint = pal.warning)
                    Spacer(Modifier.width(4.dp))
                    Text(whoText(access), color = if (access == null) pal.muted else pal.warning, style = MaterialTheme.typography.bodySmall)
                    Ic(R.drawable.ic_chevron_right, null, Modifier.size(16.dp), tint = pal.muted)
                }
            }
            if (deleted.isNotEmpty()) item { SectionTitle("Deleted in the last 30 days", Modifier.padding(top = 20.dp)) }
            items(deleted, key = { "deleted/${it.optString("kind")}/${it.optString("id")}" }) { item ->
                ItemRow(item, "deleted by ${item.optString("by")}") {
                    TextButton({
                        scope.launch {
                            if (s.changeShared("workspace:restore", JSONObject().put("kind", item.optString("kind")).put("id", item.optString("id")))) {
                                s.say("Restored ${item.optString("name")}")
                                s.sync(quiet = true)
                                load()
                            }
                        }
                    }) { Text("Restore") }
                }
            }
        }
    }
    editing?.let { item ->
        AccessSheet(s, item, list?.optJSONArray("people").objects()) { saved ->
            editing = null
            if (saved) scope.launch { load() }
        }
    }
}

@Composable
private fun ItemRow(item: JSONObject, detail: String, modifier: Modifier = Modifier, end: @Composable () -> Unit) {
    val kind = Kinds.firstOrNull { it.first == item.optString("kind") }
    Row(Modifier.fillMaxWidth().then(modifier).heightIn(min = 60.dp).padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Ic(kind?.third ?: R.drawable.ic_box, null, tint = pal.muted)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f).padding(end = 8.dp)) {
            Text(item.optString("name"), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text("${kind?.second?.second ?: "Item"} · $detail", color = pal.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        end()
    }
    HorizontalDivider(color = pal.border)
}

/** "Who can use this" for one label, from its menu (owners and admins). */
@Composable
fun LabelAccessSheet(s: AppState, id: String, onDone: () -> Unit) {
    var list by remember { mutableStateOf<JSONObject?>(null) }
    LaunchedEffect(id) {
        val all = s.sharedItems()
        if (all == null) return@LaunchedEffect onDone()
        if (all.optJSONArray("items").objects().none { it.optString("id") == id && it.optString("kind") == "template" }) {
            s.say("This label is still on its way to the team. Try again after the next sync.", true)
            return@LaunchedEffect onDone()
        }
        list = all
    }
    val all = list ?: return
    val item = all.optJSONArray("items").objects().first { it.optString("id") == id && it.optString("kind") == "template" }
    AccessSheet(s, item, all.optJSONArray("people").objects()) { onDone() }
}

private enum class Who { Everyone, Admins, Chosen }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AccessSheet(s: AppState, item: JSONObject, people: List<JSONObject>, onDone: (saved: Boolean) -> Unit) {
    val scope = rememberCoroutineScope()
    val now = accessOf(item)
    var who by remember { mutableStateOf(if (now == null) Who.Everyone else if (now.isEmpty()) Who.Admins else Who.Chosen) }
    var chosen by remember { mutableStateOf(now.orEmpty().toSet()) }
    var saving by remember { mutableStateOf(false) }
    val others = people.filter { !it.optBoolean("always") }
    ModalBottomSheet({ onDone(false) }, containerColor = pal.panel) {
        Column(Modifier.navigationBarsPadding().padding(horizontal = 16.dp).padding(bottom = 16.dp)) {
            Text("Who can use this", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            Text(item.optString("name"), color = pal.muted, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(bottom = 8.dp))
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                @Composable
                fun option(value: Who, text: String, enabled: Boolean = true) = Row(
                    Modifier.fillMaxWidth().selectable(who == value, enabled = enabled, role = Role.RadioButton) { who = value }.heightIn(min = 48.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RadioButton(who == value, null, enabled = enabled)
                    Spacer(Modifier.width(12.dp))
                    Text(text, color = if (enabled) pal.text else pal.muted)
                }
                option(Who.Everyone, "Everyone in the team")
                option(Who.Admins, "Only the owner and admins")
                option(Who.Chosen, "Chosen people, the owner and admins", enabled = others.isNotEmpty())
                if (others.isEmpty()) Text("Everyone in this team is an owner or admin, and they always have access.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                if (who == Who.Chosen && chosen.isEmpty()) Text("Choose at least one person, or pick “Only the owner and admins”.", color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(start = 32.dp))
                if (who == Who.Chosen) others.forEach { p ->
                    val id = p.optString("id")
                    Row(
                        Modifier.fillMaxWidth().toggleable(id in chosen, role = Role.Checkbox) { on -> chosen = if (on) chosen + id else chosen - id }.heightIn(min = 48.dp).padding(start = 32.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(id in chosen, null)
                        Spacer(Modifier.width(12.dp))
                        Text(p.optString("email"), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton({ onDone(false) }) { Text(T("Cancel")) }
                Button(
                    {
                        saving = true
                        scope.launch {
                            val access: Any = when (who) {
                                Who.Everyone -> JSONObject.NULL
                                Who.Admins -> JSONArray()
                                Who.Chosen -> JSONArray(chosen.toList())
                            }
                            val ok = s.changeShared("workspace:setAccess", JSONObject().put("kind", item.optString("kind")).put("id", item.optString("id")).put("access", access))
                            saving = false
                            if (ok) {
                                s.say("Saved. Other devices follow at their next sync.")
                                onDone(true)
                            }
                        }
                    },
                    enabled = !saving && (who != Who.Chosen || chosen.isNotEmpty()),
                    colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill),
                ) { Text("Save") }
            }
        }
    }
}
