package com.lumevo.labelstudio.print

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import android.os.Build
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/**
 * USB printers on an OTG cable, driven directly by the app (Android's USB host API): no
 * driver, any printer with a bulk OUT endpoint, printer-class devices first.
 */
object UsbPrinters {
    private const val ACTION = "com.lumevo.labelstudio.USB_PERMISSION"

    data class Device(val name: String, val address: String, val printerClass: Boolean, val device: UsbDevice)

    private fun manager(context: Context) = context.getSystemService(Context.USB_SERVICE) as UsbManager

    private fun address(d: UsbDevice) = "%04x:%04x".format(d.vendorId, d.productId)

    /** The interface and bulk OUT endpoint to send print data to. */
    private fun output(d: UsbDevice): Pair<UsbInterface, UsbEndpoint>? {
        val interfaces = (0 until d.interfaceCount).map { d.getInterface(it) }
            .sortedBy { if (it.interfaceClass == UsbConstants.USB_CLASS_PRINTER) 0 else 1 }
        for (i in interfaces) {
            for (e in 0 until i.endpointCount) {
                val ep = i.getEndpoint(e)
                if (ep.type == UsbConstants.USB_ENDPOINT_XFER_BULK && ep.direction == UsbConstants.USB_DIR_OUT) return i to ep
            }
        }
        return null
    }

    fun list(context: Context): List<Device> = manager(context).deviceList.values.mapNotNull { d ->
        val (iface, _) = output(d) ?: return@mapNotNull null
        val printer = iface.interfaceClass == UsbConstants.USB_CLASS_PRINTER
        val name = listOfNotNull(d.manufacturerName?.trim(), d.productName?.trim()).joinToString(" ").ifBlank { "USB device ${address(d)}" }
        Device(name, address(d), printer, d)
    }.sortedBy { !it.printerClass }

    /** Asks the user (once) to let the app use the device. */
    suspend fun permission(context: Context, device: UsbDevice): Boolean {
        val m = manager(context)
        if (m.hasPermission(device)) return true
        val result = CompletableDeferred<Boolean>()
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(c: Context, intent: Intent) {
                if (intent.action == ACTION) result.complete(intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false))
            }
        }
        val filter = IntentFilter(ACTION)
        if (Build.VERSION.SDK_INT >= 33) context.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
        else context.registerReceiver(receiver, filter)
        try {
            val flags = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
            val intent = PendingIntent.getBroadcast(context, 0, Intent(ACTION).setPackage(context.packageName), flags)
            m.requestPermission(device, intent)
            return withTimeoutOrNull(60_000) { result.await() } ?: false
        } finally {
            runCatching { context.unregisterReceiver(receiver) }
        }
    }

    suspend fun connect(context: Context, address: String): Transport {
        val d = list(context).firstOrNull { it.address == address }?.device
            ?: error("The USB printer is not connected. Plug it in with an OTG cable.")
        if (!permission(context, d)) error("USB permission was not given")
        val (iface, ep) = output(d) ?: error("This USB device has no print channel")
        val conn = manager(context).openDevice(d) ?: error("Could not open the USB printer")
        if (!conn.claimInterface(iface, true)) {
            conn.close()
            error("The USB printer is busy")
        }
        return UsbLink(conn, iface, ep)
    }
}

private class UsbLink(
    private val conn: UsbDeviceConnection,
    private val iface: UsbInterface,
    private val ep: UsbEndpoint,
) : Transport {
    override suspend fun send(bytes: ByteArray, safe: Boolean, progress: (Float) -> Unit) = withContext(Dispatchers.IO) {
        val chunk = if (safe) 512 else 16384
        var sent = 0
        while (sent < bytes.size) {
            val n = minOf(chunk, bytes.size - sent)
            val wrote = conn.bulkTransfer(ep, bytes, sent, n, 10_000)
            if (wrote <= 0) error("USB write failed")
            sent += wrote
            progress(sent.toFloat() / bytes.size)
        }
    }

    override fun close() {
        runCatching { conn.releaseInterface(iface) }
        runCatching { conn.close() }
    }
}
