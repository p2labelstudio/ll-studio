package com.lumevo.labelstudio.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.BuildConfig
import com.lumevo.labelstudio.core.Engine
import kotlinx.coroutines.launch
import org.json.JSONObject

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.net.HttpURLConnection
import java.net.URL

class Usage(private val s: AppState) {
    private val official get() = com.lumevo.labelstudio.edition.current.requireSignIn
    private val edition get() = com.lumevo.labelstudio.edition.current.name.lowercase()

    private val lock = Mutex()
    private val delivery = Mutex()
    private var generation = 0
    var ready by mutableStateOf(false)
    /** Nothing is shared before the person says so: asked once, in the official app after signing in. */
    val asking get() = ready && (!official || s.signedIn) && consent == null

    var consent by mutableStateOf<Boolean?>(null)
    var sharing by mutableStateOf(false)
    var feedbackDue by mutableStateOf(false)

    private fun args() = JSONObject().put("official", official).put("edition", edition).put("version", BuildConfig.VERSION_NAME)

    private suspend fun call(method: String, extra: JSONObject.() -> Unit = {}) {
        val reply = Engine.cloud(method, args().apply(extra)).getOrNull()?.let(::JSONObject) ?: return
        consent = if (reply.isNull("consent")) null else reply.optBoolean("consent")
        sharing = reply.optBoolean("sharing")
        feedbackDue = reply.optBoolean("feedbackDue")
    }

    companion object {
        // One handler per process, with no Activity or label retained.
        @Volatile private var reportCrashes = false
        private var installed = false
        private var appOpened = false
    }

    suspend fun start(context: android.content.Context) {
        lock.withLock { call("usage") }
        ready = true
        if (!BuildConfig.DEBUG && !installed) {
            installed = true
            val mark = java.io.File(context.filesDir, "usage-crash")
            if (mark.delete() && sharing) event("app_crashed")
            val previous = Thread.getDefaultUncaughtExceptionHandler()
            if (previous != null) {
                Thread.setDefaultUncaughtExceptionHandler { thread, error ->
                    if (reportCrashes) runCatching { mark.createNewFile() }
                    previous.uncaughtException(thread, error)
                }
            }
        }
        opened()
    }

    private fun opened() {
        reportCrashes = sharing
        if (sharing && !appOpened) {
            appOpened = true
            event("app_opened")
        }
    }

    fun event(name: String, detail: String = "", count: Int = 0, account: String? = s.email) {
        if (!ready || (!sharing && name != "printed")) return
        val user = if (sharing) account.orEmpty() else ""
        val epoch = generation
        s.scope.launch {
            val request = lock.withLock {
                if (generation != epoch) return@launch
                val data = args().put("name", name).put("detail", detail).put("count", count).put("account", user)
                Engine.cloud("usage_event", data).getOrNull()
            }
            if (BuildConfig.DEBUG || request == null || request == "null") return@launch
            delivery.withLock {
                val item = JSONObject(request)
                for (route in listOf("identify", "events")) {
                    if (generation != epoch || !sharing) return@launch
                    val body = item.optJSONObject(route) ?: continue
                    withContext(Dispatchers.IO) {
                        runCatching {
                            val c = URL(item.getString("base") + "/api/v1/track/" + route).openConnection() as HttpURLConnection
                            try {
                                c.connectTimeout = 5000
                                c.readTimeout = 5000
                                c.instanceFollowRedirects = false
                                c.requestMethod = "POST"
                                c.doOutput = true
                                c.setRequestProperty("Content-Type", "application/json")
                                c.setRequestProperty("x-tracking-key", item.getString("key"))
                                c.outputStream.use { it.write(body.toString().toByteArray()) }
                                c.responseCode
                            } finally { c.disconnect() }
                        }
                    }
                }
            }
        }
    }

    fun setSharing(on: Boolean) = s.scope.launch {
        generation++
        if (!on) { sharing = false; reportCrashes = false }
        lock.withLock { call("usage_consent") { put("on", on) } }
        opened()
    }
    fun later() = s.scope.launch { lock.withLock { call("feedback_later") } }
    fun never() = s.scope.launch { lock.withLock { call("feedback_done") } }
    fun send(better: String, wanted: String, email: String, done: (Boolean) -> Unit) = s.scope.launch {
        val ok = lock.withLock { Engine.cloud("feedback_send", args().put("better", better).put("wanted", wanted).put("email", email)).isSuccess }
        if (ok) feedbackDue = false
        done(ok)
    }
}

/** The one-time question about sharing usage, then the feedback card when it is due. */
@Composable
fun UsagePrompts(s: AppState) {
    val u = s.usage
    if (u.asking) {
        AlertDialog(
            onDismissRequest = {},
            title = { Text("Help make LL Studio better?") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("Share app activity with the LL Studio developers to help improve the app?")
                    Text("Feature use, guide steps, printer types, counts, app version and error categories.")
                    Text("When signed in, your email connects activity across devices and our website.")
                    Text("No label contents, files, passwords or printer addresses. Change this in Settings › Privacy.", color = pal.muted)
                }
            },
            confirmButton = { TextButton({ u.setSharing(true) }) { Text("Yes, share") } },
            dismissButton = { TextButton({ u.setSharing(false) }) { Text("No thanks") } },
        )
        return
    }
    if (!u.feedbackDue) return
    var better by remember { mutableStateOf("") }
    var wanted by remember { mutableStateOf("") }
    var email by remember { mutableStateOf("") }
    var sending by remember { mutableStateOf(false) }
    AlertDialog(
        onDismissRequest = { u.later() },
        title = { Text("How's LL Studio working for you?") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Two quick questions. A sentence is plenty.", color = pal.muted)
                OutlinedTextField(better, { better = it }, label = { Text("What could be better?") }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(wanted, { wanted = it }, label = { Text("What feature would you like next?") }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(email, { email = it.trim() }, label = { Text("Email for a reply (optional)") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                TextButton({ u.never() }) { Text("Don't ask again") }
            }
        },
        confirmButton = {
            TextButton({
                sending = true
                u.send(better.trim(), wanted.trim(), email) { ok ->
                    sending = false
                    s.say(if (ok) "Thank you! We read every answer." else "That didn't send. Try again later.", !ok)
                }
            }, enabled = !sending && (better.isNotBlank() || wanted.isNotBlank())) { Text("Send") }
        },
        dismissButton = { TextButton({ u.later() }) { Text("Later") } },
    )
}

/** Settings › Privacy: the switch. */
@Composable
fun UsageSetting(s: AppState) {
    val u = s.usage
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                .toggleable(value = u.sharing, role = Role.Switch, onValueChange = { u.setSharing(it) }),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Share app usage with the LL Studio developers", Modifier.weight(1f))
            Switch(checked = u.sharing, onCheckedChange = null)
        }
        Text(
            "Includes feature use, printer types, counts and error categories. Your email connects activity across devices and our website when signed in. No label contents, files or printer addresses.",
            color = pal.muted,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}
