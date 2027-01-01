package it.iu2vtm.digital.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import it.iu2vtm.digital.R
import it.iu2vtm.digital.data.Bands
import it.iu2vtm.digital.data.Grid
import it.iu2vtm.digital.radio.Hub
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.DataInputStream

/** Longitude to the right, latitude down, in degrees from the top left: the map's own coordinates. */
private fun world(lat: Double, lon: Double) = Offset((lon + 180).toFloat(), (90 - lat).toFloat())

private class Spot(val grid: String, val at: Offset, val calls: MutableSet<String>, val worked: Boolean)

@Composable
fun MapScreen(hub: Hub, myGrid: String, modifier: Modifier = Modifier) {
    val ctx = LocalContext.current
    val land by produceState<Path?>(null) {
        value = withContext(Dispatchers.Default) {
            Path().also { p ->
                DataInputStream(ctx.assets.open("world.dat").buffered()).use { s ->
                    while (s.available() > 0) {
                        repeat(s.readUnsignedShort()) { i ->
                            val lon = s.readShort() / 100.0
                            val o = world(s.readShort() / 100.0, lon)
                            if (i == 0) p.moveTo(o.x, o.y) else p.lineTo(o.x, o.y)
                        }
                        p.close()
                    }
                }
            }
        }
    }
    val log by hub.store.log.collectAsStateWithLifecycle()
    val lines by hub.lines.collectAsStateWithLifecycle()
    var band by rememberSaveable { mutableStateOf("") }
    val spots = remember(log, lines, band) {
        val out = LinkedHashMap<String, Spot>()
        for (q in log) {
            if (q.unfinished || band.isNotEmpty() && q.band != band) continue
            val c = Grid.centre(q.grid) ?: continue
            out.getOrPut(q.grid) { Spot(q.grid, world(c.first, c.second), LinkedHashSet(), true) }.calls += q.call
        }
        val since = System.currentTimeMillis() - 30 * 60_000
        for (l in lines) {
            if (l.sent || l.startMs < since || band.isNotEmpty() && l.band != band) continue
            val c = Grid.centre(l.grid) ?: continue
            out.getOrPut(l.grid) { Spot(l.grid, world(c.first, c.second), LinkedHashSet(), false) }.calls += l.heard.from
        }
        out.values.toList()
    }
    val home = Grid.centre(myGrid)?.let { world(it.first, it.second) }
    var size by remember { mutableStateOf(IntSize.Zero) }
    // pixels a degree, and the map's point at the screen's centre
    var zoom by rememberSaveable { mutableStateOf(0f) }
    var cx by rememberSaveable { mutableStateOf(0f) }
    var cy by rememberSaveable { mutableStateOf(0f) }
    var picked by remember { mutableStateOf<String?>(null) }
    val least = if (size.width == 0) 1f else maxOf(size.width / 360f, size.height / 180f * .6f)
    if (zoom == 0f && size.width > 0) {
        zoom = size.width / 70f
        cx = home?.x ?: world(45.0, 10.0).x
        cy = home?.y ?: world(45.0, 10.0).y
    }
    fun at(o: Offset) = Offset(size.width / 2 + (o.x - cx) * zoom, size.height / 2 + (o.y - cy) * zoom)

    Column(modifier.fillMaxSize()) {
        val bands = remember(log, lines) { Bands.NAMES.filter { b -> log.any { it.band == b } || lines.any { it.band == b } } }
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp), Arrangement.spacedBy(8.dp)) {
            FilterChip(band.isEmpty(), { band = "" }, { Text(stringResource(R.string.all_bands)) })
            bands.forEach { b -> FilterChip(band == b, { band = b }, { Text(b) }) }
        }
        val c = MaterialTheme.colorScheme
        Box(Modifier.weight(1f).fillMaxWidth()) {
            Canvas(
                Modifier.fillMaxSize().clipToBounds().onSizeChanged { size = it }
                    .pointerInput(least) {
                        detectTransformGestures { mid, pan, by, _ ->
                            val z = (zoom * by).coerceIn(least, 200f)
                            // the point under the fingers stays under them
                            val fx = cx + (mid.x - size.width / 2) / zoom
                            val fy = cy + (mid.y - size.height / 2) / zoom
                            cx = (fx - (mid.x + pan.x - size.width / 2) / z).coerceIn(0f, 360f)
                            cy = (fy - (mid.y + pan.y - size.height / 2) / z).coerceIn(0f, 180f)
                            zoom = z
                        }
                    }
                    .pointerInput(spots) {
                        detectTapGestures(onDoubleTap = { zoom = (zoom * 2).coerceAtMost(200f) }) { tap ->
                            picked = spots.minByOrNull { (at(it.at) - tap).getDistance() }?.takeIf { (at(it.at) - tap).getDistance() < 28.dp.toPx() }?.grid
                        }
                    },
            ) {
                drawRect(c.surfaceContainerLowest)
                withTransform({
                    translate(size.width / 2f - cx * zoom, size.height / 2f - cy * zoom)
                    scale(zoom, zoom, Offset.Zero)
                }) {
                    land?.let {
                        drawPath(it, c.surfaceContainerHighest)
                        drawPath(it, c.outline, style = Stroke(1f / zoom))
                    }
                    // the squares worked, as they really lie: 2 degrees by 1
                    for (s in spots) if (s.worked) drawRect(c.primary.copy(alpha = .28f), Offset(s.at.x - 1f, s.at.y - .5f), Size(2f, 1f))
                }
                picked?.let { g -> spots.firstOrNull { it.grid == g } }?.let { s -> home?.let { drawLine(c.secondary, at(it), at(s.at), 2.dp.toPx()) } }
                for (s in spots) {
                    val o = at(s.at)
                    if (s.worked) drawCircle(c.primary, 5.dp.toPx(), o) else drawCircle(c.tertiary, 5.dp.toPx(), o, style = Stroke(2.dp.toPx()))
                    if (s.grid == picked) drawCircle(c.secondary, 10.dp.toPx(), o, style = Stroke(2.dp.toPx()))
                }
                home?.let {
                    val o = at(it)
                    drawCircle(c.onSurface, 7.dp.toPx(), o, style = Stroke(2.dp.toPx()))
                    drawCircle(c.onSurface, 2.5f.dp.toPx(), o)
                }
            }
            Surface(Modifier.align(Alignment.BottomCenter).padding(12.dp), RoundedCornerShape(12.dp), c.surfaceContainerHigh) {
                val s = spots.firstOrNull { it.grid == picked }
                Column(Modifier.padding(horizontal = 16.dp, vertical = 10.dp)) {
                    if (s == null) {
                        Text(stringResource(if (spots.isEmpty()) R.string.map_none else R.string.map_key), style = MaterialTheme.typography.bodySmall)
                    } else {
                        Text(listOfNotNull(s.grid, way(myGrid, s.grid)).joinToString("  ·  "), style = MaterialTheme.typography.titleSmall)
                        val who = s.calls.take(6)
                        Text(who.joinToString("  ") + if (s.calls.size > who.size) "  +${s.calls.size - who.size}" else "", fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodyMedium)
                        hub.countries.of(who.first())?.let { Text("${it.flag} ${it.shown(locale())}".trim(), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant) }
                    }
                }
            }
        }
    }
}
