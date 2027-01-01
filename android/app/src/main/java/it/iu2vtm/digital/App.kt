package it.iu2vtm.digital

import android.app.Application
import it.iu2vtm.digital.radio.Hub
import kotlin.concurrent.thread

class App : Application() {
    lateinit var hub: Hub
        private set

    override fun onCreate() {
        super.onCreate()
        hub = Hub(this)
        thread { hub.store.load() }
    }
}
