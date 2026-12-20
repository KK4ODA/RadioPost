// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.design

import androidx.compose.runtime.Composable
import com.github.takahirom.roborazzi.captureRoboImage
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private fun shot(name: String, body: @Composable (Palette) -> Unit) {
    for (dark in listOf(false, true)) {
        captureRoboImage("build/outputs/roborazzi/tablet/$name-${if (dark) "dark" else "light"}.png") { body(palette(dark)) }
    }
}

/** Concept A on a Galaxy Tab A9+ held sideways (1280 x 800 dp at 240 dpi). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w1280dp-h800dp-land-hdpi")
class TabletLand {
    @Test fun a() {
        shot("T1-mail-land") { AMailTablet(it) }
        shot("T2-radio-land") { ARadioIdleTablet(it) }
        shot("T3-call-land") { ARadioCallTablet(it) }
        shot("T4-settings-land") { ASettingsTablet(it) }
    }
}

/** The same tablet held upright. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w800dp-h1280dp-port-hdpi")
class TabletPort {
    @Test fun a() {
        shot("T5-mail-port") { AMailTablet(it, listWidth = 320) }
        shot("T6-radio-port") { ARadioIdleTabletPortrait(it) }
    }
}
