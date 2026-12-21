// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.mail

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import java.net.URLEncoder

/**
 * A bug report or a feature request as a prefilled GitHub issue on RadioPost's forms
 * (`.github/ISSUE_TEMPLATE/`). Nothing is sent from the app: the browser opens the form with
 * the facts the user saw and could edit, and the user submits it there, or not.
 */
object Issue {
    private const val NEW = "https://github.com/KK4ODA/RadioPost/issues/new"
    // GitHub refuses very long links; the description goes first, so a long one is cut at its end.
    private const val URL_MAX = 7600

    /** What the dialog offers, one fact a line, for the user to read and edit. */
    fun facts(version: String, callsign: String?, postOffice: String?, air: String, radio: String?): String =
        buildList {
            add("RadioPost: $version (Android app)")
            add("Computer: Android ${Build.VERSION.RELEASE} (${Build.MANUFACTURER} ${Build.MODEL})")
            add("Program: RadioPost for Android")
            add("Modem: " + if (air == "hf") "Aether HF, built in" else "Aether FM, built in")
            radio?.takeIf { it.isNotBlank() }?.let { add("Radio: $it") }
            callsign?.let { add("Callsign: $it") }
            postOffice?.let { add("Post office: $it") }
        }.joinToString("\n")

    /** Email addresses never leave in a report. */
    fun scrub(text: String): String =
        text.replace(Regex("[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,}"), "<email>")

    fun url(bug: Boolean, facts: String): String {
        val lines = scrub(facts).lines().map { it.trim() }.filter { it.isNotEmpty() }
        val version = lines.firstOrNull { it.startsWith("RadioPost:") }?.substringAfter(":")?.trim() ?: ""
        val os = lines.firstOrNull { it.startsWith("Computer:") }?.substringAfter(":")?.trim() ?: ""
        val rest = lines.filterNot { it.startsWith("RadioPost:") || (bug && it.startsWith("Computer:")) }
        val fields = buildList {
            add("template" to if (bug) "bug_report.yml" else "feature_request.yml")
            add("version" to version)
            if (bug) add("os" to os)
            add("setup" to rest.joinToString("\n"))
        }
        val link = NEW + "?" + fields.joinToString("&") { (k, v) -> k + "=" + URLEncoder.encode(v, "UTF-8").replace("+", "%20") }
        if (link.length <= URL_MAX) return link
        val cut = link.take(URL_MAX)
        val escape = cut.lastIndexOf('%')
        return if (escape >= 0 && escape > cut.length - 3) cut.take(escape) else cut
    }

    fun open(context: Context, bug: Boolean, facts: String) {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url(bug, facts))).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}
