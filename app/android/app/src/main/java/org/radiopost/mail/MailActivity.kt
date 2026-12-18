// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.mail

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.AttachFile
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Inbox
import androidx.compose.material.icons.filled.Radio
import androidx.compose.material.icons.filled.Outbox
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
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
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import java.text.DateFormat
import java.util.Date
import org.radiopost.spike.RadioTestActivity
import uniffi.radiopost_android.Attachment
import uniffi.radiopost_android.Draft
import uniffi.radiopost_android.Summary

/** RadioPost on the phone: join the account, then read and write mail over the Internet. */
class MailActivity : ComponentActivity() {
    private val model: MailModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            val dark = isSystemInDarkTheme()
            val colours = when {
                dark -> dynamicDarkColorScheme(this)
                else -> dynamicLightColorScheme(this)
            }
            MaterialTheme(colorScheme = colours) { App(model) }
        }
    }
}

private enum class Tab { INBOX, SENT, WRITE, RADIO, ACCOUNT }

/** A reply or forward to start the composer from. */
private data class Start(val to: String = "", val subject: String = "", val text: String = "")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun App(model: MailModel) {
    val snack = remember { SnackbarHostState() }
    LaunchedEffect(model.said) {
        model.said?.let { snack.showSnackbar(it); model.said = null }
    }
    var tab by rememberSaveable { mutableStateOf(Tab.INBOX) }
    var start by remember { mutableStateOf(Start()) }
    val account = model.account
    val opened = model.opened

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(if (opened != null) opened.summary.subject.ifEmpty { "(no subject)" } else "RadioPost") },
                navigationIcon = {
                    if (opened != null) IconButton(onClick = { model.close() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back")
                    }
                },
                actions = {
                    if (account?.enrolled == true && model.hasPassword && opened == null &&
                        (tab == Tab.INBOX || tab == Tab.SENT)
                    ) IconButton(onClick = { model.check() }) { Icon(Icons.Filled.Refresh, "Check for mail") }
                },
            )
        },
        bottomBar = {
            if (account?.enrolled == true && model.hasPassword && opened == null) NavigationBar {
                NavigationBarItem(tab == Tab.INBOX, { tab = Tab.INBOX }, { Icon(Icons.Filled.Inbox, null) }, label = { Text("Inbox") })
                NavigationBarItem(tab == Tab.SENT, { tab = Tab.SENT }, { Icon(Icons.Filled.Outbox, null) }, label = { Text("Sent") })
                NavigationBarItem(tab == Tab.WRITE, { start = Start(); tab = Tab.WRITE }, { Icon(Icons.Filled.Edit, null) }, label = { Text("Write") })
                NavigationBarItem(tab == Tab.RADIO, { tab = Tab.RADIO }, { Icon(Icons.Filled.Radio, null) }, label = { Text("Radio") })
                NavigationBarItem(tab == Tab.ACCOUNT, { tab = Tab.ACCOUNT }, { Icon(Icons.Filled.AccountCircle, null) }, label = { Text("Account") })
            }
        },
        snackbarHost = { SnackbarHost(snack) },
    ) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (model.busy) LinearProgressIndicator(Modifier.fillMaxWidth())
            when {
                account == null -> {}
                !account.enrolled -> Join(model)
                !model.hasPassword -> MailPassword(model)
                opened != null -> Read(model) { s -> start = s; model.close(); tab = Tab.WRITE }
                tab == Tab.INBOX -> Folder(model, model.inbox, inbox = true)
                tab == Tab.SENT -> Folder(model, model.sent, inbox = false)
                tab == Tab.WRITE -> Write(model, start) { tab = Tab.INBOX }
                tab == Tab.RADIO -> org.radiopost.radio.RadioScreen()
                tab == Tab.ACCOUNT -> AccountScreen(model)
            }
        }
    }
    BackHandler(enabled = opened != null) { model.close() }
}

@Composable
private fun Join(model: MailModel) {
    var grant by rememberSaveable { mutableStateOf("") }
    val scan = rememberLauncherForActivityResult(ScanContract()) { result ->
        result.contents?.let { grant = it.trim(); model.enroll(grant) }
    }
    Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("Join my account", style = MaterialTheme.typography.headlineSmall)
        Text(
            "On the computer where RadioPost has your account, open Setup and click Add a device. " +
                "Then scan the QR code it shows, or paste its text here. The code works once, for an hour.",
        )
        Button(onClick = {
            scan.launch(
                ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                    .setPrompt("The QR code under Add a device").setBeepEnabled(false).setOrientationLocked(false),
            )
        }, enabled = !model.busy) { Text("Scan the QR code") }
        OutlinedTextField(grant, { grant = it }, Modifier.fillMaxWidth(), label = { Text("Or paste the code") }, minLines = 3)
        OutlinedButton(onClick = { model.enroll(grant) }, enabled = grant.isNotBlank() && !model.busy) { Text("Join") }
    }
}

@Composable
private fun MailPassword(model: MailModel) {
    var password by rememberSaveable { mutableStateOf("") }
    Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("Your mail", style = MaterialTheme.typography.headlineSmall)
        Text("Joined as ${model.account?.address}.")
        Text(
            "Type the password of your mailbox: the one your mail program uses, which came in the " +
                "post office's welcome email. The phone keeps it encrypted and sends it only to your post office's mail server.",
        )
        OutlinedTextField(
            password, { password = it }, Modifier.fillMaxWidth(), label = { Text("Mail password") },
            singleLine = true, visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
        )
        Button(onClick = { model.setUpMail(password) }, enabled = password.isNotEmpty() && !model.busy) { Text("Sign in") }
    }
}

private fun stamp(seconds: ULong): String =
    if (seconds == 0UL) "" else DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(seconds.toLong() * 1000))

@Composable
private fun Folder(model: MailModel, list: List<Summary>, inbox: Boolean) {
    LazyColumn(Modifier.fillMaxSize()) {
        item {
            val waiting = model.waiting
            if (inbox && waiting.isNotEmpty()) {
                Text(
                    "${waiting.size} message(s) wait to go: they go at the next check.",
                    Modifier.padding(16.dp, 8.dp), style = MaterialTheme.typography.bodySmall,
                )
            }
            Text(
                if (model.checked == 0UL) "Not checked yet" else "Checked ${stamp(model.checked)}",
                Modifier.padding(16.dp, 4.dp), style = MaterialTheme.typography.labelSmall,
            )
        }
        if (list.isEmpty()) item { Text("Nothing here.", Modifier.padding(16.dp)) }
        items(list, key = { it.id }) { m ->
            Column(Modifier.fillMaxWidth().clickable { model.open(m.id) }.padding(16.dp, 10.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        if (inbox) m.from else "To ${m.to}", Modifier.weight(1f),
                        fontWeight = if (inbox && !m.seen) FontWeight.Bold else FontWeight.Normal,
                        maxLines = 1, overflow = TextOverflow.Ellipsis,
                    )
                    if (m.hasAttachment) Icon(Icons.Filled.AttachFile, "Attachment", Modifier.size(16.dp))
                    Spacer(Modifier.width(8.dp))
                    Text(stamp(m.received), style = MaterialTheme.typography.labelSmall)
                }
                Text(
                    m.subject.ifEmpty { "(no subject)" }, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    fontWeight = if (inbox && !m.seen) FontWeight.Bold else FontWeight.Normal,
                )
                Text(m.preview, maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall)
            }
            HorizontalDivider()
        }
    }
}

@Composable
private fun Read(model: MailModel, answer: (Start) -> Unit) {
    val m = model.opened ?: return
    val context = LocalContext.current
    var saving by remember { mutableStateOf<Pair<String, ByteArray>?>(null) }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri ->
        val (_, bytes) = saving ?: return@rememberLauncherForActivityResult
        if (uri != null) {
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
            model.said = "saved"
        }
        saving = null
    }
    Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("From ${m.summary.from}", style = MaterialTheme.typography.bodyMedium)
        Text("To ${m.summary.to}", style = MaterialTheme.typography.bodySmall)
        if (m.cc.isNotEmpty()) Text("Cc ${m.cc}", style = MaterialTheme.typography.bodySmall)
        Text(stamp(m.summary.received), style = MaterialTheme.typography.labelSmall)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = {
                answer(Start(firstAddress(m.summary.from), re(m.summary.subject), quoted(m.summary.from, m.text)))
            }) { Text("Reply") }
            OutlinedButton(onClick = {
                answer(Start("", fwd(m.summary.subject), "\n\n---------- Forwarded message ----------\nFrom: ${m.summary.from}\nSubject: ${m.summary.subject}\n\n${m.text}"))
            }) { Text("Forward") }
        }
        HorizontalDivider()
        for (a in m.attachments) {
            TextButton(onClick = {
                model.attachment(a.blob, a.name, a.mime) { bytes ->
                    saving = a.name to bytes
                    save.launch(a.name)
                }
            }) {
                Icon(Icons.Filled.AttachFile, null, Modifier.size(16.dp))
                Text(" ${a.name} (${size(a.size)}): save")
            }
        }
        Text(m.text)
    }
}

private fun size(bytes: ULong): String = when {
    bytes < 1024UL -> "$bytes B"
    bytes < 1024UL * 1024UL -> "${bytes / 1024UL} kB"
    else -> "%.1f MB".format(bytes.toDouble() / 1048576.0)
}

private fun firstAddress(from: String): String =
    Regex("<([^>]+)>").find(from)?.groupValues?.get(1) ?: from.trim()

private fun re(subject: String) = if (subject.startsWith("Re:", true)) subject else "Re: $subject"
private fun fwd(subject: String) = if (subject.startsWith("Fwd:", true)) subject else "Fwd: $subject"
private fun quoted(from: String, text: String) =
    "\n\n$from wrote:\n" + text.lines().joinToString("\n") { "> $it" }

@Composable
private fun Write(model: MailModel, start: Start, sent: () -> Unit) {
    val context = LocalContext.current
    var to by rememberSaveable(start) { mutableStateOf(start.to) }
    var cc by rememberSaveable(start) { mutableStateOf("") }
    var subject by rememberSaveable(start) { mutableStateOf(start.subject) }
    var text by rememberSaveable(start) { mutableStateOf(start.text) }
    val attached = remember(start) { mutableStateListOf<Attachment>() }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        for (uri in uris) attachmentOf(context, uri)?.let { attached.add(it) } ?: run { model.said = "could not read that file" }
    }
    Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        AddressField("To", to, { to = it }, model)
        AddressField("Cc", cc, { cc = it }, model)
        OutlinedTextField(subject, { subject = it }, Modifier.fillMaxWidth(), label = { Text("Subject") }, singleLine = true)
        OutlinedTextField(text, { text = it }, Modifier.fillMaxWidth(), label = { Text("Message") }, minLines = 8)
        for ((i, a) in attached.withIndex()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Filled.AttachFile, null, Modifier.size(16.dp))
                Text(" ${a.name} (${size(a.bytes.size.toULong())})", Modifier.weight(1f))
                TextButton(onClick = { attached.removeAt(i) }) { Text("Remove") }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { pick.launch(arrayOf("*/*")) }) {
                Icon(Icons.Filled.AttachFile, null); Text("Attach")
            }
            Button(onClick = {
                model.send(Draft(to, cc, subject, text, attached.toList())) { sent() }
            }, enabled = to.isNotBlank() && !model.busy) {
                Icon(Icons.AutoMirrored.Filled.Send, null); Text(" Send")
            }
            OutlinedButton(onClick = {
                model.sendByRadio(Draft(to, cc, subject, text, attached.toList())) { sent() }
            }, enabled = to.isNotBlank() && !model.busy) {
                Icon(Icons.Filled.Radio, null); Text(" By radio")
            }
        }
    }
}

/** A To or Cc box that offers addresses from the list as the last one is typed. */
@Composable
private fun AddressField(label: String, value: String, change: (String) -> Unit, model: MailModel) {
    val typing = value.substringAfterLast(',').trim()
    val offered = if (typing.length < 2) emptyList() else model.addresses.filter {
        it.address.contains(typing, true) || (it.name?.contains(typing, true) ?: false)
    }.filter { !value.contains(it.address, true) }.take(5)
    var shown by remember { mutableStateOf(true) }
    Column {
        OutlinedTextField(
            value, { change(it); shown = true }, Modifier.fillMaxWidth(), label = { Text(label) }, singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
        )
        DropdownMenu(expanded = shown && offered.isNotEmpty(), onDismissRequest = { shown = false }) {
            for (a in offered) DropdownMenuItem(text = { Text(a.written) }, onClick = {
                val before = value.substringBeforeLast(',', "").trim()
                change((if (before.isEmpty()) "" else "$before, ") + a.written + ", ")
                shown = false
            })
        }
    }
}

private fun attachmentOf(context: android.content.Context, uri: Uri): Attachment? = try {
    val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
        if (it.moveToFirst()) it.getString(0) else null
    } ?: "attachment"
    val mime = context.contentResolver.getType(uri) ?: "application/octet-stream"
    val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: return null
    Attachment(name, mime, bytes)
} catch (e: Exception) {
    null
}

@Composable
private fun AccountScreen(model: MailModel) {
    val a = model.account ?: return
    val context = LocalContext.current
    var forgetting by remember { mutableStateOf(false) }
    Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(a.address ?: "", style = MaterialTheme.typography.headlineSmall)
        Text("Operator ${a.operator ?: "?"}")
        Text("Post office ${a.postOffice ?: "?"}")
        a.expires?.let { Text("Credential ${a.serial ?: ""}, valid to ${stamp(it)} (${a.daysLeft ?: 0UL} days)") }
        Text("${a.gateways} gateways kept for the radio")
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { model.renew() }, enabled = !model.busy) { Text("Renew") }
            OutlinedButton(onClick = { model.refreshGateways() }, enabled = !model.busy) { Text("Refresh gateways") }
        }
        HorizontalDivider()
        Text("Waiting to go (${model.waiting.size})", style = MaterialTheme.typography.titleMedium)
        for ((i, d) in model.waiting.withIndex()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("To ${d.to}: ${d.subject}", Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                TextButton(onClick = { model.dropWaiting(i) }) { Text("Delete") }
            }
        }
        HorizontalDivider()
        OutlinedButton(onClick = { forgetting = true }) { Text("Forget the mail password") }
        OutlinedButton(onClick = { context.startActivity(Intent(context, RadioTestActivity::class.java)) }) {
            Text("Radio test (DigiRig)")
        }
    }
    if (forgetting) AlertDialog(
        onDismissRequest = { forgetting = false },
        title = { Text("Forget the mail password?") },
        text = { Text("The phone forgets the password and the mail it kept. The account stays joined.") },
        confirmButton = { TextButton(onClick = { forgetting = false; model.forgetPassword() }) { Text("Forget") } },
        dismissButton = { TextButton(onClick = { forgetting = false }) { Text("Cancel") } },
    )
}
