// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.screens

import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performSemanticsAction
import com.github.takahirom.roborazzi.captureRoboImage
import androidx.compose.ui.test.onRoot
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.radiopost.mail.MailActivity
import org.radiopost.mail.MailModel
import org.radiopost.radio.Live
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.radiopost_android.Account
import uniffi.radiopost_android.Address
import uniffi.radiopost_android.AddressGroup
import uniffi.radiopost_android.Draft
import uniffi.radiopost_android.RadioFile
import uniffi.radiopost_android.RadioFolder
import uniffi.radiopost_android.RadioMessage
import uniffi.radiopost_android.RadioState
import uniffi.radiopost_android.SavedDraft
import uniffi.radiopost_android.Summary
import uniffi.radiopost_android.WinlinkAccount
import uniffi.radiopost_android.WinlinkMessage
import uniffi.radiopost_android.WinlinkSummary

/**
 * The app's screens as they render, with made-up sample mail, on a phone (this class) and on the
 * Galaxy Tab A9+ both ways, light and dark (TabletScreens.kt). The real activity and the real Rust
 * core run; only the lists are filled by hand, since a test home has no account. Pictures in
 * build/outputs/roborazzi/<dir>; with -Proborazzi.test.verify=true a picture that changed fails.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xxhdpi")
open class AppScreens {
    open val dir = "phone"
    @get:Rule val compose = createAndroidComposeRule<MailActivity>()

    private fun model(): MailModel =
        androidx.lifecycle.ViewModelProvider(compose.activity)[MailModel::class.java]

    private fun set(target: Any, name: String, value: Any?) {
        val f = target.javaClass.getDeclaredField("$name\$delegate")
        f.isAccessible = true
        @Suppress("UNCHECKED_CAST")
        (f.get(target) as androidx.compose.runtime.MutableState<Any?>).value = value
    }

    private val now = System.currentTimeMillis() / 1000

    private fun seed(calling: String? = null, running: Boolean = false) {
        compose.mainClock.autoAdvance = false
        Live.sample = true
        org.radiopost.radio.BluetoothTnc.sample(null, null)
        val m = model()
        set(m, "account", Account(true, "kk4oda@radiopost.org", "KK4ODA", 7UL, (now + 75 * 86400).toULong(), 75UL,
            "https://api.radiopost.org", "https://po.radiopost.org/jmap", 6u, 1u))
        set(m, "hasPassword", true)
        set(m, "checked", (now - 240).toULong())
        set(m, "inbox", listOf(
            Summary("1", "N1CALL <n1call@radiopost.org>", "kk4oda@radiopost.org", "Net check-in, Saturday",
                "Thanks for checking in. Next week's net moves to 145.530 at 20:00 local, same procedure.", (now - 600).toULong(), false, false, 2100UL),
            Summary("2", "County EOC <eoc@example.org>", "kk4oda@radiopost.org", "ICS-213: shelter status",
                "Shelter at the high school opened 14:00, 42 occupants, generator on, water OK.", (now - 5400).toULong(), false, true, 18000UL),
            Summary("3", "K2ABC <k2abc@radiopost.org>", "kk4oda@radiopost.org", "Re: Antenna for the field day",
                "The EFHW worked fine on 40 m, I'll bring the 20 ft mast.", (now - 86400).toULong(), true, false, 1500UL),
        ))
        set(m, "radioInbox", listOf(RadioMessage("r1", "N1CALL-7", "KK4ODA", "Traffic for the net manager",
            now.toULong() - 3600UL, "Two messages waiting at the gateway for the net manager.", RadioFolder.INBOX, true,
            listOf(RadioFile("roster.csv", "text/csv", 2300UL)), null, null, "")))
        set(m, "radioOutbox", listOf(RadioMessage("o1", "KK4ODA", "n1call@radiopost.org", "Supplies list",
            now.toULong() - 900UL, "Cots, water, radios: see the list below.", RadioFolder.OUTBOX, true, emptyList(), null, null, "")))
        set(m, "trash", listOf(Summary("4", "Mailer <news@example.org>", "kk4oda@radiopost.org", "Weekly bulletin",
            "This week in the club.", (now - 2 * 86400).toULong(), true, false, 4000UL)))
        set(m, "radioTrash", listOf(RadioMessage("t1", "KK4ODA", "N1CALL-7", "Old check-in", now.toULong() - 7200UL,
            "Checking in, nothing to report.", RadioFolder.SENT, true, emptyList(), null, null, "")))
        set(m, "waiting", listOf(Draft("k2abc@radiopost.org", "", "Photos", "From the field day", emptyList())))
        set(m, "drafts", listOf(SavedDraft("d1", Draft("eoc@example.org", "", "Shelter report, evening",
            "Occupants at 18:00: ", emptyList()), true, (now - 1200).toULong())))
        set(m, "addresses", listOf(
            Address("eoc@example.org", "County EOC", "County EOC <eoc@example.org>"),
            Address("k2abc@radiopost.org", "K2ABC", "K2ABC <k2abc@radiopost.org>"),
            Address("n1call@radiopost.org", "N1CALL", "N1CALL <n1call@radiopost.org>"),
            Address("w4net@radiopost.org", null, "w4net@radiopost.org"),
        ))
        set(m, "groups", listOf(AddressGroup("Net control", listOf("n1call@radiopost.org", "k2abc@radiopost.org", "w4net@radiopost.org"))))
        live(calling, running)
        compose.waitForIdle()
    }

    /** The radio's state as the sample shows it; set again after the Radio tab's own loop has read the (empty) test station. */
    private fun live(calling: String?, running: Boolean) {
        set(Live, "state", RadioState(running, null, calling, running, if (running) "Listening on 145.530 MHz" else null))
        set(Live, "lines", listOf(
            "station: Aether FM on the DigiRig, 48 kHz",
            "call N1CALL-10 on 145.530 MHz",
            "connected N1CALL-10 at 2400 Hz",
            "sent 1 message, 412 bytes",
            "received 2 messages",
        ))
        if (calling != null) set(Live, "callingSince", System.currentTimeMillis() - 83_000)
        signal(calling)
    }

    /**
     * A made-up waterfall and session for the Signal panel: noise, with a data signal in the
     * channel half the time, and a session's numbers when a call is up. Sample data for the
     * screenshots only; the app reads the station's own.
     */
    private fun signal(calling: String?) {
        val r = java.util.Random(7)
        val bin = 48000.0 / 4096
        org.radiopost.radio.Signal.binHz = bin
        org.radiopost.radio.Signal.passband = 400.0 to 2600.0
        org.radiopost.radio.Signal.rows = List(org.radiopost.radio.Signal.ROWS) { y ->
            val on = calling != null && (y / 14) % 2 == 0
            DoubleArray(342) { x ->
                val hz = x * bin
                val noise = -96 + r.nextGaussian() * 2.5 - (if (hz > 3000) (hz - 3000) / 60 else 0.0)
                if (on && hz in 500.0..2500.0) noise + 24 + r.nextGaussian() * 2 else noise
            }
        }
        val now = System.currentTimeMillis()
        org.radiopost.radio.Signal.metrics = if (calling == null) org.radiopost.radio.Signal.Metrics(
            null, null, 0.0, null, null, null, null, null, false,
        ) else org.radiopost.radio.Signal.Metrics(18.4, 15.1, 412.0, 9, 7, null, 0, calling, false)
        org.radiopost.radio.Signal.history = if (calling == null) emptyList() else List(83) { i ->
            org.radiopost.radio.Signal.Point(now - (82 - i) * 1000L, if (i < 12) 0.0 else 300.0 + 140 * Math.sin(i / 9.0),
                17.0 + 2 * Math.sin(i / 7.0), if (i < 12) null else 14.5 + 1.5 * Math.cos(i / 6.0))
        }
    }

    /** Lets a tap's state change through: the snapshot applied, then a second of frames. */
    private fun settle() {
        androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(1000)
    }

    private fun shot(name: String) {
        compose.mainClock.advanceTimeByFrame()
        compose.onRoot().captureRoboImage("build/outputs/roborazzi/$dir/$name.png")
    }

    private fun tap(text: String, substring: Boolean = false) {
        repeat(3) { compose.mainClock.advanceTimeByFrame() }
        val merged = compose.onAllNodesWithText(text, substring = substring)
        val nodes = if (merged.fetchSemanticsNodes().isNotEmpty()) merged
            else compose.onAllNodesWithText(text, substring = substring, useUnmergedTree = true)
        nodes.onFirst()
            .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.OnClick)
        settle()
    }

    @Test fun inbox() { seed(); shot("01-inbox") }
    @Test fun outbox() { seed(); tap("Outbox", substring = true); shot("02-outbox") }
    @Test fun read() {
        seed()
        set(model(), "opened", uniffi.radiopost_android.Opened(
            Summary("1", "N1CALL <n1call@radiopost.org>", "kk4oda@radiopost.org", "Net check-in, Saturday", "", (now - 600).toULong(), true, false, 2100UL),
            "k2abc@radiopost.org", "Thanks for checking in.\n\nNext week's net moves to 145.530 MHz at 20:00 local, same procedure: " +
                "call in with your callsign, location and any traffic.\n\n73, net control", emptyList()))
        shot("03-read")
    }
    /** Reply all goes to the sender and the other addresses, its copies to Cc, never to the account's own. */
    @Test fun replyAll() {
        read(); tap("Reply all")
        val boxes = compose.onAllNodes(androidx.compose.ui.test.hasSetTextAction()).fetchSemanticsNodes()
            .map { it.config[androidx.compose.ui.semantics.SemanticsProperties.EditableText].text }
            .filter { it.isNotEmpty() } // a tablet's search box, beside Write, is empty
        org.junit.Assert.assertEquals("n1call@radiopost.org", boxes[0])
        org.junit.Assert.assertEquals("k2abc@radiopost.org", boxes[1])
        shot("03c-reply-all")
    }
    @Test fun trash() { seed(); tap("Trash", substring = true); shot("10-trash") }
    /** A message waiting in the Internet outbox opens in Write, to be changed or sent. */
    @Test fun outboxOpens() {
        seed(); tap("Outbox", substring = true); tap("Photos")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Discard").fetchSemanticsNodes().isNotEmpty())
        shot("11-outbox-edit")
    }
    @Test fun readRadio() {
        seed(); tap("Traffic for the net manager")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("roster.csv", substring = true).fetchSemanticsNodes().isNotEmpty())
        shot("03b-read-radio")
    }
    @Test fun radioOff() { seed(); tap("Radio"); shot("04-radio-off") }
    @Test fun radioOn() { seed(running = true); tap("Radio"); live(null, true); shot("05-radio-on") }
    /** APRS through a radio's own TNC: the panel says it is connected and the APRS panel drops the frequency switch. */
    @Test fun radioTnc() {
        seed(running = true)
        org.radiopost.radio.BluetoothTnc.sample("TH-D74", "connected: APRS goes through TH-D74")
        tap("Radio"); live(null, true)
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Disconnect TH-D74").fetchSemanticsNodes().isNotEmpty())
        shot("05b-radio-tnc")
    }
    @Test fun inCall() { seed(calling = "N1CALL-10", running = true); tap("Radio"); live("N1CALL-10", true); shot("06-in-call") }
    @Test fun settings() { seed(); tap("Settings"); shot("07-settings") }
    /** A grid square kept on Settings shows at once in the strip at the top, which had read "no grid" until a restart. */
    @Test fun keptGridShowsInTheStrip() {
        seed(); tap("Settings")
        compose.onAllNodes(androidx.compose.ui.test.hasSetTextAction() and hasText("Grid square", substring = true)).onFirst()
            .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.SetText) {
                it(androidx.compose.ui.text.AnnotatedString("EM73ts"))
            }
        settle(); tap("Keep"); settle()
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("EM73ts").fetchSemanticsNodes().size >= 2)
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("no grid").fetchSemanticsNodes().isEmpty())
    }
    @Test fun aprs() { seed(running = true); tap("APRS"); live(null, true); shot("08-aprs") }
    @Test fun write() {
        seed(); repeat(3) { compose.mainClock.advanceTimeByFrame() }
        compose.onAllNodes(hasClickAction() and hasAnyDescendant(hasText("Write")), useUnmergedTree = true).onFirst().performClick()
        settle(); shot("09-write") }

    private fun fill(label: String, text: String) {
        repeat(3) { compose.mainClock.advanceTimeByFrame() }
        compose.onAllNodes(androidx.compose.ui.test.hasSetTextAction() and hasText(label, substring = true)).onFirst()
            .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.SetText) {
                it(androidx.compose.ui.text.AnnotatedString(text))
            }
        settle()
    }

    /** An ICS-213 filled in on the phone: it says what is missing until its required fields are in. */
    @Test fun writeForm() {
        write(); tap("Add a form"); tap("ICS-213 General Message")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("fill in To (name and position)").fetchSemanticsNodes().isNotEmpty())
        fill("To (name", "Net manager, DeKalb ARES")
        fill("From (name", "KK4ODA, Shelter 3")
        fill("Incident name", "Winter storm")
        fill("Message *", "Shelter 3 open, 42 residents, generator running. Need 2 cots and water for 50.")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Ready to go.").fetchSemanticsNodes().isNotEmpty())
        compose.mainClock.autoAdvance = true // a scroll waits on frames
        compose.onAllNodesWithText("Ready to go.").onFirst().performScrollTo()
        compose.mainClock.autoAdvance = false
        settle(); shot("09b-write-form")
    }

    private fun type(nth: Int, text: String) {
        repeat(3) { compose.mainClock.advanceTimeByFrame() }
        compose.onAllNodes(androidx.compose.ui.test.hasSetTextAction())[nth]
            .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.SetText) {
                it(androidx.compose.ui.text.AnnotatedString(text))
            }
        settle()
    }

    /** A search reads the radio's folders on this phone too, and says what it searched. */
    @Test fun search() {
        seed(); type(0, "net")
        compose.onAllNodes(androidx.compose.ui.test.hasSetTextAction()).onFirst()
            .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.OnImeAction)
        settle(); compose.waitForIdle(); settle()
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Traffic for the net manager").fetchSemanticsNodes().isNotEmpty())
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Searched what this phone keeps", substring = true).fetchSemanticsNodes().isNotEmpty())
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Weekly bulletin").fetchSemanticsNodes().isEmpty())
    }
    @Test fun searchShows() {
        seed(); type(0, "shelter")
        val m = model()
        set(m, "found", org.radiopost.mail.Found("shelter", listOf(m.inbox[1]),
            listOf(RadioFolder.OUTBOX to m.radioOutbox[0]), true))
        settle(); shot("13-search")
    }
    /** Drafts are kept on the phone; one opens in Write, whose Close keeps it. */
    @Test fun drafts() {
        seed(); tap("Drafts", substring = true); shot("12-drafts")
        tap("Shelter report, evening")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Save draft").fetchSemanticsNodes().isNotEmpty())
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Close").fetchSemanticsNodes().isNotEmpty())
    }
    /** A folder whose hundred came from the mail server offers the next hundred at its end. */
    @Test fun olderMessages() {
        seed()
        set(model(), "inbox", (1..100).map {
            Summary("m$it", "K2ABC <k2abc@radiopost.org>", "kk4oda@radiopost.org", "Message $it", "", (now - it * 3600).toULong(), true, false, 900UL)
        })
        settle()
        compose.mainClock.autoAdvance = true // a scroll waits on frames
        val list = compose.onAllNodes(androidx.compose.ui.test.hasScrollToIndexAction()).onFirst()
        val rows = list.fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsProperties.CollectionInfo].rowCount
        list.performScrollToIndex(rows - 2) // the button, above the closing spacer
        settle()
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Show 100 older", useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty() ||
            compose.onAllNodesWithText("Older messages need the Internet", useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty())
        shot("15-older")
    }
    /** A Winlink account beside RadioPost's: its own folders, with made-up messages. */
    private fun seedWinlink() {
        val m = model()
        set(m, "winlinkAccount", WinlinkAccount("KK4ODA", "EM73", now - 1800, "1 received, 1 sent"))
        set(m, "hasWinlinkPassword", true)
        set(m, "winlinkLists", mapOf(
            "in" to listOf(
                WinlinkSummary("8XK2M1QW4ZTA", "W4NET", listOf("KK4ODA"), "Net roster for Saturday", "2026/12/21 14:02", 1900UL, 0u, false),
                WinlinkSummary("3LQ9D8VB1NRE", "SERVICE", listOf("KK4ODA"), "Winlink system notice", "2026/12/20 09:15", 900UL, 0u, true),
            ),
            "out" to listOf(WinlinkSummary("5HB2C7PQ0MJK", "KK4ODA", listOf("N1CALL"), "Exercise check-in", "2026/12/21 15:40", 700UL, 0u, true)),
            "sent" to emptyList(), "archive" to emptyList(),
        ))
        compose.waitForIdle()
    }
    @Test fun winlink() {
        seed(); seedWinlink(); tap("Winlink")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Net roster for Saturday").fetchSemanticsNodes().isNotEmpty())
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Send and check").fetchSemanticsNodes().isNotEmpty())
        shot("16-winlink")
    }
    /** With the radio's TNC connected, a Winlink check can go by packet to the gateway named. */
    @Test fun winlinkByPacket() {
        seed(); seedWinlink()
        org.radiopost.radio.BluetoothTnc.sample("VR-N7600", "connected: APRS goes through VR-N7600")
        tap("Winlink")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("WD5EMA-10").fetchSemanticsNodes().isNotEmpty())
        compose.onAllNodesWithText("Check by packet").onFirst().assertIsEnabled()
        org.junit.Assert.assertTrue(
            compose.onAllNodesWithText("By packet through VR-N7600's TNC, 1200 bit/s: a few minutes.").fetchSemanticsNodes().isNotEmpty(),
        )
        shot("16d-winlink-packet")
    }
    /** With no TNC, a packet check goes through the station's own modem: the button stays on. */
    @Test fun winlinkByPacketWithoutTnc() {
        seed(); seedWinlink(); tap("Winlink")
        compose.onAllNodesWithText("Check by packet").onFirst().assertIsEnabled()
        org.junit.Assert.assertTrue(
            compose.onAllNodesWithText("station's own modem", substring = true).fetchSemanticsNodes().isNotEmpty(),
        )
    }
    /** A reply to a Winlink message is written from the Winlink account, to the sender's callsign. */
    @Test fun winlinkReply() {
        seed(); seedWinlink()
        set(model(), "winlinkOpened", "in" to WinlinkMessage("8XK2M1QW4ZTA", "W4NET", listOf("KK4ODA"), emptyList(),
            "Net roster for Saturday", "2026/12/21 14:02", "Saturday's net at 20:00 on 145.530 MHz.\r\nRoster attached below.\r\n", emptyList()))
        shot("16b-winlink-read")
        tap("Reply")
        val boxes = compose.onAllNodes(androidx.compose.ui.test.hasSetTextAction()).fetchSemanticsNodes()
            .map { it.config[androidx.compose.ui.semantics.SemanticsProperties.EditableText].text }
            .filter { it.isNotEmpty() }
        org.junit.Assert.assertEquals("W4NET", boxes[0])
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("KK4ODA (Winlink)").fetchSemanticsNodes().isNotEmpty())
        shot("16c-winlink-reply")
    }
    @Test fun winlinkSettings() {
        seed(); seedWinlink(); tap("Settings")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Forget the password").fetchSemanticsNodes().isNotEmpty())
    }
    /** A new account's password, from Winlink's first message, is shown once. */
    @Test fun winlinkNewPassword() {
        seed(); seedWinlink()
        set(model(), "winlinkNewPassword", "K1CHN7")
        settle()
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("K1CHN7").fetchSemanticsNodes().isNotEmpty())
        shot("16d-winlink-password")
    }
    /** The address book is in Settings; a group in To offers its members together. */
    @Test fun addressBook() {
        seed(); tap("Settings")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Net control").fetchSemanticsNodes().isNotEmpty())
        shot("14-address-book")
    }
    @Test fun groupInTo() {
        seed(); repeat(3) { compose.mainClock.advanceTimeByFrame() }
        compose.onAllNodes(hasClickAction() and hasAnyDescendant(hasText("Write")), useUnmergedTree = true).onFirst().performClick()
        settle()
        val boxes = compose.onAllNodes(androidx.compose.ui.test.hasSetTextAction()).fetchSemanticsNodes().size
        // To is the first box of Write; a tablet's search box comes before it
        type(if (boxes > 4) 1 else 0, "net c")
        org.junit.Assert.assertTrue(compose.onAllNodesWithText("Net control (group of 3)").fetchSemanticsNodes().isNotEmpty())
    }
}
