package it.iu2vtm.digital.radio

import android.content.Context
import android.content.SharedPreferences
import androidx.core.content.edit
import it.iu2vtm.digital.data.Countries
import it.iu2vtm.digital.data.Country
import it.iu2vtm.digital.data.Heard
import it.iu2vtm.digital.data.LogStore
import it.iu2vtm.digital.link.Ft8Cfg
import it.iu2vtm.digital.link.Ft8Head
import it.iu2vtm.digital.link.LinkError
import it.iu2vtm.digital.link.Transport
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class Conn { OFF, CONNECTING, ON }

/** One line for the screen: the radio's row with what the phone knows of it. */
data class Line(
    val key: Long,
    val startMs: Long,
    val band: String,
    val snr: Int,
    val hz: Int,
    val text: String,
    val sent: Boolean,
    val toMe: Boolean,
    val heard: Heard,
    val country: Country?,
    /** The station's square, from this line or an earlier one. */
    val grid: String,
    val newCountry: Boolean,
    val newGrid: Boolean,
    val worked: Boolean,
    /** The radio's row number while it can still be answered. */
    val row: Long,
)

data class RadioInfo(val version: String = "", val call: String = "", val clockByGps: Boolean = false)

data class Settings(
    val address: String = "",
    val name: String = "",
    val alertToMe: Boolean = true,
    val alertCountry: Boolean = true,
    val alertGrid: Boolean = false,
)

/** What the person asks the radio for. */
sealed interface Ask {
    data class Open(val band: Int, val ft4: Boolean?) : Ask
    data class Answer(val row: Long) : Ask
    data object Cq : Ask
    data class Auto(val on: Boolean) : Ask
    data object Stop : Ask
    data class Config(val cfg: Ft8Cfg) : Ask
    data object SyncLog : Ask
}

/** Said once, at the bottom of the screen. */
sealed interface Note {
    data class Link(val kind: LinkError.Kind) : Note
    data class Radio(val why: String) : Note
    data class Synced(val new: Int) : Note
    data class Stopped(val how: it.iu2vtm.digital.link.Ended) : Note
}

/** The app's state, shared by the service that talks to the radio and the screens. */
class Hub(private val context: Context) {
    val conn = MutableStateFlow(Conn.OFF)
    val head = MutableStateFlow<Ft8Head?>(null)
    val info = MutableStateFlow(RadioInfo())
    val cfg = MutableStateFlow<Ft8Cfg?>(null)
    val lines = MutableStateFlow<List<Line>>(emptyList())
    val syncing = MutableStateFlow(false)

    /** The person said yes to transmitting from the phone, for this connection. */
    val txArmed = MutableStateFlow(false)
    val askPin = MutableStateFlow(false)

    /** The last PIN given was refused. */
    @Volatile var pinWrong = false

    /** The app is open in front of the person. */
    @Volatile var onScreen = false
    val asks = Channel<Ask>(Channel.UNLIMITED)
    val notes = Channel<Note>(Channel.UNLIMITED)
    val store = LogStore(context)
    val countries by lazy { Countries(context.assets.open("countries.txt").bufferedReader().use { it.readText() }) }

    private val prefs: SharedPreferences = context.getSharedPreferences("app", Context.MODE_PRIVATE)
    private val set = MutableStateFlow(load())
    val settings = set.asStateFlow()

    /** Kept only while the app runs: the radio's PIN isn't written on the phone. */
    @Volatile
    var pin: String = ""

    fun change(s: Settings) {
        set.value = s
        prefs.edit {
            putString("address", s.address); putString("name", s.name)
            putBoolean("toMe", s.alertToMe); putBoolean("country", s.alertCountry); putBoolean("grid", s.alertGrid)
        }
    }

    private fun load() = Settings(
        prefs.getString("address", "").orEmpty(), prefs.getString("name", "").orEmpty(),
        prefs.getBoolean("toMe", true), prefs.getBoolean("country", true), prefs.getBoolean("grid", false),
    )

    fun ask(a: Ask) {
        asks.trySend(a)
    }

    fun transport(address: String): Transport = transportFor(context, address)
}
