package it.iu2vtm.digital.ui

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.LocationManager
import android.os.CancellationSignal
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.location.LocationManagerCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import it.iu2vtm.digital.BuildConfig
import it.iu2vtm.digital.R
import it.iu2vtm.digital.data.Grid
import it.iu2vtm.digital.link.Ft8Cfg
import it.iu2vtm.digital.radio.Ask
import it.iu2vtm.digital.radio.Conn
import it.iu2vtm.digital.radio.Hub
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.coroutines.resume

@Composable
fun RadioScreen(hub: Hub, onChoose: () -> Unit, onConnect: () -> Unit, onDisconnect: () -> Unit, say: (String) -> Unit, modifier: Modifier = Modifier) {
    val conn by hub.conn.collectAsStateWithLifecycle()
    val info by hub.info.collectAsStateWithLifecycle()
    val cfg by hub.cfg.collectAsStateWithLifecycle()
    val set by hub.settings.collectAsStateWithLifecycle()
    val head by hub.head.collectAsStateWithLifecycle()
    val dim = MaterialTheme.colorScheme.onSurfaceVariant
    Column(modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), Arrangement.spacedBy(20.dp)) {
        Section(stringResource(R.string.r_link)) {
            Text(set.name.ifEmpty { stringResource(R.string.r_none) }, style = MaterialTheme.typography.titleMedium)
            if (conn == Conn.ON) {
                Text(stringResource(R.string.r_firmware, info.version), color = dim)
                Text("${stringResource(R.string.r_call)}: ${info.call.ifEmpty { stringResource(R.string.r_no_call) }}", color = if (info.call.isEmpty()) MaterialTheme.colorScheme.error else dim)
                Text("${stringResource(R.string.r_clock)}: ${stringResource(if (info.clockByGps) R.string.r_by_gps else R.string.r_by_phone)}", color = dim)
            } else if (conn == Conn.CONNECTING) {
                Text(stringResource(R.string.connecting), color = dim)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (conn != Conn.OFF) OutlinedButton(onDisconnect) { Text(stringResource(R.string.disconnect)) }
                else {
                    if (set.address.isNotEmpty()) Button(onConnect) { Text(stringResource(R.string.connect)) }
                    OutlinedButton(onChoose) { Text(stringResource(R.string.choose_radio)) }
                }
            }
        }
        cfg?.takeIf { conn == Conn.ON }?.let { c -> Ft8Settings(c, head?.onAir != true, { hub.ask(Ask.Config(it)) }, say) }
        Section(stringResource(R.string.r_alerts)) {
            Toggle(R.string.al_me, set.alertToMe) { hub.change(set.copy(alertToMe = it)) }
            Toggle(R.string.al_country, set.alertCountry) { hub.change(set.copy(alertCountry = it)) }
            Toggle(R.string.al_grid, set.alertGrid) { hub.change(set.copy(alertGrid = it)) }
        }
        Text(stringResource(R.string.r_about, BuildConfig.VERSION_NAME), style = MaterialTheme.typography.bodySmall, color = dim)
    }
}

@Composable
private fun Toggle(text: Int, on: Boolean, change: (Boolean) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(stringResource(text), Modifier.weight(1f))
        Switch(on, change)
    }
}

@Composable
private fun Ft8Settings(c: Ft8Cfg, free: Boolean, save: (Ft8Cfg) -> Unit, say: (String) -> Unit) {
    var n by remember(c) { mutableStateOf(c) }
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val good = n.grid.isEmpty() || Grid.isValid(n.grid)
    val place = {
        scope.launch {
            val g = here(ctx)
            if (g == null) say(ctx.getString(R.string.r_no_fix)) else n = n.copy(grid = g)
        }
        Unit
    }
    val may = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { if (it) place() }
    Section(stringResource(R.string.r_ft8)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                n.grid, { n = n.copy(grid = it.uppercase().filter(Char::isLetterOrDigit).take(6)) }, Modifier.weight(1f), singleLine = true, isError = !good,
                label = { Text(stringResource(R.string.r_grid)) }, supportingText = { Text(stringResource(if (good) R.string.r_grid_how else R.string.r_grid_bad)) },
                keyboardOptions = KeyboardOptions(KeyboardCapitalization.Characters),
            )
            TextButton({
                if (ContextCompat.checkSelfPermission(ctx, Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED) place()
                else may.launch(Manifest.permission.ACCESS_COARSE_LOCATION)
            }) { Text(stringResource(R.string.r_here)) }
        }
        Column {
            Text(stringResource(R.string.r_tone, n.txHz))
            Slider(n.txHz.toFloat(), { n = n.copy(txHz = (it / 50).toInt() * 50) }, valueRange = 200f..2600f)
        }
        Toggle(R.string.r_hold, n.hold) { n = n.copy(hold = it) }
        Text(stringResource(R.string.r_power))
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
            listOf(R.string.p_low, R.string.p_mid, R.string.p_high).forEachIndexed { i, t ->
                SegmentedButton(n.power == i, { n = n.copy(power = i) }, SegmentedButtonDefaults.itemShape(i, 3)) { Text(stringResource(t)) }
            }
        }
        Button({ save(n) }, enabled = good && free && n != c) { Text(stringResource(R.string.save)) }
    }
}

/** The phone's square, from a place it already knows or a fresh one; asked for only when the person taps. */
@SuppressLint("MissingPermission")
private suspend fun here(ctx: Context): String? {
    val m = ctx.getSystemService(LocationManager::class.java)
    val all = m.getProviders(true)
    val last = all.mapNotNull { runCatching { m.getLastKnownLocation(it) }.getOrNull() }.maxByOrNull { it.time }
    if (last != null && System.currentTimeMillis() - last.time < 3600_000) return Grid.of(last.latitude, last.longitude)
    val by = listOf(LocationManager.NETWORK_PROVIDER, LocationManager.GPS_PROVIDER).firstOrNull { it in all } ?: return null
    val now = withTimeoutOrNull(20_000) {
        suspendCancellableCoroutine { k ->
            val stop = CancellationSignal()
            k.invokeOnCancellation { stop.cancel() }
            runCatching { LocationManagerCompat.getCurrentLocation(m, by, stop, ContextCompat.getMainExecutor(ctx)) { k.resume(it) } }.onFailure { k.resume(null) }
        }
    } ?: last
    return now?.let { Grid.of(it.latitude, it.longitude) }
}
