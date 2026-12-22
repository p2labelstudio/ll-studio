package com.lumevo.labelstudio

import androidx.lifecycle.Lifecycle
import androidx.lifecycle.repeatOnLifecycle
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import com.lumevo.labelstudio.print.Spooler
import com.lumevo.labelstudio.ui.AppState
import com.lumevo.labelstudio.ui.LabelScreen
import com.lumevo.labelstudio.ui.LabelStudioTheme
import com.lumevo.labelstudio.ui.PrintersScreen
import com.lumevo.labelstudio.ui.Screen
import com.lumevo.labelstudio.ui.AboutScreen
import com.lumevo.labelstudio.ui.AccountScreen
import com.lumevo.labelstudio.ui.DataFilesScreen
import com.lumevo.labelstudio.ui.ExcelScreen
import com.lumevo.labelstudio.ui.HelpTopicScreen
import com.lumevo.labelstudio.ui.HistoryScreen
import com.lumevo.labelstudio.ui.ImagePrintScreen
import com.lumevo.labelstudio.ui.LanguageScreen
import com.lumevo.labelstudio.ui.LocalLang
import com.lumevo.labelstudio.ui.MainTabs
import com.lumevo.labelstudio.ui.NewLabelScreen
import com.lumevo.labelstudio.ui.PdfScreen
import com.lumevo.labelstudio.ui.Tabs
import com.lumevo.labelstudio.ui.pal

class MainActivity : ComponentActivity() {
    private var state: AppState? = null
    private var pending: List<Uri> = emptyList()

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        pending = incoming(intent)
        val firstShortcut = intent?.getStringExtra(com.lumevo.labelstudio.widget.ShortcutExtra)
        setContent {
            val scope = rememberCoroutineScope()
            val s = remember { AppState(applicationContext, scope).also { state = it } }
            val dark = when (s.theme) {
                "light" -> false
                "dark" -> true
                else -> isSystemInDarkTheme()
            }
            // The clock and battery follow the app's theme, also when it changes while open.
            androidx.compose.runtime.LaunchedEffect(dark) {
                val style = if (dark) androidx.activity.SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
                else androidx.activity.SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT)
                enableEdgeToEdge(style, style)
            }
            LabelStudioTheme(dark) {
                CompositionLocalProvider(LocalLang provides s.language) {
                val snackbar = remember { SnackbarHostState() }
                LaunchedEffect(Unit) {
                    s.start().join()
                    if (pending.isNotEmpty()) s.receive(pending).also { pending = emptyList() }
                    firstShortcut?.let { s.shortcut = it }
                }
                LaunchedEffect(s.accountKnown, s.signedIn) {
                    if (s.accountKnown && s.signedIn) {
                        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { s.receiveLoop() }
                    }
                }
                LaunchedEffect(s.message) {
                    s.message?.let { (text, error) ->
                        snackbar.currentSnackbarData?.dismiss()
                        snackbar.showSnackbar(text, duration = if (error) SnackbarDuration.Long else SnackbarDuration.Short)
                        s.message = null
                    }
                }
                Surface(Modifier.fillMaxSize(), color = pal.raised) {
                    // Editions that need an account show the sign-in screen first.
                    if (!s.accountKnown) return@Surface
                    if (!s.signedIn && com.lumevo.labelstudio.edition.current.requireSignIn) {
                        com.lumevo.labelstudio.ui.AccountScreen(s, gate = true)
                        androidx.compose.material3.SnackbarHost(snackbar)
                        return@Surface
                    }
                    // Usage data (asked first in the community edition) and the feedback card.
                    com.lumevo.labelstudio.ui.UsagePrompts(s)
                    // The four tabs are one screen; switching between them does not fade.
                    AnimatedContent(if (s.screen in Tabs) Screen.Home else s.screen, transitionSpec = { fadeIn() togetherWith fadeOut() }, label = "screen") { screen ->
                        when (screen) {
                            Screen.Label -> LabelScreen(s, snackbar)
                            Screen.Printers -> PrintersScreen(s, snackbar)
                            Screen.NewLabel -> NewLabelScreen(s)
                            Screen.Excel -> ExcelScreen(s)
                            Screen.ImagePrint -> ImagePrintScreen(s)
                            Screen.Pdf -> PdfScreen(s)
                            Screen.History -> HistoryScreen(s)
                            Screen.Account -> AccountScreen(s)
                            Screen.DataFiles -> DataFilesScreen(s)
                            Screen.Language -> LanguageScreen(s)
                            Screen.HelpTopic -> HelpTopicScreen(s)
                            Screen.About -> AboutScreen(s)
                            Screen.Fonts -> com.lumevo.labelstudio.ui.FontsScreen(s)
                            Screen.Widgets -> com.lumevo.labelstudio.ui.WidgetsScreen(s)
                            Screen.Plan -> com.lumevo.labelstudio.ui.PlanScreen(s)
                            Screen.Team -> com.lumevo.labelstudio.ui.TeamScreen(s)
                            Screen.Shared -> com.lumevo.labelstudio.ui.SharedScreen(s)
                            Screen.EditionPage -> com.lumevo.labelstudio.edition.current.Screen(s.editionScreen, s)
                            else -> MainTabs(s, snackbar)
                        }
                    }
                    com.lumevo.labelstudio.ui.TourOverlay(s)
                    // A print stopped at the plan's printer limit, wherever it was started.
                    com.lumevo.labelstudio.ui.PrinterLimitDialog(s)
                    // Messages on screens without their own place for them (account, plan, team…).
                    if (s.screen !in Tabs && s.screen != Screen.Label && s.screen != Screen.Printers) {
                        androidx.compose.foundation.layout.Box(Modifier.fillMaxSize()) {
                            androidx.compose.material3.SnackbarHost(
                                snackbar,
                                Modifier.align(androidx.compose.ui.Alignment.BottomCenter).navigationBarsPadding(),
                            )
                        }
                    }
                    // Back leaves a screen opened over the tabs; the label screen handles its own.
                    BackHandler(s.canGoBack && s.screen != Screen.Label) { s.back() }
                }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val uris = incoming(intent)
        if (uris.isNotEmpty()) state?.receive(uris)
        intent.getStringExtra(com.lumevo.labelstudio.widget.ShortcutExtra)?.let { shortcut ->
            state?.let {
                // An open label stays open; the shortcut runs when Home shows again.
                if (it.screen != Screen.Label) it.screen = Screen.Home
                it.shortcut = shortcut
            }
        }
    }

    override fun onStop() {
        // The system may close the app from here on without a word.
        state?.keepDraftNow()
        super.onStop()
    }

    override fun onDestroy() {
        if (isFinishing) Spooler.closeAll()
        super.onDestroy()
    }

    /** Files opened with or shared to the app. */
    private fun incoming(intent: Intent?): List<Uri> {
        intent ?: return emptyList()
        return when (intent.action) {
            Intent.ACTION_VIEW -> listOfNotNull(intent.data)
            Intent.ACTION_SEND -> listOfNotNull(
                if (Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                else @Suppress("DEPRECATION") intent.getParcelableExtra(Intent.EXTRA_STREAM),
            )
            Intent.ACTION_SEND_MULTIPLE ->
                if (Build.VERSION.SDK_INT >= 33) intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
                else @Suppress("DEPRECATION") intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty()
            else -> emptyList()
        }
    }
}
