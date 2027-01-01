package it.iu2vtm.digital.ui

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import it.iu2vtm.digital.R
import it.iu2vtm.digital.data.Adif
import it.iu2vtm.digital.data.Qso
import it.iu2vtm.digital.radio.Ask
import it.iu2vtm.digital.radio.Conn
import it.iu2vtm.digital.radio.Hub
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

private val WHEN = DateTimeFormatter.ofPattern("dd/MM/yy HH:mm").withZone(ZoneOffset.UTC)

@Composable
fun LogScreen(hub: Hub, myGrid: String, say: (String) -> Unit, modifier: Modifier = Modifier) {
    val log by hub.store.log.collectAsStateWithLifecycle()
    val conn by hub.conn.collectAsStateWithLifecycle()
    val syncing by hub.syncing.collectAsStateWithLifecycle()
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var find by rememberSaveable { mutableStateOf("") }
    var menu by remember { mutableStateOf(false) }
    var open by remember { mutableStateOf<Qso?>(null) }
    val l = locale()

    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) scope.launch {
            withContext(Dispatchers.IO) { ctx.contentResolver.openOutputStream(uri, "wt")?.use { it.write(Adif.write(log).toByteArray(Charsets.US_ASCII)) } }
            say(ctx.getString(R.string.saved, log.count { !it.unfinished }))
        }
    }
    val load = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) scope.launch { say(import(ctx, hub, uri)) }
    }

    Column(modifier.fillMaxSize()) {
        if (syncing) LinearProgressIndicator(Modifier.fillMaxWidth())
        Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            val done = log.filter { !it.unfinished }
            val places = remember(log) { done.mapNotNullTo(HashSet()) { hub.countries.of(it.call)?.key }.size }
            Text(stringResource(R.string.log_sum, done.size, places, done.mapNotNullTo(HashSet()) { it.grid.ifEmpty { null } }.size), Modifier.weight(1f), style = MaterialTheme.typography.titleSmall)
            Box {
                IconButton({ menu = true }) { Icon(Icons.Default.MoreVert, stringResource(R.string.tab_log)) }
                DropdownMenu(menu, { menu = false }) {
                    val item = @Composable { text: Int, on: Boolean, act: () -> Unit ->
                        DropdownMenuItem({ Text(stringResource(text)) }, {
                            menu = false
                            act()
                        }, enabled = on)
                    }
                    item(R.string.export_adif, done.isNotEmpty()) { save.launch(fileName()) }
                    item(R.string.share_adif, done.isNotEmpty()) { share(ctx, log) }
                    item(R.string.import_adif, true) { load.launch(arrayOf("*/*")) }
                    item(R.string.sync, conn == Conn.ON && !syncing) { hub.ask(Ask.SyncLog) }
                }
            }
        }
        if (log.isEmpty()) {
            Nothing(R.drawable.ic_log, stringResource(R.string.log_empty), stringResource(R.string.log_empty_how)) {
                Button({ load.launch(arrayOf("*/*")) }) { Text(stringResource(R.string.import_adif)) }
            }
            return@Column
        }
        OutlinedTextField(find, { find = it }, Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), singleLine = true, placeholder = { Text(stringResource(R.string.search)) })
        val shown = remember(log, find) {
            val f = find.trim()
            if (f.isEmpty()) log else log.filter { q ->
                q.call.contains(f, true) || q.grid.startsWith(f, true) || q.band.equals(f, true) || hub.countries.of(q.call)?.let { it.shown(l).contains(f, true) || it.name.contains(f, true) } == true
            }
        }
        LazyColumn(Modifier.weight(1f)) {
            items(shown, key = { "${it.start}${it.call}" }) { q ->
                val c = MaterialTheme.colorScheme
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 60.dp).clickable(role = Role.Button) { open = q }.padding(horizontal = 16.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(q.call, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.SemiBold, style = MaterialTheme.typography.titleMedium)
                        val p = hub.countries.of(q.call)
                        Text(listOfNotNull(p?.let { "${it.flag} ${it.shown(l)}".trim() }, q.grid.ifEmpty { null }).joinToString(" · "), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        Text("${q.band} ${q.mode}", style = MaterialTheme.typography.bodyMedium)
                        Text(WHEN.format(Instant.ofEpochSecond(q.start)), style = MaterialTheme.typography.labelSmall, color = c.onSurfaceVariant)
                        if (q.unfinished) Text(stringResource(R.string.unfinished), style = MaterialTheme.typography.labelSmall, color = c.error)
                    }
                }
                HorizontalDivider(color = c.outlineVariant)
            }
        }
    }

    open?.let { q ->
        val p = hub.countries.of(q.call)
        AlertDialog(
            { open = null },
            title = { Text(q.call, fontFamily = FontFamily.Monospace) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    p?.let { Text("${it.flag} ${it.shown(l)}".trim()) }
                    val way = way(q.myGrid.ifEmpty { myGrid }, q.grid)
                    if (q.grid.isNotEmpty()) Text(listOfNotNull(q.grid, way).joinToString("  ·  "))
                    Text(WHEN.format(Instant.ofEpochSecond(q.start)) + " UTC")
                    Text(listOf(q.band, q.mode, if (q.hz > 0) mhz(q.hz) + " MHz" else "").filter { it.isNotEmpty() }.joinToString("  ·  "))
                    val db = { v: Int? -> v?.let { "%+d dB".format(it) } ?: "–" }
                    Text("${stringResource(R.string.sent_rst)} ${db(q.sent)}   ${stringResource(R.string.rcvd_rst)} ${db(q.rcvd)}")
                    if (q.unfinished) Text(stringResource(R.string.unfinished), color = MaterialTheme.colorScheme.error)
                    if (!q.fromRadio) Text(stringResource(R.string.from_file), color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            },
            confirmButton = { TextButton({ open = null }) { Text(stringResource(R.string.close)) } },
            // one of the radio's would only come back at the next connection
            dismissButton = {
                if (!q.fromRadio) TextButton({
                    scope.launch(Dispatchers.IO) { hub.store.delete(q) }
                    open = null
                }) { Text(stringResource(R.string.delete), color = MaterialTheme.colorScheme.error) }
            },
        )
    }
}

private fun fileName() = "vtm-digital-${LocalDate.now(ZoneOffset.UTC)}.adi"

private suspend fun import(ctx: Context, hub: Hub, uri: Uri): String = withContext(Dispatchers.IO) {
    val got = runCatching { ctx.contentResolver.openInputStream(uri)?.use { Adif.read(it.readBytes()) } }.getOrNull().orEmpty()
    if (got.isEmpty()) ctx.getString(R.string.import_bad) else ctx.getString(R.string.imported, hub.store.put(got), got.size)
}

private fun share(ctx: Context, log: List<Qso>) {
    val dir = File(ctx.cacheDir, "share").apply { mkdirs() }
    val f = File(dir, fileName()).apply { writeBytes(Adif.write(log).toByteArray(Charsets.US_ASCII)) }
    val uri = FileProvider.getUriForFile(ctx, "${ctx.packageName}.files", f)
    val send = Intent(Intent.ACTION_SEND).setType("application/octet-stream").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    send.clipData = ClipData.newRawUri("", uri)
    ctx.startActivity(Intent.createChooser(send, null))
}
