// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import org.radiopost.ui.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import org.radiopost.ui.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.radiopost.ui.Ink
import org.radiopost.ui.Label
import org.radiopost.ui.Mono
import org.radiopost.ui.Panel
import org.radiopost.ui.Pill
import org.radiopost.ui.Tag
import uniffi.radiopost_android.HfChannel

/** Account, Station, on HF: the bandwidth, the radio's CAT, its keying and the rules. */
@Composable
fun HfSetup() {
    val context = LocalContext.current
    var bandwidth by remember { mutableIntStateOf(Setup.bandwidth(context)) }
    var cat by remember { mutableStateOf(Setup.cat(context)) }
    var baud by remember { mutableIntStateOf(Setup.baud(context)) }
    var civ by remember { mutableStateOf("%02X".format(Setup.civ(context))) }
    var keyByCat by remember { mutableStateOf(Setup.keyByCat(context)) }
    var line by remember { mutableStateOf(Setup.line(context)) }
    var rules by remember { mutableStateOf(Setup.rules(context)) }
    var licence by remember { mutableStateOf(Setup.licence(context)) }
    Label("Bandwidth")
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        for (hz in listOf(2300, 500)) Pill("$hz Hz", bandwidth == hz, { bandwidth = hz; Setup.put(context, "hf_bandwidth", hz) })
    }
    Label("Radio control (CAT)")
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        for ((id, name) in Setup.CATS) Pill(name, cat == id, { cat = id; Setup.put(context, "cat", id) })
    }
    if (cat != "none") {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for (b in Setup.BAUDS) Pill("$b", baud == b, { baud = b; Setup.put(context, "cat_baud", b) })
        }
        if (cat == "icom") OutlinedTextField(
            civ, { t ->
                civ = t.trim().uppercase().take(2)
                civ.toIntOrNull(16)?.let { Setup.put(context, "civ_address", it) }
            },
            label = { Text("CI-V address (hex, 94 for an IC-7300)") }, singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono),
        )
        Label("Keying")
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for ((id, name) in listOf("rts" to "RTS", "dtr" to "DTR")) Pill(name, !keyByCat && line == id, {
                keyByCat = false; line = id
                Setup.put(context, "key_by_cat", false); Setup.put(context, "serial_line", id)
            })
            Pill("CAT command", keyByCat, { keyByCat = true; Setup.put(context, "key_by_cat", true) })
        }
        Text(
            "The CAT speed must match the radio's menu. The serial port is the DigiRig Mobile's, or the radio's own when its USB cable " +
                "carries sound and serial (an FX-4CR, a QMX): Aether reads and sets the dial and the mode (USB data) over CAT, " +
                "and keys by the line chosen, or by CAT command. Pick the line the radio's menu says keys it.",
            style = MaterialTheme.typography.bodySmall, color = Ink.third,
        )
    } else {
        Text(
            "Without CAT, set the radio's dial and USB data mode by hand to the channel you call; the app tells Aether that dial for the rules.",
            style = MaterialTheme.typography.bodySmall, color = Ink.third,
        )
    }
    Label("Rules")
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Pill("US FCC Part 97", rules == "us-fcc-part97", { rules = "us-fcc-part97"; Setup.put(context, "rules", rules) })
        Pill("Not checked", rules == "none", { rules = "none"; Setup.put(context, "rules", rules) })
    }
    if (rules == "us-fcc-part97") Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        for ((id, name) in Setup.CLASSES) Pill(name, licence == id, { licence = id; Setup.put(context, "license_class", id) })
    } else Text(
        "Aether keys on any dial: you keep to your administration's rules yourself.",
        style = MaterialTheme.typography.bodySmall, color = Ink.warn,
    )
}

/** The Radio tab on HF: the gateways' HF channels with each one's chance now, best first. */
@Composable
fun HfGatewaysPanel(running: Boolean, call: (HfChannel) -> Unit) {
    val context = LocalContext.current
    val radio = remember { Station.radioOf(context) }
    var channels by remember { mutableStateOf<List<HfChannel>>(emptyList()) }
    var tick by remember { mutableIntStateOf(0) }
    var predicting by remember { mutableStateOf(true) }
    var all by remember { mutableStateOf(false) }
    LaunchedEffect(tick, Where.fix) {
        predicting = true
        val f = Where.fresh()
        channels = withContext(Dispatchers.IO) {
            Engine.setUp(context)
            runCatching { radio.hfChannels(f?.lat, f?.lon) }.getOrDefault(emptyList())
        }
        predicting = false
    }
    // predictions hold for the hour: read them again every 15 minutes
    LaunchedEffect(Unit) { while (true) { delay(15 * 60_000L); tick++ } }
    Panel("Gateways on HF", trailing = {
        TextButton(onClick = { tick++ }, enabled = !predicting) { Text(if (predicting) "Predicting…" else "Predict again") }
    }) {
        Engine.why?.let {
            Text("No band predictions: $it", style = MaterialTheme.typography.bodySmall, color = Ink.warn)
        }
        if (channels.isEmpty() && !predicting) Text("No HF gateway in the list. Refresh it on the Settings tab.", color = Ink.second)
        val shown = if (all) channels else channels.take(12)
        for ((i, c) in shown.withIndex()) {
            if (i > 0) HorizontalDivider(color = Ink.hairline)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(c.callsign, fontFamily = Mono, fontWeight = FontWeight.Medium, fontSize = 16.sp)
                        c.chance?.let { p ->
                            val pct = (p * 100).toInt()
                            when {
                                p >= 0.5 -> Tag("$pct %", Ink.good, Ink.goodBack)
                                p >= 0.2 -> Tag("$pct %", Ink.warn, Ink.warnBack)
                                else -> Tag("$pct %", Ink.bad, Ink.badBack)
                            }
                        }
                    }
                    Text(
                        "%.4f MHz%s%s%s".format(
                            c.dialHz.toDouble() / 1e6,
                            c.bandwidthHz?.let { ", $it Hz" } ?: "",
                            c.km?.let { ", %.0f km".format(it) } ?: "",
                            if (c.scanS != null) ", scans" else "",
                        ),
                        style = MaterialTheme.typography.bodySmall, color = Ink.third,
                    )
                    Text(c.words, style = MaterialTheme.typography.bodySmall, color = Ink.second)
                }
                Spacer(Modifier.width(8.dp))
                Button(onClick = { call(c) }, enabled = running) { Text("Call") }
            }
        }
        if (channels.size > 12) TextButton(onClick = { all = !all }) { Text(if (all) "Fewer" else "All ${channels.size}") }
    }
}
