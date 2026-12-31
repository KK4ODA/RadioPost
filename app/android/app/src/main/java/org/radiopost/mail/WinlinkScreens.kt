// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.mail

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AttachFile
import androidx.compose.material3.AlertDialog
import org.radiopost.ui.Button
import org.radiopost.radio.BluetoothTnc
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import org.radiopost.ui.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.Switch
import org.radiopost.ui.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.radiopost.radio.Where
import org.radiopost.ui.Banner
import org.radiopost.ui.Ink
import org.radiopost.ui.Label
import org.radiopost.ui.Line
import org.radiopost.ui.Mono
import org.radiopost.ui.Panel
import org.radiopost.ui.Pill
import org.radiopost.ui.Tag
import uniffi.radiopost_android.WinlinkMessage
import uniffi.radiopost_android.WinlinkSummary

/** The Winlink folders, by the names the mailbox keeps them under, and what the screen calls them. */
private val WINLINK_FOLDERS = listOf("in" to "Inbox", "out" to "Outbox", "sent" to "Sent", "archive" to "Archive")

/** Addresses typed in a To or Cc box, comma or space separated. */
internal fun addresses(text: String): List<String> =
    text.split(',', ';', ' ').map { it.trim() }.filter { it.isNotEmpty() }

/**
 * Winlink mail: its own folders, apart from RadioPost's, and the Check button that sends the
 * Winlink outbox and fetches new mail from Winlink's server over the Internet.
 */
@Composable
internal fun WinlinkMail(model: MailModel, edit: (Start) -> Unit) {
    val context = LocalContext.current
    var folder by rememberSaveable { mutableStateOf("in") }
    val a = model.winlinkAccount
    val list = model.winlinkLists[folder] ?: emptyList()
    val waiting = model.winlinkLists["out"]?.size ?: 0
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(12.dp, 0.dp, 12.dp, 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f)) {
                Text("Winlink, as ${a.callsign}", style = MaterialTheme.typography.titleSmall, color = Ink.text)
                Text(
                    when {
                        model.winlinkProgress.isNotEmpty() -> model.winlinkProgress
                        a.lastCheck == null -> "Not checked yet"
                        else -> "Checked ${stamp(a.lastCheck!!)}" + (a.lastSaid?.let { ": $it" } ?: "")
                    },
                    style = MaterialTheme.typography.labelSmall, color = Ink.third, maxLines = 2, overflow = TextOverflow.Ellipsis,
                )
            }
            Button(
                onClick = { model.checkWinlink(Where.grid(context)) },
                enabled = model.winlinkProgress.isEmpty() && model.online,
            ) { Text(if (waiting > 0) "Send and check" else "Check") }
        }
        PacketRow(model)
        if (!model.online) Banner(
            "No Internet: Check waits for it. Check by packet goes through the radio's TNC instead.",
            Ink.warn, Ink.warnBack, Modifier.padding(12.dp, 0.dp, 12.dp, 8.dp),
        )
        if (!model.hasWinlinkPassword) Banner(
            "No Winlink password kept. A new account checks without one, and Winlink sends its password in the first message; " +
                "an account that has one needs it in Settings, Winlink.",
            Ink.action, Ink.actionBack, Modifier.padding(12.dp, 0.dp, 12.dp, 8.dp),
        )
        FlowRow(Modifier.fillMaxWidth().padding(12.dp, 0.dp, 12.dp, 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((name, shown) in WINLINK_FOLDERS) {
                val count = when (name) {
                    "in" -> model.winlinkUnread
                    "out" -> waiting
                    else -> null
                }
                Pill(shown, folder == name, { folder = name; model.closeWinlink() }, count)
            }
        }
        LazyColumn(Modifier.fillMaxSize()) {
            if (folder == "out" && list.isNotEmpty()) item {
                Text(
                    "These go at the next check.",
                    Modifier.padding(16.dp, 0.dp, 16.dp, 6.dp), style = MaterialTheme.typography.bodySmall, color = Ink.second,
                )
            }
            if (list.isEmpty()) item { Text("Nothing here.", Modifier.padding(16.dp), color = Ink.second) }
            items(list, key = { it.mid }) { m -> WinlinkLine(m, folder) { model.openWinlink(folder, m.mid) } }
            item { Spacer(Modifier.height(88.dp)) }
        }
    }
}

@Composable
private fun WinlinkLine(m: WinlinkSummary, folder: String, open: () -> Unit) {
    val bold = folder == "in" && !m.read
    val weight = if (bold) FontWeight.SemiBold else FontWeight.Normal
    Column(Modifier.fillMaxWidth().background(Ink.white).clickable(onClick = open).padding(16.dp, 12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                if (folder == "in" || folder == "archive") m.from else "To ${m.to.joinToString(", ")}", Modifier.weight(1f),
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = weight),
                maxLines = 1, overflow = TextOverflow.Ellipsis, color = Ink.text,
            )
            if (m.files > 0u) Icon(Icons.Filled.AttachFile, "Attachment", Modifier.size(16.dp), tint = Ink.third)
            Tag("winlink", Ink.warn, Ink.warnBack)
            Text(m.date, style = MaterialTheme.typography.labelSmall, color = Ink.third)
        }
        Text(
            m.subject.ifEmpty { "(no subject)" }, maxLines = 1, overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = weight),
        )
    }
    HorizontalDivider(color = Ink.hairline)
}

/** One Winlink message, with what can be done to it. */
@Composable
internal fun WinlinkRead(model: MailModel, folder: String, m: WinlinkMessage, answer: (Start) -> Unit) {
    val context = LocalContext.current
    var saving by remember { mutableStateOf<ByteArray?>(null) }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri ->
        val bytes = saving ?: return@rememberLauncherForActivityResult
        if (uri != null) {
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
            model.said = "saved"
        }
        saving = null
    }
    val own = model.winlinkAccount.callsign
    // Winlink's text uses CRLF line ends; the screen and the quote in a reply use LF
    val body = m.body.replace("\r\n", "\n").trimEnd()
    Column(
        Modifier.fillMaxSize().background(Ink.white).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 16.dp).widthIn(max = 680.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(m.subject.ifEmpty { "(no subject)" }, style = MaterialTheme.typography.headlineSmall)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(m.from, Modifier.weight(1f), style = MaterialTheme.typography.titleSmall)
            Tag("winlink", Ink.warn, Ink.warnBack)
        }
        Text(
            "To ${m.to.joinToString(", ")}" + if (m.cc.isNotEmpty()) "\nCc ${m.cc.joinToString(", ")}" else "",
            style = MaterialTheme.typography.bodySmall, color = Ink.third,
        )
        Text("${m.date} UTC · ${m.mid}", style = MaterialTheme.typography.labelSmall, color = Ink.third)
        if (folder == "out") Banner("In the Winlink outbox: it goes at the next check.", Ink.action, Ink.actionBack)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (folder != "out") {
                OutlinedButton(onClick = {
                    answer(Start(m.from, re(m.subject), quoted(m.from, body), winlink = true))
                }) { Text("Reply") }
                val all = (listOf(m.from) + m.to + m.cc).filter { !it.equals(own, true) }.distinctBy { it.uppercase() }
                if (all.size > 1) OutlinedButton(onClick = {
                    answer(Start(all.joinToString(", "), re(m.subject), quoted(m.from, body), winlink = true))
                }) { Text("Reply all") }
                OutlinedButton(onClick = {
                    answer(Start("", fwd(m.subject), forwarded(m.from, m.subject, body), winlink = true))
                }) { Text("Forward") }
            }
            if (folder == "in") {
                OutlinedButton(onClick = { model.markWinlinkUnread(m.mid) }) { Text("Mark unread") }
                OutlinedButton(onClick = { model.archiveWinlink(m.mid) }) { Text("Archive") }
            }
            var asking by remember { mutableStateOf(false) }
            OutlinedButton(onClick = { asking = true }) { Text("Delete") }
            if (asking) AlertDialog(
                onDismissRequest = { asking = false },
                title = { Text("Delete this Winlink message?") },
                text = {
                    Text(
                        if (folder == "out") "It will not be sent." else "It is deleted from this phone. Winlink's server no longer holds it.",
                    )
                },
                confirmButton = { TextButton(onClick = { asking = false; model.deleteWinlink(folder, m.mid) }) { Text("Delete", color = Ink.bad) } },
                dismissButton = { TextButton(onClick = { asking = false }) { Text("Cancel") } },
            )
        }
        HorizontalDivider(color = Ink.hairline)
        for (f in m.files) {
            TextButton(onClick = { saving = f.bytes; save.launch(f.name) }) {
                Icon(Icons.Filled.AttachFile, null, Modifier.size(16.dp))
                Text(" ${f.name} (${size(f.bytes.size.toULong())}): save")
            }
        }
        SelectionContainer { Text(body, style = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono)) }
    }
}

/** Settings' Winlink panel: the callsign, the grid square sent with each check, and the password. */
@Composable
internal fun WinlinkPanel(model: MailModel) {
    val context = LocalContext.current
    val a = model.winlinkAccount
    var callsign by remember(a.callsign) { mutableStateOf(a.callsign) }
    var locator by remember(a.locator) { mutableStateOf(a.locator) }
    var password by remember { mutableStateOf("") }
    var forgetting by remember { mutableStateOf(false) }
    Panel("Winlink") {
        Text(
            "A Winlink account of its own, apart from RadioPost: its own callsign, password and folders. " +
                "Mail goes to and from Winlink's server over the Internet, or by packet through an RMS Packet gateway.",
            style = MaterialTheme.typography.bodySmall, color = Ink.second,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                callsign, { callsign = it.trim().uppercase().take(12) }, Modifier.width(150.dp), label = { Text("Callsign") }, singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono),
            )
            OutlinedTextField(
                locator, { locator = it.trim().take(6) }, Modifier.width(130.dp), label = { Text("Locator") }, singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono),
            )
        }
        if (locator.isEmpty()) TextButton(onClick = { locator = Where.grid(context) }) { Text("Use ${Where.grid(context).ifEmpty { "the station's grid square" }}") }
        OutlinedTextField(
            password, { password = it }, Modifier.fillMaxWidth(),
            label = { Text(if (model.hasWinlinkPassword) "New Winlink password (kept one stays if empty)" else "Winlink password") },
            singleLine = true, visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
        )
        Line("Password", if (model.hasWinlinkPassword) "kept, encrypted" else "none")
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Switch(model.winlinkTestServer, { model.useWinlinkTestServer(it) })
            Text("Use Winlink's test server (cms-z)", style = MaterialTheme.typography.bodyMedium)
        }
        if (model.winlinkTestServer) Text(
            "Internet checks go to Winlink's test server, which takes programs not yet on Winlink's list. " +
                "Mail sent there does not reach the Winlink network. Turn it off for real mail.",
            style = MaterialTheme.typography.bodySmall, color = Ink.second,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = {
                model.setWinlink(callsign, locator, password.ifEmpty { null })
                password = ""
            }, enabled = callsign.isNotBlank() && !model.busy) { Text("Keep Winlink settings") }
            if (model.hasWinlinkPassword) TextButton(onClick = { forgetting = true }) { Text("Forget the password") }
        }
        Text(
            "The password is kept encrypted on this phone and goes only to Winlink's server, as the answer to its login " +
                "challenge (the password itself never crosses the Internet). A new callsign needs no password: the first check " +
                "makes the account, and Winlink sends its password in a message, which the app keeps.",
            style = MaterialTheme.typography.bodySmall, color = Ink.third,
        )
    }
    if (forgetting) AlertDialog(
        onDismissRequest = { forgetting = false },
        title = { Text("Forget the Winlink password?") },
        text = { Text("The phone forgets it. The Winlink folders stay.") },
        confirmButton = { TextButton(onClick = { forgetting = false; model.setWinlink(a.callsign, a.locator, "") }) { Text("Forget") } },
        dismissButton = { TextButton(onClick = { forgetting = false }) { Text("Cancel") } },
    )
}

/**
 * Checking through an RMS Packet gateway: its callsign, the digipeaters on the way, and the
 * button. The radio's own KISS TNC carries it when one is connected on the Radio tab, else the
 * station's own 1200 Bd packet through the radio interface (a DigiRig), with the station on FM.
 */
@Composable
private fun PacketRow(model: MailModel) {
    val context = LocalContext.current
    var gateway by remember(model.packetGateway) { mutableStateOf(model.packetGateway) }
    var via by remember(model.packetVia) { mutableStateOf(model.packetVia) }
    val tnc = BluetoothTnc.connected
    FlowRow(
        Modifier.fillMaxWidth().padding(12.dp, 0.dp, 12.dp, 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        OutlinedTextField(
            gateway, { gateway = it.trim().uppercase().take(10) }, Modifier.width(150.dp),
            label = { Text("Packet gateway") }, singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono),
        )
        OutlinedTextField(
            via, { via = it.uppercase().take(40) }, Modifier.width(170.dp),
            label = { Text("Via (optional)") }, singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono),
        )
        OutlinedButton(
            onClick = { model.setPacketRoute(gateway, via); model.checkWinlinkByPacket(Where.grid(context)) },
            enabled = model.winlinkProgress.isEmpty() && gateway.isNotBlank(),
            modifier = Modifier.align(Alignment.CenterVertically),
        ) { Text("Check by packet") }
    }
    Text(
        if (tnc != null) "By packet through $tnc's TNC, 1200 bit/s: a few minutes."
        else "By packet through the station's own modem and the radio interface, with the station on FM; " +
            "or connect the radio's TNC on the Radio tab. 1200 bit/s: a few minutes.",
        Modifier.padding(16.dp, 0.dp, 16.dp, 8.dp), style = MaterialTheme.typography.labelSmall, color = Ink.third,
    )
}

/** A password Winlink gave a new account, shown once so the operator can write it down. */
@Composable
internal fun WinlinkNewPassword(model: MailModel) {
    val p = model.winlinkNewPassword ?: return
    AlertDialog(
        onDismissRequest = {},
        title = { Text("Your Winlink password") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Winlink made your account and sent its password. The app keeps it, encrypted. Write it down too: other Winlink programs ask for it.")
                SelectionContainer { Text(p, style = MaterialTheme.typography.headlineSmall.copy(fontFamily = Mono)) }
                Text("Change it at winlink.org if you like, then type the new one in Settings, Winlink.", style = MaterialTheme.typography.bodySmall, color = Ink.second)
            }
        },
        confirmButton = { TextButton(onClick = { model.winlinkNewPassword = null }) { Text("I have written it down") } },
    )
}
