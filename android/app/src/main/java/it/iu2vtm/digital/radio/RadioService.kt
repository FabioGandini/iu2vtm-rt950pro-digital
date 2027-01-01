package it.iu2vtm.digital.radio

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import it.iu2vtm.digital.App
import it.iu2vtm.digital.MainActivity
import it.iu2vtm.digital.R
import it.iu2vtm.digital.link.Ft8Head
import it.iu2vtm.digital.link.LinkError
import it.iu2vtm.digital.link.Refusal
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Keeps the connection while the app is out of sight, and says when somebody calls. */
class RadioService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val hub get() = (application as App).hub
    private var job: Job? = null
    private var wake: PowerManager.WakeLock? = null
    private var shown = ""

    override fun onBind(intent: Intent?) = null

    override fun onCreate() {
        super.onCreate()
        val m = getSystemService(NotificationManager::class.java)
        m.createNotificationChannel(NotificationChannel(LINK, getString(R.string.ch_link), NotificationManager.IMPORTANCE_DEFAULT).apply { setSound(null, null) })
        m.createNotificationChannel(NotificationChannel(CALLS, getString(R.string.ch_calls), NotificationManager.IMPORTANCE_HIGH))
        m.createNotificationChannel(NotificationChannel(NEWS, getString(R.string.ch_news), NotificationManager.IMPORTANCE_DEFAULT))
    }

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        when (intent?.action) {
            STOP_TX -> hub.ask(Ask.Stop)
            CLOSE -> end()
            else -> {
                val type = if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE else 0
                ServiceCompat.startForeground(this, 1, link(getString(R.string.connecting)), type)
                if (job?.isActive != true) job = scope.launch { connect() }
            }
        }
        return START_NOT_STICKY
    }

    /** The app swiped away: nobody is at the controls any more, so nothing stays on air. */
    override fun onTaskRemoved(root: Intent?) {
        end()
    }

    override fun onDestroy() {
        scope.cancel()
        wake?.takeIf { it.isHeld }?.release()
        super.onDestroy()
    }

    private fun end() {
        scope.launch {
            job?.cancelAndJoin()
            withContext(Dispatchers.Main) {
                ServiceCompat.stopForeground(this@RadioService, ServiceCompat.STOP_FOREGROUND_REMOVE)
                stopSelf()
            }
        }
    }

    private suspend fun connect() {
        wake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "vtm:link").apply { acquire(12 * 3600_000L) }
        hub.store.load()
        var been = false
        var fails = 0
        try {
            while (true) {
                while (hub.asks.tryReceive().isSuccess) Unit // nothing asked of an earlier connection goes out now
                hub.conn.value = Conn.CONNECTING
                val t = hub.transport(hub.settings.value.address)
                val s = Session(hub, t, ::heard, ::state)
                val why = try {
                    t.open()
                    s.run()
                    null
                } catch (e: LinkError) {
                    e.kind
                } catch (e: Refusal) {
                    LinkError.Kind.WRONG_DEVICE
                } catch (e: IndexOutOfBoundsException) {
                    LinkError.Kind.WRONG_DEVICE
                } finally {
                    withContext(NonCancellable) { s.goodbye() }
                    t.close()
                    been = been || hub.conn.value == Conn.ON
                    if (hub.conn.value == Conn.ON) fails = 0
                    hub.head.value = null
                    hub.txArmed.value = false
                }
                fails++
                val again = why in setOf(LinkError.Kind.LOST, LinkError.Kind.NO_ANSWER) || been && why == LinkError.Kind.NOT_FOUND
                if (why != null && (fails == 1 || !again)) hub.notes.trySend(Note.Link(why))
                hub.pinWrong = why == LinkError.Kind.PIN_WRONG
                if (why == LinkError.Kind.PIN_NEEDED || why == LinkError.Kind.PIN_WRONG) hub.askPin.value = true
                if (!again || !been && fails >= 3) break
                notify(getString(R.string.reconnecting))
                delay(if (fails < 5) 3_000 else 15_000)
            }
        } finally {
            hub.conn.value = Conn.OFF
            hub.head.value = null
            hub.txArmed.value = false
            wake?.takeIf { it.isHeld }?.release()
        }
        end()
    }

    private fun state(h: Ft8Head) {
        val dial = "%.3f".format(h.dial / 1e5)
        notify(
            when {
                h.onAir -> getString(R.string.n_on_air, dial)
                h.active && h.call.isNotEmpty() -> getString(R.string.n_working, h.call)
                h.active -> getString(R.string.n_active, dial)
                h.up -> getString(R.string.n_listening, dial)
                else -> getString(R.string.n_connected)
            },
            h.active,
        )
    }

    private fun heard(l: Line) {
        val s = hub.settings.value
        val from = listOfNotNull(l.country?.flag, l.country?.shown()).joinToString(" ").trim()
        val first = l.toMe && System.currentTimeMillis() - (callers.put(l.heard.from, System.currentTimeMillis()) ?: 0) > 5 * 60_000
        if (hub.onScreen) return // the list shows it
        when {
            first && s.alertToMe -> tell(CALLS, l.heard.from, getString(R.string.a_calls, l.heard.from), "${l.text}  ·  $from")
            l.heard.cq && l.newCountry && s.alertCountry -> tell(NEWS, "country" + l.country?.key, getString(R.string.a_country, from), "${l.text}  ·  ${l.band}")
            l.heard.cq && l.newGrid && s.alertGrid -> tell(NEWS, "grid" + l.grid, getString(R.string.a_grid, l.grid), "${l.text}  ·  ${l.band}")
        }
    }

    private fun tell(channel: String, tag: String, title: String, text: String) {
        val n = NotificationCompat.Builder(this, channel).setSmallIcon(R.drawable.ic_radio).setContentTitle(title).setContentText(text)
            .setContentIntent(open()).setAutoCancel(true).setTimeoutAfter(10 * 60_000).setGroup(channel)
        if (channel == NEWS) {
            // an open band brings many at once: one notification with the last few, heard once until it is put away
            val m = getSystemService(NotificationManager::class.java)
            if (m.activeNotifications.none { it.tag == NEWS }) news.clear()
            news.removeAll { it.first == tag }
            news.add(0, tag to "$title  ·  $text")
            while (news.size > 6) news.removeAt(news.size - 1)
            n.setOnlyAlertOnce(true).setStyle(NotificationCompat.InboxStyle().also { s -> news.forEach { s.addLine(it.second) } })
        }
        runCatching { getSystemService(NotificationManager::class.java).notify(if (channel == NEWS) NEWS else tag, 2, n.build()) }
    }

    /** When each station last sent us something: only its first call is announced. */
    private val callers = HashMap<String, Long>()
    private val news = ArrayList<Pair<String, String>>()

    private fun notify(text: String, active: Boolean = false) {
        if (shown == "$text$active") return
        shown = "$text$active"
        getSystemService(NotificationManager::class.java).notify(1, link(text, active))
    }

    private fun open() = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE)

    private fun link(text: String, active: Boolean = false): Notification {
        val act = { code: Int, a: String -> PendingIntent.getService(this, code, Intent(this, RadioService::class.java).setAction(a), PendingIntent.FLAG_IMMUTABLE) }
        return NotificationCompat.Builder(this, LINK).setSmallIcon(R.drawable.ic_radio).setContentTitle(getString(R.string.app_name)).setContentText(text)
            .setContentIntent(open()).setOngoing(true).setOnlyAlertOnce(true).setGroup(LINK) // alone, so its stop button is always in sight
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .apply { if (active) addAction(0, getString(R.string.stop_tx), act(1, STOP_TX)) }
            .addAction(0, getString(R.string.disconnect), act(2, CLOSE)).build()
    }

    companion object {
        private const val LINK = "link"
        private const val CALLS = "calls"
        private const val NEWS = "news"
        private const val STOP_TX = "stop"
        private const val CLOSE = "close"

        fun start(c: Context) = ContextCompat.startForegroundService(c, Intent(c, RadioService::class.java))
        fun stop(c: Context) {
            c.startService(Intent(c, RadioService::class.java).setAction(CLOSE))
        }
    }
}
