package it.iu2vtm.digital.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import it.iu2vtm.digital.R
import it.iu2vtm.digital.data.Bands
import it.iu2vtm.digital.link.Ft8Head
import it.iu2vtm.digital.radio.Ask
import it.iu2vtm.digital.radio.Conn
import it.iu2vtm.digital.radio.Hub
import it.iu2vtm.digital.radio.Line
import kotlinx.coroutines.delay
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

private val HMS = DateTimeFormatter.ofPattern("HH:mm:ss").withZone(ZoneOffset.UTC)

private enum class Show(val label: Int) { ALL(R.string.f_all), CQ(R.string.f_cq), ME(R.string.f_me), NEW(R.string.f_new) }

@Composable
fun LiveScreen(hub: Hub, myGrid: String, onConnect: () -> Unit, onChoose: () -> Unit, modifier: Modifier = Modifier) {
    val conn by hub.conn.collectAsStateWithLifecycle()
    val head by hub.head.collectAsStateWithLifecycle()
    val lines by hub.lines.collectAsStateWithLifecycle()
    val armed by hub.txArmed.collectAsStateWithLifecycle()
    val set by hub.settings.collectAsStateWithLifecycle()
    var show by rememberSaveable { mutableStateOf(Show.ALL) }
    var picked by remember { mutableStateOf<Line?>(null) }
    var bands by remember { mutableStateOf(false) }
    var wants by remember { mutableStateOf<Ask?>(null) }
    val h = head
    val send = { a: Ask -> if (armed) hub.ask(a) else wants = a }

    Column(modifier.fillMaxSize()) {
        if (conn == Conn.ON && h != null) Status(h) { bands = true }
        else if (lines.isNotEmpty()) {
            val c = MaterialTheme.colorScheme
            Surface(color = c.errorContainer, contentColor = c.onErrorContainer) {
                Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    Text(stringResource(if (conn == Conn.OFF) R.string.not_connected else R.string.reconnecting), Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                    if (conn == Conn.OFF) Button(onConnect) { Text(stringResource(R.string.connect)) }
                }
            }
        }
        when {
            conn == Conn.OFF && lines.isEmpty() -> Nothing(R.drawable.ic_radio, stringResource(R.string.not_connected), stringResource(R.string.not_connected_how)) {
                if (set.address.isNotEmpty()) Button(onConnect) { Text(stringResource(R.string.connect)) }
                OutlinedButton(onChoose) { Text(stringResource(R.string.choose_radio)) }
            }
            conn == Conn.CONNECTING && lines.isEmpty() -> Nothing(R.drawable.ic_radio, stringResource(R.string.connecting), "") { LinearProgressIndicator(Modifier.width(160.dp)) }
            h != null && !h.up && lines.isEmpty() -> Nothing(R.drawable.ic_live, stringResource(R.string.ft8_closed), stringResource(R.string.ft8_closed_how)) {
                Button({ hub.ask(Ask.Open(0xFF, null)) }) { Text(stringResource(R.string.open_ft8)) }
            }
            else -> {
                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp), Arrangement.spacedBy(8.dp)) {
                    Show.entries.forEach { s -> FilterChip(show == s, { show = s }, { Text(stringResource(s.label)) }) }
                }
                val seen = lines.filter {
                    when (show) {
                        Show.ALL -> true
                        Show.CQ -> it.heard.cq && !it.sent
                        Show.ME -> it.toMe || it.sent
                        Show.NEW -> it.newCountry || it.newGrid
                    }
                }.asReversed()
                if (seen.isEmpty()) {
                    Nothing(R.drawable.ic_live, stringResource(R.string.nothing_heard), stringResource(R.string.nothing_heard_how), Modifier.weight(1f))
                } else {
                    Lines(seen, Modifier.weight(1f)) { picked = it }
                }
            }
        }
        if (conn == Conn.ON && h != null && (h.up || h.active)) Controls(h, { send(Ask.Cq) }, { on -> if (on) send(Ask.Auto(true)) else hub.ask(Ask.Stop) }, { hub.ask(Ask.Stop) })
        else if (conn == Conn.ON && h != null && lines.isNotEmpty()) {
            OutlinedButton({ hub.ask(Ask.Open(0xFF, null)) }, Modifier.fillMaxWidth().padding(12.dp)) { Text(stringResource(R.string.open_ft8)) }
        }
    }

    picked?.let { l ->
        Station(l, myGrid, h, { picked = null }) {
            picked = null
            send(Ask.Answer(l.row))
        }
    }
    if (bands && h != null) BandSheet(h, { bands = false }) { b, ft4 -> hub.ask(Ask.Open(b, ft4)) }
    wants?.let { a ->
        val dial = h?.dial?.times(10) ?: 0
        AlertDialog(
            { wants = null },
            title = { Text(stringResource(R.string.tx_title)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(stringResource(R.string.tx_body, mhz(dial + (h?.txHz ?: 0))))
                    if (Bands.needsFilter(dial)) Text(stringResource(R.string.tx_filter), color = MaterialTheme.colorScheme.error)
                    Text(stringResource(R.string.tx_untried))
                }
            },
            confirmButton = {
                Button({
                    hub.txArmed.value = true
                    hub.ask(a)
                    wants = null
                }) { Text(stringResource(R.string.tx_yes)) }
            },
            dismissButton = { TextButton({ wants = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }
}

/** The dial, the time and how far the period is; red while on air. */
@Composable
private fun Status(h: Ft8Head, onBand: () -> Unit) {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            now = System.currentTimeMillis()
            delay(100)
        }
    }
    val c = MaterialTheme.colorScheme
    Surface(color = if (h.onAir) c.errorContainer else c.surfaceContainer, contentColor = if (h.onAir) c.onErrorContainer else c.onSurface) {
        Column(Modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f).clickable(enabled = !h.onAir, role = Role.Button, onClick = onBand)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(mhz(h.dial * 10), fontSize = 26.sp, fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace)
                        Text("▾", color = c.primary)
                    }
                    Text("${Bands.DIALS.getOrNull(h.band)?.name ?: ""} · ${if (h.ft4) "FT4" else "FT8"}", style = MaterialTheme.typography.bodyMedium)
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text(HMS.format(Instant.ofEpochMilli(now)), fontSize = 18.sp, fontFamily = FontFamily.Monospace)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        if (h.dry) Tag(stringResource(R.string.dry), c.tertiaryContainer, c.onTertiaryContainer)
                        Text(
                            stringResource(if (!h.clock) R.string.no_clock else if (h.onAir) R.string.on_air else R.string.receiving),
                            style = MaterialTheme.typography.labelLarge, color = if (h.onAir) c.onErrorContainer else if (h.clock) c.tertiary else c.error,
                        )
                    }
                }
            }
            LinearProgressIndicator(
                { now % h.periodMs / h.periodMs.toFloat() }, Modifier.fillMaxWidth(),
                color = if (h.onAir) c.error else c.primary, trackColor = c.surfaceContainerHighest, drawStopIndicator = {},
            )
        }
    }
}

@Composable
private fun Lines(lines: List<Line>, modifier: Modifier, onPick: (Line) -> Unit) {
    val list = rememberLazyListState()
    val first = lines.first().key
    // the newest stays in sight, unless the person has gone down the list
    var follow by remember { mutableStateOf(true) }
    val dragged by list.interactionSource.collectIsDraggedAsState()
    LaunchedEffect(dragged) { if (dragged) follow = false }
    LaunchedEffect(list.isScrollInProgress) { if (!list.isScrollInProgress && !list.canScrollBackward) follow = true }
    LaunchedEffect(first, follow) { if (follow) list.scrollToItem(0) }
    val l = locale()
    LazyColumn(modifier.fillMaxWidth(), list) {
        items(lines, key = { it.key }) { line ->
            val c = MaterialTheme.colorScheme
            Surface(color = if (line.sent) c.errorContainer.copy(alpha = .35f) else if (line.toMe) c.primaryContainer else c.surface) {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 56.dp).clickable(enabled = !line.sent, role = Role.Button) { onPick(line) }.padding(horizontal = 16.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(Modifier.widthIn(min = 34.dp), horizontalAlignment = Alignment.End) {
                        Text(if (line.sent) "TX" else "%+d".format(line.snr), fontFamily = FontFamily.Monospace, color = if (line.sent) c.error else c.onSurfaceVariant, softWrap = false)
                    }
                    Column(Modifier.weight(1f)) {
                        Text(line.text, fontFamily = FontFamily.Monospace, fontSize = 17.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = if (line.heard.cq || line.toMe) FontWeight.SemiBold else null)
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                            line.country?.let { Text("${it.flag} ${it.shown(l)}".trim(), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, false)) }
                            if (line.newCountry) Tag(stringResource(R.string.new_country), c.tertiaryContainer, c.onTertiaryContainer)
                            else if (line.worked) Tag(stringResource(R.string.worked), c.surfaceContainerHighest, c.onSurfaceVariant)
                            else if (line.newGrid) Tag(stringResource(R.string.new_grid), c.secondaryContainer, c.onSecondaryContainer)
                        }
                    }
                    Text(HMS.format(Instant.ofEpochMilli(line.startMs)), style = MaterialTheme.typography.labelSmall, fontFamily = FontFamily.Monospace, color = c.onSurfaceVariant)
                }
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        }
    }
}

@Composable
private fun Controls(h: Ft8Head, onCq: () -> Unit, onAuto: (Boolean) -> Unit, onStop: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Surface(color = c.surfaceContainer) {
        Column(Modifier.fillMaxWidth().padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (h.active) {
                Text(
                    when {
                        h.done && h.cq == 0 -> stringResource(R.string.contact_done, h.call)
                        h.call.isNotEmpty() && !h.done -> stringResource(R.string.working, h.call)
                        h.cq != 0 -> stringResource(R.string.calling_cq, h.cqLeft)
                        else -> stringResource(R.string.auto_on)
                    },
                    Modifier.padding(horizontal = 4.dp), style = MaterialTheme.typography.titleMedium,
                )
                if (h.done && h.cq == 0) OutlinedButton(onCq, Modifier.fillMaxWidth().heightIn(min = 48.dp)) { Text(stringResource(R.string.call_cq)) }
                Button(onStop, Modifier.fillMaxWidth().heightIn(min = 56.dp), colors = ButtonDefaults.buttonColors(c.error, c.onError)) {
                    Text(stringResource(R.string.stop), fontSize = 20.sp, fontWeight = FontWeight.Bold)
                }
            } else if (!Bands.canTx(h.dial * 10)) {
                Text(stringResource(R.string.rx_only), Modifier.padding(8.dp), color = c.onSurfaceVariant)
            } else {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onCq, Modifier.weight(1f).heightIn(min = 52.dp)) { Text(stringResource(R.string.call_cq)) }
                    OutlinedButton({ onAuto(true) }, Modifier.weight(1f).heightIn(min = 52.dp)) { Text(stringResource(R.string.auto)) }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Station(l: Line, myGrid: String, h: Ft8Head?, onClose: () -> Unit, onAnswer: () -> Unit) {
    val c = MaterialTheme.colorScheme
    ModalBottomSheet(onClose) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(l.heard.from.ifEmpty { l.text }, style = MaterialTheme.typography.headlineMedium, fontFamily = FontFamily.Monospace)
            l.country?.let { Text("${it.flag} ${it.shown(locale())}".trim(), style = MaterialTheme.typography.titleMedium) }
            val way = if (l.grid.isNotEmpty()) way(myGrid, l.grid) else null
            Text(listOfNotNull(l.grid.ifEmpty { null }, way).joinToString("  ·  "), color = c.onSurfaceVariant)
            Text("${l.text}   ${"%+d".format(l.snr)} dB   ${l.hz} Hz", fontFamily = FontFamily.Monospace, color = c.onSurfaceVariant)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                if (l.newCountry) Tag(stringResource(R.string.new_country), c.tertiaryContainer, c.onTertiaryContainer)
                if (l.newGrid) Tag(stringResource(R.string.new_grid), c.secondaryContainer, c.onSecondaryContainer)
                if (l.worked) Tag(stringResource(R.string.worked), c.surfaceContainerHighest, c.onSurfaceVariant)
            }
            val held = h != null && h.up && l.row in h.first until h.next
            when {
                l.heard.from.isEmpty() || h == null -> Unit
                !Bands.canTx(h.dial * 10) -> Text(stringResource(R.string.rx_only), color = c.onSurfaceVariant)
                l.band != Bands.DIALS.getOrNull(h.band)?.name -> Text(stringResource(R.string.other_band, l.band), color = c.onSurfaceVariant)
                !held -> Text(stringResource(R.string.too_old), color = c.onSurfaceVariant)
                else -> Button(onAnswer, Modifier.fillMaxWidth().padding(top = 8.dp).heightIn(min = 52.dp)) { Text(stringResource(R.string.answer, l.heard.from)) }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BandSheet(h: Ft8Head, onClose: () -> Unit, onPick: (Int, Boolean) -> Unit) {
    val c = MaterialTheme.colorScheme
    ModalBottomSheet(onClose) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(stringResource(R.string.band_title), style = MaterialTheme.typography.titleLarge)
            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                listOf(false, true).forEachIndexed { i, ft4 ->
                    SegmentedButton(h.ft4 == ft4, { onPick(0xFF, ft4) }, SegmentedButtonDefaults.itemShape(i, 2)) { Text(if (ft4) "FT4" else "FT8") }
                }
            }
            LazyColumn(Modifier.fillMaxWidth(), rememberLazyListState((h.band - 2).coerceAtLeast(0))) {
                items(Bands.DIALS.size) { i ->
                    val d = Bands.DIALS[i]
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable(role = Role.Button) {
                            onPick(i, h.ft4)
                            onClose()
                        }.padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(d.name, Modifier.width(72.dp), fontWeight = FontWeight.SemiBold, color = if (i == h.band) c.primary else c.onSurface)
                        Text(mhz(d.hz(h.ft4)), Modifier.weight(1f), fontFamily = FontFamily.Monospace, color = if (i == h.band) c.primary else c.onSurface)
                        if (!Bands.canTx(d.hz(h.ft4))) Text(stringResource(R.string.rx_short), style = MaterialTheme.typography.labelSmall, color = c.onSurfaceVariant)
                    }
                }
            }
        }
    }
}
