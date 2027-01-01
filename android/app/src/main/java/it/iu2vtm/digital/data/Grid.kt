package it.iu2vtm.digital.data

import kotlin.math.asin
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

/** Maidenhead locators. */
object Grid {
    private val FOUR = Regex("[A-R]{2}[0-9]{2}")
    private val SIX = Regex("[A-R]{2}[0-9]{2}([A-X]{2})?")

    fun isFour(s: String) = FOUR.matches(s) && s != "RR73"
    fun isValid(s: String) = SIX.matches(s.uppercase()) && s.uppercase() != "RR73"

    /** The square's centre, latitude then longitude. */
    fun centre(grid: String): Pair<Double, Double>? {
        val g = grid.uppercase()
        if (!SIX.matches(g)) return null
        var lon = (g[0] - 'A') * 20.0 - 180 + (g[2] - '0') * 2.0
        var lat = (g[1] - 'A') * 10.0 - 90 + (g[3] - '0') * 1.0
        if (g.length == 6) {
            lon += (g[4] - 'A') / 12.0 + 1 / 24.0
            lat += (g[5] - 'A') / 24.0 + 1 / 48.0
        } else {
            lon += 1.0
            lat += 0.5
        }
        return lat to lon
    }

    fun of(lat: Double, lon: Double): String {
        val x = (lon + 180).coerceIn(0.0, 359.9999)
        val y = (lat + 90).coerceIn(0.0, 179.9999)
        return buildString {
            append('A' + (x / 20).toInt()).append('A' + (y / 10).toInt())
            append('0' + (x % 20 / 2).toInt()).append('0' + (y % 10).toInt())
            append('A' + (x % 2 * 12).toInt()).append('A' + (y % 1 * 24).toInt())
        }
    }

    /** Kilometres and the bearing to start on, between two squares' centres. */
    fun path(from: String, to: String): Pair<Int, Int>? {
        val (la1, lo1) = centre(from.take(4)) ?: return null
        val (la2, lo2) = centre(to.take(4)) ?: return null
        val a = Math.toRadians(la1)
        val b = Math.toRadians(la2)
        val d = Math.toRadians(lo2 - lo1)
        val h = sin((b - a) / 2).let { it * it } + cos(a) * cos(b) * sin(d / 2).let { it * it }
        val km = 2 * 6371.0 * asin(sqrt(h.coerceIn(0.0, 1.0)))
        val brg = Math.toDegrees(atan2(sin(d) * cos(b), cos(a) * sin(b) - sin(a) * cos(b) * cos(d)))
        return km.roundToInt() to ((brg + 360).roundToInt() % 360)
    }
}
