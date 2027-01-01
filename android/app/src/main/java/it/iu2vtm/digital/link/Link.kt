package it.iu2vtm.digital.link

import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull

/** The radio said no, and why ([why] is the radio's own words, in English; empty for a bare status). */
class Refusal(val status: Int, val why: String) : Exception("status $status $why")

/** One question at a time, each with its answer. */
class Link(private val t: Transport) {
    private val one = Mutex()
    private var seq = 0
    private val buf = java.io.ByteArrayOutputStream()
    private val frames = ArrayDeque<Wire.Frame>()

    /** The answer's payload after its status. Asks again while the radio's store is busy. */
    suspend fun ask(type: Int, payload: ByteArray = ByteArray(0), timeoutMs: Long = 4000, tries: Int = 1): ByteArray = one.withLock {
        var left = tries
        var busy = 0
        while (true) {
            val a = once(type, payload, timeoutMs)
            when {
                a == null -> if (--left <= 0) throw LinkError(LinkError.Kind.NO_ANSWER)
                a.isEmpty() -> throw LinkError(LinkError.Kind.WRONG_DEVICE)
                a.u8(0) == OK -> return a.copyOfRange(1, a.size)
                a.u8(0) == BAD_FRAME -> if (--left <= 0) throw Refusal(BAD_FRAME, "")
                a.u8(0) == BUSY && type != Wire.AUTH && busy < 10 -> {
                    busy++
                    delay(150)
                }
                else -> throw Refusal(a.u8(0), String(a, 1, a.size - 1, Charsets.US_ASCII))
            }
        }
        @Suppress("UNREACHABLE_CODE")
        error("")
    }

    private suspend fun once(type: Int, payload: ByteArray, timeoutMs: Long): ByteArray? {
        seq = (seq + 1) and 0xFF
        val mine = seq
        t.write(Wire.build(type, mine, payload))
        return withTimeoutOrNull(timeoutMs) {
            while (true) {
                val f = next()
                // events and late answers to an earlier question go by
                if (f.type == type or Wire.ANSWER && f.seq == mine) return@withTimeoutOrNull f.payload
            }
            @Suppress("UNREACHABLE_CODE")
            null
        }
    }

    private suspend fun next(): Wire.Frame {
        while (true) {
            frames.removeFirstOrNull()?.let { return it }
            val got = t.incoming.receiveCatching().getOrNull() ?: throw LinkError(LinkError.Kind.LOST)
            for (b in got) {
                if (b.toInt() != 0) {
                    if (buf.size() < 600) buf.write(b.toInt())
                    continue
                }
                Wire.parse(buf.toByteArray())?.let { frames.addLast(it) }
                buf.reset()
            }
        }
    }

    companion object {
        const val OK = 0
        const val BAD_FRAME = 1
        const val UNKNOWN_TYPE = 2
        const val REFUSED = 4
        const val NOT_AUTHORISED = 5
        const val BUSY = 7
        const val INVALID = 9
    }
}
