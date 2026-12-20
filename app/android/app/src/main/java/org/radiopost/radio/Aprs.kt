// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.content.Context
import kotlin.concurrent.thread
import uniffi.radiopost_android.aprsTag

/**
 * APRS beacons at the interval the operator chose, sent while the station runs, is not in a
 * call, and the operator has said the radio is on 144.390 MHz. The position is the last GPS fix
 * (the app asks for one only on screen, at the operator's word); with none, no beacon goes.
 */
object AprsBeacons {
    const val APRS_MHZ = "144.390"
    @Volatile private var running = false
    @Volatile var lastSent = 0L; private set

    fun start(context: Context) {
        if (running) return
        running = true
        val app = context.applicationContext
        thread(name = "aprs-beacons", isDaemon = true) {
            while (running) {
                try { Thread.sleep(15_000) } catch (_: InterruptedException) { break }
                runCatching { tick(app) }
            }
        }
    }

    fun stop() { running = false }

    /** A radio's own TNC keeps its own APRS frequency; through the sound card the user says so. */
    fun onFrequency(prefs: android.content.SharedPreferences) =
        BluetoothTnc.connected != null || prefs.getBoolean("aprs_freq", false)

    private fun tick(context: Context) {
        val prefs = context.getSharedPreferences("radio", Context.MODE_PRIVATE)
        val every = prefs.getInt("aprs_every_min", 0)
        if (every == 0 || !onFrequency(prefs)) return
        if (BluetoothTnc.connected == null) {
            val st = Station.radioOf(context).state()
            if (!st.running || st.calling != null) return
        }
        if (System.currentTimeMillis() - lastSent < every * 60_000L) return
        sendNow(context)
    }

    /** Sends a position beacon now; what to tell the user, or null when it went. */
    fun sendNow(context: Context): String? {
        val prefs = context.getSharedPreferences("radio", Context.MODE_PRIVATE)
        if (!onFrequency(prefs)) return "put the radio on $APRS_MHZ MHz first, and say so with the switch"
        val fix = Where.fix ?: return "no position yet: press Use GPS on the Settings tab"
        val radio = Station.radioOf(context)
        val precision = prefs.getString("aprs_precision", "grid6") ?: "grid6"
        return try {
            radio.aprsBeacon(fix.lat, fix.lon, precision, comment(context))
            lastSent = System.currentTimeMillis()
            null
        } catch (e: Exception) {
            e.message ?: e.toString()
        }
    }

    /**
     * The beacon's comment: RadioPost, and the P2P channel's tag when the operator asked for it and
     * the station listens there, so another RadioPost station can call from its APRS list.
     */
    fun comment(context: Context): String {
        val prefs = context.getSharedPreferences("radio", Context.MODE_PRIVATE)
        val mhz = prefs.getString("p2p_mhz", "")?.toDoubleOrNull()
        val listening = runCatching { Station.radioOf(context).state().listening }.getOrDefault(false)
        return if (prefs.getBoolean("aprs_tag", false) && listening && mhz != null) {
            "RadioPost " + aprsTag((mhz * 1e6).toLong().toULong(), null)
        } else "RadioPost"
    }

    /** Compass words for a bearing in degrees. */
    fun compass(deg: Double): String {
        val names = arrayOf("N", "NE", "E", "SE", "S", "SW", "W", "NW")
        return names[(((deg % 360) + 360 + 22.5) / 45).toInt() % 8]
    }
}
