// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.radiopost.spike.R

/** The colours of the approved mockups: light, high contrast, colour only for state. */
object Ink {
    val action = Color(0xFF1D4ED8)
    val good = Color(0xFF15803D)
    val bad = Color(0xFFB91C1C)
    val warn = Color(0xFFB45309)
    val text = Color(0xFF111827)
    val second = Color(0xFF334155)
    val third = Color(0xFF475569)
    val line = Color(0xFFCBD5E1)
    val hairline = Color(0xFFE2E8F0)
    val panel = Color(0xFFF1F5F9)
    val page = Color(0xFFF8FAFC)
    val white = Color.White
    val goodBack = Color(0xFFDCFCE7)
    val warnBack = Color(0xFFFEF3C7)
    val badBack = Color(0xFFFEE2E2)
    val actionBack = Color(0xFFDBEAFE)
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
    labelMedium = TextStyle(fontFamily = Condensed, fontWeight = FontWeight.SemiBold, fontSize = 13.sp, lineHeight = 16.sp, letterSpacing = 0.6.sp),
    labelSmall = TextStyle(fontFamily = Sans, fontSize = 12.sp, lineHeight = 16.sp),
)

private val colours = lightColorScheme(
    primary = Ink.action,
    onPrimary = Ink.white,
    secondary = Ink.second,
    tertiary = Ink.action,
    error = Ink.bad,
    background = Ink.page,
    onBackground = Ink.text,
    surface = Ink.white,
    onSurface = Ink.text,
    surfaceVariant = Ink.panel,
    onSurfaceVariant = Ink.second,
    outline = Ink.line,
    outlineVariant = Ink.hairline,
    surfaceContainer = Ink.white,
    surfaceContainerLow = Ink.page,
    surfaceContainerHigh = Ink.panel,
    secondaryContainer = Ink.actionBack,
    onSecondaryContainer = Ink.action,
)

@Composable
fun RadioPostTheme(content: @Composable () -> Unit) =
    MaterialTheme(colorScheme = colours, typography = type, content = content)

/** A card: a white panel with a hairline border and a label in capitals above its content. */
@Composable
fun Panel(label: String? = null, modifier: Modifier = Modifier, trailing: @Composable RowScope.() -> Unit = {}, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(Ink.white)
            .border(BorderStroke(1.dp, Ink.line), RoundedCornerShape(10.dp)).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (label != null) Row(verticalAlignment = Alignment.CenterVertically) {
            Label(label, Modifier.weight(1f))
            trailing()
        }
        content()
    }
}

/** A section's name, condensed capitals in the secondary colour. */
@Composable
fun Label(text: String, modifier: Modifier = Modifier) =
    Text(text.uppercase(), modifier, style = MaterialTheme.typography.labelMedium, color = Ink.third)

/** A pill to choose among a few: filled when chosen. */
@Composable
fun Pill(text: String, chosen: Boolean, onClick: () -> Unit, count: Int? = null) {
    val shape = RoundedCornerShape(50)
    Row(
        Modifier.clip(shape).background(if (chosen) Ink.text else Ink.white)
            .border(1.dp, if (chosen) Ink.text else Ink.line, shape).clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, style = MaterialTheme.typography.labelLarge, color = if (chosen) Ink.white else Ink.second)
        if (count != null && count > 0) Text(
            " $count", style = MaterialTheme.typography.labelLarge, color = if (chosen) Ink.line else Ink.third,
        )
    }
}

/** A small tag beside a message or a station: RADIO, INTERNET, DIRECT. */
@Composable
fun Tag(text: String, colour: Color, back: Color) =
    Text(
        text.uppercase(),
        Modifier.clip(RoundedCornerShape(4.dp)).background(back).padding(horizontal = 6.dp, vertical = 2.dp),
        style = MaterialTheme.typography.labelMedium.copy(fontSize = 11.sp), color = colour,
    )

/** A state's dot: green good, amber waiting, red transmitting or wrong, grey off. */
@Composable
fun Dot(colour: Color, modifier: Modifier = Modifier) =
    Box(modifier.size(10.dp).clip(CircleShape).background(colour))

/** A box of words in a state's colours: a banner. */
@Composable
fun Banner(text: String, colour: Color, back: Color, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) {
    Row(
        modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).background(back)
            .border(1.dp, colour.copy(alpha = 0.35f), RoundedCornerShape(8.dp)).padding(12.dp, 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = colour)
        action?.invoke()
    }
}

/** A label and its value on one line, the value in the main colour. */
@Composable
fun Line(name: String, value: String, mono: Boolean = false) {
    Row(Modifier.fillMaxWidth().padding(vertical = 1.dp)) {
        Text(name, Modifier.weight(0.42f), style = MaterialTheme.typography.bodyMedium, color = Ink.third)
        Text(
            value, Modifier.weight(0.58f),
            style = if (mono) MaterialTheme.typography.bodyMedium.copy(fontFamily = Mono) else MaterialTheme.typography.bodyMedium,
            color = Ink.text,
        )
    }
}
