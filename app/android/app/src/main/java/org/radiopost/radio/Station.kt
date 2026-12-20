// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.os.Build
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.concurrent.thread
import kotlin.math.abs
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.sqrt
import uniffi.radiopost_android.CatPort
import uniffi.radiopost_android.Keyer
import uniffi.radiopost_android.Radio

/**
 * Aether FM in the app: the station (Rust, [Radio]) and the two things only Android can do for
 * it, the USB interface's audio and its keying. One station for the whole app; the foreground
 * service keeps it running while the screen is off.
 */
object Station {
    const val RATE = 48_000
    private const val BLOCK = RATE / 50 // 20 ms
    private const val ACTION_USB_PERMISSION = "org.radiopost.radio.USB_PERMISSION"
    private const val CMEDIA_VENDOR = 0x0d8c
    private const val SILABS_VENDOR = 0x10c4

    @Volatile var radio: Radio? = null; private set
    @Volatile private var pumping = false
    @Volatile private var keyer: UsbKeyer? = null

    /** The interface in use, in words, or why there is none. */
    @Volatile var interfaceLine: String = "no interface yet"; private set
    /** Receive level, dBFS RMS and peak, over the last fifth of a second. */
    @Volatile var rxRmsDb: Double = -120.0; private set
    @Volatile var rxPeakDb: Double = -120.0; private set
    /** Whether the radio is keyed now. */
    @Volatile var keyed: Boolean = false; private set

    private var receiver: BroadcastReceiver? = null

    fun radioOf(context: Context): Radio =
        radio ?: synchronized(this) {
            radio ?: Radio(context.filesDir.resolve("home").path).also { radio = it }
        }

    /**
     * Starts the station: asks for the USB devices first when Android has not yet let the app
     * use them (the answer starts it again), then opens the audio and the keying.
     * Returns what to tell the user, or null when it started.
     */
    fun start(context: Context, grid: String): String? {
        val app = context.applicationContext
        val usb = app.getSystemService(UsbManager::class.java)
        val audio = app.getSystemService(AudioManager::class.java)
        listenForUsb(app)
        val serial = usb.deviceList.values.firstOrNull { it.vendorId == SILABS_VENDOR }
        val cm108 = usb.deviceList.values.firstOrNull { it.vendorId == CMEDIA_VENDOR }
        for (d in listOfNotNull(serial, cm108)) {
            if (!usb.hasPermission(d)) {
                val intent = Intent(ACTION_USB_PERMISSION).setPackage(app.packageName)
                    .putExtra("grid", grid)
                usb.requestPermission(d, PendingIntent.getBroadcast(app, 0, intent, PendingIntent.FLAG_MUTABLE))
                return "allow RadioPost to use ${d.productName ?: "the interface"}, then press Start again"
            }
        }
        val input = usbAudio(audio, true)
        val output = usbAudio(audio, false)
        if (input == null || output == null) {
            interfaceLine = "no USB sound card: plug in the DigiRig"
            return interfaceLine
        }
        val setup = Setup.load(app)
        if (setup.cat != "none" && serial == null) {
            return "CAT needs the interface's serial port (a DigiRig Mobile): none is plugged in"
        }
        val k = try {
            when {
                serial != null -> SerialRts.open(usb, serial)
                cm108 != null -> Cm108Gpio.open(usb, cm108)
                else -> Vox
            }
        } catch (e: Exception) {
            return "could not open the keying: ${e.message}"
        }
        val cat = if (setup.cat != "none") {
            (k as SerialRts).cat(Setup.baud(app)) ?: run { k.close(); return "the serial chip refused its speed (${Setup.baud(app)} Bd)" }
        } else null
        keyer = k
        val keying = if (setup.keyByCat) "CAT" else k.describe()
        interfaceLine = "${input.productName}, keyed by $keying, ${Setup.words(app)}"
        val r = radioOf(app)
        try {
            r.start(grid, KeyerBridge, setup, cat)
        } catch (e: Exception) {
            k.close()
            keyer = null
            return e.message ?: "the station would not start"
        }
        startPump(input, output, r)
        return null
    }

    fun stop() {
        LevelByEar.stop()
        pumping = false
        radio?.stop()
        keyer?.close()
        keyer = null
        keyed = false
    }

    private fun usbAudio(audio: AudioManager, input: Boolean): AudioDeviceInfo? {
        val flag = if (input) AudioManager.GET_DEVICES_INPUTS else AudioManager.GET_DEVICES_OUTPUTS
        return audio.getDevices(flag).firstOrNull {
            it.type == AudioDeviceInfo.TYPE_USB_DEVICE || it.type == AudioDeviceInfo.TYPE_USB_HEADSET
        }
    }

    private fun listenForUsb(app: Context) {
        if (receiver != null) return
        val r = object : BroadcastReceiver() {
            override fun onReceive(c: Context, intent: Intent) {
                when (intent.action) {
                    UsbManager.ACTION_USB_DEVICE_DETACHED -> radio?.setFault("the USB interface was unplugged")
                    UsbManager.ACTION_USB_DEVICE_ATTACHED -> {}
                }
            }
        }
        val filter = IntentFilter().apply {
            addAction(ACTION_USB_PERMISSION)
            addAction(UsbManager.ACTION_USB_DEVICE_DETACHED)
            addAction(UsbManager.ACTION_USB_DEVICE_ATTACHED)
        }
        if (Build.VERSION.SDK_INT >= 33) app.registerReceiver(r, filter, Context.RECEIVER_NOT_EXPORTED)
        else app.registerReceiver(r, filter)
        receiver = r
    }

    private fun format(channel: Int): AudioFormat = AudioFormat.Builder()
        .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
        .setSampleRate(RATE)
        .setChannelMask(channel)
        .build()

    private fun bytes(samples: FloatArray, count: Int): ByteArray {
        val b = ByteBuffer.allocate(count * 4).order(ByteOrder.LITTLE_ENDIAN)
        b.asFloatBuffer().put(samples, 0, count)
        return b.array()
    }

    private fun floats(bytes: ByteArray): FloatArray {
        val out = FloatArray(bytes.size / 4)
        ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer().get(out)
        return out
    }

    private fun db(x: Double) = if (x > 0) 20 * log10(x) else -120.0

    /** The interface's audio, both ways, for as long as the station runs. */
    private fun startPump(input: AudioDeviceInfo, output: AudioDeviceInfo, r: Radio) {
        pumping = true
        thread(name = "radio-capture", priority = Thread.MAX_PRIORITY) {
            val record = AudioRecord.Builder()
                .setAudioSource(MediaRecorder.AudioSource.VOICE_RECOGNITION)
                .setAudioFormat(format(AudioFormat.CHANNEL_IN_MONO))
                .setBufferSizeInBytes(RATE * 4)
                .build()
            record.setPreferredDevice(input)
            record.startRecording()
            val block = FloatArray(BLOCK)
            var sum = 0.0
            var peak = 0f
            var n = 0
            try {
                while (pumping) {
                    val got = record.read(block, 0, BLOCK, AudioRecord.READ_BLOCKING)
                    if (got <= 0) continue
                    r.captured(bytes(block, got), 0u)
                    AudioWatch.hear(block, got, keyed)
                    for (i in 0 until got) {
                        sum += block[i] * block[i]
                        peak = max(peak, abs(block[i]))
                    }
                    n += got
                    if (n >= RATE / 5) {
                        rxRmsDb = db(sqrt(sum / n))
                        rxPeakDb = db(peak.toDouble())
                        sum = 0.0; peak = 0f; n = 0
                    }
                }
            } finally {
                record.stop()
                record.release()
            }
        }
        thread(name = "radio-playback", priority = Thread.MAX_PRIORITY) {
            val track = AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_UNKNOWN)
                        .build(),
                )
                .setAudioFormat(format(AudioFormat.CHANNEL_OUT_MONO))
                .setTransferMode(AudioTrack.MODE_STREAM)
                .setBufferSizeInBytes(BLOCK * 4 * 6)
                .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
                .build()
            track.setPreferredDevice(output)
            track.play()
            var written = 0L
            try {
                while (pumping) {
                    // what is queued in the track still has to play before these leave
                    val head = track.playbackHeadPosition.toLong() and 0xffffffffL
                    val delay = max(0L, written - head).toDouble() / RATE
                    val out = floats(r.fill(BLOCK.toUInt(), delay))
                    track.write(out, 0, out.size, AudioTrack.WRITE_BLOCKING)
                    written += out.size
                }
            } finally {
                track.stop()
                track.release()
            }
        }
    }

    /** The station's keying, answered by whichever keyer the interface has. */
    private object KeyerBridge : Keyer {
        override fun key(): String? {
            val k = keyer ?: return "no keying open"
            return k.set(true).also { if (it == null) keyed = true }
        }

        override fun unkey(): String? {
            keyed = false
            val k = keyer ?: return null
            return k.set(false)
        }

        override fun describe(): String = keyer?.describe() ?: "nothing"
    }
}

/** A way to key the radio: `set` answers null when done, or why not. */
interface UsbKeyer {
    fun set(on: Boolean): String?
    fun describe(): String
    fun close()
}

/** No keying: the radio's VOX keys on the audio. */
object Vox : UsbKeyer {
    override fun set(on: Boolean): String? = null
    override fun describe() = "the radio's VOX"
    override fun close() {}
}

/**
 * The DigiRig Mobile's push-to-talk: RTS of its CP2102N, set by vendor requests on the control
 * endpoint (Silicon Labs AN571): IFC_ENABLE once, then SET_MHS. The FT5D and K1 cables (the
 * AR-5RM, Baofeng-type HTs) key the same way.
 */
class SerialRts private constructor(
    private val device: UsbDevice,
    private val connection: UsbDeviceConnection,
    private val intf: UsbInterface,
) : UsbKeyer {
    override fun describe() = "RTS on ${device.productName ?: "the CP210x"}"

    override fun set(on: Boolean): String? {
        val r = connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, if (on) 0x0202 else 0x0200, intf.id, null, 0, 500)
        return if (r >= 0) null else "the serial chip refused (gave $r)"
    }

    override fun close() {
        connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, 0x0300, intf.id, null, 0, 500)
        connection.releaseInterface(intf)
        connection.close()
    }

    /**
     * The chip's serial data, for the radio's CAT: `baud`, 8 data bits, no parity, one stop
     * bit (SET_BAUDRATE and SET_LINE_CTL, AN571), read and written on its bulk endpoints. Null
     * when the chip refuses the speed.
     */
    fun cat(baud: Int): CatPort? {
        val rate = byteArrayOf(baud.toByte(), (baud shr 8).toByte(), (baud shr 16).toByte(), (baud shr 24).toByte())
        if (connection.controlTransfer(VENDOR_INTERFACE, SET_BAUDRATE, 0, intf.id, rate, 4, 500) < 0) return null
        if (connection.controlTransfer(VENDOR_INTERFACE, SET_LINE_CTL, 0x0800, intf.id, null, 0, 500) < 0) return null
        val endpoints = (0 until intf.endpointCount).map { intf.getEndpoint(it) }
            .filter { it.type == UsbConstants.USB_ENDPOINT_XFER_BULK }
        val input = endpoints.firstOrNull { it.direction == UsbConstants.USB_DIR_IN } ?: return null
        val output = endpoints.firstOrNull { it.direction == UsbConstants.USB_DIR_OUT } ?: return null
        val name = "${device.productName ?: "CP210x"} at $baud Bd"
        return object : CatPort {
            override fun write(bytes: ByteArray): String? {
                var at = 0
                while (at < bytes.size) {
                    val n = connection.bulkTransfer(output, bytes, at, bytes.size - at, 1000)
                    if (n <= 0) return "the serial chip did not take the command (gave $n)"
                    at += n
                }
                return null
            }

            override fun read(max: UInt, waitMs: UInt): ByteArray {
                val buf = ByteArray(maxOf(input.maxPacketSize, max.toInt().coerceAtMost(4096)))
                val n = connection.bulkTransfer(input, buf, buf.size, waitMs.toInt().coerceAtLeast(1))
                return if (n > 0) buf.copyOf(minOf(n, max.toInt())) else ByteArray(0)
            }

            override fun clear() {
                connection.controlTransfer(VENDOR_INTERFACE, PURGE, 0x000f, intf.id, null, 0, 500)
                val buf = ByteArray(input.maxPacketSize)
                while (connection.bulkTransfer(input, buf, buf.size, 5) > 0) Unit
            }

            override fun describe(): String = name
        }
    }

    companion object {
        private const val VENDOR_INTERFACE = 0x41
        private const val IFC_ENABLE = 0x00
        private const val SET_LINE_CTL = 0x03
        private const val SET_MHS = 0x07
        private const val PURGE = 0x12
        private const val SET_BAUDRATE = 0x1e

        fun open(usb: UsbManager, device: UsbDevice): SerialRts {
            val connection = usb.openDevice(device) ?: error("the serial chip would not open")
            val intf = device.getInterface(0)
            if (!connection.claimInterface(intf, true)) {
                connection.close()
                error("claiming the serial chip was refused")
            }
            if (connection.controlTransfer(VENDOR_INTERFACE, IFC_ENABLE, 1, intf.id, null, 0, 500) < 0) {
                connection.close()
                error("the serial chip refused to start")
            }
            connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, 0x0300, intf.id, null, 0, 500)
            return SerialRts(device, connection, intf)
        }
    }
}

/** The DigiRig Lite's push-to-talk: GPIO3 of its CM108, by a HID output report. */
class Cm108Gpio private constructor(
    private val device: UsbDevice,
    private val connection: UsbDeviceConnection,
    private val hid: UsbInterface,
) : UsbKeyer {
    override fun describe() = "GPIO3 on ${device.productName ?: "the CM108"}"

    override fun set(on: Boolean): String? {
        val report = byteArrayOf(0, if (on) 0x04 else 0, 0x04, 0)
        val sent = connection.controlTransfer(0x21, 0x09, 0x0200, hid.id, report, report.size, 500)
        return if (sent == report.size) null else "the sound chip refused (gave $sent)"
    }

    override fun close() {
        set(false)
        connection.releaseInterface(hid)
        connection.close()
    }

    companion object {
        fun open(usb: UsbManager, device: UsbDevice): Cm108Gpio {
            val connection = usb.openDevice(device) ?: error("the sound chip would not open")
            val hid = (0 until device.interfaceCount).map { device.getInterface(it) }
                .firstOrNull { it.interfaceClass == UsbConstants.USB_CLASS_HID }
                ?: run { connection.close(); error("the sound chip has no HID interface") }
            connection.claimInterface(hid, true)
            return Cm108Gpio(device, connection, hid)
        }
    }
}
