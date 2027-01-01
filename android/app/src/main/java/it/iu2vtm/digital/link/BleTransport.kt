package it.iu2vtm.digital.link

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.BluetoothStatusCodes
import android.content.Context
import android.os.Build
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import java.util.UUID

/**
 * The radio's Bluetooth module (BT513): a serial port on characteristic FFE1. Written without response, 20 bytes at a
 * time and paced, since its own port runs at 9600 baud and it drops what comes faster. FF31, the module's control, is
 * never touched.
 */
@SuppressLint("MissingPermission") // asked for before a connection is started
class BleTransport(private val context: Context, private val address: String) : Transport {
    override val incoming = Channel<ByteArray>(Channel.UNLIMITED)
    private var gatt: BluetoothGatt? = null
    private var data: BluetoothGattCharacteristic? = null
    private val ready = CompletableDeferred<Unit>()
    private val written = Channel<Unit>(Channel.CONFLATED)

    @Volatile
    private var closed = false

    override suspend fun open() {
        val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter
        if (adapter == null || !adapter.isEnabled) throw LinkError(LinkError.Kind.NO_BLUETOOTH)
        val device = try {
            adapter.getRemoteDevice(address)
        } catch (_: IllegalArgumentException) {
            throw LinkError(LinkError.Kind.NOT_FOUND)
        }
        gatt = device.connectGatt(context, false, callback, BluetoothDevice.TRANSPORT_LE) ?: throw LinkError(LinkError.Kind.NO_BLUETOOTH)
        withTimeoutOrNull(20_000) { ready.await() } ?: throw LinkError(LinkError.Kind.NOT_FOUND)
    }

    override suspend fun write(b: ByteArray) {
        for (i in b.indices step CHUNK) {
            val g = gatt
            val c = data
            if (closed || g == null || c == null) throw LinkError(LinkError.Kind.LOST)
            while (written.tryReceive().isSuccess) Unit
            if (!put(g, c, b.copyOfRange(i, minOf(i + CHUNK, b.size)))) {
                delay(60)
                if (!put(g, c, b.copyOfRange(i, minOf(i + CHUNK, b.size)))) throw LinkError(LinkError.Kind.LOST)
            }
            withTimeoutOrNull(1_000) { written.receive() }
            delay(PACE_MS)
        }
    }

    private fun put(g: BluetoothGatt, c: BluetoothGattCharacteristic, b: ByteArray): Boolean =
        if (Build.VERSION.SDK_INT >= 33) {
            g.writeCharacteristic(c, b, BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE) == BluetoothStatusCodes.SUCCESS
        } else {
            @Suppress("DEPRECATION")
            run {
                c.writeType = BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
                c.value = b
                g.writeCharacteristic(c)
            }
        }

    override fun close() {
        closed = true
        gatt?.disconnect()
        gatt?.close()
        gatt = null
        incoming.close()
    }

    private fun fail(kind: LinkError.Kind) {
        ready.completeExceptionally(LinkError(kind))
        incoming.close()
        closed = true
    }

    private val callback = object : BluetoothGattCallback() {
        override fun onConnectionStateChange(g: BluetoothGatt, status: Int, state: Int) {
            if (state == BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS) {
                if (!g.discoverServices()) fail(LinkError.Kind.LOST)
            } else if (state == BluetoothProfile.STATE_DISCONNECTED) {
                fail(if (ready.isCompleted) LinkError.Kind.LOST else LinkError.Kind.NOT_FOUND)
            }
        }

        override fun onServicesDiscovered(g: BluetoothGatt, status: Int) {
            val c = g.getService(SERVICE)?.getCharacteristic(DATA) ?: return fail(LinkError.Kind.WRONG_DEVICE)
            val d = c.getDescriptor(CLIENT_CONFIG)
            data = c
            g.setCharacteristicNotification(c, true)
            if (d == null) {
                ready.complete(Unit)
                return
            }
            val on = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
            if (Build.VERSION.SDK_INT >= 33) {
                g.writeDescriptor(d, on)
            } else {
                @Suppress("DEPRECATION")
                run {
                    d.value = on
                    g.writeDescriptor(d)
                }
            }
        }

        override fun onDescriptorWrite(g: BluetoothGatt, d: BluetoothGattDescriptor, status: Int) {
            if (status == BluetoothGatt.GATT_SUCCESS) ready.complete(Unit) else fail(LinkError.Kind.WRONG_DEVICE)
        }

        override fun onCharacteristicWrite(g: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) {
            written.trySend(Unit)
        }

        override fun onCharacteristicChanged(g: BluetoothGatt, c: BluetoothGattCharacteristic, value: ByteArray) {
            incoming.trySend(value)
        }

        @Deprecated("before Android 13")
        @Suppress("DEPRECATION")
        override fun onCharacteristicChanged(g: BluetoothGatt, c: BluetoothGattCharacteristic) {
            if (Build.VERSION.SDK_INT < 33) incoming.trySend(c.value.copyOf())
        }
    }

    companion object {
        private const val CHUNK = 20
        private const val PACE_MS = 25L
        val SERVICE: UUID = UUID.fromString("0000ffe0-0000-1000-8000-00805f9b34fb")
        private val DATA: UUID = UUID.fromString("0000ffe1-0000-1000-8000-00805f9b34fb")
        private val CLIENT_CONFIG: UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")

        /** The name the radio's module gives itself. */
        const val NAME = "walkie-talkie"
    }
}
