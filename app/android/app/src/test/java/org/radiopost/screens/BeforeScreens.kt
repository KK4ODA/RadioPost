// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.screens

import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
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
import uniffi.radiopost_android.Draft
import uniffi.radiopost_android.RadioFolder
import uniffi.radiopost_android.RadioMessage
import uniffi.radiopost_android.RadioState
import uniffi.radiopost_android.Summary

/**
 * The app's screens as they render today (0.3.3), with made-up sample mail: the "before" of the
 * redesign. The real activity and the real Rust core run; only the lists are filled by hand, since
 * a test home has no account. Pictures in build/outputs/roborazzi.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xxhdpi")
open class BeforeScreens {
    open val dir = "before"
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
            now.toULong() - 3600UL, "Two messages waiting at the gateway for the net manager.")))
        set(m, "radioOutbox", listOf(RadioMessage("o1", "KK4ODA", "n1call@radiopost.org", "Supplies list",
            now.toULong() - 900UL, "Cots, water, radios: see the list below.")))
        set(m, "waiting", listOf(Draft("k2abc@radiopost.org", "", "Photos", "From the field day", emptyList())))
        set(Live, "state", RadioState(running, null, calling, running, if (running) "Listening on 145.530 MHz" else null))
        set(Live, "lines", listOf(
            "station: Aether FM on the DigiRig, 48 kHz",
            "call N1CALL-10 on 145.530 MHz",
            "connected N1CALL-10 at 2400 Hz",
            "sent 1 message, 412 bytes",
            "received 2 messages",
        ))
        if (calling != null) set(Live, "callingSince", System.currentTimeMillis() - 83_000)
        compose.waitForIdle()
    }

    private fun shot(name: String) {
        compose.mainClock.advanceTimeByFrame()
        compose.onRoot().captureRoboImage("build/outputs/roborazzi/$dir/$name.png")
    }

    private fun tap(text: String, substring: Boolean = false) {
        repeat(3) { compose.mainClock.advanceTimeByFrame() }
        compose.onAllNodesWithText(text, substring = substring).onFirst()
            .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.OnClick)
        compose.mainClock.advanceTimeBy(1000)
    }

    @Test fun inbox() { seed(); shot("01-inbox") }
    @Test fun outbox() { seed(); tap("Outbox", substring = true); shot("02-outbox") }
    @Test fun read() {
        seed()
        set(model(), "opened", uniffi.radiopost_android.Opened(
            Summary("1", "N1CALL <n1call@radiopost.org>", "kk4oda@radiopost.org", "Net check-in, Saturday", "", (now - 600).toULong(), true, false, 2100UL),
            "", "Thanks for checking in.\n\nNext week's net moves to 145.530 MHz at 20:00 local, same procedure: " +
                "call in with your callsign, location and any traffic.\n\n73, net control", emptyList()))
        shot("03-read")
    }
    @Test fun readRadio() { seed(); tap("Traffic for the net manager"); shot("03b-read-radio") }
    @Test fun radioOff() { seed(); tap("Radio"); shot("04-radio-off") }
    @Test fun radioOn() { seed(running = true); tap("Radio"); shot("05-radio-on") }
    @Test fun inCall() { seed(calling = "N1CALL-10", running = true); tap("Radio"); shot("06-in-call") }
    @Test fun account() { seed(); tap("Account"); shot("07-account") }
    @Test fun aprs() { seed(running = true); tap("APRS"); shot("08-aprs") }
    @Test fun write() { seed(); tap("Write"); shot("09-write") }
}
