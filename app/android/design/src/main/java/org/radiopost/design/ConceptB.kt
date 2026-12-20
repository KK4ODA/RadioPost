// SPDX-License-Identifier: MIT OR Apache-2.0
// Concept B, professional field communications: a station band always on top, condensed caps
// labels, readings in ruled cells, large square controls for gloves and sunlight.
package org.radiopost.design

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
private fun T(
    text: String, color: Color, size: TextUnit = 15.sp, weight: FontWeight = FontWeight.Normal,
    family: FontFamily = Plex, lines: Int = 1, modifier: Modifier = Modifier,
) = Text(
    text, modifier, color = color, fontSize = size, fontWeight = weight, fontFamily = family,
    maxLines = lines, overflow = TextOverflow.Ellipsis, lineHeight = size * 1.3f,
)

/** A label in condensed capitals, the site's heading face. */
@Composable
private fun Cap(text: String, color: Color, size: TextUnit = 12.sp, modifier: Modifier = Modifier) =
    T(text.uppercase(), color, size, FontWeight.SemiBold, PlexCondensed, modifier = modifier)

@Composable
private fun Rule(c: Palette) = Box(Modifier.fillMaxWidth().height(1.dp).background(c.hair))

@Composable
private fun VRule(c: Palette) = Box(Modifier.width(1.dp).fillMaxHeight().background(c.hair))

/** The band on every screen: the station's state, the channel, the four connections. */
@Composable
private fun Band(c: Palette, inCall: Boolean) {
    val back = if (c.dark) c.sunk else c.ink
    val ink = if (c.dark) c.ink else Color(0xFFF1F0EA)
    val ink3 = if (c.dark) c.ink3 else Color(0xFFA9AFB5)
    Column(Modifier.fillMaxWidth().background(back).padding(horizontal = 16.dp, vertical = 10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            StatusShape(if (inCall) Shape.SESSION else Shape.LISTENING, if (inCall) Graphite.session else Graphite.listen, 10.dp)
            Spacer(Modifier.width(8.dp))
            Cap(if (inCall) "Call  N1CALL-10" else "Listening", ink, 15.sp)
            Spacer(Modifier.weight(1f))
            T("145.530", ink, 17.sp, FontWeight.Medium, PlexMono)
            Spacer(Modifier.width(4.dp)); T("MHz", ink3, 12.sp)
        }
        Spacer(Modifier.height(7.dp))
        Row {
            listOf(
                Triple("Modem", "on", Graphite.listen),
                Triple("Radio", if (inCall) "TX" else "RX", if (inCall) Graphite.fault else Graphite.listen),
                Triple("Gateway", if (inCall) "linked" else "—", if (inCall) Graphite.session else ink3),
                Triple("Internet", "none", ink3),
            ).forEach { (k, v, col) ->
                Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
                    Cap(k, ink3, 11.sp); Spacer(Modifier.width(5.dp)); T(v, col, 12.sp, FontWeight.Medium, PlexMono)
                }
            }
        }
    }
}

@Composable
private fun Tabs(c: Palette, selected: Int) {
    Row(Modifier.fillMaxWidth().background(c.plate).height(46.dp)) {
        listOf("Mail", "Stations", "Radio", "Setup").forEachIndexed { i, n ->
            val on = i == selected
            Column(Modifier.weight(1f).fillMaxHeight()) {
                Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) { Cap(n, if (on) c.ink else c.ink3, 14.sp) }
                Box(Modifier.fillMaxWidth().height(3.dp).background(if (on) c.accent else Color.Transparent))
            }
        }
    }
    Rule(c)
}

@Composable
private fun BigButton(c: Palette, text: String, primary: Boolean, danger: Boolean = false, modifier: Modifier = Modifier) {
    val bg = if (primary) c.accent else c.plate
    val fg = when { primary -> c.onAccent; danger -> c.fault; else -> c.ink }
    Box(
        modifier.height(60.dp).background(bg).border(1.dp, if (danger) c.fault else if (primary) bg else c.hair2),
        contentAlignment = Alignment.Center,
    ) { Cap(text, fg, 16.sp) }
}

private fun wayCode(w: Way) = when (w) { Way.RADIO -> "RF"; Way.INTERNET -> "NET"; Way.DIRECT -> "P2P" }

@Composable
fun BInbox(c: Palette) = PhoneFrame(if (c.dark) c.sunk else c.ink, if (c.dark) c.ink else Color(0xFFF1F0EA)) {
    Column(Modifier.fillMaxSize().background(c.ground)) {
        Band(c, false)
        Tabs(c, 0)
        Row(Modifier.fillMaxWidth().background(c.sunk).padding(horizontal = 16.dp, vertical = 8.dp)) {
            Cap("Inbox 6", c.ink, 12.sp, Modifier.padding(end = 18.dp))
            Cap("Outbox 3", c.ink3, 12.sp, Modifier.padding(end = 18.dp))
            Cap("Sent", c.ink3, 12.sp, Modifier.padding(end = 18.dp))
            Cap("APRS", c.ink3, 12.sp)
        }
        Rule(c)
        Column(Modifier.weight(1f)) {
            Sample.inbox.forEach { m ->
                Row(Modifier.fillMaxWidth().height(70.dp)) {
                    Box(Modifier.width(4.dp).fillMaxHeight().background(if (m.unread) c.accent else Color.Transparent))
                    Column(Modifier.width(62.dp).fillMaxHeight().padding(start = 8.dp, top = 10.dp)) {
                        T(m.time.replace("Yesterday", "Yest."), c.ink2, 13.sp, family = PlexMono)
                        Cap(wayCode(m.way), c.ink3, 11.sp, Modifier.padding(top = 3.dp))
                    }
                    VRule(c)
                    Column(Modifier.weight(1f).padding(horizontal = 12.dp, vertical = 9.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            val call = if (m.from.contains("@")) (m.fromName ?: m.from) else m.from
                            T(call, c.ink, 15.sp, if (m.unread) FontWeight.SemiBold else FontWeight.Medium, if (m.from.contains("@")) Plex else PlexMono)
                            if (m.priority == Priority.PRIORITY) { Spacer(Modifier.width(8.dp)); Cap("Priority", c.caution, 11.sp) }
                            if (m.attachment != null) { Spacer(Modifier.weight(1f)); Cap(m.attachment, c.ink3, 11.sp) }
                        }
                        T(m.subject, c.ink2, 14.sp)
                    }
                }
                Rule(c)
            }
        }
        Row(Modifier.fillMaxWidth().padding(12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            BigButton(c, "Write", false, modifier = Modifier.weight(1f))
            BigButton(c, "Call gateway", true, modifier = Modifier.weight(1.4f))
        }
    }
}

@Composable
private fun Cell(c: Palette, label: String, value: String, unit: String, modifier: Modifier, big: Boolean = true) {
    Column(modifier.padding(horizontal = 12.dp, vertical = 10.dp)) {
        Cap(label, c.ink3, 11.sp)
        Row(verticalAlignment = Alignment.Bottom) {
            T(value, c.ink, if (big) 30.sp else 20.sp, FontWeight.Medium, PlexMono)
            Spacer(Modifier.width(4.dp)); T(unit, c.ink3, 12.sp, modifier = Modifier.padding(bottom = 4.dp))
        }
    }
}

@Composable
fun BRadio(c: Palette) = PhoneFrame(if (c.dark) c.sunk else c.ink, if (c.dark) c.ink else Color(0xFFF1F0EA)) {
    Column(Modifier.fillMaxSize().background(c.ground)) {
        Band(c, true)
        Tabs(c, 2)
        Column(Modifier.background(c.plate)) {
            Row(Modifier.height(78.dp)) {
                Cell(c, "We hear them", Live.snrHere, "dB", Modifier.weight(1f)); VRule(c)
                Cell(c, "They hear us", Live.snrThere, "dB", Modifier.weight(1f))
            }
            Rule(c)
            Row(Modifier.height(78.dp)) {
                Cell(c, "Rate", Live.rate, "bit/s", Modifier.weight(1f)); VRule(c)
                Cell(c, "Rung", Live.rung, "", Modifier.weight(1f))
            }
            Rule(c)
            Row(Modifier.height(64.dp)) {
                Cell(c, "Left to send", Live.queued, "", Modifier.weight(1f), big = false); VRule(c)
                Cell(c, "Elapsed", Live.elapsed, "", Modifier.weight(1f), big = false)
            }
            Rule(c)
        }
        Column(Modifier.padding(16.dp)) {
            Cap("Receive audio", c.ink3, 12.sp)
            Spacer(Modifier.height(6.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f).height(14.dp).background(c.sunk)) {
                    Box(Modifier.fillMaxHeight().fillMaxWidth(0.62f).background(c.ink2))
                    Box(Modifier.fillMaxHeight().width(2.dp).padding(start = 0.dp).background(Color.Transparent))
                }
                Spacer(Modifier.width(10.dp)); T("${Live.inDb} dBFS", c.ink, 14.sp, FontWeight.Medium, PlexMono)
            }
            Spacer(Modifier.height(16.dp))
            Cap("Chain", c.ink3, 12.sp)
            Spacer(Modifier.height(4.dp))
            listOf(
                "Modem" to Live.modem,
                "Interface" to "${Live.interfaceName}, ${Live.keying}",
                "Radio" to "${Live.radio}, no CAT: dial set by hand",
                "Air" to Live.air,
            ).forEach { (k, v) ->
                Row(Modifier.padding(vertical = 3.dp)) { Cap(k, c.ink3, 12.sp, Modifier.width(84.dp)); T(v, c.ink2, 14.sp) }
            }
        }
        Spacer(Modifier.weight(1f))
        Row(Modifier.fillMaxWidth().padding(12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            BigButton(c, "Hang up", false, modifier = Modifier.weight(1f))
            BigButton(c, "Abort", false, danger = true, modifier = Modifier.weight(1f))
        }
    }
}

@Composable
fun BMessage(c: Palette) = PhoneFrame(if (c.dark) c.sunk else c.ink, if (c.dark) c.ink else Color(0xFFF1F0EA)) {
    val m = Sample.inbox[1]
    Column(Modifier.fillMaxSize().background(c.ground)) {
        Band(c, false)
        Row(Modifier.fillMaxWidth().height(50.dp).background(c.plate).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.AutoMirrored.Outlined.ArrowBack, null, Modifier.padding(8.dp).size(22.dp), tint = c.ink)
            Cap("Inbox", c.ink2, 14.sp)
        }
        Rule(c)
        Column(Modifier.background(c.plate)) {
            listOf("From" to "County EOC  eoc@example.org", "To" to "KK4ODA", "Time" to "2026-12-19 13:05", "Way" to "NET, radiopost.org post office", "Prec." to "Priority").forEach { (k, v) ->
                Row(Modifier.fillMaxWidth().height(34.dp), verticalAlignment = Alignment.CenterVertically) {
                    Cap(k, c.ink3, 12.sp, Modifier.width(76.dp).padding(start = 16.dp))
                    VRule(c)
                    T(v, if (k == "Prec.") c.caution else c.ink, 14.sp, if (k == "Prec.") FontWeight.Medium else FontWeight.Normal, if (k == "Time") PlexMono else Plex, modifier = Modifier.padding(start = 12.dp))
                }
                Rule(c)
            }
        }
        Column(Modifier.padding(16.dp).weight(1f)) {
            T(m.subject, c.ink, 19.sp, FontWeight.SemiBold, lines = 2)
            Spacer(Modifier.height(10.dp))
            T(
                "Shelter at the high school opened at 14:00 with 42 occupants. The generator is running and water is fine. " +
                    "We need cots and two more radio operators for the night shift. Please confirm by 18:00.",
                c.ink, 16.sp, lines = 12,
            )
            Spacer(Modifier.height(14.dp))
            Row(Modifier.fillMaxWidth().border(1.dp, c.hair2).background(c.plate).padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                Cap("Form", c.ink3, 12.sp, Modifier.width(52.dp)); T("ICS-213 General message, 9 fields", c.ink, 14.sp, modifier = Modifier.weight(1f))
            }
        }
        Row(Modifier.fillMaxWidth().padding(12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            BigButton(c, "Reply", true, modifier = Modifier.weight(1f))
            BigButton(c, "Forward", false, modifier = Modifier.weight(1f))
        }
    }
}

@Composable
fun BGateways(c: Palette) = PhoneFrame(if (c.dark) c.sunk else c.ink, if (c.dark) c.ink else Color(0xFFF1F0EA)) {
    Column(Modifier.fillMaxSize().background(c.ground)) {
        Band(c, false)
        Tabs(c, 1)
        Row(Modifier.fillMaxWidth().background(c.sunk).padding(horizontal = 16.dp, vertical = 8.dp)) {
            Cap("Gateways  FM", c.ink, 12.sp, Modifier.weight(1f)); Cap("From EM73ts  GPS", c.ink3, 12.sp)
        }
        Rule(c)
        Row(Modifier.fillMaxWidth().background(c.plate).padding(vertical = 6.dp)) {
            Cap("Callsign", c.ink3, 11.sp, Modifier.weight(1.3f).padding(start = 16.dp))
            Cap("MHz", c.ink3, 11.sp, Modifier.weight(1f))
            Cap("km", c.ink3, 11.sp, Modifier.weight(0.6f))
            Cap("Worked", c.ink3, 11.sp, Modifier.weight(1f))
        }
        Rule(c)
        Sample.gateways.forEachIndexed { i, g ->
            Row(
                Modifier.fillMaxWidth().height(58.dp).background(if (i == 0) c.plate else Color.Transparent),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.width(4.dp).fillMaxHeight().background(if (i == 0) c.accent else Color.Transparent))
                Column(Modifier.weight(1.3f).padding(start = 12.dp)) {
                    T(g.callsign, c.ink, 15.sp, FontWeight.Medium, PlexMono)
                    T(g.air.removePrefix("FM ") + if (g.scans) ", scans" else "", c.ink3, 12.sp)
                }
                T(g.mhz, c.ink, 15.sp, family = PlexMono, modifier = Modifier.weight(1f))
                T("${g.km} ${g.bearing}", c.ink2, 14.sp, family = PlexMono, modifier = Modifier.weight(0.6f))
                T(g.lastWorked ?: "never", c.ink3, 13.sp, modifier = Modifier.weight(1f))
            }
            Rule(c)
        }
        Column(Modifier.padding(16.dp)) {
            Cap("Selected", c.ink3, 12.sp)
            T("N1CALL-10 on 145.530 MHz. Set the FT5D to this channel: it has no CAT, so the app cannot tune it.", c.ink2, 14.sp, lines = 3)
        }
        Spacer(Modifier.weight(1f))
        Row(Modifier.fillMaxWidth().padding(12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            BigButton(c, "Beacon", false, modifier = Modifier.weight(1f))
            BigButton(c, "Call N1CALL-10", true, modifier = Modifier.weight(1.6f))
        }
    }
}
