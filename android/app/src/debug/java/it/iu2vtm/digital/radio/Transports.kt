package it.iu2vtm.digital.radio

import android.content.Context
import it.iu2vtm.digital.link.BleTransport
import it.iu2vtm.digital.link.LinkError
import it.iu2vtm.digital.link.Transport
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.withContext
import java.net.InetSocketAddress
import java.net.Socket
import kotlin.concurrent.thread

/** The simulated radio on the PC, from the emulator; only in the debug build. */
const val SIMULATOR = "tcp:10.0.2.2:7300"

fun transportFor(c: Context, address: String): Transport = if (address.startsWith("tcp:")) TcpTransport(address) else BleTransport(c, address)

private class TcpTransport(private val spec: String) : Transport {
    override val incoming = Channel<ByteArray>(Channel.UNLIMITED)
    private val s = Socket()

    override suspend fun open() = withContext(Dispatchers.IO) {
        val (_, host, port) = spec.split(':')
        try {
            s.connect(InetSocketAddress(host, port.toInt()), 5_000)
        } catch (_: java.io.IOException) {
            throw LinkError(LinkError.Kind.NOT_FOUND)
        }
        thread {
            val b = ByteArray(512)
            runCatching {
                while (true) {
                    val n = s.getInputStream().read(b)
                    if (n < 0) break
                    incoming.trySend(b.copyOf(n))
                }
            }
            incoming.close()
        }
        Unit
    }

    override suspend fun write(b: ByteArray) = withContext(Dispatchers.IO) {
        try {
            s.getOutputStream().write(b)
        } catch (_: java.io.IOException) {
            throw LinkError(LinkError.Kind.LOST)
        }
    }

    override fun close() {
        runCatching { s.close() }
        incoming.close()
    }
}
