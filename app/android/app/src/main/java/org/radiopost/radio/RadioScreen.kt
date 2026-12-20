// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import org.radiopost.ui.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import org.radiopost.ui.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import org.radiopost.ui.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import kotlin.math.pow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import org.radiopost.ui.Banner
import org.radiopost.ui.Columns
import org.radiopost.ui.columnsFor
import org.radiopost.ui.Dot
import org.radiopost.ui.Ink
import org.radiopost.ui.Label
import org.radiopost.ui.Mono
import org.radiopost.ui.Panel
import org.radiopost.ui.Pill
import org.radiopost.ui.Tag
import uniffi.radiopost_android.FmChannel

private const val PREFS = "radio"

/**
 * The strip at the top of every tab: the station's state in one line, a dot in its colour, and
 * the grid square. A tap opens the Radio tab.
 */
@Composable
fun RadioStrip(onClick: () -> Unit) {
    val context = LocalContext.current
    val s = Live.state
    val (colour, words) = when {
        Live.keyed -> Ink.bad to "Transmitting"
        s?.calling != null -> Ink.warn to "In a call with ${s.calling}"
        s?.running == true && s.listening -> Ink.good to "Listening for calls"
        s?.running == true -> Ink.good to "Station on"
        else -> Ink.line to "Station off"
    }
    Row(
        Modifier.fillMaxWidth().background(Ink.panel).clickable(onClick = onClick).padding(16.dp, 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Dot(colour)
        Text(words, style = MaterialTheme.typography.titleSmall, color = Ink.text)
        Text(
            if (s?.running == true) Station.interfaceLine.substringBefore(',') else "Radio tab to start",
            Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = Ink.third,
            maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        if (s?.running == true && !Live.keyed) MiniMeter(Live.reading)
        Text(Where.grid(context).ifEmpty { "no grid" }, fontFamily = Mono, fontSize = 13.sp, color = Ink.second)
    }
    HorizontalDivider(color = Ink.line)
}

@Composable
private fun MiniMeter(r: AudioWatch.Reading) {
    val inRange = r.squelch == AudioWatch.Squelch.SIGNAL && r.rmsDb in AudioWatch.SIGNAL_LOW_DB..AudioWatch.SIGNAL_HIGH_DB
    Canvas(Modifier.width(40.dp).height(8.dp)) {
        drawRect(Ink.hairline, size = size)
        if (r.squelch != AudioWatch.Squelch.CLOSED) {
            val w = (((r.rmsDb + 60.0) / 60.0).coerceIn(0.0, 1.0) * size.width).toFloat()
            drawRect(if (r.clipped > 0) Ink.bad else if (inRange) Ink.good else Ink.warn, size = Size(w, size.height))
        }
    }
}

/** The Radio tab: Aether FM on the interface, gateway and P2P calls, Listen, APRS. */
@Composable
fun RadioScreen(message: (String) -> Unit) {
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences(PREFS, Context.MODE_PRIVATE) }
    val radio = remember { Station.radioOf(context) }
    val scope = rememberCoroutineScope()
    var channels by remember { mutableStateOf<List<FmChannel>>(emptyList()) }
    var nearestNote by remember { mutableStateOf<String?>(null) }

    fun work(what: () -> String?) {
        scope.launch {
            Live.said = withContext(Dispatchers.IO) {
                try { what() } catch (e: Exception) { e.message ?: e.toString() }
            }
        }
    }

    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { got ->
        Live.said = if (got[Manifest.permission.RECORD_AUDIO] == true) startStation(context)
        else "the radio needs the microphone permission: it is how Android names the USB sound card's input"
    }

    LaunchedEffect(Where.fix) {
        val f = Where.fresh()
        channels = withContext(Dispatchers.IO) { runCatching { radio.fmChannels(f?.lat, f?.lon) }.getOrDefault(emptyList()) }
        val first = channels.firstOrNull()
        if (first != null && first.km != null) {
            val before = prefs.getString("nearest", null)
            if (before != null && before != first.callsign) {
                nearestNote = "The nearest gateway is now ${first.callsign}, %.0f km away.".format(first.km)
            }
            prefs.edit().putString("nearest", first.callsign).apply()
        }
    }

    val s = Live.state
    if (s?.calling != null) {
        CallScreen(s.calling!!) { now -> radio.hangUp(now) }
        return
    }
    val running = Live.running
    val hf = Setup.air(context) == "hf"
    val stationPanel: @Composable () -> Unit = {
        Panel("Station") {
            Text(Station.interfaceLine, style = MaterialTheme.typography.bodyMedium, color = Ink.second)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                if (!running) {
                    Button(onClick = {
                        val wanted = buildList {
                            add(Manifest.permission.RECORD_AUDIO)
                            if (Build.VERSION.SDK_INT >= 33) add(Manifest.permission.POST_NOTIFICATIONS)
                        }.filter { ContextCompat.checkSelfPermission(context, it) != PackageManager.PERMISSION_GRANTED }
                        if (wanted.isEmpty()) Live.said = startStation(context) else ask.launch(wanted.toTypedArray())
                    }) { Text("Start station") }
                } else {
                    OutlinedButton(onClick = { LevelByEar.stop(); RadioService.stop(context); Station.stop() }) { Text("Stop station") }
                }
                Text(if (hf) Setup.words(context) else "Radio: ${AudioWatch.radioName}", style = MaterialTheme.typography.bodySmall, color = Ink.third)
            }
            s?.stoppedBecause?.let { if (!running) Text("Stopped: $it", color = Ink.bad, style = MaterialTheme.typography.bodyMedium) }
            Live.said?.let { Text(it, color = Ink.action, style = MaterialTheme.typography.bodyMedium) }
        }
    }
    val audio: @Composable () -> Unit = { AudioPanel(hf, work = ::work) }
    val gateways: @Composable () -> Unit = {
        if (hf) HfGatewaysPanel(running) { c -> work { radio.callGateway(c.callsign, c.dialHz, c.scanS) } }
        else GatewaysPanel(channels, nearestNote, running) { c -> work { radio.callGateway(c.callsign, c.dialHz, c.scanS) } }
    }
    val direct: @Composable () -> Unit = { StationToStation(running) { peer, hz, via -> work { radio.callStation(peer, hz, via) } } }
    val aprs: @Composable () -> Unit = { AprsPanel(running) }
    val tnc: @Composable () -> Unit = { TncPanel() }
    val heard: @Composable () -> Unit = {
        AprsHeard(running, call = { st -> work { radio.callStation(st.callsign, st.p2pHz, null) } }, message = message)
    }
    val project: @Composable () -> Unit = { ProjectPanel(radio, work = ::work) }
    val log: @Composable () -> Unit = { LogPanel() }
    val signal: @Composable () -> Unit = { SignalPanel(running) }
    // The station and its audio first, then whom to call, then APRS; the log and files last.
    val first = listOfNotNull(stationPanel, audio.takeIf { running }, signal.takeIf { running })
    val calls = listOf(gateways, direct)
    // A radio's own TNC carries APRS on either air; on HF its panels show once one is connected.
    val fm = if (!hf) listOf(tnc, aprs, heard)
    else if (BluetoothTnc.connected != null) listOf(tnc, aprs, heard) else listOf(tnc)
    val last = listOfNotNull(project.takeIf { running }, log)
    BoxWithConstraints(Modifier.fillMaxSize()) {
    val groups = when (columnsFor(maxWidth)) {
        3 -> if (hf) listOf(first, calls + fm, last) else listOf(first + log, calls + listOfNotNull(project.takeIf { running }), fm)
        2 -> listOf(first + gateways, listOf(direct) + fm + last)
        else -> listOf(first + calls + fm + last)
    }
    Columns(
        groups,
        Modifier.fillMaxSize().background(Ink.page).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 16.dp),
    )
    }
}

/** A recording for a test that is no session (APRS), and the station's files for the project. */
@Composable
private fun ProjectPanel(radio: uniffi.radiopost_android.Radio, work: (() -> String?) -> Unit) {
    var recording by rememberSaveable { mutableStateOf(false) }
    var upload by remember { mutableStateOf<Upload?>(null) }
    LaunchedEffect(radio) {
        while (true) {
            upload = withContext(Dispatchers.IO) {
                runCatching { uploadOf(radio.ask("status", "{}")) }.getOrNull()
            }
            delay(1000)
        }
    }
    val sending = upload?.going == true
    Panel("Files for the project") {
        Text(
            "Sessions are recorded by themselves. Record keeps everything heard and sent, for a test such as APRS. " +
                "Send to the project sends the log, settings and recordings of the last 3 hours, audio included.",
            style = MaterialTheme.typography.bodySmall, color = Ink.second,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(onClick = {
                val on = !recording
                work {
                    radio.record(on)
                    recording = on
                    if (on) "recording" else "recording stopped"
                }
            }) { Text(if (recording) "Stop recording" else "Record") }
            Button(onClick = {
                work {
                    if (recording) { radio.record(false); recording = false }
                    val name = radio.sendToProject(3.0, "Radio: ${AudioWatch.radioName}.")
                    "sending $name"
                }
            }, enabled = !sending) { Text(if (sending) "Sending…" else "Send to the project") }
        }
        upload?.let { u ->
            if (u.line.isNotEmpty()) {
                Text(
                    u.line, style = MaterialTheme.typography.titleSmall,
                    color = if (u.failed) Ink.bad else if (u.going) Ink.text else Ink.second,
                )
            }
        }
    }
}

/** The station's upload to the project, read from `status.upload`. */
internal data class Upload(val going: Boolean, val failed: Boolean, val line: String)

internal fun uploadOf(status: String): Upload? {
    val u = JSONObject(status).optJSONObject("upload") ?: return null
    val name = u.optString("name")
    val sent = u.optLong("sent")
    val total = u.optLong("total")
    fun kb(n: Long) = "%.0f kB".format(n / 1000.0)
    return when (u.optString("state")) {
        "starting" -> Upload(true, false, "Sending $name: starting…")
        "sending", "finishing" -> Upload(
            true, false,
            if (total > 0) "Sending $name: ${kb(sent)} of ${kb(total)} (${sent * 100 / total} %)"
            else "Sending $name…",
        )
        "done" -> Upload(false, false, "Sent $name (${kb(total)}) to the project.")
        "failed" -> Upload(
            false, true,
            "$name was not sent: ${u.optString("error").ifEmpty { "no reason given" }}",
        )
        else -> Upload(false, false, "")
    }
}

@Composable
private fun AudioPanel(hf: Boolean, work: (() -> String?) -> Unit) {
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences(PREFS, Context.MODE_PRIVATE) }
    val radio = remember { Station.radioOf(context) }
    var level by remember { mutableFloatStateOf(prefs.getFloat("tx_db", -20f)) }
    var guideLoud by remember { mutableFloatStateOf(prefs.getFloat("guide_loudness", 0.6f).also { LevelByEar.loudness = it }) }
    val guiding = Live.guiding
    val r = Live.reading
    Panel("Receive audio") {
        AudioState(r, guiding, hf)
        if (!hf) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (guiding) {
                Button(onClick = { LevelByEar.stop() }) { Text("Done") }
                Text(LevelByEar.said(r), style = MaterialTheme.typography.titleSmall)
            } else {
                OutlinedButton(onClick = {
                    Live.knob = null
                    Live.said = LevelByEar.start(context)
                        ?: if (AudioWatch.needsOpenSquelch()) "Set the squelch to 0 and turn the radio's volume until the tone is steady. Leave the squelch open."
                        else "Hold the radio's monitor key and turn its volume until the tone is steady. Then close the squelch again."
                }, enabled = Live.state?.calling == null && !Live.keyed) { Text("Level by ear") }
                Text(
                    "Hiss range %.0f to %.0f dBFS%s".format(
                        AudioWatch.hissLow, AudioWatch.hissHigh,
                        if (AudioWatch.learnedFrom > 0) ", learned" else ", first guess",
                    ),
                    style = MaterialTheme.typography.bodySmall, color = Ink.third,
                )
            }
        }
        if (guiding) {
            Text("Guide loudness", style = MaterialTheme.typography.bodySmall, color = Ink.third)
            Slider(guideLoud, { guideLoud = it; LevelByEar.loudness = it }, valueRange = 0.1f..1f, onValueChangeFinished = {
                prefs.edit().putFloat("guide_loudness", guideLoud).apply()
            })
        }
        HorizontalDivider(color = Ink.hairline)
        Text((if (hf) "Drive %.0f dB" else "Drive ceiling %.0f dB").format(level), style = MaterialTheme.typography.titleSmall)
        Slider(level, { level = it }, valueRange = -40f..0f, steps = 39, onValueChangeFinished = {
            prefs.edit().putFloat("tx_db", level).apply()
            val amp = 10.0.pow(level / 20.0)
            work {
                radio.ask("config.set", JSONObject().put("audio.tx_level", amp).toString())
                driveSaid(radio.ask("status", "{}"))
            }
        })
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { work { radio.ask("tune", """{"duration_s":10}"""); "tone for 10 s" } }) { Text("Tone 10 s") }
            OutlinedButton(onClick = { work { radio.ask("tune", """{"duration_s":0}"""); null } }) { Text("Stop tone") }
            OutlinedButton(onClick = { work { radio.ask("beacon", "{}"); "Aether beacon queued" } }) { Text("Beacon") }
        }
    }
}

/**
 * The receive audio's state, always shown while the station runs: a meter with the good range
 * marked, the squelch, transmit or receive, and a warning in plain words when one is due.
 */
@Composable
private fun AudioState(r: AudioWatch.Reading, guiding: Boolean, hf: Boolean) {
    val keyed = Live.keyed
    val low = if (guiding) AudioWatch.hissLow else AudioWatch.SIGNAL_LOW_DB
    val high = if (guiding) AudioWatch.hissHigh else AudioWatch.SIGNAL_HIGH_DB
    val squelch = when (r.squelch) {
        AudioWatch.Squelch.CLOSED -> "squelch closed"
        AudioWatch.Squelch.OPEN -> "squelch open"
        AudioWatch.Squelch.SIGNAL -> "audio"
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Dot(if (keyed) Ink.bad else if (r.squelch == AudioWatch.Squelch.CLOSED) Ink.line else Ink.good)
        Text(
            if (keyed) "Transmitting" else if (hf) "%.0f dBFS, peaks %.0f".format(r.rmsDb, r.peakDb)
            else "%.0f dBFS, peaks %.0f, %s".format(r.rmsDb, r.peakDb, squelch),
            style = MaterialTheme.typography.titleSmall, color = if (keyed) Ink.bad else Ink.text,
        )
    }
    Canvas(Modifier.fillMaxWidth().height(16.dp).clip(RoundedCornerShape(4.dp))) {
        fun x(db: Double) = (((db + 60.0) / 60.0).coerceIn(0.0, 1.0) * size.width).toFloat()
        drawRect(Ink.hairline, size = size)
        drawRect(Ink.goodBack, topLeft = Offset(x(low), 0f), size = Size(x(high) - x(low), size.height))
        if (!keyed && (hf || r.squelch != AudioWatch.Squelch.CLOSED)) {
            val inRange = r.rmsDb in low..high && r.clipped == 0
            drawRect(if (inRange) Ink.good else Ink.bad, size = Size(x(r.rmsDb), size.height * 0.5f), topLeft = Offset(0f, size.height * 0.25f))
            drawLine(Ink.text, Offset(x(r.peakDb), 0f), Offset(x(r.peakDb), size.height), strokeWidth = 3f)
        }
    }
    if (!keyed && !hf) AudioWatch.warning(r, guiding)?.let {
        if (AudioWatch.isFault(r)) Banner(it, Ink.bad, Ink.badBack) else Banner(it, Ink.warn, Ink.warnBack)
    }
    Live.knob?.let { Banner(it, Ink.warn, Ink.warnBack) }
    Live.exchangeNote?.let { if (Live.exchangeBad) Banner(it, Ink.bad, Ink.badBack) else Text(it, style = MaterialTheme.typography.bodySmall, color = Ink.second) }
}

@Composable
private fun GatewaysPanel(channels: List<FmChannel>, note: String?, running: Boolean, call: (FmChannel) -> Unit) {
    Panel("Gateways on FM", trailing = {
        Text(if (Where.fresh() != null) "by distance from GPS" else "by distance from grid", style = MaterialTheme.typography.labelSmall, color = Ink.third)
    }) {
        note?.let { Banner(it, Ink.action, Ink.actionBack) }
        if (channels.isEmpty()) Text("No FM gateway in the list. Refresh it on the Settings tab.", color = Ink.second)
        for ((i, c) in channels.withIndex()) {
            if (i > 0) HorizontalDivider(color = Ink.hairline)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(c.callsign, fontFamily = Mono, fontWeight = FontWeight.Medium, fontSize = 16.sp)
                    Text(
                        "%.3f MHz%s%s".format(
                            c.dialHz.toDouble() / 1e6,
                            c.km?.let { ", %.0f km".format(it) } ?: "",
                            if (c.scanS != null) ", scans" else "",
                        ),
                        style = MaterialTheme.typography.bodySmall, color = Ink.third,
                    )
                }
                Button(onClick = { call(c) }, enabled = running) { Text("Call") }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StationToStation(running: Boolean, call: (String, ULong?, String?) -> Unit) {
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences(PREFS, Context.MODE_PRIVATE) }
    val radio = remember { Station.radioOf(context) }
    var peer by remember { mutableStateOf(prefs.getString("peer", "") ?: "") }
    var p2pMhz by remember { mutableStateOf(prefs.getString("p2p_mhz", "") ?: "") }
    var via by remember { mutableStateOf(prefs.getString("via", "") ?: "") }
    val s = Live.state
    Panel("Station to station", trailing = {
        Text("Listen", style = MaterialTheme.typography.titleSmall)
        Spacer(Modifier.width(8.dp))
        Switch(s?.listening == true, { on -> radio.listen(on) }, enabled = running)
    }) {
        s?.listenNote?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = Ink.good) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(peer, { peer = it.trim().uppercase(); prefs.edit().putString("peer", peer).apply() },
                Modifier.width(150.dp), label = { Text("Callsign") }, singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono))
            OutlinedTextField(p2pMhz, { p2pMhz = it.trim(); prefs.edit().putString("p2p_mhz", p2pMhz).apply() },
                Modifier.width(150.dp), label = { Text("MHz, optional") }, singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono))
            OutlinedTextField(via, { via = it.trim().uppercase(); prefs.edit().putString("via", via).apply() },
                Modifier.width(250.dp), label = { Text("Via digipeater, optional") }, singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono))
        }
        Button(onClick = {
            val hz = p2pMhz.toDoubleOrNull()?.let { (it * 1e6).toLong().toULong() }
            call(peer, hz, via.ifEmpty { null })
        }, enabled = running && peer.isNotEmpty()) { Text("Call $peer".trim()) }
    }
}

@Composable
private fun AprsPanel(running: Boolean) {
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences(PREFS, Context.MODE_PRIVATE) }
    var onFreq by remember { mutableStateOf(prefs.getBoolean("aprs_freq", false)) }
    var every by remember { mutableIntStateOf(prefs.getInt("aprs_every_min", 0)) }
    var precision by remember { mutableStateOf(prefs.getString("aprs_precision", "grid6") ?: "grid6") }
    var tag by remember { mutableStateOf(prefs.getBoolean("aprs_tag", false)) }
    var said by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val viaTnc = BluetoothTnc.connected != null
    Panel("APRS", trailing = {
        if (!viaTnc) {
            Text("Radio on ${AprsBeacons.APRS_MHZ}", style = MaterialTheme.typography.titleSmall)
            Spacer(Modifier.width(8.dp))
            Switch(onFreq, { onFreq = it; prefs.edit().putBoolean("aprs_freq", it).apply() })
        }
    }) {
        if (viaTnc) Text(
            "APRS goes through ${BluetoothTnc.connected}'s own TNC, on the frequency set on the radio.",
            style = MaterialTheme.typography.bodySmall, color = Ink.second,
        ) else Text(
            "APRS shares one channel, ${AprsBeacons.APRS_MHZ} MHz. Turn the switch on only while the radio is tuned there: " +
                "the app cannot tune an HT, and a beacon elsewhere lands on someone's channel.",
            style = MaterialTheme.typography.bodySmall, color = Ink.second,
        )
        if (!viaTnc && (AudioWatch.radioName == "FT5D" || AudioWatch.radioName == "ID-52")) Text(
            "Your ${AudioWatch.radioName} has APRS of its own on its second receiver; you may prefer it for beacons and keep this radio on RadioPost's channel.",
            style = MaterialTheme.typography.bodySmall, color = Ink.third,
        )
        Label("Beacon every")
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for ((m, name) in listOf(0 to "Off", 10 to "10 min", 20 to "20 min", 30 to "30 min")) {
                Pill(name, every == m, { every = m; prefs.edit().putInt("aprs_every_min", m).apply() })
            }
        }
        Label("Position sent")
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for ((p, name) in listOf("exact" to "Exact", "grid6" to "Grid, 6", "grid4" to "Grid, 4")) {
                Pill(name, precision == p, { precision = p; prefs.edit().putString("aprs_precision", p).apply() })
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Say my P2P channel in the comment, while I listen", Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
            Switch(tag, { tag = it; prefs.edit().putBoolean("aprs_tag", it).apply() })
        }
        val fix = Where.fix
        Text(
            if (fix == null) "No position yet: press Use GPS on the Settings tab."
            else "Position from the GPS fix of %s.".format(ago(fix.at)),
            style = MaterialTheme.typography.bodySmall, color = Ink.third,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = {
                scope.launch { said = withContext(Dispatchers.IO) { AprsBeacons.sendNow(context) } ?: "position sent" }
            }, enabled = (running || viaTnc) && (onFreq || viaTnc) && fix != null) { Text("Send position now") }
            if (AprsBeacons.lastSent > 0) Text("last sent ${ago(AprsBeacons.lastSent)}", style = MaterialTheme.typography.bodySmall, color = Ink.third)
        }
        said?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = Ink.action) }
    }
}

/** A radio's own TNC over Bluetooth, for APRS: the paired radios, Connect, and how it went. */
@Composable
private fun TncPanel() {
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences(PREFS, Context.MODE_PRIVATE) }
    var allowed by remember { mutableStateOf(BluetoothTnc.allowed(context)) }
    var tick by remember { mutableIntStateOf(0) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { got -> allowed = got; tick++ }
    val paired = remember(allowed, tick) { BluetoothTnc.paired(context) }
    var pick by remember { mutableStateOf(prefs.getString("tnc_address", null)) }
    val connected = BluetoothTnc.connected
    Panel("Radio's TNC", trailing = {
        if (connected != null) Tag("connected", Ink.good, Ink.goodBack)
    }) {
        if (connected == null) Text(
            "A TH-D74 or TH-D75, a VR-N76 or VR-N7600, or a UV-PRO makes the APRS packets itself. " +
                "Pair it in Android's Bluetooth settings, turn its KISS mode on, then connect here. No USB interface needed.",
            style = MaterialTheme.typography.bodySmall, color = Ink.second,
        )
        when {
            connected != null -> OutlinedButton(onClick = { BluetoothTnc.disconnect(context) }) { Text("Disconnect $connected") }
            !allowed -> Button(onClick = { ask.launch(Manifest.permission.BLUETOOTH_CONNECT) }) { Text("Allow Bluetooth") }
            !BluetoothTnc.bluetoothOn(context) -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Bluetooth is off.", style = MaterialTheme.typography.bodyMedium, color = Ink.second)
                TextButton(onClick = { tick++ }) { Text("Look again") }
            }
            paired.isEmpty() -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("No paired radio yet.", style = MaterialTheme.typography.bodyMedium, color = Ink.second)
                TextButton(onClick = { tick++ }) { Text("Look again") }
            }
            else -> {
                Label("Paired")
                @OptIn(ExperimentalLayoutApi::class)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (d in paired) Pill(d.name, pick == d.address, { pick = d.address })
                }
                val device = paired.firstOrNull { it.address == pick }
                Button(onClick = { device?.let { BluetoothTnc.connect(context, it) } }, enabled = device != null && !BluetoothTnc.connecting) {
                    Text(if (BluetoothTnc.connecting) "Connecting…" else "Connect")
                }
            }
        }
        BluetoothTnc.line?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = if (connected != null) Ink.second else Ink.action) }
    }
}

@Composable
private fun AprsHeard(running: Boolean, call: (uniffi.radiopost_android.AprsStation) -> Unit, message: (String) -> Unit) {
    val heard = Live.heard
    Panel("APRS heard", trailing = { Text("${heard.size}", style = MaterialTheme.typography.labelSmall, color = Ink.third) }) {
        if (heard.isEmpty()) Text(
            if (BluetoothTnc.connected != null) "Nothing heard yet through ${BluetoothTnc.connected}."
            else "Nothing heard yet. The station hears APRS whenever the radio is on ${AprsBeacons.APRS_MHZ} MHz.",
            style = MaterialTheme.typography.bodySmall, color = Ink.second)
        for ((i, st) in heard.take(30).withIndex()) {
            if (i > 0) HorizontalDivider(color = Ink.hairline)
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(st.callsign, fontFamily = Mono, fontWeight = FontWeight.Medium, fontSize = 16.sp)
                    if (st.direct) Tag("direct", Ink.good, Ink.goodBack) else Tag("via digi", Ink.third, Ink.panel)
                    if (st.p2pHz != null) Tag("RadioPost", Ink.action, Ink.actionBack)
                    Spacer(Modifier.weight(1f))
                    Text(ago(st.heardAt.toLong() * 1000), style = MaterialTheme.typography.labelSmall, color = Ink.third)
                }
                val where = listOfNotNull(
                    st.km?.let { "%.0f km".format(it) },
                    st.bearing?.let { AprsBeacons.compass(it) },
                ).joinToString(" ")
                val line = listOf(where, st.comment).filter { it.isNotBlank() }.joinToString(" · ")
                if (line.isNotEmpty()) Text(line, style = MaterialTheme.typography.bodySmall, color = Ink.second, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (st.p2pHz != null) OutlinedButton(onClick = { call(st) }, enabled = running) {
                        Text("Call for P2P on %.3f".format(st.p2pHz!!.toDouble() / 1e6))
                    }
                    TextButton(onClick = { message(st.callsign) }) { Text("Message") }
                }
            }
        }
    }
}

@Composable
private fun LogPanel() {
    var all by remember { mutableStateOf(false) }
    val lines = Live.lines
    Panel("Log", trailing = { TextButton(onClick = { all = !all }) { Text(if (all) "Less" else "All") } }) {
        Text(
            (if (all) lines else lines.takeLast(10)).joinToString("\n").ifEmpty { "Nothing yet." },
            fontFamily = Mono, fontSize = 12.sp, lineHeight = 16.sp, color = Ink.second,
        )
    }
}

/** The call in progress, over the whole tab: who, how long, the audio, the latest lines. */
@Composable
private fun CallScreen(who: String, hangUp: (Boolean) -> Unit) {
    var now by remember { mutableStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) { while (true) { now = System.currentTimeMillis(); delay(500) } }
    val since = Live.callingSince.takeIf { it > 0 } ?: now
    val secs = ((now - since) / 1000).coerceAtLeast(0)
    val r = Live.reading
    val head: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Label("In a call")
            Text(who, fontFamily = Mono, fontWeight = FontWeight.Medium, fontSize = 40.sp, color = Ink.text)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Tile("Time", "%d:%02d".format(secs / 60, secs % 60), Modifier.weight(1f))
                Tile(
                    if (Live.keyed) "Now" else "Receive",
                    if (Live.keyed) "Transmitting" else if (r.squelch == AudioWatch.Squelch.SIGNAL) "%.0f dBFS".format(r.rmsDb) else "quiet",
                    Modifier.weight(1f), if (Live.keyed) Ink.bad else Ink.text,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedButton(onClick = { hangUp(false) }, Modifier.weight(1f).height(56.dp)) { Text("Hang up") }
                Button(
                    onClick = { hangUp(true) }, Modifier.weight(1f).height(56.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = Ink.bad, contentColor = Ink.white),
                ) { Text("Abort now") }
            }
            Text(
                "Hang up finishes what is under way and says goodbye. Abort now stops at once; the other station gives up after a while.",
                style = MaterialTheme.typography.bodySmall, color = Ink.third,
            )
        }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val sideBySide = columnsFor(maxWidth) > 1
        val latest: @Composable () -> Unit = {
            Panel("Latest") {
                Text(
                    Live.lines.takeLast(if (sideBySide) 24 else 8).joinToString("\n"),
                    fontFamily = Mono, fontSize = 12.sp, lineHeight = 17.sp, color = Ink.second,
                )
            }
        }
        val signal: @Composable () -> Unit = { SignalPanel(true, tall = sideBySide) }
        Columns(
            if (sideBySide) listOf(listOf(head, latest), listOf(signal)) else listOf(listOf(head, signal, latest)),
            Modifier.fillMaxSize().background(Ink.page).verticalScroll(rememberScrollState()).padding(20.dp),
        )
    }
}

@Composable
private fun Tile(name: String, value: String, modifier: Modifier = Modifier, colour: androidx.compose.ui.graphics.Color = Ink.text) {
    Column(
        modifier.background(Ink.white).border(1.dp, Ink.hairline).padding(12.dp),
    ) {
        Label(name)
        Text(value, style = MaterialTheme.typography.titleLarge, color = colour)
    }
}

/** How long ago, in words: "just now", "4 min ago", "2 h ago". */
internal fun ago(ms: Long): String {
    val s = (System.currentTimeMillis() - ms) / 1000
    return when {
        s < 60 -> "just now"
        s < 3600 -> "${s / 60} min ago"
        s < 86400 -> "${s / 3600} h ago"
        else -> "${s / 86400} d ago"
    }
}

/** Starts the station and the foreground service that keeps it running; what to tell the user. */
private fun startStation(context: Context): String? {
    val grid = Where.grid(context)
    if (!Regex("^[A-Ra-r]{2}[0-9]{2}([A-Xa-x]{2})?$").matches(grid)) {
        return "set your grid square first: Use GPS or type it on the Settings tab"
    }
    AudioWatch.loadRange(context)
    val why = Station.start(context, grid) ?: run { RadioService.start(context); return null }
    return why
}

/**
 * What the drive means now, from the modem's status. On FM the slider is a ceiling: the level data
 * frames go at is set by the other station's report on a level ladder (Aether's ADR-0117), and a
 * new ceiling keeps that level unless it is above it. The tuning tone goes at the ceiling.
 */
internal fun driveSaid(status: String): String {
    val d = JSONObject(status).optJSONObject("drive") ?: return "drive set"
    val ceiling = d.optDouble("drive_db")
    val running = d.optDouble("running_db")
    val how = if (d.optBoolean("calibrated")) "set by the other station's report" else "not yet calibrated"
    val asks = if (d.isNull("asks_db")) "" else "; the other station asks for %.0f dB, above the ceiling".format(d.optDouble("asks_db"))
    return "Ceiling %.0f dB (the tone goes here). Data frames at %.0f dB, %s%s.".format(ceiling, running, how, asks)
}
