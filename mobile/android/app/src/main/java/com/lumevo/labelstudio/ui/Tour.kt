package com.lumevo.labelstudio.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateRectAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R
import kotlinx.coroutines.delay

/** One step: what it lights up on which page, and what it says (20 words at most). */
enum class TourStep(val title: String, val text: String) {
    Size("Pick a size", "Pick the size printed on your roll, or type your own. Then tap Next."),
    AddText("Add text", "Add text to your label. Barcodes and QR codes work the same way."),
    Content("Say something", "Open the properties and type what it should say on the label."),
    Save("Save it", "Save keeps it in Templates, ready to print again."),
    Printer("Choose a printer", "Choose your printer, or add one. You can do this later."),
    Print("Print it", "Check the preview and how many labels it prints. Then print when you are ready."),
    End("You know the way now", "That was new, design, save and print. Have a spreadsheet? Every row can become its own label."),
    Sheet("Use a spreadsheet", "Tap Excel and choose your file. Every row becomes its own label."),
}

/**
 * The first-run guide. It opens the real screens, lights up one real control at a time and
 * moves on when that control is used. It never prints, saves, signs in or replaces an open
 * label by itself. Back pauses it (Home shows "Continue the guide"), Skip ends it.
 */
class Tour(private val s: AppState, saved: Int) {
    private val numbered = TourStep.entries.filter { it.ordinal < TourStep.End.ordinal }
    var step by mutableStateOf<TourStep?>(null)
        private set
    var paused by mutableStateOf(numbered.getOrNull(saved - 1))
        private set
    /** Where the marked controls are now. */
    val places = mutableStateMapOf<String, Rect>()
    private var steps by mutableStateOf(numbered)
    private var before = Snapshot()

    private data class Snapshot(val objects: Int = 0, val content: String = "", val saved: Boolean = false, val printer: String? = null, val prints: Int = 0)

    val running get() = step != null
    val count get() = steps.size
    val at get() = steps.indexOf(step)

    /** The control this step lights up on the screen that is open. */
    val target: String
        get() = when (step) {
            TourStep.Size -> if (s.screen == Screen.NewLabel) "sizes" else "new"
            TourStep.AddText -> "text"
            TourStep.Content -> "properties"
            TourStep.Save -> "save"
            TourStep.Printer -> "printer"
            TourStep.Print -> "print"
            TourStep.Sheet -> "excel"
            else -> ""
        }

    /** What the card says. Two steps speak of what is lit now, not of the step as a whole. */
    fun words(step: TourStep): Pair<String, String> = when {
        step == TourStep.Size && s.screen != Screen.NewLabel -> "Start here" to "Tap New label. The size of your roll comes next."
        step == TourStep.Print && s.printer == null -> step.title to "With a printer added, this button prints your label. Check the preview first."
        else -> step.title to step.text
    }

    private fun now(): Snapshot {
        val label = s.label
        return Snapshot(
            label?.objects?.size ?: 0,
            label?.objects?.joinToString("\n") { it.content } ?: "",
            label != null && !label.dirty && label.id != null,
            s.printer?.id,
            s.tourPrints,
        )
    }

    fun begin() {
        // Starting over a label that is open would replace it: go on with that label instead.
        steps = if (s.label == null) numbered else numbered - TourStep.Size
        // Every later step needs a label: without one it begins at the size.
        val from = paused?.takeIf { it in steps && (s.label != null || it == TourStep.Size) } ?: steps.first()
        // Emptied meanwhile: something goes on it first.
        go(if (from > TourStep.AddText && !printable) TourStep.AddText else from)
    }

    fun restart() {
        paused = null
        begin()
    }

    private fun go(to: TourStep) {
        paused = null
        step = to
        before = now()
        s.keepTourStep(if (to in numbered) to.ordinal + 1 else 0)
        if (to in steps) s.usage.event("guide_step", count = steps.indexOf(to) + 1)
        // Open the page this step is about. The label the guide made is still there.
        when (to) {
            TourStep.Size -> s.screen = Screen.Home
            // Another label would replace the open one: it is saved or let go first.
            TourStep.Sheet -> when {
                s.label == null -> s.screen = Screen.Home
                s.label?.dirty == true -> s.askLeave = true
                else -> { s.closeLabel(); s.screen = Screen.Home }
            }
            TourStep.AddText, TourStep.Content, TourStep.Save -> if (s.label != null) {
                s.screen = Screen.Label
                s.editing = true
                if (to == TourStep.Content && s.selected == null) s.selected = s.label?.objects?.firstOrNull { it.isText }?.index
            }
            TourStep.Printer, TourStep.Print -> if (s.label != null) {
                s.screen = Screen.Label
                s.selected = null
                s.editing = false
            }
            TourStep.End -> {}
        }
    }

    fun next() {
        val i = at
        when {
            step == TourStep.End || step == TourStep.Sheet -> finish("guide_finished")
            // Without a label there is nothing to point at in the editor.
            step == TourStep.Size && s.screen != Screen.Label -> if (s.screen == Screen.NewLabel) s.createLabel?.invoke() else { s.start = Start.Blank; s.screen = Screen.NewLabel }
            // Only a barcode or a picture was added: there is no text to change.
            step == TourStep.AddText && s.label?.objects?.none { it.isText } == true -> go(TourStep.Save)
            i + 1 < steps.size -> go(steps[i + 1])
            else -> go(TourStep.End)
        }
    }

    /** Something on the label prints: an object that is not a text without words. */
    private val printable get() = s.label?.objects?.any { !it.isText || it.content.isNotBlank() } == true

    /** A new size would replace the label, so not once there is something on it. */
    val mayGoBack get() = at > 0 && !(steps[at - 1] == TourStep.Size && s.label?.objects?.isNotEmpty() == true)

    /** On the size page it goes on with a size that can be made, then with something on it. */
    val mayGoOn get() = when (step) {
        TourStep.Size -> s.screen != Screen.NewLabel || s.createLabel != null
        // An empty label is not worth saving or printing: something goes on it first.
        TourStep.AddText, TourStep.Content -> printable
        else -> true
    }

    fun back() {
        if (!mayGoBack) return
        // A saved label has no Save button to light up.
        val saved = s.label?.let { it.id != null && !it.dirty } == true
        val to = steps[at - 1].let { if (it == TourStep.Save && saved && at > 1) steps[at - 2] else it }
        go(to)
        if (to == TourStep.Size) { s.start = Start.Blank; s.screen = Screen.NewLabel }
    }

    fun sheet() = go(TourStep.Sheet)

    fun pause() {
        val from = step ?: return
        if (from !in numbered) return finish("guide_finished")
        step = null
        paused = from
    }

    fun skip() = finish("guide_skipped")

    private fun finish(event: String) {
        s.usage.event(event, count = (at + 1).coerceAtLeast(1))
        step = null
        paused = null
        s.finishTour()
    }

    /** Called whenever something the guide waits for may have changed. */
    fun check() {
        val was = before
        val now = now()
        val done = when (step) {
            TourStep.Size -> s.label != null && s.screen == Screen.Label
            TourStep.AddText -> now.objects > was.objects
            // Finished typing: the sheet is closed again.
            TourStep.Content -> now.content != was.content && !s.showInspector && mayGoOn
            TourStep.Save -> now.saved && !was.saved
            TourStep.Printer -> now.printer != null && now.printer != was.printer && s.screen == Screen.Label
            TourStep.Print -> now.prints > was.prints
            TourStep.Sheet -> s.screen == Screen.Excel
            else -> false
        }
        when {
            done -> next()
            // The text was deleted again: there is nothing to type in, save or print.
            step == TourStep.Content && s.label != null && now.objects == 0 -> go(TourStep.AddText)
        }
    }
}

/** The way back into a guide put off until later, on Home and over an open label. */
@Composable
fun ContinueGuide(s: AppState, modifier: Modifier = Modifier) {
    if (s.tour.paused == null || s.tour.running) return
    AssistChip({ s.tour.begin() }, { Text(T("Continue the guide")) }, modifier, leadingIcon = { Ic(R.drawable.ic_wand_sparkles, null) })
}

/** Marks a control the guide can light up; it is scrolled into view when its step starts. */
@OptIn(ExperimentalFoundationApi::class)
fun Modifier.tour(s: AppState, name: String): Modifier = composed {
    val request = remember { BringIntoViewRequester() }
    val wanted = s.tour.running && s.tour.target == name
    LaunchedEffect(wanted) { if (wanted) request.bringIntoView() }
    DisposableEffect(name) { onDispose { s.tour.places.remove(name) } }
    this.bringIntoViewRequester(request).onGloballyPositioned { s.tour.places[name] = it.boundsInRoot() }
}

/** The guide over the whole app: a dimmed page, one lit control and a small card beside it. */
@Composable
fun TourOverlay(s: AppState) {
    val tour = s.tour
    LaunchedEffect(s.label, s.screen, s.showInspector, s.printer, s.tourPrints, tour.step) { tour.check() }
    val step = tour.step ?: return
    // The open properties say the rest themselves; the card is back when they close.
    if (s.showInspector) return
    BackHandler { tour.pause() }
    val place = tour.places[tour.target]?.takeIf { it.width > 1f && it.height > 1f }
    val centred = step == TourStep.End
    // A control that never shows up (a screen in between, a plan without it) is left out.
    LaunchedEffect(step, place == null, s.screen, s.askLeave) {
        if (place != null || centred || s.askLeave) return@LaunchedEffect
        delay(1500)
        if (s.screen == Screen.Label || s.screen == Screen.Home) tour.next()
    }
    if (place == null && !centred) return
    val pad = with(LocalDensity.current) { 6.dp.toPx() }
    // Follows the phone's animation setting: with animations off it jumps.
    val hole by animateRectAsState(place?.inflate(pad) ?: Rect.Zero, tween(220), label = "guide")
    val accent = pal.accent
    val radius = with(LocalDensity.current) { 14.dp.toPx() }
    val line = with(LocalDensity.current) { 3.dp.toPx() }
    Box(
        Modifier.fillMaxSize()
            .drawBehind {
                val page = Path().apply {
                    fillType = PathFillType.EvenOdd
                    addRect(Rect(Offset.Zero, size))
                    if (!centred) addRoundRect(RoundRect(hole, CornerRadius(radius)))
                }
                drawPath(page, Color.Black.copy(alpha = 0.62f))
                if (!centred) drawRoundRect(accent, hole.topLeft, hole.size, CornerRadius(radius), style = Stroke(line))
            },
    )
    // Touches reach the page only through the lit control: four walls stand around it.
    val open = if (centred) Rect.Zero else hole
    Layout({ repeat(4) { Box(Modifier.pointerInput(Unit) { awaitEachGesture { awaitFirstDown().consume() } }) } }, Modifier.fillMaxSize()) { walls, limits ->
        val w = limits.maxWidth
        val h = limits.maxHeight
        val left = open.left.toInt().coerceIn(0, w)
        val right = open.right.toInt().coerceIn(left, w)
        val top = open.top.toInt().coerceIn(0, h)
        val bottom = open.bottom.toInt().coerceIn(top, h)
        val areas = listOf(IntRect(0, 0, w, top), IntRect(0, bottom, w, h), IntRect(0, top, left, bottom), IntRect(right, top, w, bottom))
        val placed = walls.zip(areas) { wall, a -> wall.measure(Constraints.fixed(a.width, a.height)) to a.topLeft }
        layout(w, h) { placed.forEach { (wall, at) -> wall.place(at) } }
    }
    val gap = with(LocalDensity.current) { 14.dp.roundToPx() }
    Layout({ TourCard(tour, step) }, Modifier.fillMaxSize()) { items, limits ->
        val card = items.first().measure(limits.copy(minWidth = 0, minHeight = 0))
        layout(limits.maxWidth, limits.maxHeight) {
            val x = if (centred) (limits.maxWidth - card.width) / 2
            else (hole.center.x.toInt() - card.width / 2).coerceIn(gap, (limits.maxWidth - card.width - gap).coerceAtLeast(gap))
            val below = hole.bottom.toInt() + gap
            val above = hole.top.toInt() - gap - card.height
            val y = when {
                centred -> (limits.maxHeight - card.height) / 2
                below + card.height + gap * 3 <= limits.maxHeight -> below
                above >= gap * 3 -> above
                else -> limits.maxHeight - card.height - gap * 3
            }
            card.place(x, y)
        }
    }
}

@Composable
private fun TourCard(tour: Tour, step: TourStep) {
    val numbered = tour.at >= 0
    Column(
        Modifier.widthIn(max = 340.dp).padding(horizontal = 4.dp).clip(RoundedCornerShape(16.dp)).background(pal.panel).border(1.dp, pal.border, RoundedCornerShape(16.dp))
            .semantics { paneTitle = "Guide"; liveRegion = LiveRegionMode.Polite }
            // The card takes its own touches; none fall through to the page.
            .pointerInput(Unit) { awaitEachGesture { awaitFirstDown() } }
            .padding(start = 16.dp, end = 16.dp, top = if (numbered) 4.dp else 16.dp, bottom = 12.dp),
    ) {
        if (numbered) Row(Modifier.fillMaxWidth(), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            Text("${tour.at + 1} / ${tour.count}", color = pal.muted, style = MaterialTheme.typography.labelMedium)
            Spacer(Modifier.weight(1f))
            TextButton({ tour.pause() }, Modifier.offset(x = 12.dp)) { Text(T("Later")) }
        }
        val (title, text) = tour.words(step)
        Text(T(title), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
        Text(T(text), color = pal.text, modifier = Modifier.padding(top = 4.dp, bottom = 10.dp))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            if (numbered) TextButton({ tour.skip() }) { Text(T("Skip"), color = pal.muted) }
            if (step == TourStep.End) TextButton({ tour.sheet() }) { Text(T("Use a spreadsheet")) }
            Spacer(Modifier.weight(1f))
            if (tour.mayGoBack) TextButton({ tour.back() }) { Text(T("Back")) }
            Button({ tour.next() }, enabled = tour.mayGoOn, colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill)) { Text(T(if (numbered) "Next" else "Done")) }
        }
    }
}
