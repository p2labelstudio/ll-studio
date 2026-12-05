package com.lumevo.labelstudio.edition

import androidx.compose.runtime.Composable
import com.lumevo.labelstudio.ui.AppState

/**
 * What an edition of the app adds. The community edition adds nothing; the official
 * edition (built from a private source set) adds billing, logs and single sign-on.
 * Each build has exactly one `current` edition (Current.kt in its flavor).
 */
interface Edition {
    val name: String

    /** The app opens only for a signed-in account. The community edition works without one. */
    val requireSignIn: Boolean get() = false

    /** Opens billing for `purpose` (upgrade, manage, printer, editor); false when not available. */
    fun openBilling(s: AppState, purpose: String, plan: String?): Boolean = false

    /** At the end of the plan screen: what the plan includes, buying and managing it. */
    @Composable
    fun PlanExtras(s: AppState) {}

    /** Screens this edition adds, listed in Settings and on the plan screen. */
    fun screens(s: AppState): List<EditionScreen> = emptyList()

    /** Draws one of the screens from [screens]. */
    @Composable
    fun Screen(key: String, s: AppState) {}

    /** Under the password form: other ways to sign in. */
    @Composable
    fun SignInExtras(s: AppState, email: String) {}
}

/** A screen an edition adds: its key, title, one-line hint and icon. */
data class EditionScreen(val key: String, val title: String, val hint: String, val icon: Int)
