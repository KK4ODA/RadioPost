// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.radiopost_android.AprsMessage
import uniffi.radiopost_android.AprsStation
import uniffi.radiopost_android.RadioState

/**
 * What every screen shows of the radio, read every 400 ms while the app is on screen: the
 * station's state, the receive audio, the log, the APRS stations and messages. The end of each
 * exchange is judged here, whichever tab is open, and teaches the radio's hiss range.
 */
object Live {
    var state by mutableStateOf<RadioState?>(null); private set
    var lines by mutableStateOf<List<String>>(emptyList()); private set
    var reading by mutableStateOf(AudioWatch.last); private set
    var guiding by mutableStateOf(false); private set
    var keyed by mutableStateOf(false); private set
    var heard by mutableStateOf<List<AprsStation>>(emptyList()); private set
    var aprs by mutableStateOf<List<AprsMessage>>(emptyList()); private set
    /** The volume knob moved: what to say, until dismissed. */
    var knob by mutableStateOf<String?>(null)
    /** The last exchange's frames, in words, and whether they were out of range. */
    var exchangeNote by mutableStateOf<String?>(null); private set
    var exchangeBad by mutableStateOf(false); private set
    /** What the last action came to, for the Radio tab. */
    var said by mutableStateOf<String?>(null)
    /** Since when (ms) the current call has run, or 0. */
    var callingSince by mutableStateOf(0L); private set

    val running get() = state?.running == true

    /** Set by the screenshot tests, which fill the state with sample data by hand: the loop then reads no station. */
    @androidx.annotation.VisibleForTesting internal var sample = false

    suspend fun run(context: Context) {
        if (sample) return
        val radio = Station.radioOf(context)
        AudioWatch.loadRange(context)
        var wasCalling = false
        var tick = 0
        while (true) {
            state = radio.state()
            reading = AudioWatch.last
            guiding = LevelByEar.running
            keyed = Station.keyed
            AudioWatch.knobMoved?.let {
                AudioWatch.knobMoved = null
                LevelByEar.hissDb = it
                knob = "The volume knob moved: the hiss is now %.0f dBFS.".format(it)
            }
            val callingNow = state?.calling != null
            if (callingNow && !wasCalling) { AudioWatch.exchangeBegins(); callingSince = System.currentTimeMillis() }
            if (!callingNow && wasCalling) { callingSince = 0L; judgeExchange(context) }
            wasCalling = callingNow
            lines = radio.lines().takeLast(60)
            if (tick % 5 == 0) {
                val f = Where.fresh()
                heard = withContext(Dispatchers.IO) { radio.aprsHeard(f?.lat, f?.lon) }
                aprs = withContext(Dispatchers.IO) { radio.aprsMessages() }
            }
            tick++
            delay(400)
        }
    }

    private fun judgeExchange(context: Context) {
        val got = AudioWatch.exchangeEnds() ?: run { exchangeNote = null; return }
        val hiss = LevelByEar.hissDb
        val hissSaid = hiss?.let { ", hiss set at %.0f".format(it) } ?: ""
        exchangeBad = got < AudioWatch.SIGNAL_LOW_DB || got > AudioWatch.SIGNAL_HIGH_DB
        exchangeNote = when {
            got < AudioWatch.SIGNAL_LOW_DB ->
                "The last exchange's frames came in too quiet (%.0f dBFS%s): turn the radio's volume up a little.".format(got, hissSaid)
            got > AudioWatch.SIGNAL_HIGH_DB ->
                "The last exchange's frames came in too loud (%.0f dBFS%s): turn the radio's volume down a little.".format(got, hissSaid)
            else -> "Last exchange: frames at %.0f dBFS%s, in range.".format(got, hissSaid)
        }
        if (hiss != null) AudioWatch.learn(context, got, hiss)?.let { exchangeNote = exchangeNote + " " + it }
        if (exchangeBad) LevelByEar.chime(context)
    }
}
