package it.iu2vtm.digital.radio

import it.iu2vtm.digital.data.Heard
import it.iu2vtm.digital.data.Qso
import it.iu2vtm.digital.data.Bands
import it.iu2vtm.digital.link.Ended
import it.iu2vtm.digital.link.Ft8Cfg
import it.iu2vtm.digital.link.Ft8Head
import it.iu2vtm.digital.link.Ft8Op
import it.iu2vtm.digital.link.Ft8Row
import it.iu2vtm.digital.link.Link
import it.iu2vtm.digital.link.LinkError
import it.iu2vtm.digital.link.Refusal
import it.iu2vtm.digital.link.Transport
import it.iu2vtm.digital.link.Wire
import it.iu2vtm.digital.link.le16
import it.iu2vtm.digital.link.le32
import it.iu2vtm.digital.link.text
import it.iu2vtm.digital.link.u16
import it.iu2vtm.digital.link.u32
import it.iu2vtm.digital.link.u8
import kotlinx.coroutines.delay
import kotlinx.coroutines.selects.onTimeout
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.ExperimentalCoroutinesApi

/**
 * One connection's life: hello, the clock, the log, then a question a second. That question is also what keeps a
 * transmission the phone started alive: without it the radio stops by itself ([KEEPALIVE_MS] in the firmware).
 */
class Session(private val hub: Hub, t: Transport, private val onLine: (Line) -> Unit, private val onState: (Ft8Head) -> Unit) {
    private val link = Link(t)
    private var next = 0L
    private val grids = HashMap<String, String>()
    private var clockSetAt = 0L
    private var wasActive = false
    private var closing = false
    private var quietFor = 0

    suspend fun run() {
        hello()
        hub.cfg.value = readCfg()
        var h = head(Ft8Op.read(0), tries = 3)
        setClock(h)
        hub.conn.value = Conn.ON
        syncLog(tell = false)
        h = head(Ft8Op.read(0), tries = 3)
        // rows from before this connection are shown, not announced
        take(h, quiet = true)
        while (true) {
            val more = h.first.second.next > next
            val ask = if (more) hub.asks.tryReceive().getOrNull() else wait()
            if (ask != null) handle(ask)
            h = head(Ft8Op.read(next), tries = 2)
            take(h, quiet = false)
            val now = h.first.second
            if (wasActive && !now.active && now.ended != Ended.NOTHING) hub.notes.trySend(Note.Stopped(now.ended))
            // a contact is logged as its last words are heard, or once they are sent
            quietFor = if (now.onAir) 0 else quietFor + 1
            if (wasActive && !now.active || closing && quietFor >= 2) {
                closing = false
                syncLog(tell = false)
                hub.lines.value = hub.lines.value.map(::marked)
            }
            wasActive = now.active
            if (!now.active && System.currentTimeMillis() - clockSetAt > 10 * 60_000) setClock(h)
        }
    }

    /** Stops what this phone started, before it hangs up. */
    suspend fun goodbye() {
        if (hub.head.value?.yours == true) runCatching { link.ask(Wire.FT8, Ft8Op.stop(), 1500) }
    }

    @OptIn(ExperimentalCoroutinesApi::class)
    private suspend fun wait(): Ask? = select {
        hub.asks.onReceive { it }
        onTimeout(1_000) { null }
    }

    private suspend fun hello() {
        // the module may still hold bytes of an earlier session: a first answer can be lost
        val a = link.ask(Wire.HELLO, byteArrayOf(1, 0, 0) + "VTM Digital".toByteArray(), 2500, tries = 4)
        if (a.size < 4) throw LinkError(LinkError.Kind.WRONG_DEVICE)
        val version = a.text(4, minOf(a.size, 4 + a.u8(3)))
        if (a.u8(2) == 0) {
            if (hub.pin.isEmpty()) throw LinkError(LinkError.Kind.PIN_NEEDED)
            try {
                link.ask(Wire.AUTH, hub.pin.toByteArray(Charsets.US_ASCII))
            } catch (e: Refusal) {
                hub.pin = ""
                throw LinkError(if (e.status == Link.BUSY) LinkError.Kind.PIN_WAIT else LinkError.Kind.PIN_WRONG)
            }
        }
        val i = link.ask(Wire.INFO, tries = 3)
        // text, count u16, zones u16, presets u8, settings u16, region u8, then the callsign
        val at = 1 + i.u8(0) + 8
        hub.info.value = RadioInfo(version, i.text(at + 1, at + 1 + i.u8(at)))
    }

    private suspend fun readCfg(): Ft8Cfg {
        val a = link.ask(Wire.READ, byteArrayOf(Wire.WHAT_FT8_CFG.toByte()) + le16(0) + le16(0) + 200.toByte(), tries = 3)
        return Ft8Cfg.of(a.copyOfRange(2, a.size))
    }

    /** The head and its rows, with the phone's clock when the answer came. */
    private suspend fun head(p: ByteArray, tries: Int = 1): Pair<Pair<Long, Ft8Head>, List<Ft8Row>> {
        val a = try {
            link.ask(Wire.FT8, p, tries = tries)
        } catch (e: Refusal) {
            if (e.status == Link.UNKNOWN_TYPE) throw LinkError(LinkError.Kind.OLD_FIRMWARE)
            throw e
        }
        val h = Ft8Head.of(a)
        hub.head.value = h
        onState(h)
        return (System.currentTimeMillis() to h) to if (p.u8(0) == Ft8Op.READ) Ft8Row.of(a, h.first) else emptyList()
    }

    private val Pair<Pair<Long, Ft8Head>, List<Ft8Row>>.rows get() = second

    private fun take(a: Pair<Pair<Long, Ft8Head>, List<Ft8Row>>, quiet: Boolean) {
        val h = a.first.second
        if (next > h.next) next = h.first // the radio was restarted: its numbers begin again
        if (next < h.first) next = h.first
        if (a.rows.isEmpty()) return
        val now = if (h.utcMs > 0) h.utcMs else a.first.first
        val band = Bands.DIALS.getOrNull(h.band)?.name ?: ""
        val add = ArrayList<Line>()
        for (r in a.rows) {
            if (r.id < next) continue
            next = r.id + 1
            if (r.title || r.text.isEmpty()) continue
            val heard = Heard.of(r.text)
            if (heard.grid.isNotEmpty()) grids[heard.from] = heard.grid
            val country = if (r.sent) null else hub.countries.of(heard.from)
            val grid = if (r.sent) "" else grids[heard.from] ?: ""
            val start = Ft8Row.startMs(r.period, now, h.periodMs)
            val line = marked(Line(
                key = start * 10_000 + r.id % 10_000, startMs = start, band = band, snr = r.snr, hz = r.hz, text = r.text, sent = r.sent, toMe = r.toMe, heard = heard,
                country = country, grid = grid, newCountry = false, newGrid = false, worked = false, row = r.id,
            ))
            add += line
            if (!quiet && (r.sent || r.toMe) && r.text.substringAfterLast(' ') in CLOSINGS) closing = true
            if (!quiet && !r.sent) onLine(line)
        }
        if (add.isNotEmpty()) {
            val keys = hub.lines.value.mapTo(HashSet()) { it.key }
            hub.lines.value = (hub.lines.value + add.filter { it.key !in keys }).takeLast(KEEP)
        }
    }

    /** What the log says of the line's station. */
    private fun marked(l: Line): Line {
        if (l.sent) return l
        val log = hub.store.log.value
        if (log !== told) {
            told = log
            countries = log.mapNotNullTo(HashSet()) { hub.countries.of(it.call)?.key }
            squares = log.mapTo(HashSet()) { it.grid }
            calls = log.mapTo(HashSet()) { it.call to it.band }
        }
        return l.copy(
            newCountry = l.country != null && l.country.key !in countries, newGrid = l.grid.isNotEmpty() && l.grid !in squares,
            worked = (l.heard.from to l.band) in calls,
        )
    }

    private var told: List<Qso>? = null
    private var countries: Set<String> = emptySet()
    private var squares: Set<String> = emptySet()
    private var calls: Set<Pair<String, String>> = emptySet()

    private suspend fun handle(a: Ask) {
        try {
            when (a) {
                is Ask.Open -> {
                    head(Ft8Op.open(a.band, a.ft4))
                }
                is Ask.Answer -> head(Ft8Op.answer(a.row))
                Ask.Cq -> head(Ft8Op.cqSoon())
                is Ask.Auto -> head(Ft8Op.auto(if (a.on) 1 else 0))
                Ask.Stop -> head(Ft8Op.stop(), tries = 5)
                is Ask.Config -> {
                    val b = a.cfg.bytes()
                    link.ask(Wire.WRITE, byteArrayOf(Wire.WHAT_FT8_CFG.toByte()) + le16(0) + le16(0) + le16(b.size) + b)
                    hub.cfg.value = readCfg()
                }
                Ask.SyncLog -> syncLog(tell = true)
            }
        } catch (e: Refusal) {
            hub.notes.trySend(Note.Radio(e.why))
        }
    }

    /** The radio's log, the newest first, as far back as the phone already has it. */
    private suspend fun syncLog(tell: Boolean) {
        hub.syncing.value = true
        try {
            val had = hub.store.log.value.associateBy { it.start to it.call }
            val got = ArrayList<Qso>()
            var at = 0
            while (true) {
                val a = link.ask(Wire.READ_MANY, byteArrayOf(Wire.WHAT_FT8_QSO.toByte()) + le16(at) + le16(0xFFFF), tries = 3)
                val to = a.u16(0)
                var i = 2
                var known = 0
                var n = 0
                while (i + 3 <= a.size && i + 3 + a.u8(i + 2) <= a.size) {
                    val q = Qso.of(a.copyOfRange(i + 3, i + 3 + a.u8(i + 2)))
                    got += q
                    n++
                    if (had[q.start to q.call] == q) known++
                    i += 3 + a.u8(i + 2)
                }
                // a whole answer already here unchanged: so is all before it, unless the person asks for it all
                if (n == 0 || to <= at || known == n && !tell) break
                at = to
            }
            val new = hub.store.put(got)
            if (tell) hub.notes.trySend(Note.Synced(new))
        } finally {
            hub.syncing.value = false
        }
    }

    /** The phone's time to the radio, unless GPS keeps it. Sent so as to arrive as a second begins. */
    private suspend fun setClock(h: Pair<Pair<Long, Ft8Head>, List<Ft8Row>>) {
        clockSetAt = System.currentTimeMillis()
        val a = link.ask(Wire.CLOCK, tries = 2)
        val gps = a.size >= 5 && a.u8(4) == 1
        hub.info.value = hub.info.value.copy(clockByGps = gps)
        if (gps) return
        val off = h.first.second.utcMs - h.first.first
        if (a.u32(0) != 0L && off in -600L..200L) return // near enough; the answer itself took part of it
        val now = System.currentTimeMillis()
        val t = (now + SEND_MS) / 1000 + 1
        delay(t * 1000 - SEND_MS - now)
        link.ask(Wire.CLOCK, le32(t))
    }

    private companion object {
        const val KEEP = 300
        val CLOSINGS = setOf("RR73", "RRR", "73")

        /** From the phone to the radio's clock: two writes, 9600 baud and the module. */
        const val SEND_MS = 120L
    }
}
