package com.lumevo.labelstudio.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import com.lumevo.labelstudio.core.Engine
import org.json.JSONObject

/** Where a service's HTTP routes live (as `sync::site_url` in the shared core). */
fun siteUrl(service: String): String {
    val s = service.trimEnd('/')
    if (s.endsWith(".convex.cloud")) return s.removeSuffix(".convex.cloud") + ".convex.site"
    if (s.endsWith(":3210")) return s.removeSuffix(":3210") + ":3211"
    return s
}

/**
 * "Continue with Google": the browser signs in at Google through LL Studio Cloud, and the app
 * picks up the session with a one-time poll code. Shown only when the server offers it (LL Studio
 * Cloud does; a self-hosted server usually does not).
 */
@Composable
fun GoogleSignIn(s: AppState) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var available by remember { mutableStateOf(false) }
    var waiting by remember { mutableStateOf(false) }
    LaunchedEffect(s.server) {
        // Quietly: a server without it (or no network) just hides the button.
        available = runCatching {
            Engine.cloud("call_public", JSONObject().put("kind", "query").put("path", "sso:googleAvailable").put("args", JSONObject())).getOrNull()
                ?.let(::JSONObject)?.optBoolean("google") == true
        }.getOrDefault(false)
    }
    if (!available) return
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (!waiting) {
            OutlinedButton({
                scope.launch {
                    val poll = java.util.UUID.randomUUID().toString() + java.util.UUID.randomUUID().toString()
                    val device = java.net.URLEncoder.encode(android.os.Build.MODEL, "UTF-8")
                    openLink(context, "${siteUrl(s.server)}/google/start?poll=$poll&device=$device")
                    waiting = true
                    val until = System.currentTimeMillis() + 10 * 60_000
                    while (waiting && System.currentTimeMillis() < until) {
                        delay(2000)
                        val r = s.call("mutation", "sso:claim", JSONObject().put("poll", poll), signedIn = false)?.let(::JSONObject) ?: break
                        val token = r.optString("token")
                        if (token.isNotEmpty() && token != "null") {
                            s.adoptSession(token, r.optString("email"))
                            break
                        }
                    }
                    waiting = false
                }
            }, Modifier.fillMaxWidth()) { Text("Continue with Google") }
            Text("Works with LL Studio Cloud accounts (p2label.com).", color = pal.muted, style = MaterialTheme.typography.bodySmall)
        } else {
            Text("Finish signing in with Google in your browser…", color = pal.muted)
            TextButton({ waiting = false }) { Text("Cancel") }
        }
    }
}
