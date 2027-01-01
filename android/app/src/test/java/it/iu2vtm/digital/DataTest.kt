package it.iu2vtm.digital

import it.iu2vtm.digital.data.Adif
import it.iu2vtm.digital.data.Bands
import it.iu2vtm.digital.data.Countries
import it.iu2vtm.digital.data.Grid
import it.iu2vtm.digital.data.Heard
import it.iu2vtm.digital.data.Qso
import it.iu2vtm.digital.link.Ft8Cfg
import it.iu2vtm.digital.link.Ft8Row
import it.iu2vtm.digital.link.Wire
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.Locale
import kotlin.random.Random

class DataTest {
    private val countries = Countries(File("src/main/assets/countries.txt").readText())
    private fun hex(s: String) = s.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

    @Test
    fun framesSurviveAndDamageIsSeen() {
        assertEquals(0x29B1, Wire.crc16("123456789".toByteArray()))
        val r = Random(7)
        for (n in 0..Wire.MAX_PAYLOAD) {
            val p = ByteArray(n) { if (r.nextInt(3) == 0) 0 else r.nextInt().toByte() }
            val w = Wire.build(0x3D, n and 0xFF, p)
            assertEquals(0, w.last().toInt())
            assertTrue(w.dropLast(1).none { it.toInt() == 0 })
            val f = Wire.parse(w.copyOf(w.size - 1))!!
            assertEquals(0x3D to (n and 0xFF), f.type to f.seq)
            assertArrayEquals(p, f.payload)
            w[w.size / 2] = (w[w.size / 2] + 1).toByte()
            assertNull(Wire.parse(w.copyOf(w.size - 1)))
        }
    }

    /** A record the radio's own code wrote. */
    @Test
    fun theRadiosRecord() {
        val q = Qso.of(hex("8fe42f6bdae42f6b49553256544d000000000000444c314142430000000000000600f8f44a4e34354a4f363268d62a00dc05b004"))
        assertEquals(listOf("IU2VTM", "DL1ABC", "JN45", "JO62", "10m", "FT8"), listOf(q.mine, q.call, q.myGrid, q.grid, q.band, q.mode))
        assertEquals(listOf(-8, -12), listOf(q.sent, q.rcvd))
        assertEquals(28_075_500L, q.hz)
        assertTrue(!q.unfinished && q.end - q.start == 75L)
    }

    /** The same calls, places and ways as the firmware's own tests. */
    @Test
    fun placesAsTheRadioSaysThem() {
        val of = { c: String -> countries.of(c)?.name }
        assertEquals(listOf("Italy", "Germany", "Canary Islands", "Canary Islands", "Germany", "France", "Hawaii", "Scotland"), listOf("IU2VTM", "DL1ABC", "EA8/DL1ABC", "DL1ABC/EA8", "DL1ABC/P", "F/IU2VTM/P", "KH6ABC", "GM4XYZ").map(of))
        for (c in listOf("", "CQ", "TNX", "DL1ABC/MM", "73")) assertNull(c, countries.of(c))
        val it = Locale.ITALIAN
        assertEquals(listOf("Italia", "Germania", "Spagna", "Scozia", "Stati Uniti", "Giappone"), listOf("IU2VTM", "DL1ABC", "EA4XYZ", "GM4XYZ", "K1ABC", "JA1ABC").map { c -> countries.of(c)!!.shown(it) })
        assertEquals("\uD83C\uDDEE\uD83C\uDDF9", countries.of("IU2VTM")!!.flag)
        assertEquals(831, Grid.path("JN45", "JO62")!!.first)
        assertEquals(1121, Grid.path("JN45", "IN80")!!.first)
        assertEquals("JN45", Grid.of(45.5, 9.2).take(4))
        assertEquals("JN45OL", Grid.of(45.48, 9.19))
    }

    @Test
    fun whoIsHeard() {
        assertEquals(Heard(true, "DL1ABC", "", "JO62"), Heard.of("CQ DL1ABC JO62"))
        assertEquals(Heard(true, "K1ABC", "", "FN42"), Heard.of("CQ DX K1ABC FN42"))
        assertEquals(Heard(true, "G4XYZ", "", "IO91"), Heard.of("CQ POTA G4XYZ IO91"))
        assertEquals(Heard(false, "SP1ABC", "F4XYZ", ""), Heard.of("F4XYZ SP1ABC -12"))
        assertEquals(Heard(false, "SP1ABC", "F4XYZ", ""), Heard.of("F4XYZ SP1ABC RR73"))
        assertEquals(Heard(false, "EA8/DL1ABC", "IU2VTM", ""), Heard.of("IU2VTM <EA8/DL1ABC> 73"))
        assertEquals("", Heard.of("TNX BOB 73 GL").from)
    }

    @Test
    fun theDialsAreTheFirmwares() {
        val src = File("../../crates/ferrite-app/src/ft8.rs").readText().replace("_", "")
        val ft8 = Regex("""\((\d+), "([\w.]+)"\)""").findAll(src.substringAfter("pub const BANDS").substringBefore("];")).map { it.groupValues[1].toLong() to it.groupValues[2] }.toList()
        assertEquals(ft8, Bands.DIALS.map { it.ft8 to it.name })
        val ft4 = Regex("""\d{5,}""").findAll(src.substringAfter("const FT4DIALS: [Freq10; 19] = [").substringBefore("];")).map { it.value.toLong() }.toList()
        assertEquals(ft4, Bands.DIALS.map { it.ft4 })
        assertEquals("FT4", if (Bands.isFt4Only(2_818_000)) "FT4" else "FT8")
        assertTrue(!Bands.isFt4Only(14_446_000))
    }

    @Test
    fun adifThereAndBack() {
        val a = Qso(1_800_000_000, 1_800_000_075, "IU2VTM", "DL1ABC", -8, 3, "JN45", "JO62", 28_075_500, "10m", "FT8", false, true)
        val b = a.copy(start = 1_800_001_000, end = 1_800_001_030, call = "EA8/K1ABC", sent = null, grid = "", hz = 28_181_500, mode = "FT4")
        val text = Adif.write(listOf(b, a, a.copy(call = "G4XYZ", unfinished = true)))
        assertTrue(text, "<CALL:6>DL1ABC" in text && "<MODE:4>MFSK <SUBMODE:3>FT4" in text && "<RST_SENT:3>-08" in text && "G4XYZ" !in text)
        assertEquals(listOf(a, b).map { it.copy(fromRadio = false) }, Adif.read(text.toByteArray()))
        // another program's: small letters, lengths in bytes, no header, a time without seconds
        val other = Adif.read("<call:5>f4xyz<qso_date:8>20270101<time_on:4>1015<mode:3>FT8<freq:6>28.074<comment:5:S>c\u00e0f\u00e8<eor>\n<CALL:2>XX<EOR>".toByteArray(Charsets.UTF_8).let { it })
        assertEquals(1, other.size)
        assertEquals(listOf("F4XYZ", "10m", "FT8"), listOf(other[0].call, other[0].band, other[0].mode))
        assertTrue(Adif.read(ByteArray(0)).isEmpty() && Adif.read("<CALL:999>X<".toByteArray()).isEmpty())
    }

    @Test
    fun periodsAndSettings() {
        val now = 1_800_000_007_000L
        val cur = now / 15_000
        assertEquals(cur * 15_000, Ft8Row.startMs((cur and 0xFFFF).toInt(), now, 15_000))
        assertEquals((cur - 3) * 15_000, Ft8Row.startMs(((cur - 3) and 0xFFFF).toInt(), now, 15_000))
        val c = Ft8Cfg("JN45", 1850, true, 2)
        assertEquals(10, c.bytes().size)
        assertEquals(c, Ft8Cfg.of(c.bytes()))
    }
}
