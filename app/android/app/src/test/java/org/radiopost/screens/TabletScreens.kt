// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.screens

import org.robolectric.annotation.Config

/** The phone by night: the Graphite palette. */
@Config(sdk = [35], qualifiers = "w411dp-h891dp-night-xxhdpi")
class PhoneDarkScreens : AppScreens() { override val dir = "phone-dark" }

/** The same screens on a Galaxy Tab A9+ (1920 x 1200 px at 240 dpi: 1280 x 800 dp), held sideways. */
@Config(sdk = [35], qualifiers = "w1280dp-h800dp-land-hdpi")
class TabletLandScreens : AppScreens() { override val dir = "tablet-land" }

/** The Tab A9+ sideways, by night. */
@Config(sdk = [35], qualifiers = "w1280dp-h800dp-land-night-hdpi")
class TabletLandDarkScreens : AppScreens() { override val dir = "tablet-land-dark" }

/** The Tab A9+ held upright. */
@Config(sdk = [35], qualifiers = "w800dp-h1280dp-port-hdpi")
class TabletPortScreens : AppScreens() { override val dir = "tablet-port" }
