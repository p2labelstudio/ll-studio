package com.lumevo.labelstudio.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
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
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.lumevo.labelstudio.R
import org.json.JSONObject
import java.io.File

/** A font in the online library. */
data class LibFont(val family: String, val group: String, val sizeKb: Int, val installed: Boolean)

/** A font on this phone that the user added; `files` are in the app's Fonts folder. */
data class MyFont(val family: String, val files: List<String>)

const val EmojiFont = "Noto Emoji"
private val FontFileTypes = arrayOf("font/ttf", "font/otf", "application/x-font-ttf", "application/x-font-otf", "application/octet-stream")

/** A Compose font family from font files the app has downloaded, for previews. */
fun previewFamily(dir: File, files: List<String>): FontFamily? =
    runCatching { FontFamily(files.map { Font(File(dir, it)) }) }.getOrNull()

@Composable
fun FontsScreen(s: AppState) {
    val context = LocalContext.current
    val dir = remember { File(context.filesDir, "Fonts") }
    var group by remember { mutableStateOf("All") }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let(s::importFont) }
    LaunchedEffect(Unit) { s.loadFonts() }
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar("Fonts", s::back)
        LazyColumn(Modifier.navigationBarsPadding(), contentPadding = PaddingValues(bottom = 24.dp)) {
            item {
                Text(
                    "Add a font here and it can be chosen for any text on your labels. Fonts you add stay on this phone.",
                    color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(16.dp),
                )
                OutlinedButton({ pick.launch(FontFileTypes) }, Modifier.padding(horizontal = 16.dp)) {
                    Ic(R.drawable.ic_file_up, null)
                    Spacer(Modifier.width(8.dp))
                    Text("Add a font file (.ttf, .otf)")
                }
            }
            val mine = s.myFonts
            if (mine.isNotEmpty()) {
                item { SectionTitle("On this phone", Modifier.padding(start = 16.dp, top = 16.dp)) }
                items(mine, key = { "mine-" + it.family }) { f ->
                    val family = remember(f) { previewFamily(dir, f.files) }
                    Row(Modifier.fillMaxWidth().background(pal.panel).padding(start = 16.dp, end = 4.dp, top = 10.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(f.family, fontFamily = family, fontSize = 20.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(if (f.family == EmojiFont) "Used by Line Emoji" else "Label 123 · ${f.files.size} file${if (f.files.size == 1) "" else "s"}", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                        }
                        IconAction(R.drawable.ic_trash, "Remove ${f.family}", tint = pal.danger) { s.removeFont(f.family) }
                    }
                    HorizontalDivider(color = pal.border)
                }
            }
            item {
                SectionTitle("Font library", Modifier.padding(start = 16.dp, top = 16.dp))
                val groups = listOf("All") + s.fontLibrary.map { it.group }.distinct()
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    groups.forEach { g ->
                        Text(
                            g, color = if (g == group) Color.White else pal.text, style = MaterialTheme.typography.labelLarge,
                            modifier = Modifier.clip(RoundedCornerShape(50)).background(if (g == group) pal.accent else pal.panel).clickable { group = g }.padding(horizontal = 12.dp, vertical = 7.dp),
                        )
                    }
                }
                when {
                    s.fontError != null -> Text(s.fontError!!, color = pal.danger, modifier = Modifier.padding(16.dp))
                    s.fontLibrary.isEmpty() -> Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                        Spacer(Modifier.width(10.dp))
                        Text("Loading the library…", color = pal.muted)
                    }
                }
            }
            items(s.fontLibrary.filter { group == "All" || it.group == group }, key = { "lib-" + it.family }) { f ->
                Row(Modifier.fillMaxWidth().background(pal.panel).padding(start = 16.dp, end = 12.dp, top = 10.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(f.family, fontWeight = FontWeight.Medium)
                        Text("${f.group} · ${if (f.sizeKb >= 1024) "%.1f MB".format(f.sizeKb / 1024f) else "${f.sizeKb} KB"}", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                    when {
                        f.family in s.fontBusy -> CircularProgressIndicator(Modifier.size(22.dp), strokeWidth = 2.dp)
                        f.installed -> Text("Added", color = pal.muted)
                        else -> TextButton({ s.installFont(f.family) }) { Ic(R.drawable.ic_download, null); Spacer(Modifier.width(6.dp)); Text("Add") }
                    }
                }
                HorizontalDivider(color = pal.border)
            }
            item {
                Text(
                    "Library fonts are open-licence fonts from Google Fonts (SIL Open Font License or Apache License).",
                    color = pal.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(16.dp),
                )
            }
        }
    }
}

/** Black-and-white emoji that print cleanly on a thermal printer. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LineEmojiSheet(s: AppState, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val dir = remember { File(context.filesDir, "Fonts") }
    val mine = s.myFonts.firstOrNull { it.family == EmojiFont }
    val family = remember(mine) { mine?.let { previewFamily(dir, it.files) } }
    var query by remember { mutableStateOf("") }
    var group by remember { mutableStateOf(EmojiGroups.first().first) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let(s::importFont) }
    val browser = LocalUriHandler.current
    LaunchedEffect(Unit) { s.loadFonts() }
    ModalBottomSheet(onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = pal.panel) {
        Column(Modifier.fillMaxWidth().height(520.dp)) {
            if (mine == null) {
                Column(Modifier.fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Ic(R.drawable.ic_smile, null, Modifier.size(40.dp), tint = pal.accent)
                    Spacer(Modifier.height(10.dp))
                    Text("Line Emoji", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    Text("Emoji drawn in black lines, so they print sharp on labels. They need the Noto Emoji font (about 2 MB), downloaded once.", color = pal.muted, modifier = Modifier.padding(vertical = 10.dp))
                    val error = s.fontError
                    when {
                        EmojiFont in s.fontBusy -> CircularProgressIndicator()
                        error == null -> Button({ s.installFont(EmojiFont) }) { Text("Download") }
                        // No server, or it has no fonts: the font is free, so it can come from a file.
                        else -> {
                            Text(error, color = pal.danger)
                            Text("Noto Emoji is free on Google Fonts. Download it there, unpack it and choose its .ttf file here.", color = pal.muted, modifier = Modifier.padding(vertical = 10.dp))
                            Button({ pick.launch(FontFileTypes) }) { Text("Choose the font file") }
                            Row {
                                TextButton({ runCatching { browser.openUri("https://fonts.google.com/noto/specimen/Noto+Emoji") } }) { Text("Open Google Fonts") }
                                TextButton({ s.loadFonts() }) { Text("Try again") }
                            }
                        }
                    }
                }
                return@Column
            }
            OutlinedTextField(query, { query = it }, placeholder = { Text("Search emoji: “heart”, “box”, “star”…") }, singleLine = true, leadingIcon = { Ic(R.drawable.ic_search, null) }, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp))
            if (query.isBlank()) {
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    EmojiGroups.forEach { (name, _) ->
                        Text(
                            name, color = if (name == group) Color.White else pal.text, style = MaterialTheme.typography.labelLarge,
                            modifier = Modifier.clip(RoundedCornerShape(50)).background(if (name == group) pal.accent else pal.raised).clickable { group = name }.padding(horizontal = 12.dp, vertical = 7.dp),
                        )
                    }
                }
            }
            val all = EmojiGroups.flatMap { it.second }
            val shown = if (query.isBlank()) EmojiGroups.first { it.first == group }.second else all.filter { (_, name) -> query.trim().lowercase() in name }
            LazyVerticalGrid(GridCells.Adaptive(56.dp), contentPadding = PaddingValues(12.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                items(shown, key = { it.first }) { (emoji, name) ->
                    Tip(name) {
                        Box(
                            Modifier.size(56.dp).clip(RoundedCornerShape(10.dp)).background(pal.raised).clickable {
                                onDismiss()
                                s.add("emoji", JSONObject().put("content", emoji))
                            },
                            contentAlignment = Alignment.Center,
                        ) { Text(emoji, fontFamily = family, fontSize = 28.sp, color = pal.text) }
                    }
                }
            }
        }
    }
}

/** Emoji by subject, with search words. Single characters only, so each prints as one drawing. */
val EmojiGroups: List<Pair<String, List<Pair<String, String>>>> = listOf(
    "Faces" to listOf(
        "😀" to "grin smile happy", "😃" to "smile happy", "😊" to "smile blush", "🙂" to "smile", "😉" to "wink", "😍" to "love heart eyes",
        "😘" to "kiss", "😋" to "yum tasty", "😎" to "cool sunglasses", "🤩" to "star struck", "🥳" to "party", "😇" to "angel halo",
        "🤔" to "think", "😐" to "neutral", "😴" to "sleep", "😷" to "mask sick", "🤒" to "ill fever", "😢" to "cry sad",
        "😡" to "angry", "😱" to "scream shock", "🤗" to "hug", "🤫" to "quiet shush", "🙏" to "thanks pray", "👍" to "thumbs up like ok",
        "👎" to "thumbs down", "👏" to "clap", "👋" to "wave hello", "✌" to "peace victory", "👌" to "ok perfect", "💪" to "strong muscle",
    ),
    "Hearts" to listOf(
        "❤" to "heart love red", "💛" to "heart yellow", "💚" to "heart green", "💙" to "heart blue", "💜" to "heart purple", "🖤" to "heart black",
        "💔" to "broken heart", "💕" to "two hearts", "💖" to "sparkle heart", "💝" to "heart gift ribbon", "💌" to "love letter", "💋" to "kiss lips",
        "🌹" to "rose flower", "💐" to "bouquet flowers", "💍" to "ring wedding", "🎀" to "ribbon bow",
    ),
    "Food" to listOf(
        "🍎" to "apple fruit", "🍌" to "banana", "🍇" to "grapes", "🍓" to "strawberry", "🍒" to "cherry", "🍋" to "lemon", "🍊" to "orange",
        "🥭" to "mango", "🍍" to "pineapple", "🥥" to "coconut", "🥕" to "carrot", "🌽" to "corn", "🌶" to "chilli pepper hot spicy", "🥦" to "broccoli vegetable",
        "🍅" to "tomato", "🧅" to "onion", "🧄" to "garlic", "🍞" to "bread", "🧀" to "cheese", "🥚" to "egg", "🍕" to "pizza",
        "🍔" to "burger", "🍟" to "fries", "🍰" to "cake", "🎂" to "birthday cake", "🍩" to "donut", "🍪" to "cookie biscuit", "🍫" to "chocolate",
        "🍬" to "sweet candy", "🍯" to "honey", "🥛" to "milk", "☕" to "coffee tea hot", "🍵" to "tea", "🧃" to "juice", "🍶" to "bottle",
        "🍚" to "rice", "🍛" to "curry", "🥗" to "salad", "🌿" to "herb leaf", "🌾" to "grain wheat",
    ),
    "Objects" to listOf(
        "📦" to "box parcel package", "🎁" to "gift present", "🛒" to "cart shop", "🛍" to "shopping bag", "💳" to "card payment", "💰" to "money bag",
        "🏷" to "tag label price", "📌" to "pin", "📎" to "paperclip", "✂" to "scissors cut", "🔑" to "key", "🔒" to "lock",
        "💡" to "bulb idea light", "🔋" to "battery", "🔌" to "plug power", "📱" to "phone mobile", "💻" to "laptop computer", "🖨" to "printer",
        "📷" to "camera", "⏰" to "alarm clock", "⌛" to "hourglass time", "📅" to "calendar date", "📝" to "note memo", "📚" to "books",
        "✏" to "pencil", "🖊" to "pen", "📏" to "ruler", "🧴" to "lotion bottle", "🧼" to "soap", "🧹" to "broom clean",
        "🔧" to "spanner wrench tool", "🔨" to "hammer tool", "⚙" to "gear settings", "🧪" to "test tube lab", "💊" to "pill medicine", "🩹" to "bandage",
        "👕" to "shirt clothes", "👗" to "dress", "👟" to "shoe", "👜" to "handbag", "💎" to "diamond gem jewel", "⌚" to "watch",
    ),
    "Places" to listOf(
        "🏠" to "home house", "🏢" to "office building", "🏪" to "shop store", "🏥" to "hospital", "🏫" to "school", "🏭" to "factory",
        "🚚" to "truck delivery", "🚗" to "car", "🚲" to "bicycle", "✈" to "plane flight", "🚢" to "ship", "🚀" to "rocket",
        "⛽" to "fuel petrol", "🌍" to "earth world globe", "⛰" to "mountain", "🏖" to "beach",
    ),
    "Nature" to listOf(
        "☀" to "sun", "🌙" to "moon night", "⭐" to "star", "🌟" to "glowing star", "⚡" to "lightning electric", "🔥" to "fire hot",
        "💧" to "drop water", "❄" to "snow cold frozen", "☁" to "cloud", "🌈" to "rainbow", "☂" to "umbrella rain", "🌱" to "seedling plant",
        "🌳" to "tree", "🍀" to "clover luck", "🌸" to "blossom flower", "🌻" to "sunflower", "🐶" to "dog", "🐱" to "cat",
        "🐄" to "cow", "🐔" to "chicken", "🐟" to "fish", "🦋" to "butterfly", "🐝" to "bee", "🐾" to "paw prints pet",
    ),
    "Signs" to listOf(
        "✅" to "check done tick", "✔" to "check tick", "❌" to "cross no wrong", "⚠" to "warning caution", "⛔" to "no entry stop", "🚫" to "prohibited",
        "♻" to "recycle", "⚕" to "medical", "☢" to "radioactive", "☣" to "biohazard", "❗" to "exclamation important", "❓" to "question",
        "➡" to "arrow right", "⬅" to "arrow left", "⬆" to "arrow up this side up", "⬇" to "arrow down", "🔄" to "repeat refresh", "↩" to "return",
        "➕" to "plus add", "➖" to "minus", "✖" to "multiply", "💯" to "hundred", "🆕" to "new", "🆓" to "free",
        "🔝" to "top", "🔞" to "eighteen adult", "♀" to "female", "♂" to "male", "©" to "copyright", "®" to "registered",
        "™" to "trademark", "🎉" to "party celebrate", "🎈" to "balloon", "🏆" to "trophy winner", "🥇" to "gold medal first", "🎵" to "music note",
    ),
)
