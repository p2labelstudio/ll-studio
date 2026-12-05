package com.lumevo.labelstudio.print

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.Context
import android.os.Build
import android.os.ParcelUuid
import android.util.Log
import android.bluetooth.BluetoothGattDescriptor
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull
import java.util.UUID

data class Found(
    val address: String,
    val name: String?,
    val rssi: Int,
    /** Advertises a service that label/receipt printers use. */
    val printerLike: Boolean,
)

/**
 * Bluetooth LE printers. These are found by scanning and connected directly: no system
 * pairing is needed (most BLE label printers never appear in Android's paired list).
 */
@SuppressLint("MissingPermission")
object Ble {
    /** (service, write characteristic) pairs used by common printer modules. */
    private val KNOWN = listOf(
        // Dothantech (WePrint, Detonger), Xprinter, Gprinter… Dothantech printers also
        // advertise E7810A71 but take print data only here.
        "0000ff00-0000-1000-8000-00805f9b34fb" to "0000ff02-0000-1000-8000-00805f9b34fb",
        "49535343-fe7d-4ae5-8fa9-9fafd205e455" to "49535343-8841-43f4-a8d4-ecbe34729bb3", // Microchip ISSC
        "000018f0-0000-1000-8000-00805f9b34fb" to "00002af1-0000-1000-8000-00805f9b34fb", // ESC/POS modules
        "e7810a71-73ae-499d-8c15-faa9aef0c3f2" to "bef8d6c9-9c21-4c9e-b632-bd58c1009f9f", // many thermal printers
        "6e400001-b5a3-f393-e0a9-e50e24dcca9e" to "6e400002-b5a3-f393-e0a9-e50e24dcca9e", // Nordic UART
        "0000ffe0-0000-1000-8000-00805f9b34fb" to "0000ffe1-0000-1000-8000-00805f9b34fb", // HM-10 style
        "0000fee7-0000-1000-8000-00805f9b34fb" to "0000fec7-0000-1000-8000-00805f9b34fb",
    ).map { (s, c) -> UUID.fromString(s) to UUID.fromString(c) }
    private val GENERIC = setOf("1800", "1801", "180a", "180f").map {
        UUID.fromString("0000$it-0000-1000-8000-00805f9b34fb")
    }.toSet()

    fun adapter(context: Context) =
        (context.getSystemService(Context.BLUETOOTH_SERVICE) as BluetoothManager).adapter

    /** Nearby BLE devices, updated as advertisements arrive. Collect to scan. */
    fun scan(context: Context): Flow<Found> = callbackFlow {
        val scanner = adapter(context)?.bluetoothLeScanner
        if (scanner == null) {
            close(IllegalStateException("Bluetooth is off"))
            return@callbackFlow
        }
        val callback = object : ScanCallback() {
            override fun onScanResult(type: Int, r: ScanResult) {
                val uuids = r.scanRecord?.serviceUuids.orEmpty().map(ParcelUuid::getUuid)
                trySend(
                    Found(
                        address = r.device.address,
                        name = r.scanRecord?.deviceName ?: r.device.name,
                        rssi = r.rssi,
                        printerLike = uuids.any { u -> KNOWN.any { it.first == u } },
                    ),
                )
            }

            override fun onScanFailed(errorCode: Int) {
                close(IllegalStateException("Bluetooth scan failed ($errorCode)"))
            }
        }
        val settings = ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build()
        scanner.startScan(null, settings, callback)
        awaitClose { runCatching { scanner.stopScan(callback) } }
    }

    /** An open GATT connection to one printer, kept between jobs for fast reprints. */
    class Connection(private val gatt: BluetoothGatt, private val callback: Callback) : Transport {
        lateinit var target: BluetoothGattCharacteristic
        /** The printer's services and characteristics, for the Inspect screen. */
        var description = ""
        var mtu = 23
        /** Pace writes the way Dothantech printers need (set for that language). */
        var paced = false
        val address: String get() = gatt.device.address
        val connected get() = callback.connected
        override val alive get() = callback.connected

        override suspend fun send(bytes: ByteArray, safe: Boolean, progress: (Float) -> Unit) {
            val noResponse = !safe &&
                target.properties and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE != 0
            val type = if (noResponse) {
                BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
            } else {
                BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT
            }
            // Safe mode uses small packets; many printer modules buffer only ~20 bytes.
            // Dothantech printers take at most 180 bytes per write with a pause after each
            // (WePrint's defaults); without the pause they drop the job silently.
            val chunk = when {
                safe -> 20
                paced -> (mtu - 3).coerceIn(20, 180)
                else -> (mtu - 3).coerceIn(20, 509)
            }
            Log.i(TAG, "sending ${bytes.size} bytes in ${chunk}-byte writes${if (paced) ", paced" else ""}")
            // Credit flow control (Dothantech): the printer grants packets on FF03.
            var credits = target.service.getCharacteristic(CREDITS) != null
            if (credits && !callback.creditSeen) {
                withTimeoutOrNull(1_500) { while (!callback.creditSeen) delay(10) }
                credits = callback.creditSeen
                Log.i(TAG, "credit flow control: $credits (${callback.credits.get()})")
            }
            var sent = 0
            while (sent < bytes.size) {
                if (!callback.connected) error("The printer disconnected")
                if (credits) {
                    withTimeoutOrNull(15_000) { while (callback.credits.get() <= 0) delay(2) }
                        ?: error("The printer stopped accepting data")
                    callback.credits.decrementAndGet()
                }
                val end = minOf(sent + chunk, bytes.size)
                val part = bytes.copyOfRange(sent, end)
                val done = CompletableDeferred<Int>()
                callback.writeDone = done
                var started = false
                repeat(50) {
                    if (started) return@repeat
                    started = if (Build.VERSION.SDK_INT >= 33) {
                        gatt.writeCharacteristic(target, part, type) == BluetoothGatt.GATT_SUCCESS
                    } else {
                        @Suppress("DEPRECATION")
                        target.writeType = type
                        @Suppress("DEPRECATION")
                        target.value = part
                        @Suppress("DEPRECATION")
                        gatt.writeCharacteristic(target)
                    }
                    if (!started) delay(10) // the stack is busy; try again shortly
                }
                if (!started) error("The printer is not accepting data")
                val status = withTimeout(10_000) { done.await() }
                if (status != BluetoothGatt.GATT_SUCCESS) {
                    Log.w(TAG, "write failed status=$status at $sent/${bytes.size}")
                    error("Bluetooth write failed ($status)")
                }
                if (safe) delay(8) else if (paced) delay(15)
                sent = end
                progress(sent.toFloat() / bytes.size)
            }
        }

        override fun close() {
            runCatching { gatt.disconnect() }
            runCatching { gatt.close() }
        }

        /**
         * Asks a Dothantech printer for a value (`1F cmd 00 chk`) and returns the data of
         * its answer, or null when it does not answer.
         */
        suspend fun query(cmd: Int, vararg data: Int): ByteArray? {
            while (callback.replies.tryReceive().isSuccess) Unit
            val body = byteArrayOf(cmd.toByte(), data.size.toByte()) + ByteArray(data.size) { data[it].toByte() }
            val sum = body.fold(0) { a, b -> a + (b.toInt() and 0xFF) }
            val packet = byteArrayOf(0x1F) + body + byteArrayOf(sum.inv().toByte())
            runCatching { send(packet, false) {} }.onFailure { return null }
            val buffer = java.io.ByteArrayOutputStream()
            return withTimeoutOrNull(1_500) {
                while (true) {
                    buffer.write(callback.replies.receive())
                    parse(buffer.toByteArray(), cmd)?.let { return@withTimeoutOrNull it }
                }
                @Suppress("UNREACHABLE_CODE") null
            }
        }

        private fun parse(b: ByteArray, cmd: Int): ByteArray? {
            var i = 0
            while (i + 3 < b.size) {
                if (b[i] != 0x1F.toByte()) { i++; continue }
                val c = b[i + 1].toInt() and 0xFF
                var len = b[i + 2].toInt() and 0xFF
                var at = i + 3
                if (len >= 192) {
                    if (at >= b.size) return null
                    len = ((len and 0x3F) shl 8) or (b[at].toInt() and 0xFF)
                    at++
                }
                if (at + len >= b.size) return null
                if (c == cmd) return b.copyOfRange(at, at + len)
                i = at + len + 1
            }
            return null
        }

        /**
         * Print-head width in dots, resolution and number of darkness levels, if the
         * printer reports them.
         */
        suspend fun headInfo(): Triple<Int, Int, Int>? {
            // One byte or big-endian two; the width answer may carry more fields after.
            fun num(d: ByteArray?) = when {
                d == null || d.isEmpty() -> null
                d.size == 1 -> d[0].toInt() and 0xFF
                else -> ((d[0].toInt() and 0xFF) shl 8) or (d[1].toInt() and 0xFF)
            }
            val width = num(query(0x72)) ?: return null
            val dpi = num(query(0x71))?.takeIf { it in 100..1200 } ?: 203
            // Darkness answer: [current level, number of levels].
            val density = query(0x43)
            val levels = density?.getOrNull(1)?.toInt()?.and(0xFF)?.takeIf { it in 2..32 } ?: 15
            Log.i(TAG, "head $width dots at $dpi dpi, darkness ${density?.getOrNull(0)?.toInt()?.and(0xFF)} of $levels")
            // Printer feature flags (alignment, 180° turn), for diagnosis.
            Log.i(TAG, "flags 0x84: ${query(0x84, 1)?.toHex()}")
            return Triple(width, dpi, levels)
        }
    }

    class Callback : BluetoothGattCallback() {
        @Volatile var connected = false
        var ready = CompletableDeferred<Unit>()
        var mtuDone = CompletableDeferred<Int>()
        var servicesDone = CompletableDeferred<Int>()
        @Volatile var writeDone: CompletableDeferred<Int>? = null
        @Volatile var descriptorDone: CompletableDeferred<Int>? = null
        val credits = java.util.concurrent.atomic.AtomicInteger(0)
        @Volatile var creditSeen = false
        val replies = kotlinx.coroutines.channels.Channel<ByteArray>(kotlinx.coroutines.channels.Channel.UNLIMITED)

        fun received(c: BluetoothGattCharacteristic, value: ByteArray) {
            Log.i(TAG, "notify ${c.uuid}: ${value.toHex()}")
            if (c.uuid == CREDITS) {
                // [1, n]: n more packets may be sent.
                if (value.size >= 2 && value[0] == 1.toByte()) {
                    credits.addAndGet(value[1].toInt() and 0xFF)
                    creditSeen = true
                }
            } else {
                replies.trySend(value)
            }
        }

        override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, newState: Int) {
            if (newState == BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS) {
                connected = true
                ready.complete(Unit)
            } else {
                val was = connected
                connected = false
                // Switched off or out of range while kept open: say so (our own close
                // has already let go of it, so this does nothing then).
                if (was) Spooler.dropped(gatt.device.address)
                val why = IllegalStateException(
                    if (status == 133) "Could not connect. Is the printer on and close by?" else "Disconnected ($status)",
                )
                ready.completeExceptionally(why)
                mtuDone.completeExceptionally(why)
                servicesDone.completeExceptionally(why)
                writeDone?.completeExceptionally(why)
            }
        }

        override fun onMtuChanged(gatt: BluetoothGatt, mtu: Int, status: Int) {
            mtuDone.complete(if (status == BluetoothGatt.GATT_SUCCESS) mtu else 23)
        }

        override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) {
            servicesDone.complete(status)
        }

        override fun onCharacteristicWrite(gatt: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) {
            writeDone?.complete(status)
        }

        override fun onDescriptorWrite(gatt: BluetoothGatt, d: BluetoothGattDescriptor, status: Int) {
            descriptorDone?.complete(status)
        }

        @Deprecated("Android 12 and older")
        override fun onCharacteristicChanged(gatt: BluetoothGatt, c: BluetoothGattCharacteristic) {
            @Suppress("DEPRECATION")
            c.value?.let { received(c, it.copyOf()) }
        }

        override fun onCharacteristicChanged(gatt: BluetoothGatt, c: BluetoothGattCharacteristic, value: ByteArray) {
            received(c, value)
        }
    }

    suspend fun connect(context: Context, address: String): Connection {
        val device: BluetoothDevice = adapter(context)?.getRemoteDevice(address)
            ?: error("Bluetooth is off")
        val callback = Callback()
        val gatt = device.connectGatt(context, false, callback, BluetoothDevice.TRANSPORT_LE)
            ?: error("Could not connect")
        val connection = Connection(gatt, callback)
        try {
            Log.i(TAG, "connecting $address")
            withTimeout(15_000) { callback.ready.await() }
            // Android runs one GATT operation at a time and some printer modules drop
            // requests made right after connecting: let the link settle, discover the
            // services first (retrying), and only then ask for a larger MTU.
            delay(600)
            var found = false
            for (attempt in 1..4) {
                callback.servicesDone = CompletableDeferred()
                if (!gatt.discoverServices()) {
                    delay(500)
                    continue
                }
                val status = withTimeoutOrNull(6_000) { callback.servicesDone.await() }
                if (status == BluetoothGatt.GATT_SUCCESS && gatt.services.isNotEmpty()) {
                    found = true
                    break
                }
                Log.w(TAG, "service discovery attempt $attempt: $status, ${gatt.services.size} services")
                // No answer: a stale cached table can stall discovery, so drop it. An
                // empty answer: the printer is still starting its services; wait.
                if (status == null) runCatching { gatt.javaClass.getMethod("refresh").invoke(gatt) }
                delay(1_000)
            }
            if (!found) error("Could not read the printer's services. Turn the printer off and on, then try again.")
            gatt.requestConnectionPriority(BluetoothGatt.CONNECTION_PRIORITY_HIGH)
            callback.mtuDone = CompletableDeferred()
            if (gatt.requestMtu(247)) {
                connection.mtu = withTimeoutOrNull(3_000) { callback.mtuDone.await() } ?: 23
            }
            connection.description = describe(gatt, connection.mtu)
            Log.i(TAG, connection.description)
            connection.target = pickCharacteristic(gatt) ?: error("This device has no printer data channel")
            Log.i(TAG, "data channel ${connection.target.uuid} in ${connection.target.service.uuid}, mtu ${connection.mtu}")
            subscribe(gatt, callback, connection.target.service)
            return connection
        } catch (e: Throwable) {
            connection.close()
            throw e
        }
    }

    const val TAG = "LabelStudioBle"
    val DOTHAN: UUID = UUID.fromString("0000ff00-0000-1000-8000-00805f9b34fb")
    val CREDITS: UUID = UUID.fromString("0000ff03-0000-1000-8000-00805f9b34fb")

    private fun ByteArray.toHex() = joinToString("") { "%02x".format(it) }

    private fun props(p: Int) = buildList {
        if (p and BluetoothGattCharacteristic.PROPERTY_READ != 0) add("read")
        if (p and BluetoothGattCharacteristic.PROPERTY_WRITE != 0) add("write")
        if (p and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE != 0) add("write-no-response")
        if (p and BluetoothGattCharacteristic.PROPERTY_NOTIFY != 0) add("notify")
        if (p and BluetoothGattCharacteristic.PROPERTY_INDICATE != 0) add("indicate")
    }.joinToString(", ")

    private fun short(u: UUID): String {
        val s = u.toString()
        return if (s.endsWith("-0000-1000-8000-00805f9b34fb")) s.substring(4, 8) else s
    }

    fun describe(gatt: BluetoothGatt, mtu: Int): String = buildString {
        appendLine("MTU $mtu")
        gatt.services.forEach { svc ->
            appendLine("Service ${short(svc.uuid)}")
            svc.characteristics.forEach { c -> appendLine("  ${short(c.uuid)}  ${props(c.properties)}") }
        }
    }

    /**
     * Turns on notifications in the data channel's service. Some printers ignore data
     * until the app listens to their status channel.
     */
    private suspend fun subscribe(gatt: BluetoothGatt, callback: Callback, service: android.bluetooth.BluetoothGattService) {
        val cccd = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")
        for (c in service.characteristics) {
            val notify = c.properties and BluetoothGattCharacteristic.PROPERTY_NOTIFY != 0
            val indicate = c.properties and BluetoothGattCharacteristic.PROPERTY_INDICATE != 0
            if (!notify && !indicate) continue
            gatt.setCharacteristicNotification(c, true)
            val d = c.getDescriptor(cccd) ?: continue
            val value = if (notify) BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE else BluetoothGattDescriptor.ENABLE_INDICATION_VALUE
            val done = CompletableDeferred<Int>()
            callback.descriptorDone = done
            val started = if (Build.VERSION.SDK_INT >= 33) {
                gatt.writeDescriptor(d, value) == BluetoothGatt.GATT_SUCCESS
            } else {
                @Suppress("DEPRECATION")
                d.value = value
                @Suppress("DEPRECATION")
                gatt.writeDescriptor(d)
            }
            if (started) runCatching { withTimeout(3_000) { done.await() } }
            Log.i(TAG, "notifications on ${c.uuid}: $started")
        }
    }

    /** Connects and lists the printer's services and characteristics. */
    suspend fun inspect(context: Context, address: String, dothan: Boolean): String {
        val c = connect(context, address)
        return try {
            val head = if (!dothan) "" else c.headInfo()?.let { (w, d, _) -> "\nPrint head: $w dots at $d dpi (%.1f mm)".format(w * 25.4 / d) } ?: "\nPrint head: no answer"
            c.description + "\nData channel: ${short(c.target.uuid)}" + head
        } finally {
            c.close()
        }
    }

    private fun pickCharacteristic(gatt: BluetoothGatt): BluetoothGattCharacteristic? {
        for ((service, char) in KNOWN) {
            gatt.getService(service)?.getCharacteristic(char)?.let { return it }
        }
        val writable = BluetoothGattCharacteristic.PROPERTY_WRITE or BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE
        val candidates = gatt.services.filter { it.uuid !in GENERIC }.flatMap { it.characteristics }
            .filter { it.properties and writable != 0 }
        return candidates.firstOrNull { it.properties and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE != 0 }
            ?: candidates.firstOrNull()
    }
}
