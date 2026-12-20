// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.annotation.SuppressLint
import android.content.Context
import android.location.Location
import android.location.LocationManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import android.os.CancellationSignal
import java.util.concurrent.Executors
import uniffi.radiopost_android.gridSquare

/**
 * Where the operator is: a position from the phone's GPS (or the network's, when the GPS has
 * none), asked for only while the app is on screen and only when the operator asks. The grid
 * square follows it, kept in the radio's store for ranking gateways and for the station's beacon.
 */
object Where {
    /** A fix older than this ranks no gateway: the operator may have driven away. */
    const val FRESH_MS = 10 * 60 * 1000L

    data class Fix(val lat: Double, val lon: Double, val at: Long, val metres: Float?)

    var fix by mutableStateOf<Fix?>(null); private set
    var locating by mutableStateOf(false); private set

    /** The fix when it is fresh, else null. */
    fun fresh(): Fix? = fix?.takeIf { System.currentTimeMillis() - it.at < FRESH_MS }

    /** The grid square kept, held as state so every screen that shows it redraws when it changes. */
    private var kept by mutableStateOf("")
    @Volatile private var loaded = false

    /** The grid square kept for the radio, or empty. */
    fun grid(context: Context): String {
        if (!loaded) {
            loaded = true
            kept = context.getSharedPreferences("radio", Context.MODE_PRIVATE).getString("grid", "") ?: ""
        }
        return kept
    }

    /** Keeps a typed grid square (or the GPS's) and tells the radio. */
    fun keepGrid(context: Context, grid: String) {
        context.getSharedPreferences("radio", Context.MODE_PRIVATE).edit().putString("grid", grid).apply()
        kept = grid; loaded = true
        Thread { runCatching { Station.radioOf(context).setGrid(grid) } }.start()
    }

    /**
     * Asks for one position; [done] gets what to tell the user, null on success. The caller holds
     * the location permission.
     */
    @SuppressLint("MissingPermission")
    fun locate(context: Context, done: (String?) -> Unit) {
        val app = context.applicationContext
        val lm = app.getSystemService(LocationManager::class.java)
        val provider = listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
            .firstOrNull { runCatching { lm.isProviderEnabled(it) }.getOrDefault(false) }
            ?: return done("location is off: turn it on in the tablet's settings, or type your grid square")
        locating = true
        val signal = CancellationSignal()
        val timer = Thread {
            try {
                Thread.sleep(45_000)
                if (locating) {
                    signal.cancel()
                    locating = false
                    val last = lm.getLastKnownLocation(provider)
                    if (last != null) { take(app, last); done("no new fix in 45 s: used the last one known") }
                    else done("no fix in 45 s: go where the sky is open, or type your grid square")
                }
            } catch (_: InterruptedException) {}
        }
        timer.start()
        lm.getCurrentLocation(provider, signal, Executors.newSingleThreadExecutor()) { loc: Location? ->
            if (!locating) return@getCurrentLocation
            locating = false
            timer.interrupt()
            if (loc == null) done("no fix: go where the sky is open, or type your grid square")
            else { take(app, loc); done(null) }
        }
    }

    private fun take(context: Context, loc: Location) {
        fix = Fix(loc.latitude, loc.longitude, System.currentTimeMillis(), if (loc.hasAccuracy()) loc.accuracy else null)
        keepGrid(context, gridSquare(loc.latitude, loc.longitude, 6u))
    }
}
