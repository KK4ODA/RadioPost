// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.mail

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.radiopost_android.WinlinkReport
import uniffi.radiopost_android.Account
import uniffi.radiopost_android.Address
import uniffi.radiopost_android.AddressGroup
import uniffi.radiopost_android.Attachment
import uniffi.radiopost_android.Draft
import uniffi.radiopost_android.Folder
import uniffi.radiopost_android.Opened
import uniffi.radiopost_android.Phone
import uniffi.radiopost_android.PhoneException
import uniffi.radiopost_android.RadioFolder
import uniffi.radiopost_android.RadioMessage
import uniffi.radiopost_android.SavedDraft
import uniffi.radiopost_android.Summary
import uniffi.radiopost_android.Winlink
import uniffi.radiopost_android.WinlinkAccount
import uniffi.radiopost_android.WinlinkException
import uniffi.radiopost_android.WinlinkFile
import uniffi.radiopost_android.WinlinkMessage
import uniffi.radiopost_android.WinlinkSummary
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import kotlinx.coroutines.delay
import org.radiopost.radio.Station

/** An outbox message being edited, which the edited one replaces. */
sealed interface Replacing {
    data class Internet(val index: Int) : Replacing
    data class Radio(val id: String) : Replacing
    /** A draft kept on this phone, by its name there. */
    data class Kept(val id: String) : Replacing
}

/** What the screens show, and every call into the Rust core, run off the main thread. */
class MailModel(app: Application) : AndroidViewModel(app) {
    private val phone = Phone(app.filesDir.resolve("home").path)
    private val secrets = Secrets(app)

    var account by mutableStateOf<Account?>(null); private set
    var hasPassword by mutableStateOf(secrets.password() != null); private set
    var inbox by mutableStateOf<List<Summary>>(emptyList()); private set
    var sent by mutableStateOf<List<Summary>>(emptyList()); private set
    /** The mail server's Trash. */
    var trash by mutableStateOf<List<Summary>>(emptyList()); private set
    var opened by mutableStateOf<Opened?>(null); private set
    var waiting by mutableStateOf<List<Draft>>(emptyList()); private set
    var addresses by mutableStateOf<List<Address>>(emptyList()); private set
    /** The address book's groups. */
    var groups by mutableStateOf<List<AddressGroup>>(emptyList()); private set
    /** Drafts kept on this phone, newest first. */
    var drafts by mutableStateOf<List<SavedDraft>>(emptyList()); private set
    /** What a search found, or null when no search is shown. */
    var found by mutableStateOf<Found?>(null); private set
    var busy by mutableStateOf(false); private set
    /** The last thing to tell the user: a result or what went wrong. */
    var said by mutableStateOf<String?>(null)
    /** When the lists were last fetched from the mail server (seconds), 0 never. */
    var checked by mutableStateOf(0UL); private set
    /** The radio's own folders: mail carried over FM. */
    var radioInbox by mutableStateOf<List<RadioMessage>>(emptyList()); private set
    var radioOutbox by mutableStateOf<List<RadioMessage>>(emptyList()); private set
    var radioSent by mutableStateOf<List<RadioMessage>>(emptyList()); private set
    var radioTrash by mutableStateOf<List<RadioMessage>>(emptyList()); private set
    /** A radio message opened. */
    var openedRadio by mutableStateOf<Pair<RadioFolder, RadioMessage>?>(null)
    /** Whether the tablet reaches the Internet now (a network Android has checked). */
    var online by mutableStateOf(true); private set
    /** The operator chose to go on without the mail password: the radio's mail only. */
    var radioOnly by mutableStateOf(false)

    // Winlink: an account and mailbox of their own, apart from RadioPost's (design D58).
    private val winlink = Winlink(app.filesDir.resolve("home").path)
    private val winlinkSecrets = Secrets(app, "winlink-password")
    private val version = runCatching { app.packageManager.getPackageInfo(app.packageName, 0).versionName }.getOrNull() ?: "0"
    var winlinkAccount by mutableStateOf(WinlinkAccount("", "", null, null)); private set
    var hasWinlinkPassword by mutableStateOf(winlinkSecrets.password() != null); private set
    /** Each Winlink folder's messages, by its name (`in`, `out`, `sent`, `archive`). */
    var winlinkLists by mutableStateOf<Map<String, List<WinlinkSummary>>>(emptyMap()); private set
    /** A Winlink message opened, with its folder. */
    var winlinkOpened by mutableStateOf<Pair<String, WinlinkMessage>?>(null); private set
    /** What a Winlink check under way is doing; empty when none is. */
    var winlinkProgress by mutableStateOf(""); private set
    /** Winlink messages in the inbox not yet opened. */
    val winlinkUnread: Int get() = winlinkLists["in"]?.count { !it.read } ?: 0
    /** A password Winlink just gave a new account, shown once. */
    var winlinkNewPassword by mutableStateOf<String?>(null)

    init {
        val cm = app.getSystemService(ConnectivityManager::class.java)
        online = cm.getNetworkCapabilities(cm.activeNetwork)
            ?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true
        cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
                online = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
            }
            override fun onLost(network: Network) { online = false }
        })
        viewModelScope.launch {
            while (true) { refreshRadio(); delay(5_000) }
        }
        refreshLocal()
        launchWork(quiet = true) { refreshWinlink() }
        launchWork(quiet = true) {
            phone.renewIfDue()?.let { said = it }
            if (account?.enrolled == true && hasPassword) fetchLists()
        }
    }

    private fun refreshLocal() {
        viewModelScope.launch {
            val a = io { phone.account() }
            val lists = if (a.enrolled) io { Triple(phone.list(Folder.INBOX, null), phone.list(Folder.SENT, null), phone.list(Folder.TRASH, null)) } else null
            val w = io { phone.waiting() }
            val book = io { phone.addresses() }
            val g = io { phone.groups() }
            val d = io { phone.drafts() }
            val c = io { phone.checked() }
            // the screen tests' sample mail stands in for this phone's
            if (org.radiopost.radio.Live.sample) return@launch
            account = a
            lists?.let { (i, s, t) -> inbox = i; sent = s; trash = t }
            waiting = w; addresses = book; groups = g; drafts = d; checked = c
        }
    }

    fun enroll(grant: String) = launchWork {
        said = phone.enroll(grant)
        account = phone.account()
    }

    fun setUpMail(password: String) = launchWork {
        said = phone.setUpMail(password)
        secrets.keep(password)
        hasPassword = true
        account = phone.account()
        fetchLists()
    }

    fun check() = launchWork { fetchLists() }

    private suspend fun fetchLists() {
        val pw = secrets.password()
        inbox = io { phone.list(Folder.INBOX, pw) }
        sent = io { phone.list(Folder.SENT, pw) }
        trash = io { runCatching { phone.list(Folder.TRASH, pw) }.getOrDefault(trash) }
        waiting = io { phone.waiting() }
        checked = io { phone.checked() }
        account = io { phone.account() }
    }

    fun open(id: String) {
        opened = null
        launchWork {
            opened = phone.open(id, secrets.password())
            inbox = phone.list(Folder.INBOX, null)
        }
    }

    fun close() {
        opened = null
        openedRadio = null
        winlinkOpened = null
    }

    suspend fun refreshRadio() {
        if (org.radiopost.radio.Live.sample) return
        val radio = Station.radioOf(getApplication())
        radioInbox = io { runCatching { radio.folder(RadioFolder.INBOX) }.getOrDefault(emptyList()) }
        radioOutbox = io { runCatching { radio.folder(RadioFolder.OUTBOX) }.getOrDefault(emptyList()) }
        radioSent = io { runCatching { radio.folder(RadioFolder.SENT) }.getOrDefault(emptyList()) }
        radioTrash = io { runCatching { radio.folder(RadioFolder.TRASH) }.getOrDefault(emptyList()) }
        openedRadio?.let { (f, m) ->
            val now = when (f) {
                RadioFolder.INBOX -> radioInbox; RadioFolder.OUTBOX -> radioOutbox
                RadioFolder.SENT -> radioSent; RadioFolder.TRASH -> radioTrash
            }.firstOrNull { it.id == m.id }
            if (now != null && now != m) openedRadio = f to now
        }
    }

    /** Opens a radio message, and marks it read on this phone. */
    fun openRadio(folder: RadioFolder, m: RadioMessage) {
        opened = null
        openedRadio = folder to m
        if (!m.seen) launchWork(quiet = true) {
            Station.radioOf(getApplication()).setSeen(m.id, true)
            refreshRadio()
        }
    }

    /** Needs the mail password and the Internet; says why not otherwise. */
    private fun online(): String? {
        val pw = secrets.password()
        if (pw == null) { said = "sign in to your mail first"; return null }
        if (!online) { said = "no Internet: Internet mail is deleted or changed on the mail server, so it waits for the Internet"; return null }
        return pw
    }

    /** Deletes an Internet message: to the Trash, or for good when it is in the Trash. */
    fun delete(id: String) {
        val pw = online() ?: return
        launchWork {
            said = phone.delete(id, pw)
            if (opened?.summary?.id == id) opened = null
            inbox = phone.list(Folder.INBOX, null); sent = phone.list(Folder.SENT, null); trash = phone.list(Folder.TRASH, null)
        }
    }

    fun restore(id: String) {
        val pw = online() ?: return
        launchWork {
            said = phone.restore(id, pw)
            if (opened?.summary?.id == id) opened = null
            inbox = phone.list(Folder.INBOX, null); sent = phone.list(Folder.SENT, null); trash = phone.list(Folder.TRASH, null)
        }
    }

    /** Marks an Internet message unread, and closes it. */
    fun markUnread(id: String) {
        val pw = online() ?: return
        launchWork {
            phone.setSeen(id, false, pw)
            opened = null
            inbox = phone.list(Folder.INBOX, null)
        }
    }

    /** Deletes a radio message on this phone: to the trash, or for good from the trash. */
    fun deleteRadio(folder: RadioFolder, m: RadioMessage) = launchWork {
        val radio = Station.radioOf(getApplication())
        if (folder == RadioFolder.TRASH) { radio.purge(m.was, m.id); said = "deleted for good" }
        else {
            radio.delete(folder, m.id)
            said = if (m.queuedAt != null) "moved to the trash on this phone; ${m.queuedAt} still passes it on" else "moved to the trash"
        }
        if (openedRadio?.second?.id == m.id) openedRadio = null
        refreshRadio()
    }

    fun restoreRadio(m: RadioMessage) = launchWork {
        Station.radioOf(getApplication()).restore(m.was, m.id)
        said = "put back"
        if (openedRadio?.second?.id == m.id) openedRadio = null
        refreshRadio()
    }

    fun markRadioUnread(m: RadioMessage) = launchWork {
        Station.radioOf(getApplication()).setSeen(m.id, false)
        openedRadio = null
        refreshRadio()
    }

    /** Empties both trashes: the mail server's (with the Internet) and the radio's. */
    fun emptyTrash() = launchWork {
        var n = Station.radioOf(getApplication()).emptyTrash().toInt()
        val pw = secrets.password()
        val left = trash.isNotEmpty() && (pw == null || !online)
        if (pw != null && online && trash.isNotEmpty()) n += phone.emptyTrash(pw).toInt()
        said = "$n deleted for good" + if (left) "; the Internet messages stay in the Trash until the Internet answers" else ""
        opened = null; openedRadio = null
        trash = phone.list(Folder.TRASH, null)
        refreshRadio()
    }

    /** A radio message's file, handed to [then] on the main thread. */
    fun radioFile(id: String, index: Int, then: (ByteArray) -> Unit) = launchWork {
        val bytes = Station.radioOf(getApplication()).file(id, index.toUInt())
        withContext(Dispatchers.Main) { then(bytes) }
    }

    /** Every file of a radio message, read for editing it, handed to [then] on the main thread. */
    fun radioFiles(m: RadioMessage, then: (List<Attachment>) -> Unit) = launchWork {
        val radio = Station.radioOf(getApplication())
        val files = m.files.mapIndexed { i, f -> Attachment(f.name, f.mime, radio.file(m.id, i.toUInt())) }
        withContext(Dispatchers.Main) { then(files) }
    }

    /** Sends an APRS message over the radio (which must be on 144.390 MHz). */
    fun aprsSend(to: String, text: String, done: () -> Unit) = launchWork {
        Station.radioOf(getApplication()).aprsSend(to, text)
        said = "APRS message to ${to.uppercase()} sent: it goes again until acknowledged"
        withContext(Dispatchers.Main) { done() }
    }

    /** An attachment's bytes, handed to [then] on the main thread. */
    fun attachment(blob: String, name: String, mime: String, then: (ByteArray) -> Unit) {
        val pw = secrets.password() ?: run { said = "sign in to your mail first"; return }
        launchWork {
            val bytes = phone.attachment(blob, name, mime, pw)
            withContext(Dispatchers.Main) { then(bytes) }
        }
    }

    /**
     * Sends [draft]. [replacing] is an outbox message it was edited from, which goes once the new
     * one is sent or kept: an index of the Internet outbox, or a radio outbox message's ID.
     */
    fun send(draft: Draft, replacing: Replacing? = null, done: () -> Unit) = launchWork {
        said = phone.send(draft, secrets.password())
        dropReplaced(replacing)
        waiting = phone.waiting()
        addresses = phone.addresses()
        account = phone.account()
        withContext(Dispatchers.Main) { done() }
        if (secrets.password() != null) sent = phone.list(Folder.SENT, null)
    }

    /** The forms the phone holds, for the composer's **Add a form**. */
    val forms: List<uniffi.radiopost_android.FormTemplate> by lazy { Station.radioOf(getApplication()).forms() }

    /** Why a form is not ready to go, or null. */
    fun formProblem(fill: uniffi.radiopost_android.FormFill): String? =
        runCatching { Station.radioOf(getApplication()).formProblem(fill) }.getOrElse { it.message }

    /** Puts the message in the radio's outbox: it goes at the next gateway or P2P call over FM. */
    fun sendByRadio(draft: Draft, replacing: Replacing? = null, done: () -> Unit) = launchWork {
        val radio = Station.radioOf(getApplication())
        if (replacing is Replacing.Radio) {
            radio.replace(replacing.id, draft)
            said = "changed in the radio's outbox"
        } else {
            radio.queue(draft)
            dropReplaced(replacing)
            said = "in the radio's outbox: it goes at the next call on the Radio tab"
        }
        addresses = phone.addresses()
        refreshRadio()
        withContext(Dispatchers.Main) { done() }
    }

    private suspend fun dropReplaced(replacing: Replacing?) {
        when (replacing) {
            is Replacing.Internet -> { phone.dropWaiting(replacing.index.toUInt()); waiting = phone.waiting() }
            is Replacing.Radio -> { Station.radioOf(getApplication()).delete(RadioFolder.OUTBOX, replacing.id); refreshRadio() }
            is Replacing.Kept -> { phone.dropDraft(replacing.id); drafts = phone.drafts() }
            null -> {}
        }
    }

    fun dropWaiting(index: Int) = launchWork {
        phone.dropWaiting(index.toUInt())
        waiting = phone.waiting()
        account = phone.account()
    }

    fun refreshGateways() = launchWork {
        said = "${phone.refreshGateways()} gateways kept for the radio"
        account = phone.account()
    }

    fun renew() = launchWork {
        said = phone.renewIfDue() ?: "not due yet: it renews in its last month"
        account = phone.account()
    }

    /** Fetches the next older messages of an Internet folder from the mail server. */
    fun more(folder: Folder) {
        val pw = online() ?: return
        launchWork {
            val list = phone.more(folder, pw)
            when (folder) {
                Folder.INBOX -> inbox = list
                Folder.SENT -> sent = list
                Folder.TRASH -> trash = list
            }
        }
    }

    /**
     * Searches the mail: the whole mail server with the Internet and the password, else what this
     * phone keeps; and the radio's folders on this phone.
     */
    fun search(text: String) {
        val q = text.trim()
        if (q.isEmpty()) { found = null; return }
        val pw = secrets.password()
        val server = pw != null && online
        launchWork {
            val mail = if (account?.enrolled == true) phone.search(q, if (server) pw else null) else emptyList()
            val radio = listOf(
                RadioFolder.INBOX to radioInbox, RadioFolder.OUTBOX to radioOutbox,
                RadioFolder.SENT to radioSent, RadioFolder.TRASH to radioTrash,
            ).flatMap { (f, list) -> list.filter { radioMatches(it, q) }.map { f to it } }
            found = Found(q, mail, radio, server)
        }
    }

    fun closeSearch() { found = null }

    fun addAddress(typed: String) = launchWork {
        addresses = phone.addAddress(typed)
        said = "added"
    }

    fun removeAddress(address: String) = launchWork { addresses = phone.removeAddress(address) }

    fun saveGroup(was: String?, name: String, members: String, done: () -> Unit) = launchWork {
        groups = phone.saveGroup(was, name, members)
        addresses = phone.addresses()
        withContext(Dispatchers.Main) { done() }
    }

    fun removeGroup(name: String) = launchWork { groups = phone.removeGroup(name) }

    /** Reads a contacts file (vCard or CSV) into the address book. */
    fun importContacts(text: String) = launchWork {
        said = phone.importContacts(text)
        addresses = phone.addresses()
        groups = phone.groups()
    }

    /**
     * Keeps what is written as a draft on this phone. An outbox message being edited ([replacing])
     * leaves the outbox for Drafts; a draft being edited is kept under its own name.
     */
    fun saveDraft(draft: Draft, byRadio: Boolean, replacing: Replacing?, done: () -> Unit) = launchWork {
        phone.saveDraft((replacing as? Replacing.Kept)?.id, draft, byRadio)
        if (replacing !is Replacing.Kept && replacing != null) {
            dropReplaced(replacing)
            said = "kept in Drafts on this phone, out of the outbox"
        } else said = "kept in Drafts on this phone"
        drafts = phone.drafts()
        withContext(Dispatchers.Main) { done() }
    }

    fun dropDraft(id: String) = launchWork {
        phone.dropDraft(id)
        drafts = phone.drafts()
    }

    fun forgetPassword() {
        secrets.forget()
        hasPassword = false
        launchWork { phone.forgetMail(); account = phone.account() }
    }

    private suspend fun refreshWinlink() {
        val a = io { winlink.account() }
        val lists = if (a.callsign.isEmpty()) emptyMap()
        else io { listOf("in", "out", "sent", "archive").associateWith { f -> runCatching { winlink.list(f) }.getOrDefault(emptyList()) } }
        if (org.radiopost.radio.Live.sample) return
        winlinkAccount = a
        winlinkLists = lists
    }

    /** Sets the Winlink callsign, grid square and, when typed, the password. */
    fun setWinlink(callsign: String, locator: String, password: String?) = launchWork {
        winlinkAccount = winlink.setAccount(callsign, locator)
        if (password != null) {
            if (password.isEmpty()) winlinkSecrets.forget() else winlinkSecrets.keep(password)
            hasWinlinkPassword = password.isNotEmpty()
        }
        refreshWinlink()
        said = "Winlink account kept"
    }

    private val packetPrefs = app.getSharedPreferences("winlink-packet", android.content.Context.MODE_PRIVATE)
    /** The RMS Packet gateway a packet check calls, and the digipeaters it goes through. */
    var packetGateway by mutableStateOf(packetPrefs.getString("gateway", "WD5EMA-10") ?: "WD5EMA-10"); private set
    var packetVia by mutableStateOf(packetPrefs.getString("via", "") ?: ""); private set

    fun setPacketRoute(gateway: String, via: String) {
        packetGateway = gateway.trim().uppercase()
        packetVia = via.trim().uppercase()
        packetPrefs.edit().putString("gateway", packetGateway).putString("via", packetVia).apply()
    }

    /**
     * Whether Internet checks go to Winlink's test server (cms-z), which takes programs not yet on
     * Winlink's list. Mail there does not reach the Winlink network.
     */
    var winlinkTestServer by mutableStateOf(packetPrefs.getBoolean("test_server", false)); private set

    fun useWinlinkTestServer(on: Boolean) {
        winlinkTestServer = on
        packetPrefs.edit().putBoolean("test_server", on).apply()
    }

    /** Sends the Winlink outbox and fetches new Winlink mail over the Internet. */
    fun checkWinlink(locator: String) {
        val test = winlinkTestServer
        checkWinlinkBy(locator, if (test) "Connecting to Winlink's test server" else "Connecting to Winlink") { password ->
            if (test) winlink.checkOnTestServer(password, version) else winlink.check(password, version)
        }
    }

    /**
     * Sends the Winlink outbox and fetches new mail through an RMS Packet gateway, over the
     * radio's own KISS TNC (connected on the Radio tab) or the station's own packet modem.
     * Takes minutes at 1200 bit/s.
     */
    fun checkWinlinkByPacket(locator: String) {
        val via = packetVia.split(' ', ',').filter { it.isNotBlank() }
        checkWinlinkBy(locator, "Calling $packetGateway by packet") { password ->
            winlink.checkByPacket(Station.radioOf(getApplication()), packetGateway, via, password, version)
        }
    }

    private fun checkWinlinkBy(locator: String, first: String, go: (String?) -> WinlinkReport) {
        if (winlinkProgress.isNotEmpty()) return
        winlinkProgress = first
        val watch = viewModelScope.launch {
            while (true) { delay(300); winlink.progress().takeIf { it.isNotEmpty() }?.let { winlinkProgress = it } }
        }
        launchWork {
            try {
                if (winlinkAccount.locator.isEmpty() && locator.isNotEmpty()) {
                    winlinkAccount = winlink.setAccount(winlinkAccount.callsign, locator)
                }
                val r = go(winlinkSecrets.password())
                r.newPassword?.let { p ->
                    winlinkSecrets.keep(p)
                    hasWinlinkPassword = true
                    winlinkNewPassword = p
                }
                said = r.said
            } finally {
                watch.cancel()
                winlinkProgress = ""
                refreshWinlink()
            }
        }
    }

    fun openWinlink(folder: String, mid: String) = launchWork {
        winlinkOpened = folder to winlink.open(folder, mid)
        refreshWinlink()
    }

    fun closeWinlink() { winlinkOpened = null }

    fun deleteWinlink(folder: String, mid: String) = launchWork {
        winlink.delete(folder, mid)
        if (winlinkOpened?.second?.mid == mid) winlinkOpened = null
        refreshWinlink()
    }

    fun archiveWinlink(mid: String) = launchWork {
        winlink.moveTo("in", "archive", mid)
        if (winlinkOpened?.second?.mid == mid) winlinkOpened = null
        refreshWinlink()
    }

    fun markWinlinkUnread(mid: String) = launchWork {
        winlink.markRead(mid, false)
        winlinkOpened = null
        refreshWinlink()
    }

    /** Puts a Winlink message in its outbox; it goes at the next check. */
    fun sendWinlink(to: List<String>, cc: List<String>, subject: String, text: String, files: List<Attachment>, done: () -> Unit) = launchWork {
        winlink.write(to, cc, subject, text, files.map { WinlinkFile(it.name, it.bytes) })
        refreshWinlink()
        said = if (online) "In the Winlink outbox: it goes when you check Winlink mail" else "In the Winlink outbox"
        withContext(Dispatchers.Main) { done() }
    }

    private suspend fun <T> io(f: () -> T): T = withContext(Dispatchers.IO) { f() }

    private fun launchWork(quiet: Boolean = false, work: suspend () -> Unit) {
        viewModelScope.launch {
            busy = true
            try {
                withContext(Dispatchers.IO) { work() }
            } catch (e: PhoneException.Failed) {
                if (!quiet) said = e.why
            } catch (e: WinlinkException.Failed) {
                if (!quiet) said = e.why
            } catch (e: Exception) {
                if (!quiet) said = e.message ?: e.toString()
            } finally {
                busy = false
            }
        }
    }
}

/** What a search found: Internet mail, and radio messages with their folders. */
data class Found(
    val text: String,
    val mail: List<Summary>,
    val radio: List<Pair<RadioFolder, RadioMessage>>,
    /** Whether the mail server was searched, or only what this phone keeps. */
    val server: Boolean,
)

/** Whether a radio message's sender, recipients, subject or text holds [q], whatever the case. */
fun radioMatches(m: RadioMessage, q: String): Boolean =
    listOf(m.from, m.to, m.subject, m.text).any { it.contains(q, ignoreCase = true) }
