package it.iu2vtm.digital.link

/** The radio's link frames: COBS(type, seq, payload, CRC-16/CCITT-FALSE little-endian), then a zero. */
object Wire {
    const val MAX_PAYLOAD = 240
    const val ANSWER = 0x80

    const val HELLO = 0x01
    const val INFO = 0x02
    const val AUTH = 0x04
    const val READ = 0x10
    const val WRITE = 0x11
    const val READ_MANY = 0x17
    const val CLOCK = 0x63
    const val FT8 = 0x3D
    const val EVENT = 0x51

    const val WHAT_FT8_QSO = 18
    const val WHAT_FT8_CFG = 19

    data class Frame(val type: Int, val seq: Int, val payload: ByteArray)

    fun crc16(b: ByteArray, n: Int = b.size): Int {
        var crc = 0xFFFF
        for (i in 0 until n) {
            crc = crc xor ((b[i].toInt() and 0xFF) shl 8)
            repeat(8) { crc = (if (crc and 0x8000 != 0) (crc shl 1) xor 0x1021 else crc shl 1) and 0xFFFF }
        }
        return crc
    }

    fun build(type: Int, seq: Int, payload: ByteArray): ByteArray {
        require(payload.size <= MAX_PAYLOAD)
        val body = ByteArray(payload.size + 4)
        body[0] = type.toByte()
        body[1] = seq.toByte()
        payload.copyInto(body, 2)
        val crc = crc16(body, payload.size + 2)
        body[payload.size + 2] = crc.toByte()
        body[payload.size + 3] = (crc shr 8).toByte()
        return cobs(body) + 0
    }

    /** One frame without its zero; null when it is damaged. */
    fun parse(raw: ByteArray): Frame? {
        val b = uncobs(raw) ?: return null
        if (b.size < 4) return null
        val n = b.size - 2
        if (crc16(b, n) != b.u16(n)) return null
        return Frame(b.u8(0), b.u8(1), b.copyOfRange(2, n))
    }

    fun cobs(b: ByteArray): ByteArray {
        val out = ArrayList<Byte>(b.size + 2)
        var codeAt = 0
        var run = 1
        out.add(0)
        for (c in b) {
            if (c.toInt() != 0) {
                out.add(c)
                run++
            }
            if (c.toInt() == 0 || run == 0xFF) {
                out[codeAt] = run.toByte()
                codeAt = out.size
                out.add(0)
                run = 1
            }
        }
        out[codeAt] = run.toByte()
        return out.toByteArray()
    }

    fun uncobs(b: ByteArray): ByteArray? {
        val out = ArrayList<Byte>(b.size)
        var i = 0
        while (i < b.size) {
            val run = b.u8(i)
            if (run == 0 || i + run > b.size) return null
            for (k in i + 1 until i + run) out.add(b[k])
            i += run
            if (run < 0xFF && i < b.size) out.add(0)
        }
        return out.toByteArray()
    }
}

fun ByteArray.u8(i: Int) = this[i].toInt() and 0xFF
fun ByteArray.u16(i: Int) = u8(i) or (u8(i + 1) shl 8)
fun ByteArray.u32(i: Int) = u16(i).toLong() or (u16(i + 2).toLong() shl 16)

/** ASCII in [from], [to), up to the first zero. */
fun ByteArray.text(from: Int, to: Int): String {
    var end = from
    while (end < to && this[end].toInt() != 0) end++
    return String(this, from, end - from, Charsets.US_ASCII)
}

fun le16(v: Int) = byteArrayOf(v.toByte(), (v shr 8).toByte())
fun le32(v: Long) = le16((v and 0xFFFF).toInt()) + le16((v shr 16 and 0xFFFF).toInt())
