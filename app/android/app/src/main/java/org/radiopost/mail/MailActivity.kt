// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.mail

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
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
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.AttachFile
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Mail
import androidx.compose.material.icons.filled.Radio
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.rememberSwipeToDismissBoxState
import org.radiopost.ui.Button
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import org.radiopost.ui.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import org.radiopost.ui.TextButton
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import java.text.DateFormat
import java.util.Date
import org.radiopost.radio.AudioWatch
import org.radiopost.radio.Live
import org.radiopost.radio.RadioScreen
import org.radiopost.radio.RadioStrip
import org.radiopost.radio.Setup
import org.radiopost.radio.Station
import org.radiopost.radio.HfSetup
import org.radiopost.radio.Where
import org.radiopost.radio.ago
import org.radiopost.spike.RadioTestActivity
import org.radiopost.ui.Banner
import org.radiopost.ui.Ink
import org.radiopost.ui.Label
import org.radiopost.ui.Line
import org.radiopost.ui.Mono
import org.radiopost.ui.Panel
import org.radiopost.ui.Pill
import org.radiopost.ui.RadioPostTheme
import org.radiopost.ui.Columns
import org.radiopost.ui.columnsFor
import org.radiopost.ui.Tag
import uniffi.radiopost_android.FormFill
import uniffi.radiopost_android.Attachment
import uniffi.radiopost_android.Draft
import uniffi.radiopost_android.Folder
import uniffi.radiopost_android.RadioFolder
import uniffi.radiopost_android.RadioMessage
import uniffi.radiopost_android.Summary

/** RadioPost on the phone: mail by Internet and by radio, the radio, the account. */
class MailActivity : ComponentActivity() {
    private val model: MailModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent { RadioPostTheme { App(model) } }
    }
}

private enum class Tab { MAIL, RADIO, ACCOUNT }
private enum class Box { INBOX, DRAFTS, OUTBOX, SENT, TRASH, APRS, WINLINK }

/** What the composer starts from: a reply, a forward, or an outbox message being edited ([replacing]). */
internal data class Start(
    val to: String = "",
    val subject: String = "",
    val text: String = "",
    val cc: String = "",
    val attachments: List<Attachment> = emptyList(),
    val replacing: Replacing? = null,
    val byRadio: Boolean? = null,
    val form: FormFill? = null,
    /** Written from the Winlink account, into the Winlink outbox. */
    val winlink: Boolean = false,
)

/** One line of a mail list, whichever way the message travelled. */
private data class Item(
    val key: String,
    val radio: Boolean,
    val from: String,
    val to: String,
    val subject: String,
    val preview: String,
    val date: Long,
    val seen: Boolean,
    val attachment: Boolean,
    /** Moves it to the trash, or deletes it for good from the trash; null where a swipe deletes nothing. */
    val delete: (() -> Unit)?,
    val open: () -> Unit,
)

@Composable
private fun App(model: MailModel) {
    val context = LocalContext.current
    val snack = remember { SnackbarHostState() }
    LaunchedEffect(model.said) { model.said?.let { snack.showSnackbar(it); model.said = null } }
    LaunchedEffect(Unit) { Live.run(context) }
    LaunchedEffect(Unit) {
        while (true) {
            withContext(Dispatchers.IO) { Updater.check(context, false) }
            delay(15 * 60_000L)
        }
    }
    var tab by rememberSaveable { mutableStateOf(Tab.MAIL) }
    var box by rememberSaveable { mutableStateOf(Box.INBOX) }
    var writing by remember { mutableStateOf<Start?>(null) }
    var aprsTo by remember { mutableStateOf("") }
    val widthDp = LocalConfiguration.current.screenWidthDp
    val tablet = widthDp >= 720
    // the radio column only where the message still gets about 520 dp beside it
    val wide = widthDp >= 1360
    val account = model.account
    val ready = account?.enrolled == true && (model.hasPassword || model.radioOnly)
    val reading = model.opened != null || model.openedRadio != null || model.winlinkOpened != null

    Scaffold(
        containerColor = Ink.page,
        topBar = {
            Column(Modifier.background(Ink.white).windowInsetsPadding(WindowInsets.statusBars)) {
                TopBar(
                    title = when {
                        writing != null && !tablet -> "Write"
                        reading && !tablet && tab == Tab.MAIL -> "Message"
                        tab == Tab.RADIO -> "Radio"
                        tab == Tab.ACCOUNT -> "Settings"
                        else -> "RadioPost"
                    },
                    back = if ((writing != null || reading) && !tablet && tab == Tab.MAIL) ({ writing = null; model.close() }) else null,
                    refresh = if (ready && tab == Tab.MAIL && model.hasPassword) ({ model.check() }) else null,
                )
                if (ready) RadioStrip { tab = Tab.RADIO; writing = null; model.close() }
                if (model.busy) LinearProgressIndicator(Modifier.fillMaxWidth().height(2.dp)) else HorizontalDivider(color = Ink.line)
            }
        },
        bottomBar = {
            if (ready && writing == null && !tablet) NavigationBar(containerColor = Ink.white) {
                NavigationBarItem(tab == Tab.MAIL, { tab = Tab.MAIL }, { Icon(Icons.Filled.Mail, null) }, label = { Text("Mail") })
                NavigationBarItem(tab == Tab.RADIO, { tab = Tab.RADIO }, { Icon(Icons.Filled.Radio, null) }, label = { Text("Radio") })
                NavigationBarItem(tab == Tab.ACCOUNT, { tab = Tab.ACCOUNT }, { Icon(Icons.Filled.Settings, null) }, label = { Text("Settings") })
            }
        },
        floatingActionButton = {
            if (ready && tab == Tab.MAIL && writing == null && box != Box.APRS && !reading && !tablet) {
                WriteButton { model.close(); writing = Start(winlink = box == Box.WINLINK) }
            }
        },
        snackbarHost = { SnackbarHost(snack) },
    ) { pad ->
        Row(Modifier.padding(pad).fillMaxSize()) {
        if (ready && tablet) {
            Rail(tab, { t -> tab = t; if (t != Tab.MAIL) writing = null }) { tab = Tab.MAIL; model.close(); writing = Start() }
            VerticalDivider(color = Ink.line)
        }
        Box(Modifier.weight(1f).fillMaxHeight()) {
            val answer: (Start) -> Unit = { s -> model.close(); writing = s }
            val message: (String) -> Unit = { to -> aprsTo = to; box = Box.APRS; tab = Tab.MAIL; model.close() }
            when {
                account == null -> {}
                !account.enrolled -> Join(model)
                !model.hasPassword && !model.radioOnly -> MailPassword(model)
                tab == Tab.RADIO -> RadioScreen(message)
                tab == Tab.ACCOUNT -> AccountScreen(model)
                tablet -> Row(Modifier.fillMaxSize()) {
                    // the list's own Write button, so it never covers the radio column's buttons
                    Box(Modifier.weight(if (wide) 0.3f else 0.4f).fillMaxHeight()) {
                        MailList(model, box, { box = it }, aprsTo, answer)
                    }
                    VerticalDivider(color = Ink.line)
                    Box(Modifier.weight(if (wide) 0.42f else 0.6f).fillMaxHeight().background(Ink.white), contentAlignment = Alignment.TopStart) {
                        val w = writing
                        when {
                            w != null -> Write(model, w) { writing = null }
                            reading -> Read(model, answer)
                            else -> Text("Choose a message, or Write.", Modifier.align(Alignment.Center), color = Ink.third, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                    if (wide) {
                        VerticalDivider(color = Ink.line)
                        Box(Modifier.weight(0.28f).fillMaxHeight()) { RadioScreen(message) }
                    }
                }
                writing != null -> Write(model, writing!!) { writing = null }
                reading -> Read(model, answer)
                else -> MailList(model, box, { box = it }, aprsTo, answer)
            }
        }
        }
    }
    WinlinkNewPassword(model)
    BackHandler(enabled = writing != null || reading || tab != Tab.MAIL) {
        when {
            writing != null -> writing = null
            reading -> model.close()
            else -> tab = Tab.MAIL
        }
    }
}

/** The tablet's navigation: Write first, then the three places, down the left edge. */
@Composable
private fun Rail(tab: Tab, choose: (Tab) -> Unit, write: () -> Unit) {
    NavigationRail(
        Modifier.fillMaxHeight(), containerColor = Ink.white,
        header = {
            Button(onClick = write, Modifier.padding(top = 8.dp, bottom = 12.dp)) {
                Icon(Icons.Filled.Edit, null, Modifier.size(18.dp)); Spacer(Modifier.width(8.dp)); Text("Write")
            }
        },
    ) {
        val colours = NavigationRailItemDefaults.colors(
            selectedIconColor = Ink.text, selectedTextColor = Ink.text, indicatorColor = Ink.panel,
            unselectedIconColor = Ink.third, unselectedTextColor = Ink.third,
        )
        NavigationRailItem(tab == Tab.MAIL, { choose(Tab.MAIL) }, { Icon(Icons.Filled.Mail, null) }, label = { Text("Mail") }, colors = colours)
        NavigationRailItem(tab == Tab.RADIO, { choose(Tab.RADIO) }, { Icon(Icons.Filled.Radio, null) }, label = { Text("Radio") }, colors = colours)
        NavigationRailItem(tab == Tab.ACCOUNT, { choose(Tab.ACCOUNT) }, { Icon(Icons.Filled.Settings, null) }, label = { Text("Settings") }, colors = colours)
    }
}

@Composable
private fun TopBar(title: String, back: (() -> Unit)?, refresh: (() -> Unit)?) {
    Row(Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (back != null) IconButton(onClick = back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
        else Spacer(Modifier.width(12.dp))
        Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleLarge, color = Ink.text)
        if (refresh != null) IconButton(onClick = refresh) { Icon(Icons.Filled.Refresh, "Check for mail") }
    }
}

@Composable
private fun Join(model: MailModel) {
    var grant by rememberSaveable { mutableStateOf("") }
    val scan = rememberLauncherForActivityResult(ScanContract()) { result ->
        result.contents?.let { grant = it.trim(); model.enroll(grant) }
    }
    Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Panel("Join my account") {
            Text(
                "On the computer where RadioPost has your account, open Setup and click Add a device. " +
                    "Then scan the QR code it shows, or paste its text here. The code works once, for an hour.",
                style = MaterialTheme.typography.bodyMedium,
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
}

@Composable
private fun MailPassword(model: MailModel) {
    var password by rememberSaveable { mutableStateOf("") }
    Column(Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Panel("Your mail") {
            Text("Joined as ${model.account?.address}.", style = MaterialTheme.typography.titleSmall)
            Text(
                "Type the password of your mailbox: the one your mail program uses, which came in the " +
                    "post office's welcome email. The tablet keeps it encrypted and sends it only to your post office's mail server.",
                style = MaterialTheme.typography.bodyMedium,
            )
            OutlinedTextField(
                password, { password = it }, Modifier.fillMaxWidth(), label = { Text("Mail password") },
                singleLine = true, visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { model.setUpMail(password) }, enabled = password.isNotEmpty() && !model.busy) { Text("Sign in") }
                TextButton(onClick = { model.radioOnly = true }) { Text("Later: radio mail only") }
            }
        }
    }
}

internal fun stamp(seconds: Long): String =
    if (seconds == 0L) "" else DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(seconds * 1000))

private fun Summary.item(model: MailModel) = Item(
    "i$id", false, from, to, subject, preview, received.toLong(), seen, hasAttachment, { model.delete(id) },
) { model.open(id) }

private fun RadioMessage.item(model: MailModel, folder: RadioFolder) = Item(
    "r$folder$id", true, from, to, subject, text.take(160).replace('\n', ' '), date.toLong(), seen, files.isNotEmpty(),
    { model.deleteRadio(folder, this) },
) { model.openRadio(folder, this) }

@Composable
private fun MailList(model: MailModel, box: Box, choose: (Box) -> Unit, aprsTo: String, edit: (Start) -> Unit) {
    val items: List<Item> = when (box) {
        Box.INBOX -> model.inbox.map { it.item(model) } + model.radioInbox.map { it.item(model, RadioFolder.INBOX) }
        Box.OUTBOX -> model.waiting.mapIndexed { i, d ->
            Item("w$i", false, "", d.to, d.subject, d.text.take(160), 0L, true, d.attachments.isNotEmpty(), { model.dropWaiting(i) }) {
                edit(Start(d.to, d.subject, d.text, d.cc, d.attachments, Replacing.Internet(i), byRadio = false, form = d.form))
            }
        } + model.radioOutbox.map { it.item(model, RadioFolder.OUTBOX) }
        Box.DRAFTS -> model.drafts.map { k ->
            val d = k.draft
            Item("d${k.id}", k.byRadio, "", d.to, d.subject, d.text.take(160), k.saved.toLong(), true, d.attachments.isNotEmpty(), { model.dropDraft(k.id) }) {
                edit(Start(d.to, d.subject, d.text, d.cc, d.attachments, Replacing.Kept(k.id), byRadio = k.byRadio, form = d.form))
            }
        }
        Box.SENT -> model.sent.map { it.item(model) } + model.radioSent.map { it.item(model, RadioFolder.SENT) }
        Box.TRASH -> model.trash.map { it.item(model) } + model.radioTrash.map { it.item(model, RadioFolder.TRASH) }
        Box.APRS, Box.WINLINK -> emptyList()
    }.sortedByDescending { it.date }
    val outCount = model.waiting.size + model.radioOutbox.size
    Column(Modifier.fillMaxSize()) {
        SearchBox(model)
        val found = model.found
        if (found != null) { FoundList(model, found); return@Column }
        FlowRow(
            Modifier.fillMaxWidth().padding(12.dp, 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Pill("Inbox", box == Box.INBOX, { choose(Box.INBOX); model.close() }, model.inbox.count { !it.seen } + model.radioInbox.count { !it.seen })
            if (model.drafts.isNotEmpty() || box == Box.DRAFTS) Pill("Drafts", box == Box.DRAFTS, { choose(Box.DRAFTS); model.close() }, model.drafts.size)
            Pill("Outbox", box == Box.OUTBOX, { choose(Box.OUTBOX); model.close() }, outCount)
            Pill("Sent", box == Box.SENT, { choose(Box.SENT); model.close() })
            Pill("Trash", box == Box.TRASH, { choose(Box.TRASH); model.close() })
            Pill("APRS", box == Box.APRS, { choose(Box.APRS); model.close() })
            if (model.winlinkAccount.callsign.isNotEmpty()) {
                Pill("Winlink", box == Box.WINLINK, { choose(Box.WINLINK); model.close() }, model.winlinkUnread)
            }
        }
        if (box == Box.WINLINK) { WinlinkMail(model, edit); return@Column }
        if (!model.online && outCount > 0) Banner(
            "No Internet. $outCount message${if (outCount == 1) "" else "s"} wait${if (outCount == 1) "s" else ""} to go by radio.",
            Ink.warn, Ink.warnBack, Modifier.padding(12.dp, 0.dp, 12.dp, 8.dp),
        ) else if (!model.online) Banner("No Internet: mail comes and goes by radio.", Ink.warn, Ink.warnBack, Modifier.padding(12.dp, 0.dp, 12.dp, 8.dp))
        if (box == Box.APRS) { AprsMessages(model, aprsTo); return@Column }
        LazyColumn(Modifier.fillMaxSize()) {
            item {
                Text(
                    if (model.checked == 0UL) "Not checked over the Internet yet" else "Checked ${stamp(model.checked.toLong())}",
                    Modifier.padding(16.dp, 2.dp), style = MaterialTheme.typography.labelSmall, color = Ink.third,
                )
            }
            if (box == Box.TRASH && items.isNotEmpty()) item {
                Row(Modifier.padding(16.dp, 0.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        "Deleted mail. Internet mail is in your post office's Trash; radio mail is on this phone only.",
                        Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = Ink.second,
                    )
                    var asking by remember { mutableStateOf(false) }
                    TextButton(onClick = { asking = true }, enabled = !model.busy) { Text("Empty trash") }
                    if (asking) AlertDialog(
                        onDismissRequest = { asking = false },
                        title = { Text("Empty the trash?") },
                        text = { Text("${items.size} message${if (items.size == 1) "" else "s"} will be deleted for good.") },
                        confirmButton = { TextButton(onClick = { asking = false; model.emptyTrash() }) { Text("Delete for good", color = Ink.bad) } },
                        dismissButton = { TextButton(onClick = { asking = false }) { Text("Cancel") } },
                    )
                }
            }
            if (box == Box.DRAFTS && items.isNotEmpty()) item {
                Text(
                    "Kept on this phone only. Open one to go on writing it.",
                    Modifier.padding(16.dp, 0.dp, 16.dp, 6.dp), style = MaterialTheme.typography.bodySmall, color = Ink.second,
                )
            }
            if (items.isEmpty()) item { Text("Nothing here.", Modifier.padding(16.dp), color = Ink.second) }
            items(items, key = { it.key }) { m -> MailRow(m, box == Box.INBOX || box == Box.TRASH, box == Box.TRASH) }
            val folder = when (box) { Box.INBOX -> Folder.INBOX; Box.SENT -> Folder.SENT; Box.TRASH -> Folder.TRASH; else -> null }
            val kept = when (folder) { Folder.INBOX -> model.inbox.size; Folder.SENT -> model.sent.size; Folder.TRASH -> model.trash.size; null -> 0 }
            // the mail server sends 100 at a time; a folder that filled them may have more
            if (folder != null && model.hasPassword && kept >= 100 && kept % 100 == 0 && kept < 2000) item {
                Row(Modifier.fillMaxWidth().padding(12.dp), horizontalArrangement = Arrangement.Center) {
                    OutlinedButton(onClick = { model.more(folder) }, enabled = !model.busy && model.online) {
                        Text(if (model.online) "Show 100 older" else "Older messages need the Internet")
                    }
                }
            }
            item { Spacer(Modifier.height(88.dp)) }
        }
    }
}

/** The search box above the folders: Enter searches, the cross closes the results. */
@Composable
private fun SearchBox(model: MailModel) {
    var q by rememberSaveable { mutableStateOf(model.found?.text ?: "") }
    OutlinedTextField(
        q, { q = it; if (it.isBlank()) model.closeSearch() },
        Modifier.fillMaxWidth().padding(12.dp, 10.dp, 12.dp, 0.dp),
        placeholder = { Text("Search mail") }, singleLine = true,
        leadingIcon = { Icon(Icons.Filled.Search, null) },
        trailingIcon = {
            if (q.isNotEmpty()) IconButton(onClick = { q = ""; model.closeSearch() }) { Icon(Icons.Filled.Close, "Clear") }
        },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { model.search(q) }),
    )
}

/** What a search found, newest first, Internet and radio together. */
@Composable
private fun FoundList(model: MailModel, found: Found) {
    val items = (found.mail.map { it.item(model).copy(delete = null) } +
        found.radio.map { (f, m) -> m.item(model, f).copy(delete = null) }).sortedByDescending { it.date }
    LazyColumn(Modifier.fillMaxSize()) {
        item {
            Row(Modifier.padding(16.dp, 8.dp, 8.dp, 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "${items.size} found for \u201c${found.text}\u201d. " + when {
                        found.server -> "Internet mail searched on the mail server; radio mail on this phone."
                        else -> "Searched what this phone keeps: with the Internet and your mail password, the mail server is searched too."
                    },
                    Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = Ink.second,
                )
                TextButton(onClick = { model.closeSearch() }) { Text("Close") }
            }
        }
        if (items.isEmpty()) item { Text("Nothing found.", Modifier.padding(16.dp), color = Ink.second) }
        items(items, key = { it.key }) { m -> MailLine(m, true) }
        item { Spacer(Modifier.height(88.dp)) }
    }
}

@Composable
private fun MailRow(m: Item, inbox: Boolean, inTrash: Boolean) {
    val delete = m.delete
    if (delete == null) { MailLine(m, inbox); return }
    val state = rememberSwipeToDismissBoxState()
    LaunchedEffect(state.currentValue) {
        if (state.currentValue == SwipeToDismissBoxValue.EndToStart) {
            delete()
            state.snapTo(SwipeToDismissBoxValue.Settled)
        }
    }
    SwipeToDismissBox(
        state, enableDismissFromStartToEnd = false,
        backgroundContent = {
            Row(Modifier.fillMaxSize().background(Ink.bad).padding(horizontal = 24.dp), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
                Text(if (inTrash) "Delete for good" else "Delete", color = Ink.white, style = MaterialTheme.typography.titleSmall)
            }
        },
    ) { MailLine(m, inbox) }
}

@Composable
private fun MailLine(m: Item, inbox: Boolean) {
    val bold = inbox && !m.seen
    Column(Modifier.fillMaxWidth().background(Ink.white).clickable(onClick = m.open).padding(16.dp, 12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                if (inbox) m.from else "To ${m.to}", Modifier.weight(1f),
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = if (bold) FontWeight.SemiBold else FontWeight.Normal),
                maxLines = 1, overflow = TextOverflow.Ellipsis, color = Ink.text,
            )
            if (m.attachment) Icon(Icons.Filled.AttachFile, "Attachment", Modifier.size(16.dp), tint = Ink.third)
            if (m.radio) Tag("radio", Ink.good, Ink.goodBack) else Tag("internet", Ink.action, Ink.actionBack)
            Text(if (m.date == 0L) "waiting" else stamp(m.date), style = MaterialTheme.typography.labelSmall, color = Ink.third)
        }
        Text(
            m.subject.ifEmpty { "(no subject)" }, maxLines = 1, overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = if (bold) FontWeight.SemiBold else FontWeight.Normal),
        )
        Text(m.preview, maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall, color = Ink.third)
    }
    HorizontalDivider(color = Ink.hairline)
}

@Composable
private fun AprsMessages(model: MailModel, startTo: String) {
    var to by remember(startTo) { mutableStateOf(startTo) }
    var text by remember { mutableStateOf("") }
    val messages = Live.aprs
    Column(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
            if (messages.isEmpty()) item {
                Text(
                    "No APRS messages yet. They come and go on ${org.radiopost.radio.AprsBeacons.APRS_MHZ} MHz while the station runs " +
                        "(say the radio is there on the Radio tab), or through a radio's TNC connected there.",
                    Modifier.padding(16.dp), color = Ink.second, style = MaterialTheme.typography.bodyMedium,
                )
            }
            items(messages.asReversed(), key = { "${it.from}>${it.to}#${it.id}#${it.at}" }) { m ->
                Column(
                    Modifier.fillMaxWidth().background(Ink.white).clickable { to = if (m.outgoing) m.to else m.from }.padding(16.dp, 10.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            if (m.outgoing) "To ${m.to}" else m.from, Modifier.weight(1f),
                            fontFamily = Mono, fontWeight = FontWeight.Medium, fontSize = 15.sp,
                        )
                        if (m.outgoing) {
                            if (m.acked) Tag("received", Ink.good, Ink.goodBack)
                            else Tag("sent ${m.tries}×", Ink.warn, Ink.warnBack)
                        }
                        Text(ago(m.at.toLong() * 1000), style = MaterialTheme.typography.labelSmall, color = Ink.third)
                    }
                    Text(m.text, style = MaterialTheme.typography.bodyMedium)
                }
                HorizontalDivider(color = Ink.hairline)
            }
        }
        HorizontalDivider(color = Ink.line)
        Row(
            Modifier.fillMaxWidth().background(Ink.white).padding(12.dp, 8.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedTextField(to, { to = it.trim().uppercase().take(9) }, Modifier.width(120.dp), label = { Text("To") }, singleLine = true,
                textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = Mono))
            OutlinedTextField(text, { text = it.take(67) }, Modifier.weight(1f), label = { Text("Message, 67 at most") }, singleLine = true)
            IconButton(
                onClick = { model.aprsSend(to, text) { text = "" } },
                enabled = (Live.running || org.radiopost.radio.BluetoothTnc.connected != null) && to.isNotBlank() && text.isNotBlank(),
            ) { Icon(Icons.AutoMirrored.Filled.Send, "Send") }
        }
    }
}

@Composable
private fun Read(model: MailModel, answer: (Start) -> Unit) {
    val r = model.openedRadio
    if (r != null) { ReadRadio(model, r.first, r.second, answer); return }
    val w = model.winlinkOpened
    if (w != null) { WinlinkRead(model, w.first, w.second, answer); return }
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
    val inTrash = model.trash.any { it.id == m.summary.id }
    val own = model.account?.address
    Column(Modifier.fillMaxSize().background(Ink.white).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 16.dp).widthIn(max = 680.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(m.summary.subject.ifEmpty { "(no subject)" }, style = MaterialTheme.typography.headlineSmall)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(m.summary.from, Modifier.weight(1f), style = MaterialTheme.typography.titleSmall)
            Tag("internet", Ink.action, Ink.actionBack)
        }
        Text("To ${m.summary.to}" + if (m.cc.isNotEmpty()) "\nCc ${m.cc}" else "", style = MaterialTheme.typography.bodySmall, color = Ink.third)
        Text(stamp(m.summary.received.toLong()), style = MaterialTheme.typography.labelSmall, color = Ink.third)
        if (inTrash) Banner("In the Trash on your mail server.", Ink.warn, Ink.warnBack)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (inTrash) {
                OutlinedButton(onClick = { model.restore(m.summary.id) }) { Text("Restore") }
                DeleteForGood { model.delete(m.summary.id) }
            } else {
                OutlinedButton(onClick = {
                    answer(Start(firstAddress(m.summary.from), re(m.summary.subject), quoted(m.summary.from, m.text)))
                }) { Text("Reply") }
                val all = others(listOf(m.summary.from, m.summary.to), own)
                val copies = others(listOf(m.cc), own).filter { it !in all }
                if (all.size + copies.size > 1) OutlinedButton(onClick = {
                    answer(Start(all.joinToString(", "), re(m.summary.subject), quoted(m.summary.from, m.text), cc = copies.joinToString(", ")))
                }) { Text("Reply all") }
                OutlinedButton(onClick = {
                    answer(Start("", fwd(m.summary.subject), forwarded(m.summary.from, m.summary.subject, m.text)))
                }) { Text("Forward") }
                OutlinedButton(onClick = { model.markUnread(m.summary.id) }) { Text("Mark unread") }
                OutlinedButton(onClick = { model.delete(m.summary.id) }) { Text("Delete") }
            }
        }
        HorizontalDivider(color = Ink.hairline)
        for (a in m.attachments) {
            TextButton(onClick = {
                model.attachment(a.blob, a.name, a.mime) { bytes -> saving = a.name to bytes; save.launch(a.name) }
            }) {
                Icon(Icons.Filled.AttachFile, null, Modifier.size(16.dp))
                Text(" ${a.name} (${size(a.size)}): save")
            }
        }
        Text(m.text, style = MaterialTheme.typography.bodyLarge)
    }
}

/** Delete for good, asked once more: it cannot be undone. */
@Composable
private fun DeleteForGood(delete: () -> Unit) {
    var asking by remember { mutableStateOf(false) }
    OutlinedButton(onClick = { asking = true }) { Text("Delete for good") }
    if (asking) AlertDialog(
        onDismissRequest = { asking = false },
        title = { Text("Delete for good?") },
        text = { Text("It cannot be put back.") },
        confirmButton = { TextButton(onClick = { asking = false; delete() }) { Text("Delete") } },
        dismissButton = { TextButton(onClick = { asking = false }) { Text("Cancel") } },
    )
}

/** The addresses in [lists] (comma separated, possibly with names), each once, less the account's own. */
private fun others(lists: List<String>, own: String?): List<String> {
    val seen = mutableListOf<String>()
    for (list in lists) for (part in list.split(',')) {
        val a = firstAddress(part)
        if (a.isEmpty() || (own != null && a.equals(own, true)) || seen.any { it.equals(a, true) }) continue
        seen.add(a)
    }
    return seen
}

@Composable
private fun ReadRadio(model: MailModel, folder: RadioFolder, m: RadioMessage, answer: (Start) -> Unit) {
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
    val own = model.account?.address
    Column(Modifier.fillMaxSize().background(Ink.white).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 16.dp).widthIn(max = 680.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(m.subject.ifEmpty { "(no subject)" }, style = MaterialTheme.typography.headlineSmall)
        when (folder) {
            RadioFolder.INBOX -> Banner("Came by radio, over FM, with no Internet on this side.", Ink.good, Ink.goodBack)
            RadioFolder.OUTBOX -> if (m.queuedAt != null) {
                Banner("Handed to ${m.queuedAt}, which passes it on. Changing it here changes nothing there.", Ink.warn, Ink.warnBack)
            } else {
                Banner("Waits in the radio's outbox: it goes at the next gateway or station call.", Ink.warn, Ink.warnBack)
            }
            RadioFolder.SENT -> Banner("Went by radio.", Ink.good, Ink.goodBack)
            RadioFolder.TRASH -> Banner("In the trash on this phone.", Ink.warn, Ink.warnBack)
        }
        Text("From ${m.from}", style = MaterialTheme.typography.titleSmall)
        Text("To ${m.to}", style = MaterialTheme.typography.bodySmall, color = Ink.third)
        if (m.date > 0UL) Text(stamp(m.date.toLong()), style = MaterialTheme.typography.labelSmall, color = Ink.third)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            when (folder) {
                RadioFolder.TRASH -> {
                    OutlinedButton(onClick = { model.restoreRadio(m) }) { Text("Restore") }
                    DeleteForGood { model.deleteRadio(folder, m) }
                }
                RadioFolder.OUTBOX -> {
                    if (m.queuedAt == null) OutlinedButton(onClick = {
                        model.radioFiles(m) { files ->
                            answer(Start(m.to, m.subject, if (m.form != null) m.note else m.text, attachments = files, replacing = Replacing.Radio(m.id), byRadio = true, form = m.form))
                        }
                    }) { Text("Edit") }
                    OutlinedButton(onClick = { model.deleteRadio(folder, m) }) { Text("Delete") }
                }
                else -> {
                    if (folder == RadioFolder.INBOX) {
                        OutlinedButton(onClick = { answer(Start(firstAddress(m.from), re(m.subject), quoted(m.from, m.text), byRadio = true)) }) { Text("Reply") }
                        val all = others(listOf(m.from, m.to), own)
                        if (all.size > 1) OutlinedButton(onClick = {
                            answer(Start(all.joinToString(", "), re(m.subject), quoted(m.from, m.text), byRadio = true))
                        }) { Text("Reply all") }
                    }
                    OutlinedButton(onClick = { answer(Start("", fwd(m.subject), forwarded(m.from, m.subject, m.text))) }) { Text("Forward") }
                    if (folder == RadioFolder.INBOX) OutlinedButton(onClick = { model.markRadioUnread(m) }) { Text("Mark unread") }
                    OutlinedButton(onClick = { model.deleteRadio(folder, m) }) { Text("Delete") }
                }
            }
        }
        HorizontalDivider(color = Ink.hairline)
        for ((i, f) in m.files.withIndex()) {
            TextButton(onClick = {
                model.radioFile(m.id, i) { bytes -> saving = bytes; save.launch(f.name) }
            }) {
                Icon(Icons.Filled.AttachFile, null, Modifier.size(16.dp))
                Text(" ${f.name} (${size(f.size)}): save")
            }
        }
        Text(m.text, style = MaterialTheme.typography.bodyLarge)
    }
}

internal fun size(bytes: ULong): String = when {
    bytes < 1024UL -> "$bytes B"
    bytes < 1024UL * 1024UL -> "${bytes / 1024UL} kB"
    else -> "%.1f MB".format(bytes.toDouble() / 1048576.0)
}

internal fun firstAddress(from: String): String =
    Regex("<([^>]+)>").find(from)?.groupValues?.get(1) ?: from.trim()

internal fun re(subject: String) = if (subject.startsWith("Re:", true)) subject else "Re: $subject"
internal fun fwd(subject: String) = if (subject.startsWith("Fwd:", true)) subject else "Fwd: $subject"
internal fun quoted(from: String, text: String) =
    "\n\n$from wrote:\n" + text.lines().joinToString("\n") { "> $it" }
internal fun forwarded(from: String, subject: String, text: String) =
    "\n\n---------- Forwarded message ----------\nFrom: $from\nSubject: $subject\n\n$text"

@Composable
private fun Write(model: MailModel, start: Start, done: () -> Unit) {
    val context = LocalContext.current
    var to by rememberSaveable(start) { mutableStateOf(start.to) }
    var cc by rememberSaveable(start) { mutableStateOf(start.cc) }
    var subject by rememberSaveable(start) { mutableStateOf(start.subject) }
    var text by rememberSaveable(start) { mutableStateOf(start.text) }
    var byRadio by rememberSaveable(start) { mutableStateOf(start.byRadio ?: (!model.online || !model.hasPassword)) }
    var winlink by rememberSaveable(start) { mutableStateOf(start.winlink) }
    val hasWinlink = model.winlinkAccount.callsign.isNotEmpty()
    val attached = remember(start) { mutableStateListOf<Attachment>().apply { addAll(start.attachments) } }
    val templates = remember { model.forms }
    var form by remember(start) {
        mutableStateOf(start.form?.let { f -> templates.find { it.fingerprint == f.template }?.let { FormState(it, f) } })
    }
    val problem = form?.let { model.formProblem(it.fill()) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        for (uri in uris) attachmentOf(context, uri)?.let { attached.add(it) } ?: run { model.said = "could not read that file" }
    }
    Column(
        Modifier.fillMaxSize().background(Ink.white).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 16.dp).widthIn(max = 680.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (hasWinlink || winlink) {
            Label("From")
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Pill(model.account?.address ?: "RadioPost", !winlink, { winlink = false })
                Pill("${model.winlinkAccount.callsign} (Winlink)", winlink, { winlink = true })
            }
        }
        AddressField("To", to, { to = it }, model)
        AddressField("Cc", cc, { cc = it }, model)
        OutlinedTextField(subject, { subject = it }, Modifier.fillMaxWidth(), label = { Text("Subject") }, singleLine = true)
        val f = form
        if (!winlink) {
            if (f == null) AddForm(templates) { form = FormState(it, null) }
            else FormEditor(f, problem) { form = null }
        }
        OutlinedTextField(
            text, { text = it }, Modifier.fillMaxWidth(),
            label = { Text(if (f == null) "Message" else "Note below the form") }, minLines = if (f == null) 8 else 3,
        )
        for ((i, a) in attached.withIndex()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Filled.AttachFile, null, Modifier.size(16.dp))
                Text(" ${a.name} (${size(a.bytes.size.toULong())})", Modifier.weight(1f))
                TextButton(onClick = { attached.removeAt(i) }) { Text("Remove") }
            }
        }
        TextButton(onClick = { pick.launch(arrayOf("*/*")) }) { Icon(Icons.Filled.AttachFile, null); Text(" Attach") }
        if (!winlink) {
            Label("Send by")
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Pill("Internet", !byRadio, { byRadio = false })
                Pill("Radio", byRadio, { byRadio = true })
            }
        }
        Text(
            when {
                winlink -> "To a Winlink user, write the callsign; to an email address, write it whole. " +
                    "It waits in the Winlink outbox and goes when you check Winlink mail."
                byRadio && attached.isNotEmpty() -> "By radio, attachments are slow: about 1 kB a second on FM at best."
                form != null && !byRadio -> "By Internet, the form goes as its text, with a map link for each position."
                byRadio -> "It waits in the radio's outbox and goes at the next gateway or station call."
                !model.online -> "No Internet now: it waits and goes at the next check."
                else -> "It goes now through your post office."
            },
            style = MaterialTheme.typography.bodySmall, color = Ink.third,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = {
                val d = Draft(to, cc, subject, text, attached.toList(), form?.fill())
                when {
                    winlink -> model.sendWinlink(addresses(to), addresses(cc), subject, text, attached.toList()) { done() }
                    byRadio -> model.sendByRadio(d, start.replacing) { done() }
                    else -> model.send(d, start.replacing) { done() }
                }
            }, enabled = to.isNotBlank() && !model.busy && (winlink || (problem == null && (byRadio || model.hasPassword)))) {
                Icon(Icons.AutoMirrored.Filled.Send, null); Text(" Send")
            }
            if (!winlink) OutlinedButton(onClick = {
                model.saveDraft(Draft(to, cc, subject, text, attached.toList(), form?.fill()), byRadio, start.replacing) { done() }
            }, enabled = !model.busy && (to.isNotBlank() || subject.isNotBlank() || text.isNotBlank() || attached.isNotEmpty() || form != null)) {
                Text("Save draft")
            }
            TextButton(onClick = done) { Text(if (start.replacing is Replacing.Kept) "Close" else "Discard") }
        }
    }
}

/** A To or Cc box that offers addresses from the list as the last one is typed. */
@Composable
private fun AddressField(label: String, value: String, change: (String) -> Unit, model: MailModel) {
    val typing = value.substringAfterLast(',').trim()
    // a group offers its members together, written out, so the message names each of them
    val offered: List<Pair<String, String>> = if (typing.length < 2) emptyList() else (
        model.groups.filter { it.name.contains(typing, true) }.map { g ->
            "${g.name} (group of ${g.members.size})" to g.members.filter { !value.contains(it, true) }.joinToString(", ")
        } + model.addresses.filter {
            (it.address.contains(typing, true) || (it.name?.contains(typing, true) ?: false)) && !value.contains(it.address, true)
        }.map { it.written to it.written }
    ).filter { it.second.isNotEmpty() }.take(6)
    var shown by remember { mutableStateOf(true) }
    Column {
        OutlinedTextField(
            value, { change(it); shown = true }, Modifier.fillMaxWidth(), label = { Text(label) }, singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
        )
        DropdownMenu(expanded = shown && offered.isNotEmpty(), onDismissRequest = { shown = false }) {
            for ((shownAs, put) in offered) DropdownMenuItem(text = { Text(shownAs) }, onClick = {
                val before = value.substringBeforeLast(',', "").trim()
                change((if (before.isEmpty()) "" else "$before, ") + put + ", ")
                shown = false
            })
        }
    }
}

private fun attachmentOf(context: Context, uri: Uri): Attachment? = try {
    val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
        if (it.moveToFirst()) it.getString(0) else null
    } ?: "attachment"
    val mime = context.contentResolver.getType(uri) ?: "application/octet-stream"
    val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: return null
    Attachment(name, mime, bytes)
} catch (e: Exception) {
    null
}

private val RADIOS = listOf("FT5D", "ID-52", AudioWatch.K1_RADIO, "Other")

@Composable
private fun AccountScreen(model: MailModel) {
    val a = model.account ?: return
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences("radio", Context.MODE_PRIVATE) }
    var forgetting by remember { mutableStateOf(false) }
    var grid by remember { mutableStateOf(Where.grid(context)) }
    var whereSaid by remember { mutableStateOf<String?>(null) }
    var radioName by remember { mutableStateOf(AudioWatch.radioName) }
    var air by remember { mutableStateOf(Setup.air(context)) }
    var rangeTick by remember { mutableStateOf(0) }
    // A report being prepared: true for a problem, false for an idea, and the facts it carries.
    var reporting by remember { mutableStateOf<Boolean?>(null) }
    var reportFacts by remember { mutableStateOf("") }
    val locate = {
        whereSaid = "asking the GPS…"
        Where.locate(context) { why -> whereSaid = why; grid = Where.grid(context) }
    }
    val askLocation = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { got ->
        if (got.values.any { it }) locate() else whereSaid = "without the location permission, type your grid square"
    }
    LaunchedEffect(Where.fix) { grid = Where.grid(context) }
    val s1: @Composable () -> Unit = {
        Panel("You") {
            Text(a.address ?: "", style = MaterialTheme.typography.titleMedium)
            Line("Callsign", a.operator ?: "?", mono = true)
            Line("Post office", a.postOffice ?: "?")
            a.expires?.let { Line("Credential", "valid to ${stamp(it.toLong())} (${a.daysLeft ?: 0UL} days)") }
            Line("Mail password", if (model.hasPassword) "kept, encrypted" else "not given: radio mail only")
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = { model.renew() }, enabled = !model.busy) { Text("Renew") }
                if (model.hasPassword) TextButton(onClick = { forgetting = true }) { Text("Forget the mail password") }
                else TextButton(onClick = { model.radioOnly = false }) { Text("Sign in to mail") }
            }
        }
    }
    val s2: @Composable () -> Unit = {
        Panel("Where you are") {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    grid, { grid = it.trim().take(6) }, Modifier.width(150.dp), label = { Text("Grid square") }, singleLine = true,
                    textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = Mono),
                )
                OutlinedButton(onClick = {
                    if (Regex("^[A-Ra-r]{2}[0-9]{2}([A-Xa-x]{2})?$").matches(grid)) {
                        val g = grid.take(2).uppercase() + grid.drop(2).take(2) + grid.drop(4).lowercase()
                        grid = g; Where.keepGrid(context, g); whereSaid = "kept"
                    } else whereSaid = "a grid square is like EM73 or EM73ts"
                }) { Text("Keep") }
            }
            Button(onClick = {
                val fine = Manifest.permission.ACCESS_FINE_LOCATION
                if (ContextCompat.checkSelfPermission(context, fine) == PackageManager.PERMISSION_GRANTED) locate()
                else askLocation.launch(arrayOf(fine, Manifest.permission.ACCESS_COARSE_LOCATION))
            }, enabled = !Where.locating) { Text(if (Where.locating) "Finding you…" else "Use GPS") }
            Where.fix?.let {
                Text(
                    "Fix %s%s. Gateways are ranked from it for 10 minutes, then from the grid square.".format(
                        ago(it.at), it.metres?.let { m -> ", within %.0f m".format(m) } ?: "",
                    ),
                    style = MaterialTheme.typography.bodySmall, color = Ink.third,
                )
            }
            whereSaid?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = Ink.action) }
            Text(
                "The tablet asks for its position only when you press Use GPS. The grid square goes in the station's beacon; " +
                    "APRS beacons send what you choose on the Radio tab.",
                style = MaterialTheme.typography.bodySmall, color = Ink.third,
            )
        }
    }
    val s3: @Composable () -> Unit = {
        Panel("Gateway list") {
            Line("Gateways kept", "${a.gateways}")
            OutlinedButton(onClick = { model.refreshGateways() }, enabled = !model.busy && model.online) { Text("Refresh gateways") }
            if (!model.online) Text("Needs the Internet.", style = MaterialTheme.typography.bodySmall, color = Ink.third)
        }
    }
    val s4: @Composable () -> Unit = {
        Panel("Station") {
            Line("Interface", Station.interfaceLine)
            Line("Modem", if (air == "hf") "Aether HF, built in" else "Aether FM, built in")
            Label("Air")
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Pill("FM", air == "fm", { air = "fm"; Setup.put(context, "air", "fm") })
                Pill("HF", air == "hf", { air = "hf"; Setup.put(context, "air", "hf") })
            }
            if (air == "hf") HfSetup()
            if (Station.radio?.running() == true) Text(
                "A change takes effect when the station starts again.",
                style = MaterialTheme.typography.bodySmall, color = Ink.third,
            )
            if (air == "fm") Label("Radio")
            if (air == "fm") Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (r in RADIOS) Pill(r, radioName == r, {
                    radioName = r
                    prefs.edit().putString("radio_name", r).apply()
                    AudioWatch.loadRange(context)
                    rangeTick++
                })
            }
            if (air == "fm" && radioName == AudioWatch.K1_RADIO) Text(
                "Keep this radio's squelch open (squelch 0). Closed, it mutes the start of every answer and sessions fail; Aether squelches by the hiss itself.",
                style = MaterialTheme.typography.bodySmall, color = Ink.warn,
            )
            if (air == "fm") key(rangeTick, Live.exchangeNote) {
                Text(
                    "Hiss range for the %s: %.0f to %.0f dBFS, %s.".format(
                        AudioWatch.radioName, AudioWatch.hissLow, AudioWatch.hissHigh,
                        if (AudioWatch.learnedFrom == 0) "a first guess until an exchange after Level by ear"
                        else "learned from ${AudioWatch.learnedFrom} exchange${if (AudioWatch.learnedFrom == 1) "" else "s"}" +
                            (AudioWatch.gapDb?.let { g -> " (frames %+.0f dB from the hiss)".format(g) } ?: ""),
                    ),
                    style = MaterialTheme.typography.bodySmall, color = Ink.second,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (AudioWatch.learnedFrom > 0) TextButton(onClick = { AudioWatch.forget(context); rangeTick++ }) { Text("Forget what was learned") }
                TextButton(onClick = { context.startActivity(Intent(context, RadioTestActivity::class.java)) }) { Text("Radio test") }
            }
        }
    }
    val s5: @Composable () -> Unit = {
        Panel("Waiting to go by Internet (${model.waiting.size})") {
            if (model.waiting.isEmpty()) Text("Nothing.", color = Ink.second)
            for ((i, d) in model.waiting.withIndex()) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("To ${d.to}: ${d.subject}", Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    TextButton(onClick = { model.dropWaiting(i) }) { Text("Delete") }
                }
            }
        }
    }
    val s6: @Composable () -> Unit = {
        Panel("App") {
            val version = remember {
                runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull() ?: "?"
            }
            Line("Version", version)
            Updater.offer?.let { o ->
                Banner("RadioPost ${o.name} is ready${if (o.notes.isNotEmpty()) ": ${o.notes}" else ""}", Ink.action, Ink.actionBack)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val scope = rememberCoroutineScope()
                if (Updater.offer != null) Button(onClick = {
                    scope.launch(Dispatchers.IO) { Updater.install(context) }
                }, enabled = !Updater.busy) { Text("Install ${Updater.offer?.name}") }
                OutlinedButton(onClick = {
                    scope.launch(Dispatchers.IO) { Updater.check(context, true) }
                }, enabled = !Updater.busy) { Text("Check for updates") }
            }
            Updater.said?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = Ink.second) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = {
                    reportFacts = Issue.facts(version, a.operator, a.postOffice, air, radioName); reporting = true
                }) { Text("Report a problem") }
                TextButton(onClick = {
                    reportFacts = Issue.facts(version, a.operator, a.postOffice, air, radioName); reporting = false
                }) { Text("Suggest a feature") }
            }
            Text(
                "Type: IBM Plex, under the SIL Open Font License 1.1. RadioPost and Aether: MIT or Apache-2.0.",
                style = MaterialTheme.typography.bodySmall, color = Ink.third,
            )
        }
    }
    val s7: @Composable () -> Unit = { AddressBook(model) }
    val s8: @Composable () -> Unit = { WinlinkPanel(model) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val groups = when (columnsFor(maxWidth)) {
            1 -> listOf(listOf(s1, s7, s8, s2, s3, s4, s5, s6))
            2 -> listOf(listOf(s1, s2, s3, s5), listOf(s7, s8, s4, s6))
            else -> listOf(listOf(s1, s2, s3), listOf(s7, s8, s5), listOf(s4, s6))
        }
        Columns(
            groups,
            Modifier.fillMaxSize().background(Ink.page).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 16.dp),
        )
    }
    reporting?.let { bug ->
        AlertDialog(
            onDismissRequest = { reporting = null },
            title = { Text(if (bug) "Report a problem" else "Suggest a feature") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "This opens RadioPost's ${if (bug) "bug report" else "feature request"} form on GitHub with the lines below. " +
                            "Edit or delete any of them. Nothing goes until you submit the form there, and what you submit is public.",
                        style = MaterialTheme.typography.bodySmall, color = Ink.second,
                    )
                    OutlinedTextField(
                        reportFacts, { reportFacts = it }, Modifier.fillMaxWidth(), label = { Text("Sent with the report") },
                        textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = Mono), minLines = 4,
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    reporting = null
                    runCatching { Issue.open(context, bug, reportFacts) }
                }) { Text("Open on GitHub") }
            },
            dismissButton = { TextButton(onClick = { reporting = null }) { Text("Cancel") } },
        )
    }
    if (forgetting) AlertDialog(
        onDismissRequest = { forgetting = false },
        title = { Text("Forget the mail password?") },
        text = { Text("The tablet forgets the password and the mail it kept. The account stays joined, and radio mail goes on.") },
        confirmButton = { TextButton(onClick = { forgetting = false; model.forgetPassword() }) { Text("Forget") } },
        dismissButton = { TextButton(onClick = { forgetting = false }) { Text("Cancel") } },
    )
}

/**
 * The address book: the addresses written to or added, and groups that write to several at once.
 * A contacts file (vCard or CSV) from another program adds to it.
 */
@Composable
private fun AddressBook(model: MailModel) {
    val context = LocalContext.current
    var typed by remember { mutableStateOf("") }
    var filter by remember { mutableStateOf("") }
    var all by remember { mutableStateOf(false) }
    var group by remember { mutableStateOf<Pair<String?, String>?>(null) }
    var groupName by remember { mutableStateOf("") }
    val import = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) runCatching {
            context.contentResolver.openInputStream(uri)?.use { it.readBytes().toString(Charsets.UTF_8) }
        }.getOrNull()?.let { model.importContacts(it) } ?: run { if (uri != null) model.said = "could not read that file" }
    }
    Panel("Address book (${model.addresses.size})") {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                typed, { typed = it }, Modifier.weight(1f), label = { Text("Add: Name <address>") }, singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
            )
            OutlinedButton(onClick = { model.addAddress(typed); typed = "" }, enabled = typed.contains('@') && !model.busy) { Text("Add") }
        }
        if (model.addresses.size > 8) OutlinedTextField(
            filter, { filter = it }, Modifier.fillMaxWidth(), placeholder = { Text("Find in the book") }, singleLine = true,
            leadingIcon = { Icon(Icons.Filled.Search, null) },
        )
        val shown = model.addresses.filter {
            filter.isBlank() || it.address.contains(filter, true) || (it.name?.contains(filter, true) ?: false)
        }
        if (model.addresses.isEmpty()) Text("Empty. Addresses you write to are added by themselves.", color = Ink.second)
        for (a in if (all || filter.isNotBlank()) shown else shown.take(12)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    a.name?.let { Text(it, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis) }
                    Text(a.address, style = MaterialTheme.typography.bodySmall.copy(fontFamily = Mono), color = Ink.second, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                TextButton(onClick = { model.removeAddress(a.address) }) { Text("Remove") }
            }
            HorizontalDivider(color = Ink.hairline)
        }
        if (!all && filter.isBlank() && shown.size > 12) TextButton(onClick = { all = true }) { Text("Show all ${shown.size}") }
        Label("Groups")
        if (model.groups.isEmpty()) Text("None. A group writes to all its members by its name in To or Cc.", style = MaterialTheme.typography.bodySmall, color = Ink.second)
        for (g in model.groups) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(g.name, style = MaterialTheme.typography.bodyMedium)
                    Text(g.members.joinToString(", "), style = MaterialTheme.typography.bodySmall, color = Ink.second, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
                TextButton(onClick = { groupName = g.name; group = g.name to g.members.joinToString(", ") }) { Text("Edit") }
                TextButton(onClick = { model.removeGroup(g.name) }) { Text("Remove") }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { groupName = ""; group = null to "" }) { Text("New group") }
            TextButton(onClick = { import.launch(arrayOf("text/vcard", "text/x-vcard", "text/csv", "text/comma-separated-values", "text/plain")) }) {
                Text("Import contacts")
            }
        }
        Text("Import reads a vCard (.vcf) or CSV file exported from another address book.", style = MaterialTheme.typography.bodySmall, color = Ink.third)
    }
    group?.let { (was, members) ->
        var list by remember(was) { mutableStateOf(members) }
        AlertDialog(
            onDismissRequest = { group = null },
            title = { Text(if (was == null) "New group" else "Edit group") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(groupName, { groupName = it }, Modifier.fillMaxWidth(), label = { Text("Name") }, singleLine = true)
                    AddressField("Members", list, { list = it }, model)
                }
            },
            confirmButton = {
                TextButton(onClick = { model.saveGroup(was, groupName.trim(), list) { group = null } }, enabled = groupName.isNotBlank() && list.contains('@')) { Text("Keep") }
            },
            dismissButton = { TextButton(onClick = { group = null }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun WriteButton(onClick: () -> Unit) {
    ExtendedFloatingActionButton(
        onClick = onClick,
        containerColor = Ink.action, contentColor = Ink.onAction, shape = RoundedCornerShape(2.dp),
        icon = { Icon(Icons.Filled.Edit, null) }, text = { Text("Write") },
    )
}
