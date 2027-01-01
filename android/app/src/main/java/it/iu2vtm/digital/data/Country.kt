package it.iu2vtm.digital.data

import java.util.Locale

/** Where a call was issued. [code] is the ISO one; [name] the firmware table's, in English. */
data class Country(val code: String, val name: String, private val alone: Boolean) {
    /** In the phone's language when the whole country is meant; a part of one (Sicily, Scotland) keeps its own name, or its Italian one. */
    fun shown(locale: Locale = Locale.getDefault()): String {
        val whole = alone || code in ISO && Locale("", code).getDisplayCountry(Locale.ENGLISH) == name || name == "USA"
        if (!whole || code !in ISO) return if (locale.language == "it") PARTS_IT[name] ?: name else name
        return Locale("", code).getDisplayCountry(locale).ifEmpty { name }
    }

    val flag: String
        get() = if (code !in ISO) "" else code.map { String(Character.toChars(0x1F1E6 + (it - 'A'))) }.joinToString("")

    /** What counts as one country in the log. */
    val key get() = "$code|$name"

    companion object {
        /** Parts of countries, which Java has no names for. */
        private val PARTS_IT = mapOf(
            "UK bases Cyprus" to "Basi britanniche a Cipro", "Galapagos" to "Galápagos", "Balearic Is." to "Baleari", "Ceuta, Melilla" to "Ceuta e Melilla",
            "Corsica" to "Corsica", "French overseas" to "Francia d'oltremare", "England" to "Inghilterra", "Scotland" to "Scozia", "Wales" to "Galles",
            "N. Ireland" to "Irlanda del Nord", "Crete" to "Creta", "Dodecanese" to "Dodecaneso", "Andaman Is." to "Andamane", "Lakshadweep" to "Laccadive",
            "Sardinia" to "Sardegna", "East Malaysia" to "Malaysia orientale", "Azores" to "Azzorre", "Ascension I." to "Ascensione",
            "Tristan Cunha" to "Tristan da Cunha", "Canary Islands" to "Canarie",
        )

        private val ISO = Locale.getISOCountries().toSet() + "XK"
    }
}

/** The firmware's table and its rules (country.rs), so the phone and the radio always agree. */
class Countries(table: String) {
    private class Place(val country: Country, val prefixes: List<Pair<String, String>>)

    private val places: List<Place>

    init {
        val lines = table.lines().filter { it.isNotBlank() }.map { it.split('|') }
        val count = lines.groupingBy { it[0] }.eachCount()
        places = lines.map { (code, name, prefixes) ->
            Place(Country(code, name, count[code] == 1), prefixes.split(',').map { p -> p.split('-').let { it[0] to (it.getOrNull(1) ?: it[0]) } })
        }
    }

    private fun byPrefix(call: String): Country? {
        var best = 0
        var found: Country? = null
        for (p in places) for ((lo, hi) in p.prefixes) {
            val n = lo.length
            if (n > best && call.length >= n && call.startsWith(lo.dropLast(1)) && call[n - 1] in lo[n - 1]..hi[n - 1]) {
                best = n
                found = p.country
            }
        }
        return found
    }

    private fun isCall(c: String) = c.length in 3..11 && c.all { it in 'A'..'Z' || it in '0'..'9' } && c.drop(1).any { it in '0'..'9' } && c.last() in 'A'..'Z'

    fun of(call: String): Country? {
        val s = call.uppercase().split('/')
        if (s.size > 3 || s.drop(1).any { it == "MM" || it == "AM" }) return null
        val a = s[0]
        val b = s.getOrNull(1) ?: return if (isCall(a)) byPrefix(a) else null
        if (!isCall(a)) return if (isCall(b) && a.isNotEmpty()) byPrefix(a) else null
        if (isCall(b) && b.length > a.length) return byPrefix(a)
        val word = b.length < 2 || b.all { it in '0'..'9' } || b in WORDS
        return if (word) byPrefix(a) else byPrefix(b) ?: byPrefix(a)
    }

    private companion object {
        val WORDS = setOf("QRP", "LH", "LGT", "POTA", "SOTA")
    }
}

/** What an FT8 line says: who sends it, to whom, and the square it gives. */
data class Heard(val cq: Boolean, val from: String, val to: String, val grid: String) {
    companion object {
        fun of(text: String): Heard {
            val t = text.split(' ').filter { it.isNotEmpty() }.map { it.trim('<', '>') }
            val cq = t.firstOrNull() == "CQ"
            // "CQ DX IU2VTM JN45": a word or a number may come before the call
            val at = if (cq && t.size > 2 && !(looksLikeCall(t[1]))) 2 else 1
            val from = t.getOrElse(at) { "" }.takeIf(::looksLikeCall) ?: ""
            val grid = t.lastOrNull()?.takeIf { t.size > at + 1 && Grid.isFour(it) } ?: ""
            return Heard(cq, from, if (cq) "" else t.firstOrNull().orEmpty(), if (from.isEmpty()) "" else grid)
        }

        private fun looksLikeCall(s: String) = s.length >= 3 && s.any { it.isDigit() } && s.any { it.isLetter() } && s.all { it.isLetterOrDigit() || it == '/' }
    }
}
