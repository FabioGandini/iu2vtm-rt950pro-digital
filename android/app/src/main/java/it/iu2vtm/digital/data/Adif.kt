package it.iu2vtm.digital.data

import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale

/** ADIF 3.1.4, as tools/adif.py writes it; and read from any program's file. */
object Adif {
    private val DAY = DateTimeFormatter.ofPattern("yyyyMMdd").withZone(ZoneOffset.UTC)
    private val TIME = DateTimeFormatter.ofPattern("HHmmss").withZone(ZoneOffset.UTC)

    fun write(log: List<Qso>, now: Instant = Instant.now()): String {
        fun f(k: String, v: String) = "<$k:${v.length}>$v"
        val out = StringBuilder("VTM Digital: FT8 and FT4 contacts\r\n")
        out.append(f("ADIF_VER", "3.1.4")).append(' ').append(f("PROGRAMID", "VTM Digital")).append(' ')
        out.append(f("CREATED_TIMESTAMP", DAY.format(now) + " " + TIME.format(now))).append("\r\n<EOH>\r\n")
        for (q in log.filter { !it.unfinished }.sortedBy { it.start }) {
            val on = Instant.ofEpochSecond(q.start)
            val off = Instant.ofEpochSecond(q.end)
            val rst = { v: Int? -> v?.let { String.format(Locale.ROOT, "%+03d", it) } ?: "" }
            listOf(
                "CALL" to q.call, "QSO_DATE" to DAY.format(on), "TIME_ON" to TIME.format(on), "QSO_DATE_OFF" to DAY.format(off), "TIME_OFF" to TIME.format(off),
                "BAND" to q.band, "FREQ" to if (q.hz > 0) String.format(Locale.ROOT, "%.6f", q.hz / 1e6) else "",
                "MODE" to if (q.mode == "FT4") "MFSK" else q.mode, "SUBMODE" to if (q.mode == "FT4") "FT4" else "",
                "RST_SENT" to rst(q.sent), "RST_RCVD" to rst(q.rcvd), "GRIDSQUARE" to q.grid, "STATION_CALLSIGN" to q.mine, "MY_GRIDSQUARE" to q.myGrid,
            ).filter { it.second.isNotEmpty() }.joinTo(out, " ") { (k, v) -> f(k, v) }
            out.append(" <EOR>\r\n")
        }
        return out.toString()
    }

    /** The contacts in [bytes]; a record without a call or a time is left out. A length counts bytes, as most programs write it. */
    fun read(bytes: ByteArray): List<Qso> {
        val s = String(bytes, Charsets.ISO_8859_1) // one character a byte: the lengths hold whatever the encoding
        val out = ArrayList<Qso>()
        var i = s.indexOf("<EOH>", ignoreCase = true).let { if (it < 0) 0 else it + 5 }
        var rec = HashMap<String, String>()
        while (true) {
            val a = s.indexOf('<', i)
            val b = if (a < 0) -1 else s.indexOf('>', a)
            if (b < 0) return out
            val tag = s.substring(a + 1, b).split(':')
            val name = tag[0].trim().uppercase(Locale.ROOT)
            if (name == "EOR") {
                one(rec)?.let(out::add)
                rec = HashMap()
                i = b + 1
                continue
            }
            val n = tag.getOrNull(1)?.trim()?.toIntOrNull()?.coerceIn(0, s.length - b - 1) ?: 0
            rec[name] = s.substring(b + 1, b + 1 + n).trim()
            i = b + 1 + n
        }
    }

    private fun one(r: Map<String, String>): Qso? {
        val call = r["CALL"]?.uppercase(Locale.ROOT)?.takeIf { it.isNotEmpty() } ?: return null
        val start = at(r["QSO_DATE"], r["TIME_ON"]) ?: return null
        val end = at(r["QSO_DATE_OFF"] ?: r["QSO_DATE"], r["TIME_OFF"])?.takeIf { it >= start } ?: start
        val hz = ((r["FREQ"]?.toDoubleOrNull() ?: 0.0) * 1e6).toLong()
        val mode = (r["SUBMODE"]?.takeIf { it.isNotEmpty() } ?: r["MODE"].orEmpty()).uppercase(Locale.ROOT)
        val rst = { k: String -> r[k]?.toIntOrNull()?.takeIf { it in -50..60 } }
        return Qso(
            start, end, r["STATION_CALLSIGN"] ?: r["OPERATOR"] ?: "", call, rst("RST_SENT"), rst("RST_RCVD"),
            r["MY_GRIDSQUARE"].orEmpty().uppercase(Locale.ROOT).take(4), r["GRIDSQUARE"].orEmpty().uppercase(Locale.ROOT).take(4),
            hz, r["BAND"]?.lowercase(Locale.ROOT)?.takeIf { it.isNotEmpty() } ?: Bands.of(hz), mode, unfinished = false, fromRadio = false,
        )
    }

    private fun at(day: String?, time: String?): Long? {
        if (day?.length != 8 || time == null || time.length !in setOf(4, 6)) return null
        return runCatching {
            LocalDateTime.parse(day + time.padEnd(6, '0'), DateTimeFormatter.ofPattern("yyyyMMddHHmmss")).toEpochSecond(ZoneOffset.UTC)
        }.getOrNull()
    }
}
