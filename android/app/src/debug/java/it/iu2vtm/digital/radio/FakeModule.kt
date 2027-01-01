package it.iu2vtm.digital.radio

import android.annotation.SuppressLint
import android.app.Activity
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothGattServer
import android.bluetooth.BluetoothGattServerCallback
import android.bluetooth.BluetoothGattService
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.AdvertiseCallback
import android.bluetooth.le.AdvertiseData
import android.bluetooth.le.AdvertiseSettings
import android.os.Bundle
import android.util.Log
import android.widget.TextView
import java.net.Socket
import java.util.UUID
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/**
 * For testing the app's real Bluetooth side without a radio: a second (virtual) phone that looks like the radio's
 * Bluetooth module and passes the bytes to the simulated radio on the PC (android/README.md). Debug builds only.
 */
@SuppressLint("MissingPermission")
class FakeModule : Activity() {
    private fun id(n: String) = UUID.fromString("0000$n-0000-1000-8000-00805f9b34fb")
    private lateinit var server: BluetoothGattServer
    private val sent = Semaphore(0)
    @Volatile private var socket: Socket? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(TextView(this).apply { text = "walkie-talkie" })
        val m = getSystemService(BluetoothManager::class.java)
        m.adapter.name = "walkie-talkie"
        val data = BluetoothGattCharacteristic(
            id("ffe1"), BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE or BluetoothGattCharacteristic.PROPERTY_NOTIFY, BluetoothGattCharacteristic.PERMISSION_WRITE,
        )
        data.addDescriptor(BluetoothGattDescriptor(id("2902"), BluetoothGattDescriptor.PERMISSION_READ or BluetoothGattDescriptor.PERMISSION_WRITE))
        server = m.openGattServer(this, object : BluetoothGattServerCallback() {
            override fun onConnectionStateChange(d: BluetoothDevice, status: Int, state: Int) {
                Log.i(TAG, "state $state")
                if (state == BluetoothProfile.STATE_DISCONNECTED) {
                    socket?.close()
                    socket = null
                }
            }

            override fun onCharacteristicWriteRequest(d: BluetoothDevice, r: Int, c: BluetoothGattCharacteristic, p: Boolean, answer: Boolean, o: Int, v: ByteArray) {
                if (v.size > 20) Log.e(TAG, "too long: ${v.size}")
                val s = socket
                thread { runCatching { s?.getOutputStream()?.write(v) } }.join()
            }

            override fun onDescriptorWriteRequest(d: BluetoothDevice, r: Int, c: BluetoothGattDescriptor, p: Boolean, answer: Boolean, o: Int, v: ByteArray) {
                thread { listen(d, data) }
                if (answer) server.sendResponse(d, r, BluetoothGatt.GATT_SUCCESS, 0, null)
            }

            override fun onNotificationSent(d: BluetoothDevice, status: Int) = sent.release()
        })
        server.addService(BluetoothGattService(id("ffe0"), BluetoothGattService.SERVICE_TYPE_PRIMARY).apply { addCharacteristic(data) })
        m.adapter.bluetoothLeAdvertiser.startAdvertising(
            AdvertiseSettings.Builder().setAdvertiseMode(AdvertiseSettings.ADVERTISE_MODE_LOW_LATENCY).setConnectable(true).build(),
            AdvertiseData.Builder().setIncludeDeviceName(true).build(),
            object : AdvertiseCallback() {
                override fun onStartSuccess(s: AdvertiseSettings) { Log.i(TAG, "on") }
                override fun onStartFailure(e: Int) { Log.e(TAG, "advertise $e") }
            },
        )
    }

    private fun listen(d: BluetoothDevice, c: BluetoothGattCharacteristic) = runCatching {
        val s = Socket("10.0.2.2", 7300)
        socket = s
        val b = ByteArray(20)
        while (true) {
            val n = s.getInputStream().read(b)
            if (n <= 0) break
            sent.drainPermits()
            @Suppress("DEPRECATION")
            run {
                c.value = b.copyOf(n)
                server.notifyCharacteristicChanged(d, c, false)
            }
            sent.tryAcquire(1, TimeUnit.SECONDS)
        }
    }

    override fun onDestroy() {
        server.close()
        super.onDestroy()
    }

    private companion object { const val TAG = "FakeModule" }
}
