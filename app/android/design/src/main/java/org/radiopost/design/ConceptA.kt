// SPDX-License-Identifier: MIT OR Apache-2.0
// Concept A, premium minimalist: paper and graphite, hairline lists, no cards, text first.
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
import androidx.compose.material.icons.automirrored.outlined.Reply
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Mail
import androidx.compose.material.icons.outlined.Radio
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.CellTower
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.MoreVert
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

@Composable
private fun TopA(c: Palette, title: String, back: Boolean = false, actions: List<ImageVector> = emptyList()) {
    Row(Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        if (back) Icon(Icons.AutoMirrored.Outlined.ArrowBack, null, Modifier.padding(12.dp).size(22.dp), tint = c.ink)
        else Spacer(Modifier.width(12.dp))
        T(title, c.ink, 20.sp, FontWeight.Medium, modifier = Modifier.weight(1f))
        actions.forEach { Icon(it, null, Modifier.padding(12.dp).size(22.dp), tint = c.ink2) }
    }
}

/** One line under the top bar: what the station is doing, in words, with the site's shape. */
@Composable
private fun StationLine(c: Palette, shape: Shape, color: Color, words: String, detail: String) {
    Row(
        Modifier.fillMaxWidth().background(c.plate).padding(horizontal = 20.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StatusShape(shape, color)
        Spacer(Modifier.width(10.dp))
        T(words, c.ink, 13.sp, FontWeight.Medium)
        Spacer(Modifier.width(8.dp))
        T(detail, c.ink3, 13.sp, family = PlexMono, modifier = Modifier.weight(1f))
    }
    Hair(c)
}

@Composable
private fun NavA(c: Palette, selected: Int) {
    Hair(c)
    Row(Modifier.fillMaxWidth().background(c.ground).padding(top = 8.dp, bottom = 6.dp)) {
        listOf(
            Icons.Outlined.Mail to "Mail", Icons.Outlined.CellTower to "Stations",
            Icons.Outlined.Radio to "Radio", Icons.Outlined.Settings to "Settings",
        ).forEachIndexed { i, (icon, label) ->
            val on = i == selected
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                Icon(icon, null, Modifier.size(22.dp), tint = if (on) c.accent else c.ink3)
                Spacer(Modifier.height(3.dp))
                T(label, if (on) c.accent else c.ink3, 12.sp, if (on) FontWeight.Medium else FontWeight.Normal)
            }
        }
    }
}

@Composable
private fun FolderTabs(c: Palette, names: List<String>, selected: Int) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp)) {
        names.forEachIndexed { i, n ->
            Column(Modifier.padding(end = 24.dp)) {
                T(n, if (i == selected) c.ink else c.ink3, 14.sp, if (i == selected) FontWeight.Medium else FontWeight.Normal, modifier = Modifier.padding(vertical = 10.dp))
                Box(Modifier.width(if (i == selected) 28.dp else 0.dp).height(2.dp).background(c.accent))
            }
        }
    }
    Hair(c)
}

@Composable
private fun MailRow(c: Palette, m: Msg) {
    Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 20.dp, top = 12.dp, bottom = 12.dp)) {
        Box(Modifier.width(8.dp).padding(top = 7.dp)) {
            if (m.unread) Box(Modifier.size(6.dp).background(c.accent, androidx.compose.foundation.shape.CircleShape))
        }
        Spacer(Modifier.width(8.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                val who = m.fromName ?: m.from
                T(who, c.ink, 15.sp, if (m.unread) FontWeight.SemiBold else FontWeight.Normal, modifier = Modifier.weight(1f, fill = false))
                if (m.fromName != null && !m.from.contains("@")) {
                    Spacer(Modifier.width(6.dp)); T(m.from, c.ink3, 12.sp, family = PlexMono)
                }
                Spacer(Modifier.weight(1f))
                WayGlyph(m.way, c.ink3, 13.dp)
                Spacer(Modifier.width(6.dp))
                T(m.time, c.ink3, 12.sp)
            }
            Spacer(Modifier.height(2.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (m.priority == Priority.PRIORITY) { T("Priority", c.caution, 13.sp, FontWeight.Medium); Spacer(Modifier.width(6.dp)) }
                T(m.subject, c.ink, 14.sp, if (m.unread) FontWeight.Medium else FontWeight.Normal)
            }
            T(m.preview, c.ink3, 14.sp, lines = 1)
            if (m.attachment != null) T(m.attachment, c.ink2, 12.sp, modifier = Modifier.padding(top = 3.dp))
        }
    }
    Hair(c, 28)
}

@Composable
fun AInbox(c: Palette) = PhoneFrame(c.ground, c.ink) {
    Column(Modifier.fillMaxSize()) {
        TopA(c, "Mail", actions = listOf(Icons.Outlined.Search, Icons.Outlined.MoreVert))
        StationLine(c, Shape.LISTENING, c.listen, "Listening", "N1CALL-10  145.530")
        FolderTabs(c, listOf("Inbox", "Outbox  3", "Sent"), 0)
        Column(Modifier.weight(1f).background(c.ground)) { Sample.inbox.forEach { MailRow(c, it) } }
        Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.CenterEnd) {
            Row(
                Modifier.background(c.accent, androidx.compose.foundation.shape.RoundedCornerShape(4.dp)).padding(horizontal = 18.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(Icons.Outlined.Edit, null, Modifier.size(18.dp), tint = c.onAccent)
                Spacer(Modifier.width(8.dp)); T("Write", c.onAccent, 15.sp, FontWeight.Medium)
            }
        }
        NavA(c, 0)
    }
}

@Composable
private fun OutRow(c: Palette, m: Msg) {
    Column(Modifier.fillMaxWidth().padding(start = 28.dp, end = 20.dp, top = 12.dp, bottom = 12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            T(m.to, c.ink, 15.sp, modifier = Modifier.weight(1f))
            WayGlyph(m.way, c.ink3, 13.dp); Spacer(Modifier.width(6.dp)); T(m.time, c.ink3, 12.sp)
        }
        T(m.subject, c.ink2, 14.sp)
        Row(Modifier.padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            val (shape, col) = when (m.progress) {
                Progress.ON_AIR -> Shape.SESSION to c.session
                Progress.FAILED -> Shape.DEGRADED to c.fault
                else -> Shape.NOT_HEARD to c.ink3
            }
            StatusShape(shape, col, 8.dp); Spacer(Modifier.width(7.dp))
            T(m.progress.words, col, 13.sp, FontWeight.Medium)
            if (m.progress == Progress.FAILED) T("  ·  The post office refused the attachment size", c.ink3, 13.sp)
        }
    }
    Hair(c, 28)
}

@Composable
fun AOutbox(c: Palette) = PhoneFrame(c.ground, c.ink) {
    Column(Modifier.fillMaxSize()) {
        TopA(c, "Mail", actions = listOf(Icons.Outlined.Search, Icons.Outlined.MoreVert))
        StationLine(c, Shape.SESSION, c.session, "In a call", "N1CALL-10  0:47")
        FolderTabs(c, listOf("Inbox", "Outbox  3", "Sent"), 1)
        Column(Modifier.weight(1f)) {
            Sample.outgoing.forEach { OutRow(c, it) }
            T("A message leaves the outbox only when a gateway's receipt or the post office says it has it.", c.ink3, 13.sp, lines = 3, modifier = Modifier.padding(horizontal = 28.dp, vertical = 16.dp))
        }
        NavA(c, 0)
    }
}

@Composable
fun AMessage(c: Palette) = PhoneFrame(c.ground, c.ink) {
    val m = Sample.inbox[1]
    Column(Modifier.fillMaxSize()) {
        TopA(c, "", back = true, actions = listOf(Icons.AutoMirrored.Outlined.Reply, Icons.Outlined.MoreVert))
        Column(Modifier.weight(1f).padding(horizontal = 24.dp)) {
            T("Priority", c.caution, 13.sp, FontWeight.Medium)
            Spacer(Modifier.height(4.dp))
            T(m.subject, c.ink, 22.sp, FontWeight.Medium, lines = 2)
            Spacer(Modifier.height(14.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                T(m.fromName!!, c.ink, 15.sp, FontWeight.Medium)
                Spacer(Modifier.width(8.dp)); T(m.from, c.ink3, 13.sp, family = PlexMono)
            }
            T("to KK4ODA  ·  today 13:05", c.ink3, 13.sp)
            Spacer(Modifier.height(16.dp)); Hair(c); Spacer(Modifier.height(16.dp))
            T(
                "Shelter at the high school opened at 14:00 with 42 occupants. The generator is running and water is fine. " +
                    "We need cots and two more radio operators for the night shift. Please confirm by 18:00.",
                c.ink, 16.sp, lines = 12,
            )
            Spacer(Modifier.height(20.dp))
            Row(
                Modifier.fillMaxWidth().border(1.dp, c.hair2).padding(14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    T("ICS-213 General message", c.ink, 14.sp, FontWeight.Medium)
                    T("Form, 9 fields", c.ink3, 13.sp)
                }
                T("Open", c.accent, 14.sp, FontWeight.Medium)
            }
            Spacer(Modifier.weight(1f))
            Hair(c)
            Column(Modifier.padding(vertical = 14.dp)) {
                T("How it came", c.ink3, 12.sp, FontWeight.Medium)
                Spacer(Modifier.height(6.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    WayGlyph(Way.INTERNET, c.ink2, 14.dp); Spacer(Modifier.width(8.dp))
                    T("By Internet, from radiopost.org's post office", c.ink2, 13.sp)
                }
            }
        }
    }
}

@Composable
private fun Layer(c: Palette, name: String, shape: Shape, color: Color, state: String, detail: String) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 13.dp), verticalAlignment = Alignment.Top) {
        T(name, c.ink3, 13.sp, modifier = Modifier.width(92.dp).padding(top = 1.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                StatusShape(shape, color, 8.dp); Spacer(Modifier.width(8.dp)); T(state, c.ink, 15.sp, FontWeight.Medium)
            }
            T(detail, c.ink3, 13.sp, lines = 2, modifier = Modifier.padding(start = 16.dp))
        }
    }
    Hair(c, 24)
}

@Composable
private fun Reading(c: Palette, label: String, value: String, unit: String, modifier: Modifier) {
    Column(modifier.padding(vertical = 12.dp)) {
        T(label, c.ink3, 12.sp)
        Row(verticalAlignment = Alignment.Bottom) {
            T(value, c.ink, 24.sp, FontWeight.Normal, PlexMono)
            Spacer(Modifier.width(4.dp)); T(unit, c.ink3, 13.sp, modifier = Modifier.padding(bottom = 3.dp))
        }
    }
}

@Composable
fun ARadio(c: Palette) = PhoneFrame(c.ground, c.ink) {
    Column(Modifier.fillMaxSize()) {
        TopA(c, "Radio", actions = listOf(Icons.Outlined.MoreVert))
        Column(Modifier.padding(horizontal = 24.dp, vertical = 8.dp)) {
            T("In a call with", c.ink3, 13.sp)
            Row(verticalAlignment = Alignment.Bottom) {
                T(Live.gateway, c.ink, 30.sp, FontWeight.Medium, PlexMono)
                Spacer(Modifier.width(10.dp)); T("${Live.elapsed}", c.ink3, 15.sp, family = PlexMono, modifier = Modifier.padding(bottom = 5.dp))
            }
            T("${Live.mhz} MHz  ·  ${Live.air}  ·  sending 2 messages", c.ink2, 14.sp)
        }
        Row(Modifier.padding(horizontal = 24.dp)) {
            Reading(c, "We hear them", Live.snrHere, "dB", Modifier.weight(1f))
            Reading(c, "They hear us", Live.snrThere, "dB", Modifier.weight(1f))
            Reading(c, "Rate", Live.rate, "bit/s", Modifier.weight(1.2f))
        }
        Hair(c)
        Layer(c, "Modem", Shape.LISTENING, c.listen, "Running", "${Live.modem} on this phone")
        Layer(c, "Radio link", Shape.SESSION, c.session, "Transmitting", "${Live.interfaceName}, keyed by ${Live.keying}, ${Live.radio}")
        Layer(c, "Gateway", Shape.SESSION, c.session, "Connected", "${Live.gateway} answered; ${Live.queued} left to send")
        Layer(c, "Internet", Shape.STOPPED, c.none, "Not on this phone", "The gateway carries mail to the post office")
        Row(Modifier.padding(horizontal = 24.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            T("Receive audio", c.ink3, 13.sp, modifier = Modifier.width(92.dp))
            Box(Modifier.weight(1f).height(6.dp).background(c.sunk)) {
                Box(Modifier.fillMaxHeight().fillMaxWidth(0.62f).background(c.ink2))
            }
            Spacer(Modifier.width(10.dp)); T("${Live.inDb} dBFS", c.ink2, 13.sp, family = PlexMono)
        }
        Spacer(Modifier.weight(1f))
        Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.weight(1f).border(1.dp, c.hair2).padding(vertical = 14.dp), contentAlignment = Alignment.Center) { T("Hang up", c.ink, 15.sp, FontWeight.Medium) }
            Box(Modifier.weight(1f).border(1.dp, c.fault.copy(alpha = 0.6f)).padding(vertical = 14.dp), contentAlignment = Alignment.Center) { T("Abort now", c.fault, 15.sp, FontWeight.Medium) }
        }
        NavA(c, 2)
    }
}

@Composable
fun AGateways(c: Palette) = PhoneFrame(c.ground, c.ink) {
    Column(Modifier.fillMaxSize()) {
        TopA(c, "Send by radio", back = true)
        T("2 messages wait in the outbox. Pick a gateway to call; it takes them to the post office.", c.ink2, 14.sp, lines = 3, modifier = Modifier.padding(horizontal = 24.dp))
        Spacer(Modifier.height(12.dp))
        Row(Modifier.padding(horizontal = 24.dp, vertical = 6.dp)) {
            T("Nearest from EM73ts", c.ink3, 12.sp, FontWeight.Medium, modifier = Modifier.weight(1f))
            T("GPS, 2 min ago", c.ink3, 12.sp)
        }
        Hair(c)
        Sample.gateways.forEachIndexed { i, g ->
            Row(
                Modifier.fillMaxWidth().background(if (i == 0) c.plate else Color.Transparent).padding(horizontal = 24.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(18.dp).border(1.5.dp, if (i == 0) c.accent else c.hair2, androidx.compose.foundation.shape.CircleShape), contentAlignment = Alignment.Center) {
                    if (i == 0) Box(Modifier.size(9.dp).background(c.accent, androidx.compose.foundation.shape.CircleShape))
                }
                Spacer(Modifier.width(14.dp))
                Column(Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        T(g.callsign, c.ink, 16.sp, FontWeight.Medium, PlexMono)
                        Spacer(Modifier.width(10.dp)); T("${g.mhz} MHz", c.ink2, 14.sp, family = PlexMono)
                    }
                    T(listOfNotNull(g.air, g.note, g.lastWorked?.let { "worked $it" } ?: "not worked yet").joinToString("  ·  "), c.ink3, 13.sp)
                }
                Column(horizontalAlignment = Alignment.End) {
                    T("${g.km} km", c.ink, 14.sp, family = PlexMono)
                    T(g.bearing, c.ink3, 12.sp)
                }
            }
            Hair(c, 24)
        }
        T("Distance only: nothing here says the gateway is on the air now. Its answer to the call does.", c.ink3, 13.sp, lines = 3, modifier = Modifier.padding(24.dp))
        Spacer(Modifier.weight(1f))
        Box(Modifier.fillMaxWidth().padding(16.dp).background(c.accent).padding(vertical = 15.dp), contentAlignment = Alignment.Center) {
            T("Tune radio to 145.530, then call N1CALL-10", c.onAccent, 15.sp, FontWeight.Medium)
        }
    }
}

// ---- Concept A on a tablet (Galaxy Tab A9+, 1280 x 800 dp) ----------------------------------
// Rules: a navigation rail in place of the bottom bar; panes side by side so a screen fits
// without scrolling; a button is as wide as its words; a field as wide as what it holds; a
// line of text no wider than about 70 characters.

private val ButtonH = 40.dp

@Composable
private fun Btn(c: Palette, text: String, primary: Boolean = false, enabled: Boolean = true, danger: Boolean = false) {
    val ink = when {
        !enabled -> c.ink3
        primary -> c.onAccent
        danger -> c.fault
        else -> c.ink
    }
    Box(
        Modifier.height(ButtonH)
            .then(if (primary && enabled) Modifier.background(c.accent, androidx.compose.foundation.shape.RoundedCornerShape(4.dp))
                  else Modifier.border(1.dp, if (danger) c.fault.copy(alpha = 0.6f) else c.hair2, androidx.compose.foundation.shape.RoundedCornerShape(4.dp)))
            .padding(horizontal = 18.dp),
        contentAlignment = Alignment.Center,
    ) { T(text, ink, 14.sp, FontWeight.Medium) }
}

@Composable
private fun Field(c: Palette, label: String, value: String, width: Int, mono: Boolean = true) {
    Column(Modifier.width(width.dp)) {
        T(label, c.ink3, 12.sp)
        Spacer(Modifier.height(4.dp))
        Box(Modifier.fillMaxWidth().height(ButtonH).border(1.dp, c.hair2, androidx.compose.foundation.shape.RoundedCornerShape(4.dp)).padding(horizontal = 10.dp), contentAlignment = Alignment.CenterStart) {
            if (value.isEmpty()) T("", c.ink3) else T(value, c.ink, 15.sp, family = if (mono) PlexMono else Plex)
        }
    }
}

@Composable
private fun Switch(c: Palette, on: Boolean) {
    Box(Modifier.width(36.dp).height(20.dp).background(if (on) c.accent else c.sunk, androidx.compose.foundation.shape.RoundedCornerShape(10.dp)).border(1.dp, if (on) c.accent else c.hair2, androidx.compose.foundation.shape.RoundedCornerShape(10.dp)),
        contentAlignment = if (on) Alignment.CenterEnd else Alignment.CenterStart) {
        Box(Modifier.padding(3.dp).size(14.dp).background(if (on) c.onAccent else c.ink3, androidx.compose.foundation.shape.CircleShape))
    }
}

@Composable
private fun SwitchRow(c: Palette, text: String, on: Boolean, detail: String? = null) {
    Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            T(text, c.ink, 14.sp)
            if (detail != null) T(detail, c.ink3, 12.sp, lines = 2)
        }
        Spacer(Modifier.width(12.dp)); Switch(c, on)
    }
}

@Composable
private fun Choice(c: Palette, options: List<String>, selected: Int) {
    Row(Modifier.border(1.dp, c.hair2, androidx.compose.foundation.shape.RoundedCornerShape(4.dp))) {
        options.forEachIndexed { i, o ->
            if (i > 0) Box(Modifier.width(1.dp).height(34.dp).background(c.hair2))
            Box(Modifier.height(34.dp).background(if (i == selected) c.sunk else Color.Transparent).padding(horizontal = 14.dp), contentAlignment = Alignment.Center) {
                T(o, if (i == selected) c.ink else c.ink2, 13.sp, if (i == selected) FontWeight.Medium else FontWeight.Normal)
            }
        }
    }
}

/** A section: a small heading on a hairline, then its body. No card, no box. */
@Composable
private fun Section(c: Palette, title: String, aside: String? = null, body: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(bottom = 22.dp)) {
        Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), verticalAlignment = Alignment.Bottom) {
            T(title, c.ink2, 13.sp, FontWeight.SemiBold, modifier = Modifier.weight(1f))
            if (aside != null) T(aside, c.ink3, 12.sp)
        }
        Hair(c)
        Spacer(Modifier.height(8.dp))
        body()
    }
}

@Composable
private fun Rail(c: Palette, selected: Int) {
    Row(Modifier.fillMaxHeight()) {
        Column(Modifier.width(88.dp).fillMaxHeight().background(c.ground).padding(top = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.size(52.dp).background(c.accent, androidx.compose.foundation.shape.RoundedCornerShape(4.dp)), contentAlignment = Alignment.Center) {
                Icon(Icons.Outlined.Edit, "Write", Modifier.size(22.dp), tint = c.onAccent)
            }
            Spacer(Modifier.height(4.dp)); T("Write", c.ink2, 12.sp)
            Spacer(Modifier.height(28.dp))
            listOf(Icons.Outlined.Mail to "Mail", Icons.Outlined.CellTower to "Stations", Icons.Outlined.Radio to "Radio", Icons.Outlined.Settings to "Settings")
                .forEachIndexed { i, (icon, label) ->
                    val on = i == selected
                    Column(Modifier.padding(vertical = 10.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(Modifier.width(56.dp).height(30.dp).background(if (on) c.sunk else Color.Transparent, androidx.compose.foundation.shape.RoundedCornerShape(15.dp)), contentAlignment = Alignment.Center) {
                            Icon(icon, null, Modifier.size(22.dp), tint = if (on) c.accent else c.ink3)
                        }
                        Spacer(Modifier.height(3.dp))
                        T(label, if (on) c.accent else c.ink3, 12.sp, if (on) FontWeight.Medium else FontWeight.Normal)
                    }
                }
        }
        Box(Modifier.width(1.dp).fillMaxHeight().background(c.hair))
    }
}

@Composable
fun TabletFrame(c: Palette, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxSize().background(c.ground)) {
        Row(Modifier.fillMaxWidth().height(24.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            T("14:32", c.ink, 12.sp, FontWeight.Medium); Spacer(Modifier.weight(1f)); T("USB  ·  Wi-Fi  ·  82 %", c.ink2, 12.sp)
        }
        Box(Modifier.weight(1f).fillMaxWidth()) { content() }
    }
}

/** The screen's own top bar on a tablet: title left, the station in words on the right. */
@Composable
private fun TabletTop(c: Palette, title: String, shape: Shape, color: Color, words: String, detail: String) {
    Row(Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 24.dp), verticalAlignment = Alignment.CenterVertically) {
        T(title, c.ink, 20.sp, FontWeight.Medium, modifier = Modifier.weight(1f))
        StatusShape(shape, color); Spacer(Modifier.width(8.dp))
        T(words, c.ink, 13.sp, FontWeight.Medium); Spacer(Modifier.width(8.dp))
        T(detail, c.ink3, 13.sp, family = PlexMono)
    }
    Hair(c)
}

@Composable
fun AMailTablet(c: Palette, listWidth: Int = 380) = TabletFrame(c) {
    Row(Modifier.fillMaxSize()) {
        Rail(c, 0)
        Column(Modifier.weight(1f)) {
            TabletTop(c, "Mail", Shape.LISTENING, c.listen, "Listening", "N1CALL-10  145.530")
            Row(Modifier.weight(1f)) {
                Column(Modifier.width(listWidth.dp).fillMaxHeight()) {
                    FolderTabs(c, listOf("Inbox", "Outbox  3", "Sent"), 0)
                    Sample.inbox.forEachIndexed { i, m ->
                        Box(Modifier.background(if (i == 1) c.sunk else Color.Transparent)) { Column { MailRow(c, m) } }
                    }
                }
                Box(Modifier.width(1.dp).fillMaxHeight().background(c.hair))
                val m = Sample.inbox[1]
                Column(Modifier.weight(1f).padding(horizontal = 40.dp, vertical = 24.dp)) {
                    Column(Modifier.width(620.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            T("Priority", c.caution, 13.sp, FontWeight.Medium, modifier = Modifier.weight(1f))
                            Btn(c, "Reply"); Spacer(Modifier.width(8.dp)); Btn(c, "Forward")
                        }
                        Spacer(Modifier.height(6.dp))
                        T(m.subject, c.ink, 24.sp, FontWeight.Medium, lines = 2)
                        Spacer(Modifier.height(12.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            T(m.fromName!!, c.ink, 15.sp, FontWeight.Medium); Spacer(Modifier.width(8.dp)); T(m.from, c.ink3, 13.sp, family = PlexMono)
                            Spacer(Modifier.weight(1f)); WayGlyph(Way.INTERNET, c.ink3, 13.dp); Spacer(Modifier.width(6.dp))
                            T("By Internet  ·  today 13:05", c.ink3, 13.sp)
                        }
                        Spacer(Modifier.height(16.dp)); Hair(c); Spacer(Modifier.height(16.dp))
                        T(
                            "Shelter at the high school opened at 14:00 with 42 occupants. The generator is running and water is fine. " +
                                "We need cots and two more radio operators for the night shift. Please confirm by 18:00.",
                            c.ink, 16.sp, lines = 12,
                        )
                        Spacer(Modifier.height(20.dp))
                        Row(Modifier.width(360.dp).border(1.dp, c.hair2).padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) { T("ICS-213 General message", c.ink, 14.sp, FontWeight.Medium); T("Form, 9 fields", c.ink3, 13.sp) }
                            T("Open", c.accent, 14.sp, FontWeight.Medium)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun LayersIdle(c: Palette) {
    Layer(c, "Modem", Shape.STOPPED, c.none, "Not running", "${Live.modem} starts with the station")
    Layer(c, "Radio link", Shape.LISTENING, c.listen, "Interface found", "${Live.interfaceName} on USB; ${Live.radio} picked")
    Layer(c, "Gateway", Shape.STOPPED, c.none, "None", "No call yet")
    Layer(c, "Internet", Shape.LISTENING, c.listen, "Wi-Fi", "Post office reached 2 min ago")
}

@Composable
private fun GatewayPick(c: Palette) {
    Sample.gateways.forEachIndexed { i, g ->
        Row(Modifier.fillMaxWidth().background(if (i == 0) c.sunk else Color.Transparent).padding(horizontal = 8.dp, vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(16.dp).border(1.5.dp, if (i == 0) c.accent else c.hair2, androidx.compose.foundation.shape.CircleShape), contentAlignment = Alignment.Center) {
                if (i == 0) Box(Modifier.size(8.dp).background(c.accent, androidx.compose.foundation.shape.CircleShape))
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    T(g.callsign, c.ink, 15.sp, FontWeight.Medium, PlexMono); Spacer(Modifier.width(8.dp)); T(g.mhz, c.ink2, 13.sp, family = PlexMono)
                }
                T(listOfNotNull(g.air, g.note, g.lastWorked?.let { "worked $it" }).joinToString("  ·  "), c.ink3, 12.sp)
            }
            T("${g.km} km ${g.bearing}", c.ink2, 13.sp, family = PlexMono)
        }
    }
}

@Composable
private fun StationToStation(c: Palette) {
    Row(verticalAlignment = Alignment.Bottom) {
        Field(c, "Callsign", "", 130); Spacer(Modifier.width(10.dp))
        Field(c, "MHz", "145.530", 100); Spacer(Modifier.width(10.dp))
        Field(c, "Via digipeater", "", 130); Spacer(Modifier.width(10.dp))
        Btn(c, "Call", enabled = false)
    }
    SwitchRow(c, "Listen for calls", false, "Answers a station calling KK4ODA while the station runs")
}

@Composable
private fun AprsBlock(c: Palette) {
    SwitchRow(c, "Radio is on 144.390", false, "APRS needs the HT tuned there; the app cannot tune it")
    Row(Modifier.padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        T("Beacon", c.ink2, 13.sp, modifier = Modifier.width(72.dp)); Choice(c, listOf("Off", "10", "20", "30"), 0); Spacer(Modifier.width(8.dp)); T("min", c.ink3, 13.sp)
    }
    Row(Modifier.padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        T("Position", c.ink2, 13.sp, modifier = Modifier.width(72.dp)); Choice(c, listOf("Exact", "Grid 6", "Grid 4"), 1)
    }
    SwitchRow(c, "Say my P2P channel in the comment", false)
    Btn(c, "Send position now", enabled = false)
}

@Composable
fun ARadioIdleTablet(c: Palette) = TabletFrame(c) {
    Row(Modifier.fillMaxSize()) {
        Rail(c, 2)
        Column(Modifier.weight(1f)) {
            TabletTop(c, "Radio", Shape.STOPPED, c.none, "Station off", Live.radio)
            Row(Modifier.weight(1f).padding(start = 24.dp, end = 24.dp, top = 20.dp), horizontalArrangement = Arrangement.spacedBy(32.dp)) {
                Column(Modifier.weight(1f)) {
                    Section(c, "Station") {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Btn(c, "Start station", primary = true); Spacer(Modifier.width(12.dp))
                            T("${Live.radio} on ${Live.interfaceName}", c.ink2, 13.sp)
                        }
                        Spacer(Modifier.height(8.dp))
                        Column(Modifier.padding(start = 0.dp)) { LayersIdleCompact(c) }
                    }
                    Section(c, "Log", "All") {
                        listOf("14:20 station stopped", "14:19 sent 1 message, 412 bytes", "14:18 connected N1CALL-10 at 2400 Hz").forEach { T(it, c.ink3, 12.sp, family = PlexMono) }
                    }
                }
                Column(Modifier.weight(1f)) {
                    Section(c, "Gateways on FM", "nearest from ${Sample.grid}") {
                        GatewayPick(c)
                        Spacer(Modifier.height(10.dp))
                        Btn(c, "Call N1CALL-10", enabled = false)
                        T("Start the station to call", c.ink3, 12.sp, modifier = Modifier.padding(top = 4.dp))
                    }
                    Section(c, "Station to station") { StationToStation(c) }
                }
                Column(Modifier.weight(1f)) {
                    Section(c, "APRS") { AprsBlock(c) }
                    Section(c, "APRS heard", "0") { T("Nothing heard yet", c.ink3, 13.sp) }
                    Section(c, "Files for the project") {
                        Row(verticalAlignment = Alignment.CenterVertically) { Btn(c, "Record"); Spacer(Modifier.width(8.dp)); Btn(c, "Send to the project") }
                    }
                }
            }
        }
    }
}

@Composable
private fun LayersIdleCompact(c: Palette) {
    listOf(
        Triple("Modem", Shape.STOPPED to c.none, "Not running"),
        Triple("Radio link", Shape.LISTENING to c.listen, "${Live.interfaceName} on USB"),
        Triple("Gateway", Shape.STOPPED to c.none, "No call"),
        Triple("Internet", Shape.LISTENING to c.listen, "Wi-Fi, post office reached"),
    ).forEach { (name, sc, words) ->
        Row(Modifier.padding(vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
            T(name, c.ink3, 13.sp, modifier = Modifier.width(84.dp))
            StatusShape(sc.first, sc.second, 8.dp); Spacer(Modifier.width(8.dp)); T(words, c.ink, 13.sp)
        }
    }
}

@Composable
fun ARadioIdleTabletPortrait(c: Palette) = TabletFrame(c) {
    Row(Modifier.fillMaxSize()) {
        Rail(c, 2)
        Column(Modifier.weight(1f)) {
            TabletTop(c, "Radio", Shape.STOPPED, c.none, "Station off", Live.radio)
            Row(Modifier.weight(1f).padding(start = 24.dp, end = 24.dp, top = 20.dp), horizontalArrangement = Arrangement.spacedBy(28.dp)) {
                Column(Modifier.weight(1f)) {
                    Section(c, "Station") {
                        Btn(c, "Start station", primary = true)
                        T("${Live.radio} on ${Live.interfaceName}", c.ink2, 13.sp, modifier = Modifier.padding(vertical = 6.dp))
                        LayersIdleCompact(c)
                    }
                    Section(c, "Gateways on FM", "nearest") {
                        GatewayPick(c); Spacer(Modifier.height(10.dp)); Btn(c, "Call N1CALL-10", enabled = false)
                    }
                    Section(c, "Log", "All") {
                        listOf("14:20 station stopped", "14:19 sent 1 message, 412 bytes", "14:18 connected N1CALL-10").forEach { T(it, c.ink3, 12.sp, family = PlexMono) }
                    }
                }
                Column(Modifier.weight(1f)) {
                    Section(c, "Station to station") {
                        Row(verticalAlignment = Alignment.Bottom) { Field(c, "Callsign", "", 130); Spacer(Modifier.width(10.dp)); Field(c, "MHz", "145.530", 100) }
                        Spacer(Modifier.height(8.dp))
                        Row(verticalAlignment = Alignment.Bottom) { Field(c, "Via digipeater", "", 130); Spacer(Modifier.width(10.dp)); Btn(c, "Call", enabled = false) }
                        SwitchRow(c, "Listen for calls", false)
                    }
                    Section(c, "APRS") { AprsBlock(c) }
                    Section(c, "APRS heard", "0") { T("Nothing heard yet", c.ink3, 13.sp) }
                    Section(c, "Files for the project") {
                        Row { Btn(c, "Record"); Spacer(Modifier.width(8.dp)); Btn(c, "Send to the project") }
                    }
                }
            }
        }
    }
}

@Composable
fun ARadioCallTablet(c: Palette) = TabletFrame(c) {
    Row(Modifier.fillMaxSize()) {
        Rail(c, 2)
        Column(Modifier.weight(1f)) {
            TabletTop(c, "Radio", Shape.SESSION, c.session, "In a call", "${Live.gateway}  ${Live.elapsed}")
            Row(Modifier.weight(1f).padding(start = 24.dp, end = 24.dp, top = 20.dp), horizontalArrangement = Arrangement.spacedBy(32.dp)) {
                Column(Modifier.weight(1.3f)) {
                    T("In a call with", c.ink3, 13.sp)
                    Row(verticalAlignment = Alignment.Bottom) {
                        T(Live.gateway, c.ink, 40.sp, FontWeight.Medium, PlexMono)
                        Spacer(Modifier.width(12.dp)); T(Live.elapsed, c.ink3, 18.sp, family = PlexMono, modifier = Modifier.padding(bottom = 6.dp))
                    }
                    T("${Live.mhz} MHz  ·  ${Live.air}  ·  sending 2 messages", c.ink2, 15.sp)
                    Spacer(Modifier.height(12.dp))
                    Row {
                        Reading(c, "We hear them", Live.snrHere, "dB", Modifier.weight(1f))
                        Reading(c, "They hear us", Live.snrThere, "dB", Modifier.weight(1f))
                        Reading(c, "Rate", Live.rate, "bit/s", Modifier.weight(1.2f))
                    }
                    Hair(c)
                    Layer(c, "Modem", Shape.LISTENING, c.listen, "Running", "${Live.modem} on this tablet")
                    Layer(c, "Radio link", Shape.SESSION, c.session, "Transmitting", "${Live.interfaceName}, keyed by ${Live.keying}, ${Live.radio}")
                    Layer(c, "Gateway", Shape.SESSION, c.session, "Connected", "${Live.gateway} answered; ${Live.queued} left to send")
                    Layer(c, "Internet", Shape.LISTENING, c.listen, "Wi-Fi", "Not used by this call")
                    Spacer(Modifier.height(16.dp))
                    Row { Btn(c, "Hang up"); Spacer(Modifier.width(12.dp)); Btn(c, "Abort now", danger = true) }
                }
                Column(Modifier.weight(1f)) {
                    Section(c, "In this call") {
                        Sample.outgoing.take(2).forEach { m ->
                            Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) { T(m.subject, c.ink, 14.sp); T(m.to, c.ink3, 12.sp, family = PlexMono) }
                                val (s, col) = if (m.progress == Progress.ON_AIR) Shape.SESSION to c.session else Shape.NOT_HEARD to c.ink3
                                StatusShape(s, col, 8.dp); Spacer(Modifier.width(6.dp)); T(m.progress.words, col, 13.sp, FontWeight.Medium)
                            }
                        }
                    }
                    Section(c, "Receive audio") {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.weight(1f).height(6.dp).background(c.sunk)) { Box(Modifier.fillMaxHeight().fillMaxWidth(0.62f).background(c.ink2)) }
                            Spacer(Modifier.width(10.dp)); T("${Live.inDb} dBFS", c.ink2, 13.sp, family = PlexMono)
                        }
                    }
                    Section(c, "Log", "All") {
                        listOf("14:31 call N1CALL-10 on 145.530", "14:31 connected at 2400 Hz", "14:32 sending 2 messages, 2.3 kB", "14:32 rung 6 of 9").forEach { T(it, c.ink3, 12.sp, family = PlexMono) }
                    }
                }
            }
        }
    }
}

@Composable
private fun KV(c: Palette, k: String, v: String, mono: Boolean = false) {
    Row(Modifier.padding(vertical = 5.dp)) {
        T(k, c.ink3, 14.sp, modifier = Modifier.width(140.dp))
        T(v, c.ink, 14.sp, family = if (mono) PlexMono else Plex)
    }
}

@Composable
fun ASettingsTablet(c: Palette) = TabletFrame(c) {
    Row(Modifier.fillMaxSize()) {
        Rail(c, 3)
        Column(Modifier.weight(1f)) {
            TabletTop(c, "Settings", Shape.STOPPED, c.none, "Station off", Live.radio)
            Row(Modifier.weight(1f).padding(start = 24.dp, end = 24.dp, top = 20.dp), horizontalArrangement = Arrangement.spacedBy(40.dp)) {
                Column(Modifier.weight(1f)) {
                    Section(c, "You") {
                        T(Sample.address, c.ink, 16.sp, FontWeight.Medium)
                        KV(c, "Callsign", Sample.me, true)
                        KV(c, "Post office", "radiopost.org")
                        KV(c, "Credential", "valid to 5 Mar 2027 (75 days)")
                        KV(c, "Mail password", "kept, encrypted")
                        Spacer(Modifier.height(6.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) { Btn(c, "Renew"); Spacer(Modifier.width(16.dp)); T("Forget the mail password", c.accent, 14.sp, FontWeight.Medium) }
                    }
                    Section(c, "Where you are") {
                        Row(verticalAlignment = Alignment.Bottom) {
                            Field(c, "Grid square", Sample.grid, 120); Spacer(Modifier.width(10.dp)); Btn(c, "Keep"); Spacer(Modifier.width(8.dp)); Btn(c, "Use GPS")
                        }
                        T("Asked only when you press Use GPS. Goes in the station's beacon.", c.ink3, 12.sp, lines = 2, modifier = Modifier.padding(top = 6.dp))
                    }
                    Section(c, "Gateway list") {
                        KV(c, "Gateways kept", "6")
                        KV(c, "Fetched", "today 09:12")
                        Btn(c, "Refresh gateways")
                    }
                }
                Column(Modifier.weight(1f)) {
                    Section(c, "Station") {
                        Row(Modifier.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                            T("Radio", c.ink3, 14.sp, modifier = Modifier.width(140.dp)); Choice(c, listOf("FT5D", "ID-52", "Baofeng (K1)"), 0)
                        }
                        KV(c, "Interface", "${Live.interfaceName}, keyed by ${Live.keying}")
                        KV(c, "Modem", Live.modem)
                        SwitchRow(c, "Keep the station running with the screen off", true)
                    }
                    Section(c, "Level by ear") {
                        T("Plays a guide sound while you set the radio's volume knob.", c.ink2, 13.sp, lines = 2)
                        Spacer(Modifier.height(8.dp)); Btn(c, "Start level by ear")
                    }
                    Section(c, "Updates") {
                        KV(c, "This version", "0.3.4")
                        Btn(c, "Check for updates")
                    }
                }
            }
        }
    }
}
