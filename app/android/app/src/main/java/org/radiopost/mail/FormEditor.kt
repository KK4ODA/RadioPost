// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.mail

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import org.radiopost.radio.Where
import org.radiopost.ui.Ink
import org.radiopost.ui.Label
import org.radiopost.ui.Panel
import org.radiopost.ui.Pill
import uniffi.radiopost_android.FormColumn
import uniffi.radiopost_android.FormEntry
import uniffi.radiopost_android.FormField
import uniffi.radiopost_android.FormFill
import uniffi.radiopost_android.FormTemplate
import java.time.OffsetDateTime
import java.time.ZoneOffset
import java.util.Locale
import kotlin.math.roundToInt

/**
 * A form being filled in: each field's value as text, and a table's rows as lists of cells, in the
 * shape the Rust side reads ([FormFill]).
 */
class FormState(val template: FormTemplate, from: FormFill?) {
    val values = mutableStateMapOf<ULong, String>()
    val rows = mutableStateMapOf<ULong, List<List<String>>>()

    init {
        for (e in from?.entries.orEmpty()) {
            val f = template.fields.find { it.n == e.n } ?: continue
            if (f.kind == "rows") {
                val cells = e.text.split('|').let { c -> List(f.columns.size) { c.getOrElse(it) { "" } } }
                rows[e.n] = rows[e.n].orEmpty() + listOf(cells)
            } else values[e.n] = e.text
        }
    }

    fun fill(): FormFill = FormFill(
        template.fingerprint,
        template.fields.flatMap { f ->
            if (f.kind == "rows") rows[f.n].orEmpty()
                .filter { r -> r.any { it.isNotBlank() } }
                .map { FormEntry(f.n, it.joinToString("|") { c -> c.replace('|', '/') }) }
            else values[f.n]?.takeIf { it.isNotBlank() }?.let { listOf(FormEntry(f.n, it)) }.orEmpty()
        },
    )
}

/** The kinds that fit half a line on a wide screen. */
private val SHORT = setOf("line", "date", "time", "datetime", "number", "check", "position")

/** A button to put a form in the message, listing the forms the phone holds. */
@Composable
fun AddForm(templates: List<FormTemplate>, chosen: (FormTemplate) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        OutlinedButton(onClick = { open = true }, enabled = templates.isNotEmpty()) { Text("Add a form") }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for (t in templates) DropdownMenuItem(text = { Text(t.name) }, onClick = { open = false; chosen(t) })
        }
    }
}

/** The form's fields, filled in place; short fields two to a line where there is room. */
@Composable
fun FormEditor(state: FormState, problem: String?, remove: () -> Unit) {
    Panel(state.template.name, trailing = { TextButton(onClick = remove) { Text("Remove form") } }) {
        state.template.note?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = Ink.third) }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val pairs = maxWidth >= 520.dp
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                // runs of short fields share lines; the rest take the whole width
                val runs = mutableListOf<MutableList<FormField>>()
                for (f in state.template.fields) {
                    val short = f.kind in SHORT && f.bound == null
                    if (short && runs.lastOrNull()?.first()?.let { it.kind in SHORT && it.bound == null } == true) runs.last().add(f)
                    else runs.add(mutableListOf(f))
                }
                for (run in runs) {
                    if (run.size > 1 && pairs) {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp), maxItemsInEachRow = 2) {
                            for (f in run) Box(Modifier.weight(1f)) { Field(state, f) }
                        }
                    } else for (f in run) Field(state, f)
                }
            }
        }
        Text(
            problem ?: "Ready to go.",
            style = MaterialTheme.typography.bodySmall,
            color = if (problem != null) Ink.warn else Ink.good,
        )
    }
}

@Composable
private fun Field(state: FormState, f: FormField) {
    when {
        f.kind == "heading" -> Label(f.label, Modifier.padding(top = 8.dp))
        f.bound != null -> Text(
            "${f.label}: " + if (f.bound == "subject") "the subject above" else "the ${f.bound} the message is written, UTC",
            style = MaterialTheme.typography.bodySmall, color = Ink.third,
        )
        f.kind == "rows" -> Rows(state, f)
        else -> Input(
            f.label + if (f.required) " *" else "", f.kind, f.choices, f.unit,
            state.values[f.n].orEmpty(), { state.values[f.n] = it }, lines = f.kind == "text",
        )
    }
}

@Composable
private fun Rows(state: FormState, f: FormField) {
    val rows = state.rows[f.n].orEmpty()
    val most = f.max?.toInt() ?: Int.MAX_VALUE
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Label(f.label + if (f.required) " *" else "")
        for ((i, row) in rows.withIndex()) {
            Column(
                Modifier.fillMaxWidth().border(1.dp, Ink.line).padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Row ${i + 1}", Modifier.weight(1f), style = MaterialTheme.typography.labelLarge)
                    TextButton(onClick = { state.rows[f.n] = rows.filterIndexed { j, _ -> j != i } }) { Text("Remove") }
                }
                BoxWithConstraints(Modifier.fillMaxWidth()) {
                    val each = if (maxWidth >= 520.dp) 2 else 1
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp), maxItemsInEachRow = each) {
                        for ((c, col) in f.columns.withIndex()) Box(Modifier.weight(1f)) {
                            Cell(col, row[c]) { v ->
                                state.rows[f.n] = rows.mapIndexed { j, r -> if (j == i) r.mapIndexed { k, x -> if (k == c) v else x } else r }
                            }
                        }
                    }
                }
            }
        }
        if (rows.size < most) OutlinedButton(onClick = { state.rows[f.n] = rows + listOf(List(f.columns.size) { "" }) }) {
            Text(if (rows.isEmpty()) "Add a row" else "Add another row")
        }
    }
}

@Composable
private fun Cell(col: FormColumn, value: String, change: (String) -> Unit) =
    Input(col.label + if (col.required) " *" else "", col.kind, col.choices, col.unit, value, change, lines = false)

/** One value, by its type: a box to type in, choices to pick, or a box with a button that fills it. */
@Composable
private fun Input(label: String, kind: String, choices: List<String>, unit: String?, value: String, change: (String) -> Unit, lines: Boolean) {
    when (kind) {
        "choice" -> Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Label(label)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (c in choices) Pill(c, value == c, { change(if (value == c) "" else c) })
            }
        }
        "multi" -> Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Label(label)
            val chosen = value.split(',').map { it.trim() }.filter { it.isNotEmpty() }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (c in choices) Pill(c, c in chosen, {
                    val now = if (c in chosen) chosen - c else chosen + c
                    change(choices.filter { it in now }.joinToString(", "))
                })
            }
        }
        "check" -> Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Label(label)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Pill("Yes", value == "yes", { change(if (value == "yes") "" else "yes") })
                Pill("No", value == "no", { change(if (value == "no") "" else "no") })
            }
        }
        else -> {
            val (hint, fill, filler) = when (kind) {
                "date" -> Triple("YYYY-MM-DD, UTC", "Today") { utcNow().toLocalDate().toString() }
                "time" -> Triple("HH:MM, UTC", "Now") { clock(utcNow()) }
                "datetime" -> Triple("YYYY-MM-DD HH:MM, UTC", "Now") { "${utcNow().toLocalDate()} ${clock(utcNow())}" }
                "position" -> Triple("degrees or a grid square", "Here") { here() }
                else -> Triple(null, null) { null }
            }
            val fix = Where.fix
            OutlinedTextField(
                value, change, Modifier.fillMaxWidth(),
                label = { Text(label) },
                placeholder = hint?.let { { Text(it) } },
                suffix = unit?.let { { Text(it) } },
                singleLine = !lines, minLines = if (lines) 3 else 1,
                keyboardOptions = if (kind == "number") KeyboardOptions(keyboardType = KeyboardType.Decimal) else KeyboardOptions.Default,
                trailingIcon = fill?.let {
                    { TextButton(onClick = { filler()?.let(change) }, enabled = kind != "position" || fix != null) { Text(it) } }
                },
            )
        }
    }
}

private fun utcNow(): OffsetDateTime = OffsetDateTime.now(ZoneOffset.UTC)

private fun clock(t: OffsetDateTime) = "%02d:%02d".format(t.hour, t.minute)

/** The phone's position from its GPS, as the Rust side reads it. */
private fun here(): String? = Where.fix?.let { f ->
    String.format(Locale.US, "%.6f, %.6f", f.lat, f.lon) + (f.metres?.let { " ±${it.roundToInt().coerceAtLeast(1)} m" } ?: "")
}
