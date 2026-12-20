// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Context
import android.content.pm.PackageManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import java.io.IOException
import java.util.UUID
import kotlin.concurrent.thread
import uniffi.radiopost_android.Tnc

/**
 * A radio's own TNC over Bluetooth (Classic, the Serial Port Profile): the TH-D74 and TH-D75,
 * the VR-N76 and VR-N7600, the UV-PRO. The radio makes and hears the packet; the app sends it
 * KISS frames and reads what it heard. Only radios already paired in Android's settings are
 * offered, so the app needs no Bluetooth scan and no location for it.
 */
object BluetoothTnc {
    /** The Serial Port Profile's service. */
    private val SPP: UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")
    private const val TICK_MS = 2_000L

    /** A paired device: its name and address. */
    data class Paired(val name: String, val address: String)

    /** The radio connected, by name, or null. */
    var connected by mutableStateOf<String?>(null); private set
    /** What the connection came to, in words, for the panel. */
    var line by mutableStateOf<String?>(null); private set
    /** Connecting now. */
    var connecting by mutableStateOf(false); private set

    @Volatile private var socket: BluetoothSocket? = null

    /** Set by the screenshot tests: a radio shown as connected, with nothing behind it. */
    @androidx.annotation.VisibleForTesting internal fun sample(name: String?, said: String?) {
        connected = name
        line = said
    }

    fun allowed(context: Context): Boolean =
        ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

    /** The paired devices, or none when Bluetooth is off or not allowed. */
    @SuppressLint("MissingPermission")
    fun paired(context: Context): List<Paired> {
        if (!allowed(context)) return emptyList()
        val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter ?: return emptyList()
        if (!adapter.isEnabled) return emptyList()
        return runCatching {
            adapter.bondedDevices.map { Paired(it.name ?: it.address, it.address) }.sortedBy { it.name }
        }.getOrDefault(emptyList())
    }

    fun bluetoothOn(context: Context): Boolean =
        context.getSystemService(BluetoothManager::class.java)?.adapter?.isEnabled == true

    /** Connects to the paired radio at `address`, off the main thread; the panel follows [line]. */
    @SuppressLint("MissingPermission")
    fun connect(context: Context, device: Paired) {
        if (connecting || connected != null) return
        val app = context.applicationContext
        val adapter = app.getSystemService(BluetoothManager::class.java)?.adapter ?: run {
            line = "this device has no Bluetooth"; return
        }
        connecting = true
        line = "connecting to ${device.name}…"
        thread(name = "tnc-connect", isDaemon = true) {
            val s = try {
                adapter.getRemoteDevice(device.address).createRfcommSocketToServiceRecord(SPP).also { it.connect() }
            } catch (e: IOException) {
                connecting = false
                line = "${device.name} did not answer: is it on, in reach, and its KISS mode on? (${e.message})"
                return@thread
            } catch (e: SecurityException) {
                connecting = false
                line = "allow Nearby devices for RadioPost first"
                return@thread
            }
            val out = s.outputStream
            val port = object : Tnc {
                override fun write(bytes: ByteArray): String? = try {
                    synchronized(this) { out.write(bytes); out.flush() }
                    null
                } catch (e: IOException) {
                    e.message ?: "the connection closed"
                }

                override fun describe() = device.name
            }
            val radio = Station.radioOf(app)
            try {
                radio.tncAttach(port)
            } catch (e: Exception) {
                runCatching { s.close() }
                connecting = false
                line = e.message ?: e.toString()
                return@thread
            }
            socket = s
            connected = device.name
            connecting = false
            line = "connected: APRS goes through ${device.name}"
            app.getSharedPreferences("radio", Context.MODE_PRIVATE).edit().putString("tnc_address", device.address).apply()
            AprsBeacons.start(app)
            thread(name = "tnc-tick", isDaemon = true) {
                while (socket === s) {
                    try { Thread.sleep(TICK_MS) } catch (_: InterruptedException) { break }
                    if (socket === s) radio.tncHeard(ByteArray(0))
                }
            }
            val buf = ByteArray(1024)
            val why = try {
                val input = s.inputStream
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    if (n > 0) radio.tncHeard(buf.copyOf(n))
                }
                "the radio closed the connection"
            } catch (e: IOException) {
                if (socket === s) e.message ?: "the connection closed" else null
            }
            ended(app, s, why)
        }
    }

    /** Disconnects from the radio. */
    fun disconnect(context: Context) {
        val s = socket ?: return
        ended(context.applicationContext, s, null)
        runCatching { s.close() }
    }

    private fun ended(context: Context, s: BluetoothSocket, why: String?) {
        if (socket !== s) return
        socket = null
        val name = connected
        connected = null
        Station.radioOf(context).tncDetach(why)
        line = if (why == null) "disconnected from $name" else "$name disconnected: $why"
        if (!Live.running) AprsBeacons.stop()
    }
}
