package com.lumevo.labelstudio.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.HorizontalDivider
import androidx.compose.ui.Alignment
import androidx.compose.ui.text.font.FontWeight
import com.lumevo.labelstudio.R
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
import androidx.credentials.CredentialManager
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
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
 * "Continue with Google": the phone's own Google account picker (Credential Manager) gives an
 * ID token for the server's web client, which the server checks and turns into a session.
 * Without Google Play services, or on a server that does not name its client, the browser
 * signs in at Google instead and the app picks up the session with a one-time poll code.
 * Shown only when the server offers it (LL Studio Cloud does; a self-hosted server usually not).
 */
@Composable
fun GoogleSignIn(s: AppState) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var available by remember { mutableStateOf(false) }
    var clientId by remember { mutableStateOf<String?>(null) }
    var waiting by remember { mutableStateOf(false) }
    LaunchedEffect(s.server) {
        // Quietly: a server without it (or no network) just hides the button.
        val offer = runCatching {
            Engine.cloud("call_public", JSONObject().put("kind", "query").put("path", "google:available").put("args", JSONObject())).getOrNull()?.let(::JSONObject)
        }.getOrNull()
        available = offer?.optBoolean("google") == true
        clientId = offer?.optString("clientId")?.takeIf { it.isNotEmpty() && it != "null" }
    }
    if (!available) return
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (!waiting) {
            OutlinedButton({
                scope.launch {
                    val web = clientId
                    if (web != null) {
                        val token = try {
                            val request = GetCredentialRequest.Builder().addCredentialOption(GetSignInWithGoogleOption.Builder(web).build()).build()
                            val credential = CredentialManager.create(context).getCredential(context, request).credential
                            if (credential is CustomCredential && credential.type == GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL) {
                                GoogleIdTokenCredential.createFrom(credential.data).idToken
                            } else null
                        } catch (_: GetCredentialCancellationException) {
                            return@launch
                        } catch (_: GetCredentialException) {
                            null // No Google Play services or no account picker: the browser below.
                        }
                        if (token != null) {
                            val r = s.call("action", "google:withIdToken", JSONObject().put("idToken", token).put("device", android.os.Build.MODEL), signedIn = false)?.let(::JSONObject)
                            r?.optString("token")?.takeIf { it.isNotEmpty() }?.let { s.adoptSession(it, r.optString("email")) }
                            return@launch
                        }
                    }
                    val poll = java.util.UUID.randomUUID().toString() + java.util.UUID.randomUUID().toString()
                    val device = java.net.URLEncoder.encode(android.os.Build.MODEL, "UTF-8")
                    openLink(context, "${siteUrl(s.server)}/google/start?poll=$poll&device=$device")
                    waiting = true
                    val until = System.currentTimeMillis() + 10 * 60_000
                    while (waiting && System.currentTimeMillis() < until) {
                        delay(2000)
                        val r = s.call("mutation", "google:claim", JSONObject().put("poll", poll), signedIn = false)?.let(::JSONObject) ?: break
                        val token = r.optString("token")
                        if (token.isNotEmpty() && token != "null") {
                            s.adoptSession(token, r.optString("email"))
                            break
                        }
                    }
                    waiting = false
                }
            }, Modifier.fillMaxWidth().height(50.dp), border = androidx.compose.foundation.BorderStroke(1.dp, pal.border)) {
                androidx.compose.foundation.Image(androidx.compose.ui.res.painterResource(R.drawable.ic_google), null, Modifier.size(20.dp))
                Spacer(Modifier.width(12.dp))
                Text("Continue with Google", color = MaterialTheme.colorScheme.onSurface, fontWeight = FontWeight.SemiBold)
            }
        } else {
            Text("Finish signing in with Google in your browser…", color = pal.muted)
            TextButton({ waiting = false }) { Text("Cancel") }
        }
        // "or", before the email and password.
        Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            HorizontalDivider(Modifier.weight(1f), color = pal.border)
            Text("or", Modifier.padding(horizontal = 12.dp), color = pal.muted, style = MaterialTheme.typography.bodySmall)
            HorizontalDivider(Modifier.weight(1f), color = pal.border)
        }
    }
}
