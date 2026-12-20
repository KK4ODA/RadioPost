// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.content.Context
import uniffi.radiopost_android.StationSetup

/**
 * How the station is set up (Account, Station): FM or HF, and on HF the radio's CAT, its speed,
 * how it is keyed, the bandwidth and the rules. Kept in the "radio" preferences.
 */
object Setup {
    val CATS = listOf("none" to "None", "yaesu" to "Yaesu", "kenwood" to "Kenwood", "icom" to "Icom CI-V")
    val BAUDS = listOf(4800, 9600, 19200, 38400, 115200)
    val CLASSES = listOf("technician" to "Technician", "general" to "General", "advanced" to "Advanced", "extra" to "Extra")

    @Volatile var hf: Boolean = false; private set

    private fun prefs(c: Context) = c.getSharedPreferences("radio", Context.MODE_PRIVATE)

    fun air(c: Context): String = prefs(c).getString("air", "fm") ?: "fm"
    fun bandwidth(c: Context): Int = prefs(c).getInt("hf_bandwidth", 2300)
    fun cat(c: Context): String = prefs(c).getString("cat", "none") ?: "none"
    fun baud(c: Context): Int = prefs(c).getInt("cat_baud", 38400)
    fun civ(c: Context): Int = prefs(c).getInt("civ_address", 0x94)
    fun keyByCat(c: Context): Boolean = prefs(c).getBoolean("key_by_cat", false)
    /** The serial line that keys the radio: "rts" (the DigiRig, most radios) or "dtr". */
    fun line(c: Context): String = prefs(c).getString("serial_line", "rts") ?: "rts"
    fun rules(c: Context): String = prefs(c).getString("rules", "us-fcc-part97") ?: "us-fcc-part97"
    fun licence(c: Context): String = prefs(c).getString("license_class", "general") ?: "general"

    fun put(c: Context, key: String, value: Any) {
        val e = prefs(c).edit()
        when (value) {
            is String -> e.putString(key, value)
            is Int -> e.putInt(key, value)
            is Boolean -> e.putBoolean(key, value)
            else -> error("no preference of type ${value::class}")
        }
        e.apply()
        hf = air(c) == "hf"
    }

    fun load(c: Context): StationSetup {
        hf = air(c) == "hf"
        return StationSetup(
            air = air(c),
            bandwidthHz = bandwidth(c).toUInt(),
            rules = rules(c),
            licenseClass = licence(c),
            cat = if (hf) cat(c) else "none",
            civAddress = civ(c).toUByte(),
            keyByCat = hf && cat(c) != "none" && keyByCat(c),
        )
    }

    /** The setup in a few words, for the station's line. */
    fun words(c: Context): String {
        if (air(c) != "hf") return "FM"
        val name = CATS.firstOrNull { it.first == cat(c) }?.second ?: cat(c)
        return if (cat(c) == "none") "HF at ${bandwidth(c)} Hz, no CAT"
        else "HF at ${bandwidth(c)} Hz, CAT $name at ${baud(c)} Bd"
    }
}
