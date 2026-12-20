// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.os.VibrationEffect
import android.os.VibratorManager
import kotlin.concurrent.thread
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.sin

/**
 * Setting the HT's volume by ear. The operator holds the HT's monitor key, which opens the squelch
 * and gives a steady hiss; this plays a guide sound on the phone's own speaker, never on the
 * interface: slow low beeps when the hiss is too quiet, slow high beeps when too loud, faster as
 * it nears the good range, a steady tone inside it, a buzz while the audio clips. A short
 * vibration marks entering the range.
 */
object LevelByEar {
    private const val RATE = 48_000
    private const val LOW_HZ = 440.0
    private const val HIGH_HZ = 1320.0
    private const val GOOD_HZ = 880.0
    private const val BUZZ_HZ = 150.0

    @Volatile var running = false; private set
    /** The last hiss level read while the guide ran, dBFS RMS, for comparing with the frames. */
    @Volatile var hissDb: Double? = null
    /**
     * How loud the guide plays, 0 to 1, set on the Radio screen. The tablet's volume keys are left
     * alone on purpose: they turn the media volume, and the transmit audio to the interface is media.
     */
    @Volatile var loudness = 0.6f

    /** Hysteresis at the range's edges, dB: once in, the hiss must go this far out to leave it. */
    private const val EDGE_DB = 1.5
    /** Readings (200 ms each) the guide takes the median of: one second. */
    private const val SMOOTH = 5

    /** Starts the guide; what to tell the user, or null when it started. */
    fun start(context: Context): String? {
        if (running) return null
        val audio = context.getSystemService(AudioManager::class.java)
        val speaker = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
            .firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
            ?: return "this device has no speaker of its own, and the guide must not go out on the radio"
        val vibrator = context.getSystemService(VibratorManager::class.java)?.defaultVibrator
        running = true
        thread(name = "level-by-ear") {
            val track = AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build(),
                )
                .setAudioFormat(
                    AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                        .setSampleRate(RATE).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build(),
                )
                .setTransferMode(AudioTrack.MODE_STREAM)
                .setBufferSizeInBytes(RATE / 10 * 4)
                .build()
            track.setPreferredDevice(speaker)
            track.play()
            val chunk = FloatArray(RATE / 50) // 20 ms
            var phase = 0.0
            var sinceBeep = 0.0
            var inRange = false
            var seen: AudioWatch.Reading? = null
            val recent = ArrayDeque<Double>()
            try {
                while (running && !Station.keyed) {
                    // guard: if Android moved the guide onto the interface, stop at once
                    if (track.routedDevice?.type.let { it != null && it != AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }) break
                    val r = AudioWatch.last
                    if (r !== seen) {
                        seen = r
                        recent.addLast(if (r.squelch == AudioWatch.Squelch.CLOSED) -120.0 else r.rmsDb)
                        if (recent.size > SMOOTH) recent.removeFirst()
                    }
                    val level = recent.sorted().let { it.getOrElse(it.size / 2) { -120.0 } }
                    if (level > -120.0) hissDb = level
                    val g = guide(r, level, inRange)
                    if (g.inRange && !inRange) {
                        vibrator?.vibrate(VibrationEffect.createOneShot(120, VibrationEffect.DEFAULT_AMPLITUDE))
                    }
                    inRange = g.inRange
                    for (i in chunk.indices) {
                        val sounding = g.everyS == null || (sinceBeep % g.everyS) < BEEP_S
                        val s = sin(phase)
                        chunk[i] = if (!sounding) 0f
                        else if (g.buzz) (if (s >= 0) 0.25f else -0.25f) * loudness
                        else (0.5 * loudness * s).toFloat()
                        phase += 2 * PI * g.hz / RATE
                        if (phase > 2 * PI) phase -= 2 * PI
                        sinceBeep += 1.0 / RATE
                    }
                    track.write(chunk, 0, chunk.size, AudioTrack.WRITE_BLOCKING)
                }
            } finally {
                running = false
                track.stop()
                track.release()
            }
        }
        return null
    }

    fun stop() { running = false }

    /** One short two-note sound on the phone's speaker: an exchange's frames came outside the range. */
    fun chime(context: Context) {
        val audio = context.getSystemService(AudioManager::class.java)
        val speaker = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
            .firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER } ?: return
        thread(name = "level-chime") {
            val n = RATE * 6 / 10
            val samples = FloatArray(n) { i ->
                val hz = if (i < n / 2) GOOD_HZ else LOW_HZ
                val fade = min(1.0, min(i, n - i) / (RATE * 0.01))
                (0.5 * loudness * fade * sin(2 * PI * hz * i / RATE)).toFloat()
            }
            val track = AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build(),
                )
                .setAudioFormat(
                    AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                        .setSampleRate(RATE).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build(),
                )
                .setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(n * 4)
                .build()
            track.setPreferredDevice(speaker)
            track.write(samples, 0, n, AudioTrack.WRITE_BLOCKING)
            track.play()
            Thread.sleep(800)
            track.release()
        }
    }

    private const val BEEP_S = 0.08

    private class Guide(val hz: Double, val everyS: Double?, val buzz: Boolean, val inRange: Boolean)

    /**
     * The sound for a reading: pitch says which way to turn, the beat how far. A beat of 1 s at 12 dB
     * or more from the range, 0.15 s at its edge; inside it, a steady tone.
     */
    private fun guide(r: AudioWatch.Reading, level: Double, wasIn: Boolean): Guide {
        if (r.clipped > 0) return Guide(BUZZ_HZ, null, buzz = true, inRange = false)
        val edge = if (wasIn) EDGE_DB else 0.0
        return when {
            level < AudioWatch.hissLow - edge -> Guide(LOW_HZ, beat(AudioWatch.hissLow - level), false, false)
            level > AudioWatch.hissHigh + edge -> Guide(HIGH_HZ, beat(level - AudioWatch.hissHigh), false, false)
            else -> Guide(GOOD_HZ, null, buzz = false, inRange = true)
        }
    }

    private fun beat(awayDb: Double): Double = 0.15 + 0.85 * min(1.0, abs(awayDb) / 20.0)

    /** Whether the hiss is in the good range now, in words, for the screen. */
    fun said(r: AudioWatch.Reading): String = when {
        r.clipped > 0 -> "clipping: turn down"
        r.squelch == AudioWatch.Squelch.CLOSED -> if (AudioWatch.needsOpenSquelch()) "no hiss: set the squelch to 0" else "no hiss: hold the HT's monitor key"
        r.rmsDb < AudioWatch.hissLow -> "too quiet: turn up"
        r.rmsDb > AudioWatch.hissHigh -> "too loud: turn down"
        else -> "in range"
    }
}
