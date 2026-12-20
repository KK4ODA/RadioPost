// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.radiopost.ui.Ink
import org.radiopost.ui.Label
import org.radiopost.ui.Mono
import org.radiopost.ui.Panel
import kotlin.math.roundToInt

/**
 * What the station says of the signal, for the Signal panel: the receive audio's spectrum as a
 * waterfall, and the session's numbers (the rung each way, goodput, SNR here and there). Every
 * value is the station's own reading through its control API (`status`, `spectrum`,
 * `capabilities`); a value the station does not have is null and shown as a dash.
 */
object Signal {
    /** The session's numbers at one moment, as `status.metrics` gives them. */
    data class Metrics(
        val snrDb: Double?,
        val peerSnrDb: Double?,
        val goodputBps: Double,
        val sending: Int?,
        val receiving: Int?,
        /** "floor" or "ordinary" when the other station only answered, with no data. */
        val receivingControl: String?,
        /** Frames of this station's last transmission the other station never detected. */
        val missedThere: Int?,
        val remote: String?,
        val transmitting: Boolean,
    )

    /** One second of history for the charts. */
    data class Point(val atMs: Long, val goodputBps: Double, val snrDb: Double?, val peerSnrDb: Double?)

    /** The waterfall's rows, newest first, each a spectrum in dB from 0 Hz up, [binHz] apart. */
    var rows by mutableStateOf<List<DoubleArray>>(emptyList())
    var binHz by mutableStateOf(0.0)
    /** The modem's channel, in audio Hz: the waterfall marks its edges. */
    var passband by mutableStateOf<Pair<Double, Double>?>(null)
    var metrics by mutableStateOf<Metrics?>(null)
    var history by mutableStateOf<List<Point>>(emptyList())
    /** The rungs' names, by index, from the station's `capabilities`. */
    var rungNames by mutableStateOf<List<String>>(emptyList())

    const val ROWS = 120
    const val HISTORY_MS = 10 * 60 * 1000L

    fun rungSaid(rung: Int?): String =
        if (rung == null) "\u2014" else rungNames.getOrNull(rung)?.let { "$rung \u00b7 $it" } ?: "$rung"

    fun clear() { rows = emptyList(); metrics = null; history = emptyList(); passband = null }

    /** Reads the station while the panel is on screen: the spectrum four times a second, the rest once. */
    suspend fun watch(context: Context) {
        if (Live.sample) return
        val radio = Station.radioOf(context)
        var tick = 0
        while (Live.running) {
            withContext(Dispatchers.IO) {
                runCatching { spectrum(JSONObject(radio.ask("spectrum", "{}"))) }
                if (tick % 4 == 0) runCatching { status(JSONObject(radio.ask("status", "{}"))) }
                if (rungNames.isEmpty()) runCatching { capabilities(JSONObject(radio.ask("capabilities", "{}"))) }
            }
            tick++
            delay(250)
        }
    }

    private fun spectrum(j: JSONObject) {
        val bins = j.optJSONArray("bins_db") ?: return
        if (bins.length() == 0) return
        binHz = j.optDouble("bin_hz", 0.0)
        j.optJSONArray("passband_hz")?.let { if (it.length() == 2) passband = it.getDouble(0) to it.getDouble(1) }
        val row = DoubleArray(bins.length()) { bins.optDouble(it, -120.0) }
        rows = (listOf(row) + rows).take(ROWS)
    }

    private fun status(j: JSONObject) {
        val m = j.optJSONObject("metrics") ?: return
        val got = metricsOf(m)
        metrics = got
        val now = System.currentTimeMillis()
        history = (history.filter { now - it.atMs <= HISTORY_MS } +
            Point(now, if (got.remote != null) got.goodputBps else 0.0, got.snrDb, got.peerSnrDb))
    }

    private fun capabilities(j: JSONObject) {
        val modes: JSONArray = j.optJSONArray("modes") ?: return
        rungNames = List(modes.length()) { modes.getJSONObject(it).optString("name", "") }
    }

    internal fun metricsOf(m: JSONObject): Metrics {
        fun num(k: String) = if (m.isNull(k) || !m.has(k)) null else m.optDouble(k).takeIf { !it.isNaN() }
        fun int(k: String) = if (m.isNull(k) || !m.has(k)) null else m.optInt(k)
        val link = m.optJSONObject("link")
        return Metrics(
            snrDb = num("snr_db"), peerSnrDb = num("peer_snr_db"),
            goodputBps = num("throughput_bps") ?: 0.0,
            sending = int("sending_rung"), receiving = int("receiving_rung"),
            receivingControl = if (m.isNull("receiving_control")) null else m.optString("receiving_control", "").ifEmpty { null },
            missedThere = int("missed_there"),
            remote = link?.let { if (it.isNull("remote")) null else it.optString("remote") },
            transmitting = m.optBoolean("transmitting", false),
        )
    }
}

/** The Signal panel: the waterfall, then the session's tiles, then ten minutes of goodput and SNR. */
@Composable
fun SignalPanel(running: Boolean, tall: Boolean = false) {
    val context = LocalContext.current
    LaunchedEffect(running) { if (running) Signal.watch(context) else if (!Live.sample) Signal.clear() }
    val m = Signal.metrics
    Panel("Signal", trailing = {
        Text(if (m?.transmitting == true) "transmitting" else "0\u20134 kHz", style = MaterialTheme.typography.labelSmall,
            color = if (m?.transmitting == true) Ink.bad else Ink.third)
    }) {
        Waterfall(Modifier.fillMaxWidth().height(if (tall) 220.dp else 150.dp))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            for (hz in listOf("0", "1", "2", "3", "4 kHz")) Text(hz, style = MaterialTheme.typography.labelSmall, color = Ink.third)
        }
        val inSession = m?.remote != null
        if (!inSession) {
            // between sessions only the waterfall and the last frame heard: rungs and goodput belong to a session
            Text(
                when {
                    !running -> "Start the station to see the signal."
                    m?.snrDb != null -> "Last frame heard at %.1f dB. Rungs, goodput and SNR there show during a session.".format(m.snrDb)
                    else -> "No frame heard yet. Rungs, goodput and SNR there show during a session."
                },
                style = MaterialTheme.typography.bodySmall, color = Ink.third,
            )
            return@Panel
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Small("Sending", Signal.rungSaid(m!!.sending), Modifier.weight(1f))
            val receiving = when {
                m.receiving != null -> Signal.rungSaid(m.receiving)
                m.receivingControl == "floor" -> "control \u00b7 tone floor"
                m.receivingControl == "ordinary" -> "control \u00b7 OFDM"
                else -> "\u2014"
            }
            Small("Receiving", receiving, Modifier.weight(1f))
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Small("Goodput", "%.0f bit/s".format(m.goodputBps), Modifier.weight(1f))
            Small("SNR here", m.snrDb?.let { "%.1f dB".format(it) } ?: "\u2014", Modifier.weight(1f))
            Small("Heard there", m.peerSnrDb?.let { "%.1f dB".format(it) } ?: "\u2014", Modifier.weight(1f))
        }
        if ((m.missedThere ?: 0) > 0) Text(
            "${m.missedThere} frame${if (m.missedThere == 1) "" else "s"} of the last transmission never detected at ${m.remote}.",
            style = MaterialTheme.typography.bodySmall, color = Ink.warn,
        )
        History(Modifier.fillMaxWidth().height(if (tall) 160.dp else 110.dp))
    }
}

@Composable
private fun Small(name: String, value: String, modifier: Modifier = Modifier) {
    Column(modifier.background(Ink.white).border(1.dp, Ink.hairline).padding(10.dp, 8.dp)) {
        Label(name)
        Text(value, fontFamily = Mono, fontWeight = FontWeight.Medium, fontSize = 15.sp, color = Ink.text, maxLines = 1)
    }
}

/** The waterfall's colours: dark, through the accent's teal and amber, to near white. */
private val ramp = intArrayOf(0xff10161a.toInt(), 0xff0e3f46.toInt(), 0xff0d6e6e.toInt(), 0xffd59a2f.toInt(), 0xfffff2cf.toInt())

private fun colourAt(x: Double): Int {
    val t = x.coerceIn(0.0, 1.0) * (ramp.size - 1)
    val i = t.toInt().coerceAtMost(ramp.size - 2)
    val f = t - i
    fun ch(c: Int, s: Int) = (c shr s) and 0xff
    fun mix(s: Int) = (ch(ramp[i], s) + (ch(ramp[i + 1], s) - ch(ramp[i], s)) * f).roundToInt()
    return (0xff shl 24) or (mix(16) shl 16) or (mix(8) shl 8) or mix(0)
}

/** The rows as a picture, newest at the top, scaled from the noise floor (the rows' median) to 40 dB above it. */
internal fun waterfallImage(rows: List<DoubleArray>): ImageBitmap? {
    val width = rows.firstOrNull()?.size ?: return null
    if (width == 0) return null
    val all = rows.flatMap { r -> r.asList() }.sorted()
    val floor = all[all.size / 2]
    val pixels = IntArray(width * Signal.ROWS) { 0xff10161a.toInt() }
    rows.forEachIndexed { y, r -> for (x in 0 until minOf(width, r.size)) pixels[y * width + x] = colourAt((r[x] - floor + 3) / 40.0) }
    val bitmap = android.graphics.Bitmap.createBitmap(pixels, width, Signal.ROWS, android.graphics.Bitmap.Config.ARGB_8888)
    return bitmap.asImageBitmap()
}

@Composable
private fun Waterfall(modifier: Modifier) {
    val image = waterfallImage(Signal.rows)
    val binHz = Signal.binHz
    val passband = Signal.passband
    val edge = Ink.palette.plate
    Canvas(modifier.background(Color(0xff10161a))) {
        if (image != null) drawImage(image, srcOffset = IntOffset.Zero, srcSize = IntSize(image.width, image.height),
            dstOffset = IntOffset.Zero, dstSize = IntSize(size.width.toInt(), size.height.toInt()),
            filterQuality = androidx.compose.ui.graphics.FilterQuality.Low)
        val top = if (image != null && binHz > 0) image.width * binHz else 4000.0
        if (passband != null) for (hz in listOf(passband.first, passband.second)) {
            val x = (hz / top * size.width).toFloat()
            drawLine(edge.copy(alpha = 0.7f), Offset(x, 0f), Offset(x, size.height), 1.5f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 6f)))
        }
    }
}

/** Ten minutes of goodput (the accent, its own scale) and SNR here and there (grey and amber, -20 to +30 dB). */
@Composable
private fun History(modifier: Modifier) {
    val points = Signal.history
    val accent = Ink.action
    val here = Ink.second
    val there = Ink.warn
    val grid = Ink.hairline
    val peak = points.maxOfOrNull { it.goodputBps }?.takeIf { it > 0 }
    // two minutes at least, so a new session's first seconds are not one stripe at the edge; ten at most
    val held = if (points.size < 2) 0L else points.last().atMs - points.first().atMs
    val span = held.coerceIn(2 * 60 * 1000L, Signal.HISTORY_MS)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            Key("Goodput" + (peak?.let { ", peak %.0f bit/s".format(it) } ?: ""), accent)
            Key("SNR here", here)
            Key("Heard there", there)
        }
        Canvas(modifier.background(Ink.white).border(1.dp, Ink.hairline)) {
            for (db in listOf(-10.0, 0.0, 10.0, 20.0)) {
                val y = snrY(db)
                drawLine(grid, Offset(0f, y), Offset(size.width, y), 1f)
            }
            if (points.isEmpty()) return@Canvas
            val end = points.last().atMs
            fun x(ms: Long) = (size.width * (1 - (end - ms).toFloat() / span)).coerceAtLeast(0f)
            if (peak != null) line(points.map { x(it.atMs) to (size.height * (1 - (it.goodputBps / peak).toFloat() * 0.9f)) }, accent, 2.5f)
            line(points.mapNotNull { p -> p.snrDb?.let { x(p.atMs) to snrY(it) } }, here, 1.5f)
            line(points.mapNotNull { p -> p.peerSnrDb?.let { x(p.atMs) to snrY(it) } }, there, 1.5f)
        }
        Text("Lines at -10, 0, 10 and 20 dB; the last ${(span + 30_000) / 60_000} minutes, now at the right.",
            style = MaterialTheme.typography.labelSmall, color = Ink.third)
    }
}

private fun DrawScope.snrY(db: Double) = (size.height * (1 - ((db + 20) / 50).coerceIn(0.0, 1.0))).toFloat()

private fun DrawScope.line(points: List<Pair<Float, Float>>, colour: Color, width: Float) {
    if (points.size < 2) return
    val path = Path().apply { moveTo(points[0].first, points[0].second); for (p in points.drop(1)) lineTo(p.first, p.second) }
    drawPath(path, colour, style = Stroke(width))
}

@Composable
private fun Key(text: String, colour: Color) {
    Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
        androidx.compose.foundation.layout.Box(Modifier.width(14.dp).height(3.dp).background(colour))
        Text(text, style = MaterialTheme.typography.labelSmall, color = Ink.second)
    }
}

