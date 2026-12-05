package com.lumevo.labelstudio.print

import android.annotation.SuppressLint
import android.bluetooth.BluetoothSocket
import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.net.InetSocketAddress
import java.net.Socket
import java.util.UUID

/** A way of getting print-job bytes to a printer. */
interface Transport {
    suspend fun send(bytes: ByteArray, safe: Boolean, progress: (Float) -> Unit)
    fun close()
    /** False once the link dropped (printer off, out of range, Bluetooth off). */
    val alive: Boolean get() = true
}

/** Paired (classic) Bluetooth printers: the serial port profile. */
@SuppressLint("MissingPermission")
private class Classic(private val socket: BluetoothSocket) : Transport {
    @Volatile var gone = false
    override val alive get() = !gone && socket.isConnected

    override suspend fun send(bytes: ByteArray, safe: Boolean, progress: (Float) -> Unit) = withContext(Dispatchers.IO) {
        val out = socket.outputStream
        val chunk = if (safe) 256 else 4096
        var sent = 0
        while (sent < bytes.size) {
            val end = minOf(sent + chunk, bytes.size)
            out.write(bytes, sent, end - sent)
            out.flush()
            if (safe) delay(15)
            sent = end
            progress(sent.toFloat() / bytes.size)
        }
    }

    override fun close() {
        runCatching { socket.close() }
    }

    companion object {
        private val SPP = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")

        suspend fun connect(context: Context, address: String): Classic = withContext(Dispatchers.IO) {
            val adapter = Ble.adapter(context) ?: error("Bluetooth is off")
            adapter.cancelDiscovery()
            val device = adapter.getRemoteDevice(address)
            val socket = runCatching {
                device.createRfcommSocketToServiceRecord(SPP).also { it.connect() }
            }.recoverCatching {
                device.createInsecureRfcommSocketToServiceRecord(SPP).also { it.connect() }
            }.getOrElse { throw IllegalStateException("Could not connect to ${device.name ?: address}. Is it on and paired?") }
            Classic(socket)
        }
    }
}

/** Network printers: raw TCP, usually port 9100. */
private class Tcp(private val socket: Socket) : Transport {
    override suspend fun send(bytes: ByteArray, safe: Boolean, progress: (Float) -> Unit) = withContext(Dispatchers.IO) {
        val out = socket.getOutputStream()
        var sent = 0
        while (sent < bytes.size) {
            val end = minOf(sent + 16384, bytes.size)
            out.write(bytes, sent, end - sent)
            sent = end
            progress(sent.toFloat() / bytes.size)
        }
        out.flush()
    }

    override fun close() {
        runCatching { socket.close() }
    }

    companion object {
        suspend fun connect(address: String): Tcp = withContext(Dispatchers.IO) {
            val host = address.substringBefore(':').trim()
            val port = address.substringAfter(':', "9100").trim().toIntOrNull() ?: 9100
            val socket = Socket()
            runCatching { socket.connect(InetSocketAddress(host, port), 5000) }
                .getOrElse { throw IllegalStateException("No printer answered at $host:$port") }
            Tcp(socket)
        }
    }
}

/**
 * Sends jobs and keeps the last connection open, so printing labels one by one does
 * not reconnect every time.
 */
object Spooler {
    private val lock = Mutex()
    @Volatile private var open: Pair<String, Transport>? = null

    /**
     * Told when the kept-open link changes: `linked` is the address now connected (null
     * when none); `dropped` the address whose link went down on its own.
     */
    @Volatile var onChange: ((linked: String?, dropped: String?) -> Unit)? = null

    /** The address the kept-open connection reaches, while it is up. */
    val linked: String? get() = open?.takeIf { it.second.alive }?.first?.substringAfter(':')

    /** A Bluetooth printer's link went down by itself (Ble callback, or the system said so). */
    fun dropped(address: String) {
        val o = open ?: return
        if (!o.first.endsWith(":$address", ignoreCase = true)) return
        open = null
        (o.second as? Classic)?.gone = true
        o.second.close()
        onChange?.invoke(null, address)
    }

    /** Bluetooth was switched off: every link is gone. */
    fun bluetoothOff() {
        val o = open ?: return
        if (o.first.startsWith("${Link.Ble}:") || o.first.startsWith("${Link.Classic}:")) dropped(o.first.substringAfter(':'))
    }

    /** Opens the link now (to check the printer is there) without printing. */
    suspend fun connect(context: Context, printer: Printer) = lock.withLock { connection(context, printer); Unit }

    /** The kept-open connection to `printer`, opening it if needed. */
    private suspend fun connection(context: Context, printer: Printer): Transport {
        val key = "${printer.link}:${printer.address}"
        open?.let { (k, t) ->
            if (k == key && t.alive) return t
            open = null
            t.close()
            onChange?.invoke(null, null)
        }
        val t: Transport = when (printer.link) {
            Link.Ble -> Ble.connect(context, printer.address)
            Link.Classic -> Classic.connect(context, printer.address)
            Link.Tcp -> Tcp.connect(printer.address)
            Link.Usb -> UsbPrinters.connect(context, printer.address)
            Link.Ipp -> error("AirPrint printers are printed to directly")
            Link.Remote -> error("That printer belongs to another device")
        }
        if (printer.link != Link.Tcp) {
            open = key to t
            onChange?.invoke(printer.address, null)
        }
        return t
    }

    /** Print-head width (dots) and dpi reported by a Bluetooth LE Dothantech printer. */
    suspend fun headInfo(context: Context, printer: Printer): Triple<Int, Int, Int>? = lock.withLock {
        if (printer.link != Link.Ble) return@withLock null
        (connection(context, printer) as? Ble.Connection)?.headInfo()
    }

    suspend fun send(context: Context, printer: Printer, bytes: ByteArray, progress: (Float) -> Unit) = lock.withLock {
        suspend fun connection() = connection(context, printer).also {
            (it as? Ble.Connection)?.paced = printer.language.paced
        }
        val t = connection()
        var started = false
        try {
            t.send(bytes, printer.safeMode) {
                started = true
                progress(it)
            }
        } catch (e: Throwable) {
            open = null
            t.close()
            onChange?.invoke(null, null)
            // A stale kept-open connection fails before anything is sent: reconnect once.
            // Never resend after data went out, which could print the label twice.
            if (started || printer.link == Link.Tcp) throw e
            connection().send(bytes, printer.safeMode, progress)
        } finally {
            if (printer.link == Link.Tcp) t.close()
        }
    }

    fun closeAll() {
        val o = open
        open = null
        o?.second?.close()
        if (o != null) onChange?.invoke(null, null)
    }
}
