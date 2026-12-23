package com.lumevo.labelstudio.core

import java.net.HttpURLConnection
import java.net.URL

/** HTTP for the engine's cloud sync, called from Rust over JNI. Failures throw. */
object Net {
    private fun open(url: String): HttpURLConnection = (URL(url).openConnection() as HttpURLConnection).apply {
        connectTimeout = 15_000
        readTimeout = 60_000
    }

    private fun read(c: HttpURLConnection): ByteArray = try {
        // Error replies carry a JSON body the engine reads for the reason. Read to its end the
        // connection stays open for the next request.
        (if (c.responseCode < 400) c.inputStream else c.errorStream ?: c.inputStream).use { it.readBytes() }
    } catch (e: Exception) {
        c.disconnect()
        throw e
    }

    @JvmStatic
    fun post(url: String, contentType: String, body: ByteArray): ByteArray {
        val c = open(url)
        c.requestMethod = "POST"
        c.doOutput = true
        c.setRequestProperty("Content-Type", contentType)
        c.setFixedLengthStreamingMode(body.size)
        c.outputStream.use { it.write(body) }
        return read(c)
    }

    @JvmStatic
    fun get(url: String): ByteArray = read(open(url))
}
