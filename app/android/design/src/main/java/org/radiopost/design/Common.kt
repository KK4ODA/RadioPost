// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.design

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Battery5Bar
import androidx.compose.material.icons.filled.SignalCellularAlt
import androidx.compose.material.icons.filled.Usb
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

val Plex = FontFamily(
    Font(R.font.ibmplexsans_regular, FontWeight.Normal),
    Font(R.font.ibmplexsans_medium, FontWeight.Medium),
    Font(R.font.ibmplexsans_semibold, FontWeight.SemiBold),
)
val PlexCondensed = FontFamily(Font(R.font.ibmplexsanscondensed_semibold, FontWeight.SemiBold))
val PlexMono = FontFamily(
    Font(R.font.ibmplexmono_regular, FontWeight.Normal),
    Font(R.font.ibmplexmono_medium, FontWeight.Medium),
)

/**
 * How a message travels and how far it has got, in RadioPost's own terms. Only what the protocol
 * confirms: a post office that accepted it, a gateway whose RECEIPT covers it, or a recipient's
 * own station (P2P). Nothing says "delivered" or "read": RadioPost does not report either.
 */
enum class Way { INTERNET, RADIO, DIRECT }

enum class Progress(val words: String) {
    DRAFT("Draft"),
    QUEUED("Waits for the next call"),
    ON_AIR("Sending now"),
    HANDED_TO_GATEWAY("Gateway has it"),
    ACCEPTED_BY_POST_OFFICE("Post office has it"),
    AT_STATION("Their station has it"),
    FAILED("Not sent"),
    RECEIVED("Received"),
}

enum class Priority { ROUTINE, PRIORITY, EMERGENCY }

data class Msg(
    val id: Int,
    val from: String,
    val fromName: String?,
    val to: String,
    val subject: String,
    val preview: String,
    val time: String,
    val way: Way,
    val progress: Progress,
    val unread: Boolean = false,
    val attachment: String? = null,
    val priority: Priority = Priority.ROUTINE,
    val outgoing: Boolean = false,
)

data class Gateway(
    val callsign: String,
    val mhz: String,
    val km: Int,
    val bearing: String,
    val air: String,
    val scans: Boolean,
    val lastWorked: String?,
    val note: String? = null,
)

/** Made-up sample data, the same in every concept. No real traffic is shown. */
object Sample {
    val me = "KK4ODA"
    val address = "kk4oda@radiopost.org"
    val grid = "EM73ts"

    val inbox = listOf(
        Msg(1, "N1CALL", "Net control", "KK4ODA", "Net check-in, Saturday", "Thanks for checking in. Next week's net moves to 145.530 MHz at 20:00 local.", "14:22", Way.RADIO, Progress.RECEIVED, unread = true),
        Msg(2, "eoc@example.org", "County EOC", "KK4ODA", "ICS-213: shelter status", "Shelter at the high school opened 14:00, 42 occupants, generator on, water OK.", "13:05", Way.INTERNET, Progress.RECEIVED, unread = true, attachment = "ICS-213", priority = Priority.PRIORITY),
        Msg(3, "K2ABC", null, "KK4ODA", "Re: Antenna for field day", "The EFHW worked fine on 40 m. I'll bring the 20 ft mast and the coax.", "Yesterday", Way.DIRECT, Progress.RECEIVED),
        Msg(4, "W4XYZ", "Ana Ruiz", "KK4ODA", "Repeater outage", "The 146.82 machine is off the air until the power company restores the site.", "Yesterday", Way.INTERNET, Progress.RECEIVED),
        Msg(5, "N1CALL", "Net control", "KK4ODA", "Roster for December", "Attached is the roster. Please confirm your shift by Friday.", "Dec 17", Way.INTERNET, Progress.RECEIVED, attachment = "roster.pdf"),
        Msg(6, "KD9QRS", null, "KK4ODA", "Thanks for the relay", "Message came through fine on the second try.", "Dec 15", Way.RADIO, Progress.RECEIVED),
    )

    val outgoing = listOf(
        Msg(10, "KK4ODA", null, "n1call@radiopost.org", "Supplies list", "Cots, water, radios: see the list below.", "14:31", Way.RADIO, Progress.QUEUED, outgoing = true),
        Msg(11, "KK4ODA", null, "eoc@example.org", "ICS-213: generator fuel", "Generator at the shelter needs fuel by 22:00.", "14:28", Way.RADIO, Progress.ON_AIR, outgoing = true, priority = Priority.PRIORITY),
        Msg(12, "KK4ODA", null, "k2abc@radiopost.org", "Photos from field day", "Three photos attached.", "13:50", Way.INTERNET, Progress.FAILED, outgoing = true, attachment = "3 photos, 1.8 MB"),
    )

    /** One conversation with net control, oldest first. */
    val thread = listOf(
        Msg(20, "N1CALL", "Net control", "KK4ODA", "Net check-in, Saturday", "Reminder: net tonight at 20:00 on 145.530. Check in with callsign, location and traffic.", "Dec 18", Way.INTERNET, Progress.RECEIVED),
        Msg(21, "KK4ODA", null, "N1CALL", "Re: Net check-in, Saturday", "KK4ODA checking in from EM73ts, portable, one message of traffic for the EOC.", "Dec 18", Way.RADIO, Progress.HANDED_TO_GATEWAY, outgoing = true),
        Msg(22, "N1CALL", "Net control", "KK4ODA", "Re: Net check-in, Saturday", "Thanks for checking in. Next week's net moves to 145.530 MHz at 20:00 local, same procedure.", "14:22", Way.RADIO, Progress.RECEIVED),
        Msg(23, "KK4ODA", null, "N1CALL", "Re: Net check-in, Saturday", "Copy, I'll be there. Bringing the portable station.", "14:31", Way.RADIO, Progress.QUEUED, outgoing = true),
    )

    val gateways = listOf(
        Gateway("N1CALL-10", "145.530", 3, "NE", "FM 2400 Hz", false, "today 14:22"),
        Gateway("K2ABC-10", "145.050", 11, "SW", "FM 2400 Hz", true, "Dec 15", note = "scans 2 channels"),
        Gateway("W4XYZ-10", "144.980", 27, "N", "FM 2400 Hz", false, null),
        Gateway("KD9QRS-10", "145.090", 46, "E", "FM 1200 Hz", false, null),
    )
}

/** A phone's status bar and gesture handle around a screen, so a preview reads as a phone. */
@Composable
fun PhoneFrame(back: Color, ink: Color, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxSize().background(back)) {
        Row(
            Modifier.fillMaxWidth().height(32.dp).padding(horizontal = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("14:32", color = ink, fontFamily = Plex, fontWeight = FontWeight.Medium, fontSize = 13.sp)
            Spacer(Modifier.width(8.dp))
            Icon(Icons.Filled.Usb, null, Modifier.size(14.dp), tint = ink.copy(alpha = 0.7f))
            Spacer(Modifier.weight(1f))
            Icon(Icons.Filled.SignalCellularAlt, null, Modifier.size(15.dp), tint = ink)
            Spacer(Modifier.width(4.dp))
            Icon(Icons.Filled.Battery5Bar, null, Modifier.size(15.dp), tint = ink)
        }
        Box(Modifier.weight(1f).fillMaxWidth()) { content() }
        Box(Modifier.fillMaxWidth().height(20.dp), contentAlignment = Alignment.Center) {
            Box(Modifier.width(108.dp).height(4.dp).clip(RoundedCornerShape(2.dp)).background(ink.copy(alpha = 0.55f)))
        }
    }
}
