package it.iu2vtm.digital

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import it.iu2vtm.digital.data.Grid
import it.iu2vtm.digital.radio.Hub
import it.iu2vtm.digital.radio.RadioService
import it.iu2vtm.digital.ui.LINK_PERMISSIONS
import it.iu2vtm.digital.ui.LiveScreen
import it.iu2vtm.digital.ui.LogScreen
import it.iu2vtm.digital.ui.MapScreen
import it.iu2vtm.digital.ui.RadioScreen
import it.iu2vtm.digital.ui.ScanSheet
import it.iu2vtm.digital.ui.VtmTheme
import it.iu2vtm.digital.ui.mayLink
import it.iu2vtm.digital.ui.words
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val hub = (application as App).hub
        setContent { VtmTheme { Main(hub) } }
    }

    override fun onStart() {
        super.onStart()
        (application as App).hub.onScreen = true
    }

    override fun onStop() {
        (application as App).hub.onScreen = false
        super.onStop()
    }
}

private val TABS = listOf(R.string.tab_live to R.drawable.ic_live, R.string.tab_log to R.drawable.ic_log, R.string.tab_map to R.drawable.ic_map, R.string.tab_radio to R.drawable.ic_radio)

@Composable
private fun Main(hub: Hub) {
    val ctx = LocalContext.current
    var tab by rememberSaveable { mutableIntStateOf(0) }
    var scan by rememberSaveable { mutableStateOf(false) }
    val bar = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val cfg by hub.cfg.collectAsStateWithLifecycle()
    val log by hub.store.log.collectAsStateWithLifecycle()
    val askPin by hub.askPin.collectAsStateWithLifecycle()
    // the radio's locator, else the one it last logged with
    val myGrid = cfg?.grid?.take(4)?.takeIf(Grid::isFour) ?: log.firstOrNull { it.myGrid.isNotEmpty() }?.myGrid.orEmpty()
    val say = { s: String -> scope.launch { bar.showSnackbar(s) }; Unit }
    val may = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { if (mayLink(ctx)) RadioService.start(ctx) else scan = true }
    val connect = { if (mayLink(ctx)) RadioService.start(ctx) else may.launch(LINK_PERMISSIONS) }

    LaunchedEffect(Unit) {
        for (n in hub.notes) bar.showSnackbar(ctx.words(n))
    }
    Scaffold(
        snackbarHost = { SnackbarHost(bar) },
        bottomBar = {
            NavigationBar {
                TABS.forEachIndexed { i, (name, icon) ->
                    NavigationBarItem(tab == i, { tab = i }, { Icon(painterResource(icon), null) }, label = { Text(stringResource(name)) })
                }
            }
        },
    ) { pad ->
        val m = Modifier.padding(pad).consumeWindowInsets(pad)
        when (tab) {
            0 -> LiveScreen(hub, myGrid, connect, { scan = true }, m)
            1 -> LogScreen(hub, myGrid, say, m)
            2 -> MapScreen(hub, myGrid, m)
            else -> RadioScreen(hub, { scan = true }, connect, { RadioService.stop(ctx) }, say, m)
        }
    }
    if (scan) ScanSheet({ scan = false }) { address, name ->
        scan = false
        hub.change(hub.settings.value.copy(address = address, name = name))
        connect()
        tab = 0
    }
    if (askPin) Pin(hub.pinWrong, { hub.askPin.value = false }) {
        hub.pin = it
        hub.askPin.value = false
        connect()
    }
}

@Composable
private fun Pin(wrong: Boolean, onClose: () -> Unit, onPin: (String) -> Unit) {
    var pin by remember { mutableStateOf("") }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    AlertDialog(
        onClose,
        title = { Text(stringResource(R.string.pin_title)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(stringResource(R.string.pin_body))
                OutlinedTextField(pin, { pin = it.filter(Char::isDigit).take(6) }, Modifier.focusRequester(focus), singleLine = true, isError = wrong && pin.isEmpty(),
                    supportingText = { if (wrong && pin.isEmpty()) Text(stringResource(R.string.e_pin)) }, visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword))
            }
        },
        confirmButton = { Button({ onPin(pin) }, enabled = pin.length >= 4) { Text(stringResource(R.string.connect)) } },
        dismissButton = { TextButton(onClose) { Text(stringResource(R.string.cancel)) } },
    )
}
