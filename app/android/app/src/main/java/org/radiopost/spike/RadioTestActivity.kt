// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.spike

import android.Manifest
import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Typeface
import android.hardware.usb.UsbManager
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Spinner
import android.widget.TextView
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.concurrent.thread

/**
 * Phase 0's spike: one screen of tests for a phone or tablet on a DigiRig Lite.
 *
 * Each button is one question the spike answers: does the tablet see the DigiRig, can it key
 * the radio through the CM108's GPIO, does sound go out and come in on the DigiRig and nowhere
 * else, does Aether FM's modem keep up on this processor, and do beacons cross both ways with a
 * home Aether FM station. Everything it does goes into the log, which **Copy report** copies.
 */
class RadioTestActivity : Activity() {
    private val main = Handler(Looper.getMainLooper())
    private lateinit var log: TextView
    private lateinit var status: TextView
    private lateinit var meter: ProgressBar
    private lateinit var meterText: TextView
    private lateinit var heard: TextView
    private lateinit var callsign: EditText
    private lateinit var levelBar: SeekBar
    private lateinit var levelText: TextView
    private lateinit var method: Spinner
    private lateinit var listenButton: Button

    private lateinit var usb: UsbManager
    private lateinit var audio: AudioManager
    private var keyer: Keyer? = null
    private var serialKeyer: SerialKeyer? = null
    private var listener: Listener? = null
    @Volatile private var busy = false

    private val stamp = SimpleDateFormat("HH:mm:ss", Locale.US)

    private val usbReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (intent.action) {
                ACTION_USB_PERMISSION -> {
                    val granted = intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false)
                    say(if (granted) "USB permission granted" else "USB permission refused")
                    if (granted) findDigiRig()
                }
                UsbManager.ACTION_USB_DEVICE_DETACHED -> {
                    say("a USB device was unplugged")
                    closeKeyers()
                    showStatus()
                }
                UsbManager.ACTION_USB_DEVICE_ATTACHED -> {
                    say("a USB device was plugged in")
                    findDigiRig()
                }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        usb = getSystemService(UsbManager::class.java)
        audio = getSystemService(AudioManager::class.java)
        setContentView(buildScreen())
        val filter = IntentFilter().apply {
            addAction(ACTION_USB_PERMISSION)
            addAction(UsbManager.ACTION_USB_DEVICE_DETACHED)
            addAction(UsbManager.ACTION_USB_DEVICE_ATTACHED)
        }
        if (Build.VERSION.SDK_INT >= 33) {
            registerReceiver(usbReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(usbReceiver, filter)
        }
        say("${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
        try {
            say(uniffi.radiopost_android.about())
        } catch (e: Throwable) {
            say("the modem library did not load: $e")
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 1)
        }
        findDigiRig()
    }

    override fun onDestroy() {
        listener?.stop()
        closeKeyers()
        unregisterReceiver(usbReceiver)
        super.onDestroy()
    }

    // ---- the screen ----

    private fun buildScreen(): View {
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(32, 32, 32, 32)
        }
        fun heading(text: String) = column.addView(TextView(this).apply {
            this.text = text
            textSize = 20f
            setTypeface(typeface, Typeface.BOLD)
            setPadding(0, 32, 0, 8)
        })
        fun row(vararg views: View) = column.addView(LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            views.forEach { addView(it) }
        })
        fun button(text: String, onClick: () -> Unit) = Button(this).apply {
            this.text = text
            isAllCaps = false
            setOnClickListener { onClick() }
        }

        column.addView(TextView(this).apply {
            text = "RadioPost spike (phase 0)"
            textSize = 24f
            setTypeface(typeface, Typeface.BOLD)
        })
        status = TextView(this).apply { textSize = 15f }
        column.addView(status)

        heading("1. DigiRig")
        row(button("Find DigiRig") { findDigiRig() }, button("List USB and audio") { listDevices() })

        heading("2. Keying")
        method = Spinner(this).apply {
            adapter = ArrayAdapter(
                this@RadioTestActivity,
                android.R.layout.simple_spinner_dropdown_item,
                KeyMethod.entries.map { it.label },
            )
        }
        column.addView(method)
        row(
            button("Key 2 s") { keyTest() },
            button("Unkey now") { unkeyNow() },
        )

        heading("3. Transmit level")
        levelText = TextView(this)
        levelBar = SeekBar(this).apply {
            max = 40
            progress = 34
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar, p: Int, fromUser: Boolean) = showLevel()
                override fun onStartTrackingTouch(s: SeekBar) {}
                override fun onStopTrackingTouch(s: SeekBar) {}
            })
        }
        column.addView(levelText)
        column.addView(levelBar)
        showLevel()
        row(button("Tone 1 kHz, 3 s, keyed") { toneTest() })

        heading("4. Receive")
        meterText = TextView(this).apply { text = "Receive level: not listening" }
        meter = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply { max = 60 }
        column.addView(meterText)
        column.addView(meter)
        listenButton = button("Listen") { toggleListen() }
        row(listenButton)
        heard = TextView(this).apply {
            typeface = Typeface.MONOSPACE
            textSize = 13f
            text = "Frames heard: none yet"
        }
        column.addView(heard)

        heading("5. Beacon")
        callsign = EditText(this).apply {
            hint = "Callsign, e.g. KK4ODA-7"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS
            setText(getPreferences(MODE_PRIVATE).getString("callsign", ""))
        }
        column.addView(callsign)
        row(button("Send Aether FM beacon") { beaconTest() })

        heading("6. Benchmark")
        row(button("Run benchmark") { benchTest() })

        heading("Log")
        row(button("Copy report") { copyReport() }, button("Share report") { shareReport() })
        log = TextView(this).apply {
            typeface = Typeface.MONOSPACE
            textSize = 12f
            setTextIsSelectable(true)
        }
        column.addView(log)

        // Android 15 and later draw an app under the status bar and the taskbar: keep the
        // screen's content clear of them (and of the keyboard)
        return ScrollView(this).apply {
            addView(column)
            setOnApplyWindowInsetsListener { view, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
                WindowInsets.CONSUMED
            }
        }
    }

    private fun levelDb(): Double = (levelBar.progress - 40).toDouble()

    private fun showLevel() {
        levelText.text = "Transmit level: %.0f dB (0 is full scale; Aether starts at -6)".format(levelDb())
    }

    private fun say(line: String) {
        val text = "${stamp.format(Date())} $line\n"
        main.post { log.append(text) }
    }

    private fun showStatus() = main.post {
        val k = keyer
        val inDev = usbAudio(input = true)
        val outDev = usbAudio(input = false)
        status.text = buildString {
            append(if (k != null) "DigiRig sound chip: ${k.name}" else "DigiRig sound chip: not open")
            serialKeyer?.let { append("\nDigiRig serial chip: ${it.name}") }
            append("\nSound in: ${inDev?.productName ?: "no USB input"}")
            append("\nSound out: ${outDev?.productName ?: "no USB output"}")
        }
    }

    // ---- 1. the DigiRig ----

    /**
     * Opens what the DigiRig has: its CM108 sound chip (whose GPIO keys a DigiRig Lite) and, on a
     * DigiRig Mobile, its CP2102 serial chip (whose RTS line keys the radio). Android asks for
     * each device in turn, so this runs again after every answer.
     */
    private fun findDigiRig() {
        val cm108 = usb.deviceList.values.firstOrNull { it.vendorId == CMEDIA_VENDOR }
        val serial = usb.deviceList.values.firstOrNull { it.vendorId == SerialKeyer.VENDOR }
        if (cm108 == null && serial == null) {
            say("no DigiRig found (no C-Media or CP210x chip); ${usb.deviceList.size} USB device(s) attached")
            showStatus()
            return
        }
        for (device in listOfNotNull(cm108, serial)) {
            if (!usb.hasPermission(device)) {
                say("asking for USB permission for ${device.productName}")
                val intent = Intent(ACTION_USB_PERMISSION).setPackage(packageName)
                val pending = PendingIntent.getBroadcast(this, 0, intent, PendingIntent.FLAG_MUTABLE)
                usb.requestPermission(device, pending)
                return
            }
        }
        closeKeyers()
        if (cm108 != null) {
            keyer = try {
                Keyer.open(usb, cm108).also { say("opened: ${it.describe()}") }
            } catch (e: Exception) {
                say("could not open the sound chip: ${e.message}")
                null
            }
        }
        if (serial != null) {
            serialKeyer = try {
                SerialKeyer.open(usb, serial).also { say("opened: ${it.describe()} (a DigiRig Mobile: key by Serial RTS)") }
            } catch (e: Exception) {
                say("could not open the serial chip: ${e.message}")
                null
            }
            main.post { method.setSelection(KeyMethod.RTS.ordinal) }
        } else {
            main.post { method.setSelection(KeyMethod.CLAIM.ordinal) }
        }
        showStatus()
    }

    private fun closeKeyers() {
        keyer?.close()
        keyer = null
        serialKeyer?.close()
        serialKeyer = null
    }

    private fun listDevices() {
        for (d in usb.deviceList.values) {
            say("USB %04x:%04x %s, %d interface(s)".format(d.vendorId, d.productId, d.productName, d.interfaceCount))
            for (i in 0 until d.interfaceCount) {
                val f = d.getInterface(i)
                say("  interface ${f.id} alt ${f.alternateSetting} class ${f.interfaceClass} endpoints ${f.endpointCount}")
            }
        }
        for (input in listOf(true, false)) {
            val flag = if (input) AudioManager.GET_DEVICES_INPUTS else AudioManager.GET_DEVICES_OUTPUTS
            for (a in audio.getDevices(flag)) {
                say(
                    "audio ${if (input) "in" else "out"}: ${a.productName} type ${a.type} " +
                        "rates ${a.sampleRates.joinToString(",").ifEmpty { "any" }} " +
                        "channels ${a.channelCounts.joinToString(",").ifEmpty { "any" }}",
                )
            }
        }
        val unprocessed = audio.getProperty(AudioManager.PROPERTY_SUPPORT_AUDIO_SOURCE_UNPROCESSED)
        say("unprocessed recording supported: ${unprocessed ?: "not said"}")
        showStatus()
    }

    private fun usbAudio(input: Boolean): AudioDeviceInfo? {
        val flag = if (input) AudioManager.GET_DEVICES_INPUTS else AudioManager.GET_DEVICES_OUTPUTS
        return audio.getDevices(flag).firstOrNull {
            it.type == AudioDeviceInfo.TYPE_USB_DEVICE || it.type == AudioDeviceInfo.TYPE_USB_HEADSET
        }
    }

    // ---- 2. keying ----

    private fun selectedMethod() = KeyMethod.entries[method.selectedItemPosition]

    private fun key(on: Boolean): Boolean {
        val m = selectedMethod()
        if (m == KeyMethod.VOX) return true
        if (m.serial) {
            val sk = serialKeyer
            if (sk == null) {
                say("no serial chip open (a DigiRig Lite has none): press Find DigiRig, or pick a HID method")
                return false
            }
            val result = sk.set(on, m)
            say("${if (on) "key" else "unkey"} (${m.label}): $result")
            return result.ok
        }
        val k = keyer
        if (k == null) {
            say("no DigiRig open: press Find DigiRig")
            return false
        }
        val result = k.set(on, m)
        say("${if (on) "key" else "unkey"} (${m.label}): $result")
        return result.ok
    }

    private fun exclusive(what: String, work: () -> Unit) {
        if (busy) {
            say("wait: something is already running")
            return
        }
        busy = true
        thread(name = what) {
            try {
                work()
            } catch (e: Throwable) {
                say("$what failed: $e")
                key(false)
            } finally {
                busy = false
            }
        }
    }

    private fun keyTest() = exclusive("key test") {
        if (key(true)) {
            Thread.sleep(2000)
        }
        key(false)
    }

    private fun unkeyNow() = thread { key(false) }

    // ---- 3. transmitting ----

    /** Key, wait the radio's lead, play, wait until the DigiRig has played it all, unkey. */
    private fun transmit(what: String, samples: FloatArray) {
        val out = usbAudio(input = false)
        if (out == null) {
            say("no USB sound output: is the DigiRig plugged in?")
            return
        }
        val player = Player(out)
        if (!key(true)) return
        val started = System.nanoTime()
        try {
            Thread.sleep(KEY_LEAD_MS)
            val played = player.play(samples)
            say("$what: ${"%.2f".format(samples.size / RATE.toDouble())} s of audio, $played")
        } finally {
            key(false)
            player.release()
        }
        say("$what: keyed %.2f s".format((System.nanoTime() - started) / 1e9))
    }

    private fun toneTest() = exclusive("tone") {
        val samples = Audio.floats(uniffi.radiopost_android.toneAudio(1000.0, 3.0, levelDb()))
        transmit("tone", samples)
    }

    // ---- 4. receiving ----

    private fun toggleListen() {
        val running = listener
        if (running != null) {
            running.stop()
            listener = null
            listenButton.text = "Listen"
            meterText.text = "Receive level: not listening"
            say("stopped listening; the recording is ${running.wavPath}")
            return
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 1)
            say("allow the microphone (it is the DigiRig's input), then press Listen again")
            return
        }
        val input = usbAudio(input = true)
        if (input == null) {
            say("no USB sound input: is the DigiRig plugged in?")
            return
        }
        val l = Listener(this, audio, input, ::onLevel, ::onFrame, ::say)
        l.start()
        listener = l
        listenButton.text = "Stop listening"
        heard.text = "Frames heard:"
    }

    private fun onLevel(rmsDb: Double, peakDb: Double, load: Double) = main.post {
        meterText.text = "Receive level: %.1f dBFS RMS, peak %.1f dBFS; modem load %.0f %%"
            .format(rmsDb, peakDb, load * 100)
        meter.progress = (rmsDb + 60).toInt().coerceIn(0, 60)
    }

    private fun onFrame(line: String) = main.post {
        heard.append("\n$line")
        say("heard $line")
    }

    // ---- 5. the beacon ----

    private fun beaconTest() {
        val call = callsign.text.toString().trim().uppercase()
        if (call.isEmpty()) {
            say("type a callsign first")
            return
        }
        getPreferences(MODE_PRIVATE).edit().putString("callsign", call).apply()
        exclusive("beacon") {
            val samples = Audio.floats(uniffi.radiopost_android.beaconAudio(call, levelDb(), true))
            transmit("beacon as $call", samples)
        }
    }

    // ---- 6. the benchmark ----

    private fun benchTest() = exclusive("benchmark") {
        say("benchmark: 5 frames a rung at 20 dB, fed in 20 ms blocks...")
        val t0 = System.nanoTime()
        val lines = uniffi.radiopost_android.bench(5u, 20.0)
        for (l in lines) {
            say(
                "rung %d (%d bytes): %d of %d decoded, render %.0f ms a frame, receiver load %.1f %%"
                    .format(l.rung.toInt(), l.bytes.toInt(), l.decoded.toInt(), l.frames.toInt(), l.renderMs, l.load * 100),
            )
        }
        val worst = lines.maxOf { it.load }
        say(
            "benchmark done in %.1f s; the worst rung's receiver used %.0f %% of real time (under 100 keeps up)"
                .format((System.nanoTime() - t0) / 1e9, worst * 100),
        )
    }

    // ---- the report ----

    private fun report(): String = "RadioPost spike report\n" + status.text + "\n\n" + log.text

    private fun copyReport() {
        val clip = getSystemService(ClipboardManager::class.java)
        clip.setPrimaryClip(ClipData.newPlainText("RadioPost spike report", report()))
        say("report copied")
    }

    private fun shareReport() {
        val send = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_SUBJECT, "RadioPost spike report")
            putExtra(Intent.EXTRA_TEXT, report())
        }
        startActivity(Intent.createChooser(send, "Share the report"))
    }

    companion object {
        const val RATE = 48_000
        const val CMEDIA_VENDOR = 0x0d8c
        const val KEY_LEAD_MS = 200L
        const val ACTION_USB_PERMISSION = "org.radiopost.spike.USB_PERMISSION"
    }
}
