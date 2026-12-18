package com.lumevo.labelstudio.core

import android.content.Context
import com.lumevo.labelstudio.BuildConfig
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/** A newer release for this phone (the engine checked its signature). */
data class AppUpdate(val version: String, val notes: String, val name: String, val url: String, val sha256: String, val size: Long)

/**
 * Updates outside an app store: checks this build's signed release manifest (at most daily),
 * downloads the APK, checks its SHA-256 and hands it to Android's installer, which also
 * refuses an APK not signed with the same key as the installed app.
 */
class Updater(private val context: Context, private val scope: CoroutineScope, private val outcome: (String) -> Unit, private val say: (String, Boolean) -> Unit) {
    private val prefs = context.getSharedPreferences("updates", Context.MODE_PRIVATE)
    var available by mutableStateOf<AppUpdate?>(null)
        private set
    var downloading by mutableStateOf(false)
        private set
    var progress by mutableFloatStateOf(0f)
        private set

    private val currentVersion: String
        get() = runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull() ?: "0"

    /** Looks for a newer version, quietly (no message when offline). `force` ignores the daily limit. */
    fun check(force: Boolean = false) = scope.launch {
        if (!BuildConfig.SELF_UPDATE) return@launch // installed from Google Play, which updates it
        val now = System.currentTimeMillis()
        if (!force && now - prefs.getLong("checked", 0) < 24 * 3600_000L) {
            available = restore()
            return@launch
        }
        val args = JSONObject().put("version", currentVersion).put("abis", JSONArray(Build.SUPPORTED_ABIS.toList()))
        Engine.cloud("update_check", args).onSuccess { reply ->
            prefs.edit().putLong("checked", now).putString("found", reply).apply()
            available = parse(reply)
            outcome(if (available == null) "current" else "available")
            if (force && available == null) say("LL Studio is up to date.", false)
        }.onFailure { outcome("failed"); if (force) say(it.message ?: "Could not check for updates", true) }
    }

    private fun restore(): AppUpdate? = parse(prefs.getString("found", null))?.takeIf { newer(currentVersion, it.version) }

    private fun parse(reply: String?): AppUpdate? {
        if (reply.isNullOrBlank() || reply == "null") return null
        val o = runCatching { JSONObject(reply) }.getOrNull() ?: return null
        return AppUpdate(o.optString("version"), o.optString("notes"), o.optString("name"), o.optString("url"), o.optString("sha256"), o.optLong("size"))
    }

    fun later() {
        available = null
    }

    /** Downloads and opens Android's installer (asks once for "install unknown apps"). */
    fun install() = scope.launch {
        val u = available ?: return@launch
        if (Build.VERSION.SDK_INT >= 26 && !context.packageManager.canRequestPackageInstalls()) {
            say("Allow LL Studio to install its updates, then tap Update again.", false)
            context.startActivity(
                Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            return@launch
        }
        downloading = true
        progress = 0f
        val file = runCatching { withContext(Dispatchers.IO) { download(u) } }
        downloading = false
        outcome(if (file.isSuccess) "downloaded" else "failed")
        file.onFailure { say(it.message ?: "The update did not download. Try again later.", true) }.onSuccess { apk ->
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", apk)
            context.startActivity(
                Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        }
    }

    private fun download(u: AppUpdate): File {
        require(u.url.startsWith("https://")) { "The update address is not secure" }
        val dir = File(context.cacheDir, "updates").apply { deleteRecursively(); mkdirs() }
        val out = File(dir, "LL-Studio-${u.version}.apk")
        val digest = MessageDigest.getInstance("SHA-256")
        val c = (URL(u.url).openConnection() as HttpURLConnection).apply { connectTimeout = 15_000; readTimeout = 60_000 }
        try {
            if (c.responseCode != 200) error("The update did not download (${c.responseCode}). Try again later.")
            val total = if (u.size > 0) u.size else c.contentLengthLong
            var done = 0L
            c.inputStream.use { input ->
                out.outputStream().use { output ->
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        output.write(buf, 0, n)
                        digest.update(buf, 0, n)
                        done += n
                        if (total > 0) progress = (done.toFloat() / total).coerceIn(0f, 1f)
                    }
                }
            }
        } finally {
            c.disconnect()
        }
        val hex = digest.digest().joinToString("") { "%02x".format(it) }
        if (!hex.equals(u.sha256.trim(), ignoreCase = true)) {
            out.delete()
            error("The update did not download correctly. Try again later.")
        }
        return out
    }

    companion object {
        /** "0.10.0" is newer than "0.9.3". */
        fun newer(current: String, candidate: String): Boolean {
            fun parts(v: String) = v.trim().removePrefix("v").split('.', '-', '+').take(3).map { it.toIntOrNull() ?: 0 }
            val a = parts(current)
            val b = parts(candidate)
            for (i in 0 until maxOf(a.size, b.size)) {
                val x = a.getOrElse(i) { 0 }
                val y = b.getOrElse(i) { 0 }
                if (x != y) return y > x
            }
            return false
        }
    }
}
