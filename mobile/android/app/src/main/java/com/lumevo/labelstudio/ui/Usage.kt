package com.lumevo.labelstudio.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.BuildConfig
import com.lumevo.labelstudio.core.Engine
import kotlinx.coroutines.launch
import org.json.JSONObject

/**
 * Anonymous usage data and the feedback card (the shared core's telemetry). The official
 * editions share unless switched off; the community edition asks first and sends nothing until
 * the person agrees. Never label contents, files or account details.
 */
class Usage(private val s: AppState) {
    private val official get() = com.lumevo.labelstudio.edition.current.requireSignIn
    private val edition get() = com.lumevo.labelstudio.edition.current.name.lowercase()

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

    /** At start: the current choice, and the day's report when one is due. */
    fun start() = s.scope.launch {
        call("usage")
        call("usage_send")
    }

    fun count(what: String = "", printer: String = "") = s.scope.launch { call("usage_count") { put("what", what).put("printer", printer) } }
    fun setSharing(on: Boolean) = s.scope.launch { call("usage_consent") { put("on", on) } }
    fun later() = s.scope.launch { call("feedback_later") }
    fun never() = s.scope.launch { call("feedback_done") }
    fun send(better: String, wanted: String, email: String, done: (Boolean) -> Unit) = s.scope.launch {
        val ok = Engine.cloud("feedback_send", args().put("better", better).put("wanted", wanted).put("email", email)).isSuccess
        if (ok) feedbackDue = false
        done(ok)
    }
}

/** The community edition's one-time question, then the feedback card when it is due. */
@Composable
fun UsagePrompts(s: AppState) {
    val u = s.usage
    if (!com.lumevo.labelstudio.edition.current.requireSignIn && u.consent == null) {
        AlertDialog(
            onDismissRequest = {},
            title = { Text("Help make LL Studio better?") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("May LL Studio send anonymous usage data once a day?")
                    Text("• Which features you use and how often\n• The kinds of printers\n• Your phone model type, app version, and the country and city from your connection")
                    Text("Never your labels, data files, names or account details. You can change this any time in Settings › Privacy.", color = pal.muted)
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
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Share anonymous usage data", Modifier.weight(1f))
            Switch(u.sharing, { u.setSharing(it) })
        }
        Text(
            "Which features are used, printer types, phone type and app version, and the country and city from your connection. Never your labels, files or account details.",
            color = pal.muted,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}
