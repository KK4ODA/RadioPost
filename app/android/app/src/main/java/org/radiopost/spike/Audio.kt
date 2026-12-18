// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.spike

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.math.abs
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.sqrt

/** Audio crosses to and from the modem library as little-endian 32-bit floats in bytes. */
object Audio {
    fun floats(bytes: ByteArray): FloatArray {
        val out = FloatArray(bytes.size / 4)
        ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer().get(out)
        return out
    }

    fun bytes(samples: FloatArray, count: Int): ByteArray {
        val buffer = ByteBuffer.allocate(count * 4).order(ByteOrder.LITTLE_ENDIAN)
        buffer.asFloatBuffer().put(samples, 0, count)
        return buffer.array()
    }

    fun format(channel: Int): AudioFormat = AudioFormat.Builder()
        .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
        .setSampleRate(RadioTestActivity.RATE)
        .setChannelMask(channel)
        .build()
}

/** Plays a transmission on the USB output only. */
class Player(device: AudioDeviceInfo) {
    private val track = AudioTrack.Builder()
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_UNKNOWN)
                .build(),
        )
        .setAudioFormat(Audio.format(AudioFormat.CHANNEL_OUT_MONO))
        .setTransferMode(AudioTrack.MODE_STREAM)
        .setBufferSizeInBytes(RadioTestActivity.RATE * 4)
        .build()
    private val routed = track.setPreferredDevice(device)

    /** Plays the samples and returns when the last of them has gone out, or after a timeout. */
    fun play(samples: FloatArray): String {
        // a little silence after, so the radio's audio is not cut by the unkey
        val tail = FloatArray(RadioTestActivity.RATE / 10)
        val all = samples + tail
        track.play()
        val t0 = System.nanoTime()
        track.write(all, 0, all.size, AudioTrack.WRITE_BLOCKING)
        val deadline = t0 + ((all.size.toDouble() / RadioTestActivity.RATE) + 2.0) * 1e9
        while (track.playbackHeadPosition < all.size && System.nanoTime() < deadline) {
            Thread.sleep(10)
        }
        val heads = track.playbackHeadPosition
        val routedTo = track.routedDevice?.productName ?: "unknown"
        track.stop()
        return "played ${if (heads >= all.size) "whole" else "$heads of ${all.size} samples"}, " +
            "routed to $routedTo${if (routed) "" else " (the USB choice was refused)"}"
    }

    fun release() = track.release()
}

/**
 * Records the USB input, shows its level, feeds Aether FM's receiver, and keeps a WAV of what
 * it heard in the app's folder, so a session can be replayed on the desktop.
 */
class Listener(
    context: Context,
    private val audio: AudioManager,
    private val device: AudioDeviceInfo,
    private val onLevel: (Double, Double, Double) -> Unit,
    private val onFrame: (String) -> Unit,
    private val say: (String) -> Unit,
) {
    @Volatile private var running = false
    private val queue = LinkedBlockingQueue<FloatArray>()
    private val dir = context.getExternalFilesDir(null) ?: context.filesDir
    val wavPath: String =
        File(dir, "rx-" + SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date()) + ".wav").path

    fun start() {
        running = true
        val unprocessed = audio.getProperty(AudioManager.PROPERTY_SUPPORT_AUDIO_SOURCE_UNPROCESSED) == "true"
        val source = if (unprocessed) MediaRecorder.AudioSource.UNPROCESSED
            else MediaRecorder.AudioSource.VOICE_RECOGNITION
        val record = AudioRecord.Builder()
            .setAudioSource(source)
            .setAudioFormat(Audio.format(AudioFormat.CHANNEL_IN_MONO))
            .setBufferSizeInBytes(RadioTestActivity.RATE * 4 * 2)
            .build()
        val routed = record.setPreferredDevice(device)
        record.startRecording()
        say(
            "listening on ${device.productName} (${if (unprocessed) "unprocessed" else "voice recognition"} " +
                "source${if (routed) "" else ", the USB choice was refused"}); recording to $wavPath",
        )
        thread(name = "record") {
            val block = FloatArray(BLOCK)
            var shown = System.nanoTime()
            var peak = 0f
            var sum = 0.0
            var n = 0
            var checked = false
            while (running) {
                val got = record.read(block, 0, BLOCK, AudioRecord.READ_BLOCKING)
                if (got <= 0) continue
                if (!checked) {
                    checked = true
                    say("recording from ${record.routedDevice?.productName ?: "unknown"} at ${record.sampleRate} Hz")
                }
                queue.put(block.copyOf(got))
                for (i in 0 until got) {
                    val s = block[i]
                    sum += s * s
                    peak = max(peak, abs(s))
                }
                n += got
                if (System.nanoTime() - shown > 200_000_000L) {
                    onLevel(db(sqrt(sum / max(n, 1))), db(peak.toDouble()), lastLoad)
                    shown = System.nanoTime()
                    peak = 0f
                    sum = 0.0
                    n = 0
                }
            }
            record.stop()
            record.release()
        }
        thread(name = "decode") {
            val receiver = uniffi.radiopost_android.Receiver()
            val wav = Wav(File(wavPath))
            try {
                while (running || queue.isNotEmpty()) {
                    val block = queue.poll(200, TimeUnit.MILLISECONDS) ?: continue
                    wav.write(block)
                    for (f in receiver.push(Audio.bytes(block, block.size))) {
                        onFrame(
                            "%7.2f s %-8s %s rung %s SNR %.1f dB conf %.2f %s, %.0f ms".format(
                                f.startS,
                                f.kind,
                                f.callsign ?: "-",
                                f.rung?.toString() ?: "-",
                                f.snrDb,
                                f.confidence,
                                if (f.decoded) "decoded" else "NOT decoded",
                                f.decodeMs,
                            ),
                        )
                    }
                    lastLoad = receiver.load()
                    if (queue.size > 100) say("the receiver is ${queue.size * 20} ms behind")
                }
            } finally {
                wav.close()
                receiver.close()
            }
        }
    }

    @Volatile private var lastLoad = 0.0

    fun stop() {
        running = false
    }

    private fun db(x: Double) = if (x > 0) 20 * log10(x) else -120.0

    companion object {
        const val BLOCK = RadioTestActivity.RATE / 50
    }
}

/** A 16-bit mono WAV, its sizes written as it closes. */
class Wav(file: File) {
    private val out = RandomAccessFile(file, "rw")
    private var samples = 0L

    init {
        out.setLength(0)
        out.write(ByteArray(44))
    }

    fun write(block: FloatArray) {
        val bytes = ByteBuffer.allocate(block.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        for (s in block) bytes.putShort((s.coerceIn(-1f, 1f) * 32767).toInt().toShort())
        out.write(bytes.array())
        samples += block.size
    }

    fun close() {
        val h = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN)
        val data = (samples * 2).toInt()
        h.put("RIFF".toByteArray()).putInt(36 + data).put("WAVE".toByteArray())
        h.put("fmt ".toByteArray()).putInt(16).putShort(1).putShort(1)
        h.putInt(RadioTestActivity.RATE).putInt(RadioTestActivity.RATE * 2).putShort(2).putShort(16)
        h.put("data".toByteArray()).putInt(data)
        out.seek(0)
        out.write(h.array())
        out.close()
    }
}
