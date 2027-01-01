package it.iu2vtm.digital.link

/** `FT8`'s ops (the firmware's `link::ft8`). */
object Ft8Op {
    const val READ = 0
    const val OPEN = 1
    const val ANSWER = 2
    const val CQ = 3
    const val AUTO = 4
    const val STOP = 5
    const val KEEP = 0xFF

    fun read(from: Long) = byteArrayOf(READ.toByte()) + le32(from)
    fun open(band: Int, ft4: Boolean?) = byteArrayOf(OPEN.toByte(), band.toByte(), (when (ft4) { null -> KEEP; true -> 1; false -> 0 }).toByte())
    fun answer(row: Long) = byteArrayOf(ANSWER.toByte()) + le32(row)
    fun cqSoon() = byteArrayOf(CQ.toByte(), 3)
    fun auto(level: Int) = byteArrayOf(AUTO.toByte(), level.toByte())
    fun stop() = byteArrayOf(STOP.toByte())
}

enum class Ended { NOTHING, PHONE_LOST, SESSION, AT_THE_RADIO }

/** How the radio's FT8 stands. */
data class Ft8Head(
    val flags: Int = 0,
    val band: Int = 0,
    val ft4: Boolean = false,
    val auto: Int = 0,
    val cq: Int = 0,
    val cqLeft: Int = 0,
    val dial: Long = 0,
    val txHz: Int = 1500,
    val utcMs: Long = 0,
    val ended: Ended = Ended.NOTHING,
    val call: String = "",
    val first: Long = 0,
    val next: Long = 0,
) {
    val up get() = flags and 1 != 0
    val onAir get() = flags and 2 != 0
    val clock get() = flags and 4 != 0
    val canTx get() = flags and 8 != 0
    val yours get() = flags and 16 != 0
    val active get() = flags and 32 != 0
    val dry get() = flags and 64 != 0

    /** The contact with [call] is over and logged; the radio only waits in case it repeats. */
    val done get() = flags and 128 != 0
    val periodMs get() = if (ft4) 7_500L else 15_000L

    companion object {
        const val VERSION = 1
        const val SIZE = 41

        fun of(a: ByteArray): Ft8Head {
            if (a.size < SIZE || a.u8(0) != VERSION) throw LinkError(LinkError.Kind.OLD_FIRMWARE, "FT8 head ${a.size}")
            return Ft8Head(
                flags = a.u16(1), band = a.u8(3), ft4 = a.u8(4) == 1, auto = a.u8(5), cq = a.u8(6), cqLeft = a.u8(7),
                dial = a.u32(8), txHz = a.u16(12), utcMs = a.u32(14) * 1000 + a.u16(18),
                ended = Ended.entries.getOrElse(a.u8(20)) { Ended.NOTHING }, call = a.text(21, 33), first = a.u32(33), next = a.u32(37),
            )
        }
    }
}

/** One line of the radio's list. */
data class Ft8Row(val id: Long, val flags: Int, val snr: Int, val dt: Int, val hz: Int, val period: Int, val text: String) {
    val sent get() = flags and 1 != 0
    val title get() = flags and 2 != 0
    val toMe get() = flags and 8 != 0

    companion object {
        /** The rows after a read's head. */
        fun of(a: ByteArray, first: Long): List<Ft8Row> {
            val out = ArrayList<Ft8Row>()
            var i = Ft8Head.SIZE
            while (i + 9 <= a.size) {
                val n = a.u8(i + 8)
                if (i + 9 + n > a.size) break
                out += Ft8Row(first + a.u8(i), a.u8(i + 1), a[i + 2].toInt(), a[i + 3].toInt(), a.u16(i + 4), a.u16(i + 6), a.text(i + 9, i + 9 + n))
                i += 9 + n
            }
            return out
        }

        /** When the period with these low bits began, the last such one before [nowMs]. */
        fun startMs(period: Int, nowMs: Long, periodMs: Long): Long {
            val cur = nowMs / periodMs
            return (cur - ((cur - period) and 0xFFFF)) * periodMs
        }
    }
}

/** The radio's FT8 settings record. */
data class Ft8Cfg(val grid: String, val txHz: Int, val hold: Boolean, val power: Int) {
    fun bytes(): ByteArray = grid.padEnd(6, '\u0000').take(6).toByteArray(Charsets.US_ASCII) + le16(txHz) + byteArrayOf(if (hold) 1 else 0, power.toByte())

    companion object {
        fun of(b: ByteArray) = Ft8Cfg(b.text(0, 6), b.u16(6), b.u8(8) == 1, b.u8(9))
    }
}
