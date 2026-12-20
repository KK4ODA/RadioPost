// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.design

import androidx.compose.runtime.Composable
import com.github.takahirom.roborazzi.captureRoboImage
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Renders every concept screen, light and dark, at a 411 dp phone. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-xhdpi")
class ConceptScreens {
    private fun shot(name: String, body: @Composable (Palette) -> Unit) {
        for (dark in listOf(false, true)) {
            val c = palette(dark)
            captureRoboImage("build/outputs/roborazzi/concepts/$name-${if (dark) "dark" else "light"}.png") { body(c) }
        }
    }

    @Test fun a() {
        shot("A1-inbox") { AInbox(it) }; shot("A2-outbox") { AOutbox(it) }; shot("A3-message") { AMessage(it) }
        shot("A4-radio") { ARadio(it) }; shot("A5-gateways") { AGateways(it) }
    }

    @Test fun b() {
        shot("B1-inbox") { BInbox(it) }; shot("B2-message") { BMessage(it) }
        shot("B3-radio") { BRadio(it) }; shot("B4-gateways") { BGateways(it) }
    }

    @Test fun c() {
        shot("C1-inbox") { CInbox(it) }; shot("C2-thread") { CThread(it) }
        shot("C3-radio") { CRadio(it) }; shot("C4-gateways") { CGateways(it) }
    }
}
