// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * What the receive audio is doing, read from the interface's capture as Aether's FM squelch reads
 * it (`air/fm.rs`, `FmSquelch`): its level, its peaks, and whether it is a receiver's noise. An FM
 * receiver's noise keeps much of its power above 10 kHz, where a station's audio has little, so a
 * window whose share up there is over -14 dB against 300-2700 Hz is noise: the squelch is open.
 * A radio whose speaker audio is cut above the voice band never reads as noise; for it a long
 * stretch of audio with no break is what says the squelch may be open.
 *
 * The hiss is read while the operator holds the HT's monitor key, and the frames of each exchange
 * are measured so the two can be compared: the hiss range is learned per radio from that gap.
 */
object AudioWatch {
    /** The hiss's good range before anything is learned of a radio, dBFS RMS. */
    const val HISS_LOW_DEFAULT = -28.0
    const val HISS_HIGH_DEFAULT = -16.0
    /** The loudest hiss allowed whatever is learned: louder risks clipping on a strong signal. */
    private const val HISS_CEILING_DB = -13.0
    /** Gaps kept per radio; the range comes from their median. */
    private const val GAPS_KEPT = 5
    /**
     * The hiss's good range for the radio in use, dBFS RMS. A radio's frames come in a fixed
     * number of decibels above or below its open-squelch hiss at the same volume (the gap: about
     * 0 dB on the AR-5RM), so once that gap is measured the hiss range is the signal's good range
     * moved by it, 3 dB in from each end.
     */
    @Volatile var hissLow = HISS_LOW_DEFAULT; private set
    @Volatile var hissHigh = HISS_HIGH_DEFAULT; private set
    /** The radio the range is for, as chosen on the Settings tab. */
    @Volatile var radioName = "FT5D"; private set
    /** How many exchanges the range was learned from, 0 for the first guess. */
    @Volatile var learnedFrom = 0; private set
    /** The gap the range rests on, dB (frames minus hiss), or null. */
    @Volatile var gapDb: Double? = null; private set
    /** A received signal's good range, dBFS RMS (the Phase A bench's plateau, -36 to -10.5). */
    const val SIGNAL_LOW_DB = -36.0
    const val SIGNAL_HIGH_DB = -10.0
    /** A sample this close to full scale counts as clipped. */
    private const val CLIP = 0.98f
    /** Under this the squelch is shut (or nothing is plugged in). */
    private const val SILENT_DB = -70.0
    /** Over this share above 10 kHz, the audio is a receiver's noise. */
    private const val NOISE_SHARE_DB = -14.0
    /** Audio with no break this long, not noise, may be an open squelch cut above the voice band. */
    private const val STEADY_S = 20.0
    /** A step in the open squelch's noise this large is the volume knob. */
    private const val KNOB_STEP_DB = 4.0

    enum class Squelch { CLOSED, OPEN, SIGNAL }

    /** The radio list's name for a Baofeng-type HT on a K1 cable. */
    const val K1_RADIO = "Baofeng (K1)"

    /** One window's reading (200 ms). */
    data class Reading(
        val rmsDb: Double,
        val peakDb: Double,
        val clipped: Int,
        val squelch: Squelch,
        /** Seconds the audio has run without a break, as a signal (not noise). */
        val steadyS: Double,
    )

    @Volatile var last: Reading = Reading(-120.0, -120.0, 0, Squelch.CLOSED, 0.0); private set
    /** The volume knob moved: the noise's new level, until read. */
    @Volatile var knobMoved: Double? = null
    /** The levels of the received signal during the current or last exchange. */
    private val exchange = ArrayList<Double>()
    @Volatile private var inExchange = false

    private val rate = Station.RATE.toDouble()
    private val q = sqrt(0.5)
    private val top = arrayOf(Biquad(rate, 10_000.0, q, true), Biquad(rate, 10_000.0, q, true))
    private val voice = arrayOf(
        Biquad(rate, 300.0, q, true), Biquad(rate, 300.0, q, true),
        Biquad(rate, 2700.0, q, false), Biquad(rate, 2700.0, q, false),
    )
    private var power = 0.0
    private var topPower = 0.0
    private var voicePower = 0.0
    private var peak = 0f
    private var clipped = 0
    private var n = 0
    private var steady = 0.0
    private var noiseDb: Double? = null
    private var noiseCandidate: Double? = null
    private var candidateS = 0.0

    private fun db(x: Double) = if (x > 0) 10 * log10(x) else -120.0

    /** Hears a block of receive audio; [keyed] while the station transmits. Capture thread only. */
    fun hear(block: FloatArray, count: Int, keyed: Boolean) {
        for (i in 0 until count) {
            val x = block[i].toDouble()
            power += x * x
            var t = x
            for (f in top) t = f.filter(t)
            var v = x
            for (f in voice) v = f.filter(v)
            topPower += t * t
            voicePower += v * v
            val a = abs(block[i])
            peak = max(peak, a)
            if (a >= CLIP) clipped++
        }
        n += count
        if (n < Station.RATE / 5) return
        val seconds = n / rate
        val rms = db(power / n)
        val share = if (voicePower > 0) db(topPower / voicePower) else -120.0
        val squelch = when {
            rms < SILENT_DB -> Squelch.CLOSED
            share > NOISE_SHARE_DB -> Squelch.OPEN
            else -> Squelch.SIGNAL
        }
        steady = if (squelch == Squelch.SIGNAL && !keyed) steady + seconds else 0.0
        last = Reading(rms, if (peak > 0) 20 * log10(peak.toDouble()) else -120.0, clipped, squelch, steady)
        if (keyed) {
            noiseCandidate = null
        } else {
            if (squelch == Squelch.SIGNAL && inExchange) synchronized(exchange) { exchange.add(rms) }
            if (squelch == Squelch.OPEN && !inExchange) watchKnob(rms, seconds)
        }
        power = 0.0; topPower = 0.0; voicePower = 0.0; peak = 0f; clipped = 0; n = 0
    }

    /** A step in an open squelch's noise that holds two seconds is the volume knob moving. */
    private fun watchKnob(rms: Double, seconds: Double) {
        val known = noiseDb
        if (known == null) { noiseDb = rms; return }
        if (abs(rms - known) < KNOB_STEP_DB / 2) {
            noiseDb = known + (rms - known) * 0.05
            noiseCandidate = null
            return
        }
        val c = noiseCandidate
        if (c == null || abs(rms - c) > KNOB_STEP_DB / 2) { noiseCandidate = rms; candidateS = seconds; return }
        candidateS += seconds
        noiseCandidate = c + (rms - c) * 0.2
        if (candidateS >= 2.0) {
            if (abs(c - known) >= KNOB_STEP_DB) knobMoved = c
            noiseDb = c
            noiseCandidate = null
        }
    }

    /** An exchange begins: its received signal's levels are kept from now. */
    fun exchangeBegins() {
        synchronized(exchange) { exchange.clear() }
        inExchange = true
    }

    /** The exchange ended: the median level of what was received, or null when nothing was. */
    fun exchangeEnds(): Double? {
        inExchange = false
        val levels = synchronized(exchange) { exchange.sorted() }
        return if (levels.size < 3) null else levels[levels.size / 2]
    }

    /** Reads the radio in use and its learned gaps from the settings. */
    fun loadRange(context: android.content.Context) {
        val prefs = context.getSharedPreferences("radio", android.content.Context.MODE_PRIVATE)
        radioName = prefs.getString("radio_name", "FT5D") ?: "FT5D"
        setRange(gaps(prefs))
    }

    /**
     * Learns from one exchange: its frames' median level and the hiss set by ear before it, on
     * this radio. What to tell the operator when the range moved, else null.
     */
    fun learn(context: android.content.Context, framesDb: Double, hiss: Double): String? {
        val prefs = context.getSharedPreferences("radio", android.content.Context.MODE_PRIVATE)
        val kept = (gaps(prefs) + (framesDb - hiss)).takeLast(GAPS_KEPT)
        prefs.edit().putString("gap_$radioName", kept.joinToString(",") { "%.1f".format(java.util.Locale.ROOT, it) }).apply()
        val before = hissLow to hissHigh
        setRange(kept)
        return if (before == (hissLow to hissHigh)) null
        else "The hiss range for the %s is now %.0f to %.0f dBFS, learned from %d exchange%s.".format(
            radioName, hissLow, hissHigh, learnedFrom, if (learnedFrom == 1) "" else "s",
        )
    }

    /** Forgets what was learned of the radio in use. */
    fun forget(context: android.content.Context) {
        context.getSharedPreferences("radio", android.content.Context.MODE_PRIVATE).edit().remove("gap_$radioName").apply()
        setRange(emptyList())
    }

    private fun gaps(prefs: android.content.SharedPreferences): List<Double> =
        (prefs.getString("gap_$radioName", "") ?: "").split(',').mapNotNull { it.trim().toDoubleOrNull() }

    private fun setRange(gaps: List<Double>) {
        learnedFrom = gaps.size
        if (gaps.isEmpty()) {
            gapDb = null; hissLow = HISS_LOW_DEFAULT; hissHigh = HISS_HIGH_DEFAULT; return
        }
        val g = gaps.sorted()[gaps.size / 2]
        val low = (SIGNAL_LOW_DB - g + 3).coerceAtLeast(-45.0)
        val high = minOf(SIGNAL_HIGH_DB - g - 3, HISS_CEILING_DB)
        if (high - low < 6) { gapDb = null; hissLow = HISS_LOW_DEFAULT; hissHigh = HISS_HIGH_DEFAULT; return }
        gapDb = g; hissLow = low; hissHigh = high
    }

    /**
     * A K1-plug HT (the Baofeng AR-5RM, 2026-12-19) mutes its audio for 0.35-0.40 s after its
     * squelch opens, longer than Aether FM's 0.3 s key lead: the first frame of every answer loses
     * its start and sessions fail. With such a radio the squelch stays open (Aether squelches by
     * the hiss itself), and a closed one is a fault.
     */
    fun needsOpenSquelch(): Boolean = radioName == K1_RADIO

    /** A clipped receive audio is a fault, and so is a closed squelch on a K1 radio. */
    fun isFault(r: Reading): Boolean = r.clipped > 0 || (needsOpenSquelch() && r.squelch == Squelch.CLOSED)

    /** What the receive audio's state says to the operator, or null when all is well. */
    fun warning(r: Reading, levelByEar: Boolean): String? = when {
        r.clipped > 0 -> "The receive audio is clipping: turn the HT's volume down."
        levelByEar -> null
        needsOpenSquelch() && r.squelch == Squelch.CLOSED ->
            "Open the squelch (squelch 0). A Baofeng-type radio with its squelch closed loses the start of every answer, and sessions fail."
        needsOpenSquelch() && r.squelch == Squelch.OPEN -> null
        r.squelch == Squelch.OPEN -> "The squelch is open: fine for sessions (Aether tells hiss from a signal itself), but the hiss plays all the time."
        r.steadyS >= STEADY_S ->
            "Audio for %.0f s without a break: the squelch may be open, or someone is talking.".format(r.steadyS)
        else -> null
    }

    /** One second-order Butterworth section (RBJ's cookbook), high- or low-pass. */
    private class Biquad(rate: Double, hz: Double, q: Double, high: Boolean) {
        private val b0: Double
        private val b1: Double
        private val b2: Double
        private val a1: Double
        private val a2: Double
        private var x1 = 0.0
        private var x2 = 0.0
        private var y1 = 0.0
        private var y2 = 0.0

        init {
            val w = 2 * PI * hz / rate
            val alpha = sin(w) / (2 * q)
            val c = cos(w)
            val a0 = 1 + alpha
            if (high) {
                b0 = (1 + c) / 2 / a0; b1 = -(1 + c) / a0; b2 = b0
            } else {
                b0 = (1 - c) / 2 / a0; b1 = (1 - c) / a0; b2 = b0
            }
            a1 = -2 * c / a0
            a2 = (1 - alpha) / a0
        }

        fun filter(x: Double): Double {
            val y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
            x2 = x1; x1 = x; y2 = y1; y1 = y
            return y
        }
    }
}
