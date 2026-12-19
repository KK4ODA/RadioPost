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
import uniffi.radiopost_android.Account
import uniffi.radiopost_android.Address
import uniffi.radiopost_android.Draft
import uniffi.radiopost_android.Folder
import uniffi.radiopost_android.Opened
import uniffi.radiopost_android.Phone
import uniffi.radiopost_android.PhoneException
import uniffi.radiopost_android.RadioFolder
import uniffi.radiopost_android.RadioMessage
import uniffi.radiopost_android.Summary
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import kotlinx.coroutines.delay
import org.radiopost.radio.Station

/** What the screens show, and every call into the Rust core, run off the main thread. */
class MailModel(app: Application) : AndroidViewModel(app) {
    private val phone = Phone(app.filesDir.resolve("home").path)
    private val secrets = Secrets(app)

    var account by mutableStateOf<Account?>(null); private set
    var hasPassword by mutableStateOf(secrets.password() != null); private set
    var inbox by mutableStateOf<List<Summary>>(emptyList()); private set
    var sent by mutableStateOf<List<Summary>>(emptyList()); private set
    var opened by mutableStateOf<Opened?>(null); private set
    var waiting by mutableStateOf<List<Draft>>(emptyList()); private set
    var addresses by mutableStateOf<List<Address>>(emptyList()); private set
    var busy by mutableStateOf(false); private set
    /** The last thing to tell the user: a result or what went wrong. */
    var said by mutableStateOf<String?>(null)
    /** When the lists were last fetched from the mail server (seconds), 0 never. */
    var checked by mutableStateOf(0UL); private set
    /** The radio's own folders: mail carried over FM. */
    var radioInbox by mutableStateOf<List<RadioMessage>>(emptyList()); private set
    var radioOutbox by mutableStateOf<List<RadioMessage>>(emptyList()); private set
    var radioSent by mutableStateOf<List<RadioMessage>>(emptyList()); private set
    /** A radio message opened. */
    var openedRadio by mutableStateOf<Pair<RadioFolder, RadioMessage>?>(null)
    /** Whether the tablet reaches the Internet now (a network Android has checked). */
    var online by mutableStateOf(true); private set
    /** The operator chose to go on without the mail password: the radio's mail only. */
    var radioOnly by mutableStateOf(false)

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
        launchWork(quiet = true) {
            phone.renewIfDue()?.let { said = it }
            if (account?.enrolled == true && hasPassword) fetchLists()
        }
    }

    private fun refreshLocal() {
        viewModelScope.launch {
            val a = io { phone.account() }
            account = a
            if (a.enrolled) {
                inbox = io { phone.list(Folder.INBOX, null) }
                sent = io { phone.list(Folder.SENT, null) }
            }
            waiting = io { phone.waiting() }
            addresses = io { phone.addresses() }
            checked = io { phone.checked() }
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
    }

    suspend fun refreshRadio() {
        val radio = Station.radioOf(getApplication())
        radioInbox = io { runCatching { radio.folder(RadioFolder.INBOX) }.getOrDefault(emptyList()) }
        radioOutbox = io { runCatching { radio.folder(RadioFolder.OUTBOX) }.getOrDefault(emptyList()) }
        radioSent = io { runCatching { radio.folder(RadioFolder.SENT) }.getOrDefault(emptyList()) }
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

    fun send(draft: Draft, done: () -> Unit) = launchWork {
        said = phone.send(draft, secrets.password())
        waiting = phone.waiting()
        addresses = phone.addresses()
        account = phone.account()
        withContext(Dispatchers.Main) { done() }
        if (secrets.password() != null) sent = phone.list(Folder.SENT, null)
    }

    /** Puts the message in the radio's outbox: it goes at the next gateway or P2P call over FM. */
    fun sendByRadio(draft: Draft, done: () -> Unit) = launchWork {
        org.radiopost.radio.Station.radioOf(getApplication()).queue(draft)
        said = "in the radio's outbox: it goes at the next call on the Radio tab"
        addresses = phone.addresses()
        refreshRadio()
        withContext(Dispatchers.Main) { done() }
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

    fun forgetPassword() {
        secrets.forget()
        hasPassword = false
        launchWork { phone.forgetMail(); account = phone.account() }
    }

    private suspend fun <T> io(f: () -> T): T = withContext(Dispatchers.IO) { f() }

    private fun launchWork(quiet: Boolean = false, work: suspend () -> Unit) {
        viewModelScope.launch {
            busy = true
            try {
                withContext(Dispatchers.IO) { work() }
            } catch (e: PhoneException.Failed) {
                if (!quiet) said = e.why
            } catch (e: Exception) {
                if (!quiet) said = e.message ?: e.toString()
            } finally {
                busy = false
            }
        }
    }
}
