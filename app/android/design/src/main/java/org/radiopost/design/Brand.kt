// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.design

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * The colours of radiopost.org's design system (docs/redesign/04-design-system.md), light
 * "paper" and dark "graphite". One accent, petrol teal; colour otherwise only for state.
 */
data class Palette(
    val dark: Boolean,
    val ground: Color,
    val plate: Color,
    val sunk: Color,
    val hair: Color,
    val hair2: Color,
    val ink: Color,
    val ink2: Color,
    val ink3: Color,
    val accent: Color,
    val onAccent: Color,
    val listen: Color,
    val session: Color,
    val caution: Color,
    val fault: Color,
    val none: Color,
)

val Paper = Palette(
    dark = false,
    ground = Color(0xFFF5F4EF), plate = Color(0xFFFFFFFF), sunk = Color(0xFFECEAE3),
    hair = Color(0xFFDEDBD2), hair2 = Color(0xFFC7C3B8),
    ink = Color(0xFF17191C), ink2 = Color(0xFF434950), ink3 = Color(0xFF5B626A),
    accent = Color(0xFF0B5C63), onAccent = Color(0xFFFFFFFF),
    listen = Color(0xFF1B7339), session = Color(0xFF24579A), caution = Color(0xFF855400),
    fault = Color(0xFFB0281F), none = Color(0xFF636A73),
)

val Graphite = Palette(
    dark = true,
    ground = Color(0xFF111315), plate = Color(0xFF181B1E), sunk = Color(0xFF0C0E10),
    hair = Color(0xFF2B3035), hair2 = Color(0xFF3A4046),
    ink = Color(0xFFE6E8EA), ink2 = Color(0xFFB4BBC2), ink3 = Color(0xFF949CA4),
    accent = Color(0xFF6FC4BE), onAccent = Color(0xFF0C1A1B),
    listen = Color(0xFF66CF8F), session = Color(0xFF7DB6EE), caution = Color(0xFFE2B25E),
    fault = Color(0xFFF07A6E), none = Color(0xFF8A929A),
)

fun palette(dark: Boolean) = if (dark) Graphite else Paper

/** The status shapes of the site: filled circle, filled square, triangle, hollow square, dotted. */
enum class Shape { LISTENING, SESSION, DEGRADED, STOPPED, NOT_HEARD }

@Composable
fun StatusShape(shape: Shape, color: Color, size: Dp = 9.dp) {
    Canvas(Modifier.size(size)) {
        val s = this.size.minDimension
        when (shape) {
            Shape.LISTENING -> drawCircle(color, s / 2f)
            Shape.SESSION -> drawRect(color, Offset(s * 0.06f, s * 0.06f), Size(s * 0.88f, s * 0.88f))
            Shape.DEGRADED -> drawPath(
                Path().apply { moveTo(s / 2f, 0f); lineTo(s, s * 0.92f); lineTo(0f, s * 0.92f); close() },
                color,
            )
            Shape.STOPPED -> drawRect(color, Offset(s * 0.1f, s * 0.1f), Size(s * 0.8f, s * 0.8f), style = Stroke(s * 0.16f))
            Shape.NOT_HEARD -> drawCircle(color, s / 2f - s * 0.08f, style = Stroke(s * 0.14f, pathEffect = androidx.compose.ui.graphics.PathEffect.dashPathEffect(floatArrayOf(s * 0.18f, s * 0.14f))))
        }
    }
}

/** How a message travels, drawn: radio arcs, a globe, or two stations facing. Ink only. */
@Composable
fun WayGlyph(way: Way, color: Color, size: Dp = 14.dp) {
    Canvas(Modifier.size(size)) {
        val s = this.size.minDimension
        val w = s * 0.1f
        when (way) {
            Way.RADIO -> {
                drawCircle(color, s * 0.1f, Offset(s * 0.5f, s * 0.62f))
                for (r in listOf(0.26f, 0.44f)) drawArc(
                    color, 215f, 110f, false,
                    Offset(s * 0.5f - s * r, s * 0.62f - s * r), Size(s * r * 2, s * r * 2), style = Stroke(w),
                )
            }
            Way.INTERNET -> {
                drawCircle(color, s * 0.42f, Offset(s / 2, s / 2), style = Stroke(w))
                drawOval(color, Offset(s * 0.32f, s * 0.08f), Size(s * 0.36f, s * 0.84f), style = Stroke(w))
                drawLine(color, Offset(s * 0.08f, s / 2), Offset(s * 0.92f, s / 2), w)
            }
            Way.DIRECT -> {
                drawCircle(color, s * 0.13f, Offset(s * 0.18f, s / 2))
                drawCircle(color, s * 0.13f, Offset(s * 0.82f, s / 2))
                drawLine(color, Offset(s * 0.34f, s / 2), Offset(s * 0.66f, s / 2), w, pathEffect = androidx.compose.ui.graphics.PathEffect.dashPathEffect(floatArrayOf(w * 1.4f, w * 1.2f)))
            }
        }
    }
}

fun wayWords(way: Way) = when (way) {
    Way.RADIO -> "By radio"
    Way.INTERNET -> "By Internet"
    Way.DIRECT -> "Station to station"
}

/** Which colour a message's progress takes: only failure and work under way get one. */
fun progressColor(p: Progress, c: Palette) = when (p) {
    Progress.FAILED -> c.fault
    Progress.ON_AIR -> c.session
    Progress.QUEUED, Progress.DRAFT -> c.ink3
    else -> c.ink2
}

/**
 * Made-up live readings for the radio screens: the fields the app can read today (Aether's
 * status, the audio watch, the Radio state). Shown only in previews, labelled as sample data.
 */
object Live {
    const val modem = "Aether 0.3.0-beta.18"
    const val interfaceName = "DigiRig Mobile"
    const val keying = "CP2102 RTS"
    const val radio = "Yaesu FT5D"
    const val gateway = "N1CALL-10"
    const val mhz = "145.530"
    const val air = "FM 2400 Hz"
    const val snrHere = "18.4"
    const val snrThere = "15.1"
    const val rate = "1 840"
    const val rung = "6 of 9"
    const val queued = "2.3 kB"
    const val inDb = "-24"
    const val elapsed = "0:47"
}
