package it.iu2vtm.digital.ui

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import it.iu2vtm.digital.R
import it.iu2vtm.digital.data.Grid
import it.iu2vtm.digital.link.Ended
import it.iu2vtm.digital.link.LinkError
import it.iu2vtm.digital.radio.Note
import java.text.NumberFormat
import java.util.Locale

/** The radio answers in English, in its own fixed words (ft8.rs, link/ft8.rs): the ones a person meets, in theirs. */
private val REFUSALS = mapOf(
    "the radio is in a menu: home first" to R.string.w_busy_menu,
    "another mode has the receiver" to R.string.w_busy_mode,
    "transmitting" to R.string.w_keyed,
    "Set callsign" to R.string.w_call,
    "Waiting for clock" to R.string.w_clock,
    "Receive-only build" to R.string.w_rx_build,
    "Receive only here" to R.string.rx_only,
    "Low battery" to R.string.w_batt,
    "that line is gone" to R.string.w_gone,
    "Bad FT8 call" to R.string.w_bad_call,
    "nobody to answer in that line" to R.string.w_nobody,
    "open FT8 first" to R.string.w_open,
    "Low Power Mode on the radio" to R.string.w_lpm,
)

fun Context.words(n: Note): String = when (n) {
    is Note.Radio -> REFUSALS[n.why]?.let(::getString) ?: getString(R.string.w_other, n.why)
    is Note.Synced -> getString(R.string.synced, n.new)
    is Note.Stopped -> getString(
        when (n.how) {
            Ended.PHONE_LOST -> R.string.s_phone
            Ended.SESSION -> R.string.s_session
            else -> R.string.s_radio
        },
    )
    is Note.Link -> getString(
        when (n.kind) {
            LinkError.Kind.NO_BLUETOOTH -> R.string.e_bt
            LinkError.Kind.NOT_FOUND, LinkError.Kind.NO_ANSWER -> R.string.e_not_found
            LinkError.Kind.LOST -> R.string.e_lost
            LinkError.Kind.WRONG_DEVICE -> R.string.e_wrong
            LinkError.Kind.PIN_NEEDED -> R.string.pin_title
            LinkError.Kind.PIN_WRONG -> R.string.e_pin
            LinkError.Kind.PIN_WAIT -> R.string.e_pin_wait
            LinkError.Kind.OLD_FIRMWARE -> R.string.e_old
        },
    )
}

@Composable
fun locale(): Locale = LocalConfiguration.current.locales[0]

/** "831 km, 23° NE", or null when either square isn't known. */
@Composable
fun way(from: String, to: String): String? {
    val (km, brg) = Grid.path(from, to) ?: return null
    val l = locale()
    // north, east, south, west; in Italian west is O
    val points = if (l.language == "it") "N NE E SE S SO O NO" else "N NE E SE S SW W NW"
    return stringResource(R.string.km, NumberFormat.getIntegerInstance(l).format(km), brg, points.split(' ')[(brg + 22) / 45 % 8])
}

fun mhz(hz: Long): String = String.format(Locale.ROOT, "%.3f", hz / 1e6)
