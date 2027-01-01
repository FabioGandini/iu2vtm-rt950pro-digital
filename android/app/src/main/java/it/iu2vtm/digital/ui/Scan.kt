package it.iu2vtm.digital.ui

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothManager
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.ParcelUuid
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import it.iu2vtm.digital.R
import it.iu2vtm.digital.link.BleTransport
import it.iu2vtm.digital.radio.SIMULATOR

/** What a connection needs; notifications too, so a call is heard with the phone in the pocket. */
val LINK_PERMISSIONS: Array<String> = buildList {
    if (Build.VERSION.SDK_INT >= 31) {
        add(Manifest.permission.BLUETOOTH_SCAN)
        add(Manifest.permission.BLUETOOTH_CONNECT)
    } else {
        add(Manifest.permission.ACCESS_FINE_LOCATION)
    }
    if (Build.VERSION.SDK_INT >= 33) add(Manifest.permission.POST_NOTIFICATIONS)
}.toTypedArray()

fun mayLink(c: Context) = LINK_PERMISSIONS.filter { it != "android.permission.POST_NOTIFICATIONS" }.all { ContextCompat.checkSelfPermission(c, it) == PackageManager.PERMISSION_GRANTED }

private data class Seen(val address: String, val name: String, val rssi: Int, val likely: Boolean)

@SuppressLint("MissingPermission")
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ScanSheet(onClose: () -> Unit, onPick: (address: String, name: String) -> Unit) {
    val ctx = LocalContext.current
    var may by remember { mutableStateOf(mayLink(ctx)) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { may = mayLink(ctx) }
    val found = remember { mutableStateMapOf<String, Seen>() }
    val adapter = remember { ctx.getSystemService(BluetoothManager::class.java)?.adapter }
    val scanner = if (may && adapter?.isEnabled == true) adapter.bluetoothLeScanner else null
    DisposableEffect(scanner) {
        val cb = object : ScanCallback() {
            override fun onScanResult(type: Int, r: ScanResult) {
                val name = r.scanRecord?.deviceName ?: r.device.name ?: return
                val likely = name.equals(BleTransport.NAME, true) || r.scanRecord?.serviceUuids?.contains(ParcelUuid(BleTransport.SERVICE)) == true
                found[r.device.address] = Seen(r.device.address, name, r.rssi, likely)
            }
        }
        scanner?.startScan(null, ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build(), cb)
        onDispose { runCatching { scanner?.stopScan(cb) } }
    }
    ModalBottomSheet(onClose) {
        Column(Modifier.fillMaxWidth().padding(bottom = 24.dp), Arrangement.spacedBy(8.dp)) {
            Text(stringResource(R.string.choose_radio), Modifier.padding(horizontal = 24.dp), style = MaterialTheme.typography.titleLarge)
            if (SIMULATOR.isNotEmpty()) {
                val name = stringResource(R.string.simulator)
                ListItem({ Text(name) }, Modifier.clickable(role = Role.Button) { onPick(SIMULATOR, name) }, colors = PLAIN)
            }
            val dim = MaterialTheme.colorScheme.onSurfaceVariant
            when {
                !may -> Column(Modifier.padding(horizontal = 24.dp), Arrangement.spacedBy(12.dp)) {
                    Text(stringResource(R.string.scan_perm), color = dim)
                    Button({ ask.launch(LINK_PERMISSIONS) }) { Text(stringResource(R.string.scan_allow)) }
                }
                scanner == null -> Text(stringResource(R.string.scan_bt_off), Modifier.padding(horizontal = 24.dp), color = MaterialTheme.colorScheme.error)
                else -> {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                    val (likely, others) = found.values.sortedByDescending { it.rssi }.partition { it.likely }
                    if (likely.isEmpty()) Text(stringResource(if (others.isEmpty()) R.string.scan_looking else R.string.scan_none), Modifier.padding(horizontal = 24.dp), color = dim)
                    LazyColumn {
                        if (likely.isNotEmpty()) item { Head(R.string.scan_likely) }
                        items(likely, key = { it.address }) { Device(it, onPick) }
                        if (others.isNotEmpty()) item { Head(R.string.scan_others) }
                        items(others, key = { it.address }) { Device(it, onPick) }
                    }
                }
            }
        }
    }
}

@Composable
private fun Head(text: Int) = Text(stringResource(text), Modifier.padding(horizontal = 24.dp, vertical = 8.dp), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary)

@Composable
private fun Device(d: Seen, onPick: (String, String) -> Unit) =
    ListItem({ Text(d.name) }, Modifier.clickable(role = Role.Button) { onPick(d.address, d.name) }, supportingContent = { Text("${d.address}  ·  ${d.rssi} dBm") }, colors = PLAIN)

private val PLAIN @Composable get() = ListItemDefaults.colors(containerColor = Color.Transparent)
