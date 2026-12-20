// SPDX-License-Identifier: MIT OR Apache-2.0
// Concept C, modern messaging: mail grouped by correspondent, a conversation view, a
// connection chip that opens the four layers, and "send by radio" as a sheet.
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.Send
import androidx.compose.material.icons.outlined.AttachFile
import androidx.compose.material.icons.outlined.CellTower
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Forum
import androidx.compose.material.icons.outlined.Radio
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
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
    maxLines = lines, overflow = TextOverflow.Ellipsis, lineHeight = size * 1.35f,
)

@Composable
private fun Hair(c: Palette, start: Int = 0) =
    Box(Modifier.padding(start = start.dp).fillMaxWidth().height(1.dp).background(c.hair))

/** The connection chip: one line that says the station's state; tapping it opens the layers. */
@Composable
private fun Chip(c: Palette, shape: Shape, color: Color, text: String) {
    Row(
        Modifier.border(1.dp, c.hair2, RoundedCornerShape(6.dp)).background(c.plate, RoundedCornerShape(6.dp)).padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StatusShape(shape, color, 8.dp); Spacer(Modifier.width(7.dp)); T(text, c.ink, 13.sp, FontWeight.Medium)
    }
}

@Composable
private fun Initials(c: Palette, text: String, accent: Boolean) {
    Box(
        Modifier.size(44.dp).background(if (accent) c.accent.copy(alpha = 0.14f) else c.sunk, RoundedCornerShape(8.dp)),
        contentAlignment = Alignment.Center,
    ) { T(text, if (accent) c.accent else c.ink2, 14.sp, FontWeight.Medium, PlexMono) }
}

@Composable
private fun NavC(c: Palette, selected: Int) {
    Hair(c)
    Row(Modifier.fillMaxWidth().background(c.plate).padding(vertical = 8.dp)) {
        listOf<Pair<ImageVector, String>>(
            Icons.Outlined.Forum to "Mail", Icons.Outlined.CellTower to "Stations",
            Icons.Outlined.Radio to "Radio", Icons.Outlined.Settings to "Settings",
        ).forEachIndexed { i, (icon, label) ->
            val on = i == selected
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                Box(Modifier.background(if (on) c.accent.copy(alpha = 0.14f) else Color.Transparent, RoundedCornerShape(14.dp)).padding(horizontal = 18.dp, vertical = 3.dp)) {
                    Icon(icon, null, Modifier.size(22.dp), tint = if (on) c.accent else c.ink3)
                }
                Spacer(Modifier.height(3.dp)); T(label, if (on) c.ink else c.ink3, 12.sp, if (on) FontWeight.Medium else FontWeight.Normal)
            }
        }
    }
}

private data class Conv(val who: String, val call: String?, val initials: String, val last: String, val time: String, val way: Way, val unread: Int, val state: String?, val stateColor: (Palette) -> Color)

private val convs = listOf(
    Conv("Net control", "N1CALL", "N1", "You: Copy, I'll be there. Bringing the portable…", "14:31", Way.RADIO, 0, "Waits for the next call", { it.ink3 }),
    Conv("County EOC", null, "CE", "ICS-213: shelter status", "13:05", Way.INTERNET, 1, null, { it.ink3 }),
    Conv("K2ABC", "K2ABC", "K2", "The EFHW worked fine on 40 m. I'll bring the mast.", "Yesterday", Way.DIRECT, 0, null, { it.ink3 }),
    Conv("Ana Ruiz", "W4XYZ", "W4", "The 146.82 machine is off the air until…", "Yesterday", Way.INTERNET, 0, null, { it.ink3 }),
    Conv("eoc@example.org", null, "EO", "You: ICS-213: generator fuel", "14:28", Way.RADIO, 0, "Sending now", { it.session }),
    Conv("k2abc@radiopost.org", null, "K2", "You: Photos from field day", "13:50", Way.INTERNET, 0, "Not sent: too large", { it.fault }),
)

@Composable
fun CInbox(c: Palette) = PhoneFrame(c.ground, c.ink) {
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 12.dp, top = 10.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            T("Mail", c.ink, 24.sp, FontWeight.Medium, modifier = Modifier.weight(1f))
            Icon(Icons.Outlined.Search, null, Modifier.padding(10.dp).size(22.dp), tint = c.ink2)
        }
        Row(Modifier.padding(horizontal = 20.dp, vertical = 4.dp)) { Chip(c, Shape.LISTENING, c.listen, "Listening on 145.530  ·  no Internet") }
        Spacer(Modifier.height(10.dp))
        Hair(c)
        Column(Modifier.weight(1f)) {
            convs.forEach { v ->
                Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Initials(c, v.initials, v.unread > 0)
                    Spacer(Modifier.width(14.dp))
                    Column(Modifier.weight(1f)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            T(v.who, c.ink, 15.sp, if (v.unread > 0) FontWeight.SemiBold else FontWeight.Medium, modifier = Modifier.weight(1f, fill = false))
                            if (v.call != null && v.call != v.who) { Spacer(Modifier.width(6.dp)); T(v.call, c.ink3, 12.sp, family = PlexMono) }
                            Spacer(Modifier.weight(1f)); T(v.time, if (v.unread > 0) c.accent else c.ink3, 12.sp)
                        }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            WayGlyph(v.way, c.ink3, 12.dp); Spacer(Modifier.width(6.dp))
                            T(v.last, c.ink2, 14.sp, modifier = Modifier.weight(1f))
                            if (v.unread > 0) Box(Modifier.size(20.dp).background(c.accent, CircleShape), contentAlignment = Alignment.Center) { T("${v.unread}", c.onAccent, 11.sp, FontWeight.Medium) }
                        }
                        if (v.state != null) T(v.state, v.stateColor(c), 12.sp, FontWeight.Medium)
                    }
                }
                Hair(c, 78)
            }
        }
        Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.CenterEnd) {
            Box(Modifier.size(56.dp).background(c.accent, RoundedCornerShape(14.dp)), contentAlignment = Alignment.Center) {
                Icon(Icons.Outlined.Edit, null, Modifier.size(22.dp), tint = c.onAccent)
            }
        }
        NavC(c, 0)
    }
}

@Composable
private fun Bubble(c: Palette, m: Msg) {
    val mine = m.outgoing
    Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 5.dp), horizontalAlignment = if (mine) Alignment.End else Alignment.Start) {
        Box(
            Modifier.widthIn(max = 300.dp)
                .background(if (mine) c.accent.copy(alpha = if (c.dark) 0.22f else 0.10f) else c.plate, RoundedCornerShape(10.dp))
                .border(1.dp, if (mine) Color.Transparent else c.hair, RoundedCornerShape(10.dp))
                .padding(horizontal = 13.dp, vertical = 10.dp),
        ) { T(m.preview, c.ink, 15.sp, lines = 6) }
        Row(Modifier.padding(top = 4.dp, start = 4.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            WayGlyph(m.way, c.ink3, 11.dp); Spacer(Modifier.width(5.dp))
            val words = if (mine) "${m.time}  ·  ${m.progress.words}" else "${m.time}  ·  ${wayWords(m.way)}"
            T(words, if (mine) progressColor(m.progress, c) else c.ink3, 12.sp, if (mine) FontWeight.Medium else FontWeight.Normal)
        }
    }
}

@Composable
fun CThread(c: Palette) = PhoneFrame(c.ground, c.ink) {
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().background(c.plate).padding(horizontal = 6.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.AutoMirrored.Outlined.ArrowBack, null, Modifier.padding(10.dp).size(22.dp), tint = c.ink)
            Initials(c, "N1", false)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                T("Net control", c.ink, 16.sp, FontWeight.Medium)
                T("N1CALL  ·  n1call@radiopost.org", c.ink3, 12.sp, family = PlexMono)
            }
        }
        Hair(c)
        Column(Modifier.weight(1f).padding(top = 8.dp)) {
            T("Net check-in, Saturday", c.ink3, 12.sp, FontWeight.Medium, modifier = Modifier.align(Alignment.CenterHorizontally).padding(vertical = 6.dp))
            Sample.thread.forEach { Bubble(c, it) }
        }
        Hair(c)
        Row(Modifier.fillMaxWidth().background(c.plate).padding(horizontal = 12.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Outlined.AttachFile, null, Modifier.size(22.dp), tint = c.ink3)
            Spacer(Modifier.width(10.dp))
            Box(Modifier.weight(1f).border(1.dp, c.hair2, RoundedCornerShape(8.dp)).padding(horizontal = 12.dp, vertical = 10.dp)) { T("Reply", c.ink3, 15.sp) }
            Spacer(Modifier.width(10.dp))
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Box(Modifier.size(44.dp).background(c.accent, RoundedCornerShape(10.dp)), contentAlignment = Alignment.Center) {
                    Icon(Icons.AutoMirrored.Outlined.Send, null, Modifier.size(20.dp), tint = c.onAccent)
                }
            }
        }
        Row(Modifier.fillMaxWidth().background(c.plate).padding(start = 16.dp, end = 16.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            WayGlyph(Way.RADIO, c.ink3, 12.dp); Spacer(Modifier.width(6.dp))
            T("Goes by radio: no Internet on this phone", c.ink3, 12.sp)
        }
    }
}

@Composable
fun CRadio(c: Palette) = PhoneFrame(c.ground, c.ink) {
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 12.dp, top = 10.dp, bottom = 6.dp)) { T("Radio", c.ink, 24.sp, FontWeight.Medium) }
        Column(Modifier.padding(horizontal = 16.dp).fillMaxWidth().background(c.plate, RoundedCornerShape(10.dp)).border(1.dp, c.hair, RoundedCornerShape(10.dp)).padding(16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                StatusShape(Shape.SESSION, c.session, 9.dp); Spacer(Modifier.width(8.dp))
                T("In a call", c.session, 14.sp, FontWeight.Medium); Spacer(Modifier.weight(1f)); T(Live.elapsed, c.ink3, 14.sp, family = PlexMono)
            }
            Spacer(Modifier.height(6.dp))
            T(Live.gateway, c.ink, 28.sp, FontWeight.Medium, PlexMono)
            T("${Live.mhz} MHz  ·  ${Live.air}", c.ink2, 14.sp, family = PlexMono)
            Spacer(Modifier.height(14.dp))
            Row {
                listOf("We hear them" to "${Live.snrHere} dB", "They hear us" to "${Live.snrThere} dB", "Rate" to "${Live.rate} bit/s").forEach { (k, v) ->
                    Column(Modifier.weight(1f)) { T(k, c.ink3, 12.sp); T(v, c.ink, 15.sp, FontWeight.Medium, PlexMono) }
                }
            }
            Spacer(Modifier.height(14.dp))
            T("Sending 2 messages, ${Live.queued} left", c.ink2, 14.sp)
            Spacer(Modifier.height(6.dp))
            Box(Modifier.fillMaxWidth().height(4.dp).background(c.sunk, RoundedCornerShape(2.dp))) {
                Box(Modifier.fillMaxHeight().fillMaxWidth(0.35f).background(c.accent, RoundedCornerShape(2.dp)))
            }
        }
        Spacer(Modifier.height(18.dp))
        T("Connections", c.ink3, 13.sp, FontWeight.Medium, modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp))
        listOf(
            Triple("Modem", "Running on this phone", Shape.LISTENING to c.listen),
            Triple("Radio", "Transmitting · ${Live.radio} by ${Live.interfaceName}", Shape.SESSION to c.session),
            Triple("Gateway", "Linked to ${Live.gateway}", Shape.SESSION to c.session),
            Triple("Internet", "None on this phone", Shape.STOPPED to c.none),
        ).forEach { (k, v, s) ->
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically) {
                StatusShape(s.first, s.second, 9.dp); Spacer(Modifier.width(12.dp))
                T(k, c.ink, 15.sp, FontWeight.Medium, modifier = Modifier.width(80.dp)); T(v, c.ink2, 14.sp)
            }
            Hair(c, 41)
        }
        Spacer(Modifier.weight(1f))
        Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.weight(1f).height(50.dp).border(1.dp, c.hair2, RoundedCornerShape(8.dp)), contentAlignment = Alignment.Center) { T("Hang up", c.ink, 15.sp, FontWeight.Medium) }
            Box(Modifier.weight(1f).height(50.dp).border(1.dp, c.fault, RoundedCornerShape(8.dp)), contentAlignment = Alignment.Center) { T("Abort now", c.fault, 15.sp, FontWeight.Medium) }
        }
        NavC(c, 2)
    }
}

@Composable
fun CGateways(c: Palette) = PhoneFrame(c.ground, c.ink) {
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize()) {
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, top = 10.dp, bottom = 6.dp)) { T("Mail", c.ink, 24.sp, FontWeight.Medium) }
            convs.take(4).forEach { v ->
                Row(Modifier.padding(horizontal = 20.dp, vertical = 12.dp)) { Initials(c, v.initials, false); Spacer(Modifier.width(14.dp)); T(v.who, c.ink, 15.sp) }
            }
        }
        Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = if (c.dark) 0.55f else 0.32f)))
        Column(
            Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(c.plate, RoundedCornerShape(topStart = 14.dp, topEnd = 14.dp)).padding(bottom = 16.dp),
        ) {
            Box(Modifier.fillMaxWidth().padding(top = 10.dp), contentAlignment = Alignment.Center) { Box(Modifier.width(36.dp).height(4.dp).background(c.hair2, RoundedCornerShape(2.dp))) }
            T("Send by radio", c.ink, 19.sp, FontWeight.Medium, modifier = Modifier.padding(start = 20.dp, top = 14.dp))
            T("2 messages wait. A gateway takes them to the post office.", c.ink2, 14.sp, lines = 2, modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 2.dp, bottom = 10.dp))
            Sample.gateways.forEachIndexed { i, g ->
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 3.dp)
                        .background(if (i == 0) c.accent.copy(alpha = 0.10f) else Color.Transparent, RoundedCornerShape(8.dp))
                        .padding(horizontal = 10.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            T(g.callsign, c.ink, 15.sp, FontWeight.Medium, PlexMono); Spacer(Modifier.width(8.dp)); T("${g.mhz} MHz", c.ink2, 13.sp, family = PlexMono)
                        }
                        T("${g.km} km ${g.bearing}  ·  ${g.lastWorked?.let { "worked $it" } ?: "not worked yet"}${if (g.scans) "  ·  scans" else ""}", c.ink3, 13.sp)
                    }
                    if (i == 0) T("Chosen", c.accent, 13.sp, FontWeight.Medium)
                }
            }
            Spacer(Modifier.height(8.dp))
            Row(Modifier.padding(horizontal = 20.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                StatusShape(Shape.DEGRADED, c.caution, 9.dp); Spacer(Modifier.width(8.dp))
                T("Set the FT5D to 145.530 first. It has no CAT.", c.ink2, 13.sp)
            }
            Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp).height(50.dp).background(c.accent, RoundedCornerShape(8.dp)), contentAlignment = Alignment.Center) {
                T("Call N1CALL-10", c.onAccent, 15.sp, FontWeight.Medium)
            }
        }
    }
}
