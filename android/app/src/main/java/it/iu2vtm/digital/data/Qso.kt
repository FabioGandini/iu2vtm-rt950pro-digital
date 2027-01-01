package it.iu2vtm.digital.data

import it.iu2vtm.digital.link.text
import it.iu2vtm.digital.link.u16
import it.iu2vtm.digital.link.u32
import it.iu2vtm.digital.link.u8

/** One contact. Times in UTC seconds, [hz] the frequency sent on (0 unknown), reports null when not exchanged. */
data class Qso(
    val start: Long,
    val end: Long,
    val mine: String,
    val call: String,
    val sent: Int?,
    val rcvd: Int?,
    val myGrid: String,
    val grid: String,
    val hz: Long,
    val band: String,
    val mode: String,
    val unfinished: Boolean,
    val fromRadio: Boolean,
) {
    companion object {
        const val RECORD = 52

        /** The radio's record (ft8qso.rs, `encode_link`). */
        fun of(b: ByteArray): Qso {
            val rst = { i: Int -> b[i].toInt().takeIf { it != -128 } }
            val dial = b.u32(44)
            val hz = dial * 10 + b.u16(48)
            val start = b.u32(0)
            return Qso(
                start, b.u32(4).takeIf { it != 0L } ?: start, b.text(8, 20), b.text(20, 32), rst(34), rst(35), b.text(36, 40), b.text(40, 44),
                hz, Bands.of(hz), if (Bands.isFt4Only(dial)) "FT4" else "FT8", b.u8(33) != 0, true,
            )
        }
    }
}

object Bands {
    /** The radio's bands in its own order: name, FT8 dial, FT4 dial (10 Hz units; ft8.rs). */
    data class Dial(val name: String, val ft8: Long, val ft4: Long) {
        fun hz(isFt4: Boolean) = (if (isFt4) ft4 else ft8) * 10
    }

    val DIALS = listOf(
        Dial("160m", 184_000, 184_000), Dial("80m", 353_100, 356_800), Dial("80m", 357_300, 357_500), Dial("60m", 535_700, 535_700),
        Dial("40m", 704_100, 704_750), Dial("40m", 707_400, 704_750), Dial("30m", 1_013_600, 1_014_000), Dial("20m", 1_407_400, 1_408_000),
        Dial("17m", 1_810_000, 1_810_400), Dial("15m", 2_107_400, 2_114_000), Dial("12m", 2_491_500, 2_491_900), Dial("10m", 2_807_400, 2_818_000),
        Dial("6m", 5_031_300, 5_031_800), Dial("6m", 5_032_300, 5_031_800), Dial("2m", 14_417_400, 14_417_000), Dial("2m", 14_446_000, 14_446_000),
        Dial("1.25m", 22_217_400, 22_217_400), Dial("70cm", 43_051_000, 43_051_000), Dial("70cm", 43_217_400, 43_217_400),
    )

    /** ADIF's bands, their edges in kHz. */
    private val EDGES = listOf(
        Triple(1800, 2000, "160m"), Triple(3500, 4000, "80m"), Triple(5060, 5450, "60m"), Triple(7000, 7300, "40m"), Triple(10100, 10150, "30m"),
        Triple(14000, 14350, "20m"), Triple(18068, 18168, "17m"), Triple(21000, 21450, "15m"), Triple(24890, 24990, "12m"), Triple(28000, 29700, "10m"),
        Triple(50000, 54000, "6m"), Triple(144000, 148000, "2m"), Triple(222000, 225000, "1.25m"), Triple(420000, 450000, "70cm"),
    )

    val NAMES = EDGES.map { it.third }

    fun of(hz: Long) = EDGES.firstOrNull { hz in it.first * 1000L..it.second * 1000L }?.third ?: ""

    fun isFt4Only(dial: Long) = DIALS.any { it.ft4 == dial } && DIALS.none { it.ft8 == dial }

    /** The radio transmits from 18 MHz up, and needs a filter outside it below 28. */
    fun canTx(hz: Long) = hz >= 18_000_000
    fun needsFilter(hz: Long) = hz < 28_000_000
}
