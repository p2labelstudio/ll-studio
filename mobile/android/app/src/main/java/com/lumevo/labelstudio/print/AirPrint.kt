package com.lumevo.labelstudio.print

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.atomic.AtomicBoolean

/** An AirPrint / IPP printer announced on the Wi-Fi network. */
data class IppFound(val name: String, val uri: String)

/** AirPrint / IPP Everywhere printers on the network (Bonjour `_ipp._tcp`). */
object AirPrint {
    fun discover(context: Context): Flow<IppFound> = callbackFlow {
        val nsd = context.getSystemService(Context.NSD_SERVICE) as NsdManager
        // Android resolves one service at a time: queue them.
        val queue = ConcurrentLinkedQueue<NsdServiceInfo>()
        val resolving = AtomicBoolean(false)
        fun next() {
            if (!resolving.compareAndSet(false, true)) return
            val info = queue.poll() ?: run { resolving.set(false); return }
            @Suppress("DEPRECATION")
            nsd.resolveService(info, object : NsdManager.ResolveListener {
                override fun onResolveFailed(s: NsdServiceInfo, code: Int) {
                    resolving.set(false)
                    next()
                }

                override fun onServiceResolved(s: NsdServiceInfo) {
                    @Suppress("DEPRECATION")
                    val host = s.host?.hostAddress
                    if (host != null) {
                        val rp = s.attributes["rp"]?.let { String(it) }?.trimStart('/') ?: "ipp/print"
                        val ty = s.attributes["ty"]?.let { String(it) }
                        val h = if (host.contains(':')) "[$host]" else host
                        trySend(IppFound(ty ?: s.serviceName, "ipp://$h:${s.port}/$rp"))
                    }
                    resolving.set(false)
                    next()
                }
            })
        }
        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(type: String) {}
            override fun onDiscoveryStopped(type: String) {}
            override fun onStartDiscoveryFailed(type: String, code: Int) {
                close(IllegalStateException("Network discovery failed ($code)"))
            }
            override fun onStopDiscoveryFailed(type: String, code: Int) {}
            override fun onServiceLost(info: NsdServiceInfo) {}
            override fun onServiceFound(info: NsdServiceInfo) {
                queue.add(info)
                next()
            }
        }
        nsd.discoverServices("_ipp._tcp.", NsdManager.PROTOCOL_DNS_SD, listener)
        awaitClose { runCatching { nsd.stopServiceDiscovery(listener) } }
    }
}
