// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.radiopost.spike.R

/**
 * The colours of concept A (Paper by day, Graphite by night), from radiopost.org's design system:
 * a warm ground, white plates, one accent, and colour only for state. Every screen reads its
 * colours through [Ink], so the theme switches them all at once.
 */
class Palette(
    val dark: Boolean,
    val ground: Color, val plate: Color, val sunk: Color, val hair: Color, val hair2: Color,
    val ink: Color, val ink2: Color, val ink3: Color, val accent: Color, val onAccent: Color,
    val listen: Color, val session: Color, val caution: Color, val fault: Color,
)

val Paper = Palette(
    dark = false,
    ground = Color(0xFFF5F4EF), plate = Color(0xFFFFFFFF), sunk = Color(0xFFECEAE3),
    hair = Color(0xFFDEDBD2), hair2 = Color(0xFFC7C3B8),
    ink = Color(0xFF17191C), ink2 = Color(0xFF434950), ink3 = Color(0xFF5B626A),
    accent = Color(0xFF0B5C63), onAccent = Color(0xFFFFFFFF),
    listen = Color(0xFF1B7339), session = Color(0xFF24579A), caution = Color(0xFF855400), fault = Color(0xFFB0281F),
)

val Graphite = Palette(
    dark = true,
    ground = Color(0xFF111315), plate = Color(0xFF181B1E), sunk = Color(0xFF0C0E10),
    hair = Color(0xFF2B3035), hair2 = Color(0xFF3A4046),
    ink = Color(0xFFE6E8EA), ink2 = Color(0xFFB4BBC2), ink3 = Color(0xFF949CA4),
    accent = Color(0xFF6FC4BE), onAccent = Color(0xFF0C1A1B),
    listen = Color(0xFF66CF8F), session = Color(0xFF7DB6EE), caution = Color(0xFFE2B25E), fault = Color(0xFFF07A6E),
)

/** The palette in use, by role. The names are the screens' own; the values come from [Palette]. */
object Ink {
    var palette by mutableStateOf(Paper)
    private fun tint(c: Color) = c.copy(alpha = if (palette.dark) 0.16f else 0.10f).compositeOver(palette.plate)
    val action get() = palette.accent
    val onAction get() = palette.onAccent
    val good get() = palette.listen
    val bad get() = palette.fault
    val warn get() = palette.caution
    val session get() = palette.session
    val text get() = palette.ink
    val second get() = palette.ink2
    val third get() = palette.ink3
    val line get() = palette.hair2
    val hairline get() = palette.hair
    val panel get() = palette.sunk
    val page get() = palette.ground
    /** A plate: the surface lists, the reader and bars sit on. */
    val white get() = palette.plate
    val goodBack get() = tint(palette.listen)
    val warnBack get() = tint(palette.caution)
    val badBack get() = tint(palette.fault)
    val actionBack get() = tint(palette.accent)
}

val Sans = FontFamily(
    Font(R.font.ibmplexsans_regular, FontWeight.Normal),
    Font(R.font.ibmplexsans_medium, FontWeight.Medium),
    Font(R.font.ibmplexsans_semibold, FontWeight.SemiBold),
)
val Condensed = FontFamily(Font(R.font.ibmplexsanscondensed_semibold, FontWeight.SemiBold))
val Mono = FontFamily(
    Font(R.font.ibmplexmono_regular, FontWeight.Normal),
    Font(R.font.ibmplexmono_medium, FontWeight.Medium),
)

private val type = Typography(
    headlineSmall = TextStyle(fontFamily = Condensed, fontWeight = FontWeight.SemiBold, fontSize = 24.sp, lineHeight = 30.sp),
    titleLarge = TextStyle(fontFamily = Condensed, fontWeight = FontWeight.SemiBold, fontSize = 22.sp, lineHeight = 28.sp),
    titleMedium = TextStyle(fontFamily = Sans, fontWeight = FontWeight.SemiBold, fontSize = 16.sp, lineHeight = 22.sp),
    titleSmall = TextStyle(fontFamily = Sans, fontWeight = FontWeight.SemiBold, fontSize = 14.sp, lineHeight = 20.sp),
    bodyLarge = TextStyle(fontFamily = Sans, fontSize = 16.sp, lineHeight = 24.sp),
    bodyMedium = TextStyle(fontFamily = Sans, fontSize = 15.sp, lineHeight = 22.sp),
    bodySmall = TextStyle(fontFamily = Sans, fontSize = 13.sp, lineHeight = 18.sp),
    labelLarge = TextStyle(fontFamily = Sans, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, lineHeight = 20.sp),
    labelMedium = TextStyle(fontFamily = Condensed, fontWeight = FontWeight.SemiBold, fontSize = 14.sp, lineHeight = 18.sp, letterSpacing = 0.2.sp),
    labelSmall = TextStyle(fontFamily = Sans, fontSize = 12.sp, lineHeight = 16.sp),
)

private fun colours(p: Palette) = (if (p.dark) darkColorScheme() else lightColorScheme()).copy(
    primary = p.accent,
    onPrimary = p.onAccent,
    secondary = p.ink2,
    tertiary = p.accent,
    error = p.fault,
    background = p.ground,
    onBackground = p.ink,
    surface = p.plate,
    onSurface = p.ink,
    surfaceVariant = p.sunk,
    onSurfaceVariant = p.ink2,
    outline = p.hair2,
    outlineVariant = p.hair,
    surfaceContainer = p.plate,
    surfaceContainerLow = p.ground,
    surfaceContainerLowest = p.plate,
    surfaceContainerHigh = p.plate,
    surfaceContainerHighest = p.sunk,
    secondaryContainer = p.sunk,
    onSecondaryContainer = p.ink,
    primaryContainer = p.sunk,
    onPrimaryContainer = p.ink,
    inverseSurface = p.ink,
    inverseOnSurface = p.plate,
    inversePrimary = p.accent,
    surfaceTint = Color.Transparent,
)

/** Square corners everywhere, as the brand's panels: 2 dp, enough to soften a pixel edge. */
private val shapes = Shapes(
    extraSmall = RoundedCornerShape(2.dp), small = RoundedCornerShape(2.dp), medium = RoundedCornerShape(2.dp),
    large = RoundedCornerShape(2.dp), extraLarge = RoundedCornerShape(2.dp),
)
private val square = RoundedCornerShape(2.dp)

/** Paper by day and Graphite by night, as the system says; [dark] overrides it for tests. */
@Composable
fun RadioPostTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val p = if (dark) Graphite else Paper
    Ink.palette = p
    MaterialTheme(colorScheme = colours(p), typography = type, shapes = shapes, content = content)
}

/** How many columns a width takes: 1 on a phone, 2 on a tablet held upright, 3 on a tablet on its side. */
fun columnsFor(width: Dp): Int = when {
    width >= 1100.dp -> 3
    width >= 640.dp -> 2
    else -> 1
}

/** True on a screen wide enough for a navigation rail and panes side by side. */
@Composable
fun isTablet(): Boolean = LocalConfiguration.current.screenWidthDp >= 720

/**
 * Sections side by side: each list is one column, top-aligned, the whole scrolling together.
 * On a phone the columns are read one after another.
 */
@Composable
fun Columns(groups: List<List<@Composable () -> Unit>>, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(28.dp)) {
        for (g in groups) Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(20.dp)) {
            for (section in g) section()
        }
    }
}

/** Buttons of the brand: square, 40 dp tall, as wide as their words. */
@Composable
fun Button(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    colors: ButtonColors = ButtonDefaults.buttonColors(), content: @Composable RowScope.() -> Unit,
) = androidx.compose.material3.Button(
    onClick, modifier.heightIn(min = 40.dp), enabled, shape = square, colors = colors,
    contentPadding = PaddingValues(horizontal = 18.dp, vertical = 8.dp), content = content,
)

@Composable
fun OutlinedButton(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) = androidx.compose.material3.OutlinedButton(
    onClick, modifier.heightIn(min = 40.dp), enabled, shape = square,
    colors = ButtonDefaults.outlinedButtonColors(contentColor = Ink.text),
    border = BorderStroke(1.dp, if (enabled) Ink.line else Ink.hairline),
    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp), content = content,
)

@Composable
fun TextButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) =
    androidx.compose.material3.TextButton(
        onClick, modifier, enabled, shape = square, colors = ButtonDefaults.textButtonColors(contentColor = Ink.action),
        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp), content = content,
    )

/**
 * A section: its name on a hairline, then its content, on the page's ground. No card: the hairline
 * and the space do the grouping.
 */
@Composable
fun Panel(label: String? = null, modifier: Modifier = Modifier, trailing: @Composable RowScope.() -> Unit = {}, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (label != null) Column {
            Row(Modifier.heightIn(min = 32.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(label, Modifier.weight(1f), style = MaterialTheme.typography.titleLarge.copy(fontSize = 19.sp, lineHeight = 24.sp), color = Ink.text)
                trailing()
            }
            HorizontalDivider(Modifier.padding(top = 4.dp), color = Ink.line)
        }
        content()
    }
}

/** A name over a few choices or values: condensed, sentence case, in the secondary colour. */
@Composable
fun Label(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier, style = MaterialTheme.typography.labelMedium, color = Ink.third)

/** A segment to choose among a few: square, filled in ink when chosen. */
@Composable
fun Pill(text: String, chosen: Boolean, onClick: () -> Unit, count: Int? = null) {
    val shape = square
    Row(
        Modifier.clip(shape).background(if (chosen) Ink.text else Ink.white)
            .border(1.dp, if (chosen) Ink.text else Ink.line, shape).clickable(onClick = onClick)
            .heightIn(min = 36.dp).padding(horizontal = 14.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, style = MaterialTheme.typography.labelLarge, color = if (chosen) Ink.white else Ink.text)
        if (count != null && count > 0) Text(
            " $count", style = MaterialTheme.typography.labelLarge, color = if (chosen) Ink.line else Ink.third,
        )
    }
}

/** A small tag beside a message or a station: radio, internet, direct. */
@Composable
fun Tag(text: String, colour: Color, back: Color) =
    Text(
        text,
        Modifier.clip(square).background(back).padding(horizontal = 6.dp, vertical = 2.dp),
        style = MaterialTheme.typography.labelMedium.copy(fontSize = 11.sp), color = colour,
    )

/** A state's dot: green good, amber waiting, red transmitting or wrong, grey off. */
@Composable
fun Dot(colour: Color, modifier: Modifier = Modifier) =
    Box(modifier.size(10.dp).clip(CircleShape).background(colour))

/** Words in a state's colours: a tinted band with a rule in the state's colour on its left. */
@Composable
fun Banner(text: String, colour: Color, back: Color, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) {
    Row(
        modifier.fillMaxWidth().height(IntrinsicSize.Min).background(back),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(3.dp).fillMaxHeight().background(colour))
        Spacer(Modifier.width(12.dp))
        Text(text, Modifier.weight(1f).padding(vertical = 10.dp), style = MaterialTheme.typography.bodyMedium, color = if (colour == Ink.action) Ink.text else colour)
        action?.invoke()
        Spacer(Modifier.width(8.dp))
    }
}

/** A label and its value on one line: the label a fixed width, so the value sits beside it. */
@Composable
fun Line(name: String, value: String, mono: Boolean = false) {
    Row(Modifier.fillMaxWidth().padding(vertical = 1.dp)) {
        Text(name, Modifier.width(132.dp), style = MaterialTheme.typography.bodyMedium, color = Ink.third)
        Text(
            value, Modifier.weight(1f),
            style = if (mono) MaterialTheme.typography.bodyMedium.copy(fontFamily = Mono) else MaterialTheme.typography.bodyMedium,
            color = Ink.text,
        )
    }
}
