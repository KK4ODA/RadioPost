// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import kotlin.math.pow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import uniffi.radiopost_android.FmChannel
import uniffi.radiopost_android.RadioFolder
import uniffi.radiopost_android.RadioMessage
import uniffi.radiopost_android.RadioState

private const val PREFS = "radio"

/** The Radio tab: Aether FM on the DigiRig, gateway and P2P calls, Listen, the radio's mail. */
@Composable
fun RadioScreen() {
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences(PREFS, Context.MODE_PRIVATE) }
    val radio = remember { Station.radioOf(context) }
    val scope = rememberCoroutineScope()
    var grid by remember { mutableStateOf(prefs.getString("grid", "") ?: "") }
    var said by remember { mutableStateOf<String?>(null) }
    var state by remember { mutableStateOf<RadioState?>(null) }
    var lines by remember { mutableStateOf<List<String>>(emptyList()) }
    var channels by remember { mutableStateOf<List<FmChannel>>(emptyList()) }
    var folder by remember { mutableStateOf(RadioFolder.INBOX) }
    var messages by remember { mutableStateOf<List<RadioMessage>>(emptyList()) }
    var opened by remember { mutableStateOf<RadioMessage?>(null) }
    var peer by remember { mutableStateOf(prefs.getString("peer", "") ?: "") }
    var p2pMhz by remember { mutableStateOf(prefs.getString("p2p_mhz", "") ?: "") }
    var via by remember { mutableStateOf(prefs.getString("via", "") ?: "") }
    var level by remember { mutableFloatStateOf(prefs.getFloat("tx_db", -20f)) }
    var tick by remember { mutableStateOf(0) }
    var reading by remember { mutableStateOf(AudioWatch.last) }
    var guiding by remember { mutableStateOf(false) }
    var guideLoud by remember {
        mutableStateOf(context.getSharedPreferences("radio", 0).getFloat("guide_loudness", 0.6f).also { LevelByEar.loudness = it })
    }
    var knob by remember { mutableStateOf<String?>(null) }
    var exchangeNote by remember { mutableStateOf<String?>(null) }
    var exchangeBad by remember { mutableStateOf(false) }
    var wasCalling by remember { mutableStateOf(false) }

    fun work(what: () -> String?) {
        scope.launch {
            said = withContext(Dispatchers.IO) {
                try { what() } catch (e: Exception) { e.message ?: e.toString() }
            }
        }
    }

    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { got ->
        if (got.values.all { it } || got[Manifest.permission.RECORD_AUDIO] == true) {
            said = startStation(context, grid)
        } else {
            said = "the radio needs the microphone permission: it is how Android names the USB sound card's input"
        }
    }

    LaunchedEffect(Unit) {
        channels = withContext(Dispatchers.IO) { runCatching { radio.fmChannels() }.getOrDefault(emptyList()) }
        while (true) {
            state = radio.state()
            reading = AudioWatch.last
            guiding = LevelByEar.running
            AudioWatch.knobMoved?.let {
                AudioWatch.knobMoved = null
                knob = "The volume knob moved: the hiss is now %.0f dBFS.".format(it)
            }
            val callingNow = state?.calling != null
            if (callingNow && !wasCalling) AudioWatch.exchangeBegins()
            if (!callingNow && wasCalling) {
                val got = AudioWatch.exchangeEnds()
                val hiss = LevelByEar.hissDb?.let { ", hiss set at %.0f".format(it) } ?: ""
                if (got == null) {
                    exchangeNote = null
                } else {
                    exchangeBad = got < AudioWatch.SIGNAL_LOW_DB || got > AudioWatch.SIGNAL_HIGH_DB
                    exchangeNote = when {
                        got < AudioWatch.SIGNAL_LOW_DB ->
                            "The last exchange's frames came in too quiet (%.0f dBFS%s): turn the HT's volume up a little.".format(got, hiss)
                        got > AudioWatch.SIGNAL_HIGH_DB ->
                            "The last exchange's frames came in too loud (%.0f dBFS%s): turn the HT's volume down a little.".format(got, hiss)
                        else -> "Last exchange: frames at %.0f dBFS%s, in range.".format(got, hiss)
                    }
                    if (exchangeBad) LevelByEar.chime(context)
                }
            }
            wasCalling = callingNow
            lines = radio.lines().takeLast(40)
            if (tick % 5 == 0) {
                messages = withContext(Dispatchers.IO) { runCatching { radio.folder(folder) }.getOrDefault(emptyList()) }
            }
            tick++
            delay(400)
        }
    }

    val s = state
    val running = s?.running == true
    Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Aether FM", style = MaterialTheme.typography.headlineSmall)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(grid, { grid = it.trim(); prefs.edit().putString("grid", grid).apply() },
                Modifier.weight(1f), label = { Text("Grid square") }, singleLine = true, enabled = !running)
            if (!running) {
                Button(onClick = {
                    val wanted = buildList {
                        add(Manifest.permission.RECORD_AUDIO)
                        if (Build.VERSION.SDK_INT >= 33) add(Manifest.permission.POST_NOTIFICATIONS)
                    }.filter { ContextCompat.checkSelfPermission(context, it) != PackageManager.PERMISSION_GRANTED }
                    if (wanted.isEmpty()) said = startStation(context, grid) else ask.launch(wanted.toTypedArray())
                }) { Text("Start") }
            } else {
                OutlinedButton(onClick = { LevelByEar.stop(); RadioService.stop(context); Station.stop() }) { Text("Stop") }
            }
        }
        Text("Interface: ${Station.interfaceLine}")
        if (running) {
            AudioState(reading, guiding, knob, exchangeNote, exchangeBad)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (guiding) {
                    Button(onClick = { LevelByEar.stop() }) { Text("Stop level by ear") }
                    Text("Hiss: ${LevelByEar.said(reading)}")
                } else {
                    OutlinedButton(onClick = {
                        knob = null
                        said = LevelByEar.start(context)
                            ?: "Hold the HT's monitor key and turn its volume until the tone is steady."
                    }, enabled = s?.calling == null && !Station.keyed) { Text("Level by ear") }
                }
            }
        }
        if (running && guiding) {
            Text("Guide loudness")
            Slider(guideLoud, { guideLoud = it; LevelByEar.loudness = it }, valueRange = 0.1f..1f, onValueChangeFinished = {
                context.getSharedPreferences("radio", 0).edit().putFloat("guide_loudness", guideLoud).apply()
            })
        }
        s?.stoppedBecause?.let { if (!running) Text("Stopped: $it", color = MaterialTheme.colorScheme.error) }
        s?.calling?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
        said?.let { Text(it, color = MaterialTheme.colorScheme.tertiary) }

        Text("Transmit level %.0f dB".format(level))
        Slider(level, { level = it }, valueRange = -40f..0f, steps = 39, enabled = running, onValueChangeFinished = {
            prefs.edit().putFloat("tx_db", level).apply()
            val amp = 10.0.pow(level / 20.0)
            work {
                radio.ask("config.set", JSONObject().put("audio.tx_level", amp).toString())
                driveSaid(radio.ask("status", "{}"))
            }
        })
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { work { radio.ask("tune", """{"duration_s":10}"""); "tone for 10 s" } }, enabled = running) { Text("Tone 10 s") }
            OutlinedButton(onClick = { work { radio.ask("tune", """{"duration_s":0}"""); null } }, enabled = running) { Text("Stop tone") }
            OutlinedButton(onClick = { work { radio.ask("beacon", "{}"); "beacon queued" } }, enabled = running) { Text("Beacon") }
        }
        HorizontalDivider()

        Text("Gateways on FM", style = MaterialTheme.typography.titleMedium)
        if (channels.isEmpty()) Text("No FM gateway in the list. Refresh gateways on the Account tab.")
        for (c in channels) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "${c.callsign}  %.3f MHz%s".format(c.dialHz.toDouble() / 1e6, c.km?.let { ", $it km" } ?: ""),
                    Modifier.weight(1f),
                )
                Button(onClick = { work { radio.callGateway(c.callsign, c.dialHz, c.scanS) } },
                    enabled = running && s?.calling == null) { Text("Call") }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { radio.hangUp(false) }, enabled = s?.calling != null) { Text("Hang up") }
            OutlinedButton(onClick = { radio.hangUp(true) }, enabled = s?.calling != null) { Text("Abort") }
        }
        HorizontalDivider()

        Text("Station to station", style = MaterialTheme.typography.titleMedium)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(peer, { peer = it.trim().uppercase(); prefs.edit().putString("peer", peer).apply() },
                Modifier.weight(1f), label = { Text("Callsign") }, singleLine = true)
            OutlinedTextField(p2pMhz, { p2pMhz = it.trim(); prefs.edit().putString("p2p_mhz", p2pMhz).apply() },
                Modifier.weight(1f), label = { Text("MHz (optional)") }, singleLine = true)
        }
        OutlinedTextField(via, { via = it.trim().uppercase(); prefs.edit().putString("via", via).apply() },
            Modifier.fillMaxWidth(), label = { Text("Via digipeater (optional)") }, singleLine = true)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = {
                val hz = p2pMhz.toDoubleOrNull()?.let { (it * 1e6).toULong() }
                work { radio.callStation(peer, hz, via.ifEmpty { null }) }
            }, enabled = running && peer.isNotEmpty() && s?.calling == null) { Text("Call") }
            Text("Listen for P2P")
            Switch(s?.listening == true, { on -> radio.listen(on) }, enabled = running)
        }
        s?.listenNote?.let { Text(it) }
        HorizontalDivider()

        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Radio mail", style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
            for ((f, name) in listOf(RadioFolder.INBOX to "In", RadioFolder.OUTBOX to "Out", RadioFolder.SENT to "Sent")) {
                if (folder == f) Button(onClick = {}) { Text(name) }
                else OutlinedButton(onClick = { folder = f; opened = null; tick = 0 }) { Text(name) }
            }
        }
        val o = opened
        if (o != null) {
            Text("From ${o.from}\nTo ${o.to}\n${o.subject}", style = MaterialTheme.typography.titleSmall)
            Text(o.text)
            OutlinedButton(onClick = { opened = null }) { Text("Close") }
        } else {
            if (messages.isEmpty()) Text("Nothing here.")
            for (m in messages) {
                Text(
                    "${if (folder == RadioFolder.INBOX) m.from else m.to}: ${m.subject}",
                    Modifier.fillMaxWidth().clickable { opened = m }.padding(vertical = 4.dp),
                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                )
            }
        }
        HorizontalDivider()
        Text("Log", style = MaterialTheme.typography.titleMedium)
        Text(lines.joinToString("\n"), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
    }
}

/**
 * The receive audio's state, always shown while the station runs: a meter with the good range
 * marked, the squelch, transmit or receive, and a warning in plain words when one is due.
 */
@Composable
private fun AudioState(r: AudioWatch.Reading, guiding: Boolean, knob: String?, exchange: String?, exchangeBad: Boolean) {
    val keyed = Station.keyed
    val good = MaterialTheme.colorScheme.primary
    val bad = MaterialTheme.colorScheme.error
    val track = MaterialTheme.colorScheme.surfaceVariant
    val low = if (guiding) AudioWatch.HISS_LOW_DB else AudioWatch.SIGNAL_LOW_DB
    val high = if (guiding) AudioWatch.HISS_HIGH_DB else AudioWatch.SIGNAL_HIGH_DB
    val squelch = when (r.squelch) {
        AudioWatch.Squelch.CLOSED -> "squelch closed"
        AudioWatch.Squelch.OPEN -> "squelch open"
        AudioWatch.Squelch.SIGNAL -> "audio"
    }
    Text(
        if (keyed) "TRANSMITTING" else "Receive %.0f dBFS, peaks %.0f, %s".format(r.rmsDb, r.peakDb, squelch),
        color = if (keyed) bad else MaterialTheme.colorScheme.onSurface,
    )
    Canvas(Modifier.fillMaxWidth().height(14.dp)) {
        fun x(db: Double) = (((db + 60.0) / 60.0).coerceIn(0.0, 1.0) * size.width).toFloat()
        drawRect(track, size = size)
        drawRect(good.copy(alpha = 0.25f), topLeft = Offset(x(low), 0f), size = Size(x(high) - x(low), size.height))
        if (!keyed && r.squelch != AudioWatch.Squelch.CLOSED) {
            val inRange = r.rmsDb in low..high && r.clipped == 0
            drawRect(if (inRange) good else bad, size = Size(x(r.rmsDb), size.height * 0.6f), topLeft = Offset(0f, size.height * 0.2f))
            drawLine(bad, Offset(x(r.peakDb), 0f), Offset(x(r.peakDb), size.height), strokeWidth = 3f)
        }
    }
    if (!keyed) AudioWatch.warning(r, guiding)?.let { Text(it, color = bad) }
    knob?.let { Text(it, color = MaterialTheme.colorScheme.tertiary) }
    exchange?.let { Text(it, color = if (exchangeBad) bad else MaterialTheme.colorScheme.onSurface) }
}

/** Starts the station and the foreground service that keeps it running; what to tell the user. */
private fun startStation(context: Context, grid: String): String? {
    if (!Regex("^[A-Ra-r]{2}[0-9]{2}([A-Xa-x]{2})?$").matches(grid)) return "type your grid square first, as EM73 or EM73uv"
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
