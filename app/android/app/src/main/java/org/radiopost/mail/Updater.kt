// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.mail

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import org.json.JSONObject

/**
 * The beta's updater (design Q3): a manifest on the rolling `android-beta` release of the
 * RadioPost repository names the newest APK, its version and its SHA-256. The app reads it at
 * start and every six hours, and on Check for updates. Install downloads the APK, refuses it
 * unless its SHA-256 is the manifest's and it is signed by the key this copy was signed with,
 * then hands it to Android's package installer, which asks the user.
 */
object Updater {
    const val MANIFEST = "https://github.com/KK4ODA/RadioPost/releases/download/android-beta/android.json"
    private const val EVERY_MS = 6 * 3600_000L
    private const val ACTION = "org.radiopost.mail.UPDATE_INSTALLED"

    data class Offer(val code: Long, val name: String, val url: String, val sha256: String, val size: Long, val notes: String)

    /** A newer version, when the manifest names one. */
    var offer by mutableStateOf<Offer?>(null); private set
    /** What the updater is doing or last did, in words. */
    var said by mutableStateOf<String?>(null); private set
    var busy by mutableStateOf(false); private set
    private var checkedAt = 0L

    private fun installed(c: Context): Long = c.packageManager.getPackageInfo(c.packageName, 0).longVersionCode

    /** Reads the manifest unless it was read in the last six hours (`now` reads it anyway). */
    fun check(c: Context, now: Boolean) {
        if (!now && System.currentTimeMillis() - checkedAt < EVERY_MS) return
        if (busy) return
        busy = true
        try {
            val j = JSONObject(fetch(MANIFEST).toString(Charsets.UTF_8))
            checkedAt = System.currentTimeMillis()
            val o = Offer(
                j.getLong("version_code"), j.getString("version_name"), j.getString("url"),
                j.getString("sha256").lowercase(), j.optLong("size"), j.optString("notes"),
            )
            if (!o.url.startsWith("https://github.com/KK4ODA/RadioPost/releases/download/")) {
                said = "the update manifest names an APK outside RadioPost's releases: ignored"
                offer = null
            } else if (o.code > installed(c)) {
                offer = o
                said = "RadioPost ${o.name} is ready to install"
            } else {
                offer = null
                said = "this is the newest version"
            }
        } catch (e: Exception) {
            if (now) said = "could not check for updates: ${e.message}"
        } finally {
            busy = false
        }
    }

    /** Downloads the offered APK, checks it, and asks Android to install it. */
    fun install(c: Context) {
        val o = offer ?: return
        if (busy) return
        busy = true
        try {
            said = "downloading ${o.name}…"
            val file = File(c.cacheDir, "update.apk")
            file.writeBytes(fetch(o.url))
            val sum = MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }
            if (sum != o.sha256) error("the download's SHA-256 is not the manifest's")
            if (!sameSigner(c, file)) error("the download is not signed with this app's key")
            said = "asking Android to install ${o.name}"
            hand(c, file)
        } catch (e: Exception) {
            said = "the update was not installed: ${e.message}"
        } finally {
            busy = false
        }
    }

    private fun sameSigner(c: Context, apk: File): Boolean {
        val pm = c.packageManager
        val flags = PackageManager.GET_SIGNING_CERTIFICATES
        val theirs = pm.getPackageArchiveInfo(apk.path, flags)?.signingInfo ?: return false
        if (pm.getPackageArchiveInfo(apk.path, 0)?.packageName != c.packageName) return false
        val mine = pm.getPackageInfo(c.packageName, flags).signingInfo ?: return false
        val a = (if (theirs.hasMultipleSigners()) theirs.apkContentsSigners else theirs.signingCertificateHistory).map { it.toCharsString() }
        val b = (if (mine.hasMultipleSigners()) mine.apkContentsSigners else mine.signingCertificateHistory).map { it.toCharsString() }
        return a.any { it in b }
    }

    private fun hand(c: Context, apk: File) {
        val installer = c.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(c.packageName)
        if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        val id = installer.createSession(params)
        installer.openSession(id).use { s ->
            s.openWrite("radiopost.apk", 0, apk.length()).use { out ->
                apk.inputStream().use { it.copyTo(out) }
                s.fsync(out)
            }
            listen(c)
            val intent = Intent(ACTION).setPackage(c.packageName)
            val pending = PendingIntent.getBroadcast(c, id, intent, PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            s.commit(pending.intentSender)
        }
    }

    private var receiver: BroadcastReceiver? = null

    private fun listen(c: Context) {
        if (receiver != null) return
        val app = c.applicationContext
        val r = object : BroadcastReceiver() {
            override fun onReceive(ctx: Context, intent: Intent) {
                when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
                    PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                        @Suppress("DEPRECATION")
                        val confirm = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                        confirm?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)?.let { ctx.startActivity(it) }
                        said = "confirm the update on the screen Android shows"
                    }
                    PackageInstaller.STATUS_SUCCESS -> said = "updated"
                    else -> said = "Android did not install the update: " +
                        (intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: "no reason given")
                }
            }
        }
        val filter = IntentFilter(ACTION)
        if (Build.VERSION.SDK_INT >= 33) app.registerReceiver(r, filter, Context.RECEIVER_NOT_EXPORTED)
        else app.registerReceiver(r, filter)
        receiver = r
    }

    private fun fetch(address: String): ByteArray {
        var url = URL(address)
        repeat(5) {
            val c = url.openConnection() as HttpURLConnection
            c.connectTimeout = 15_000
            c.readTimeout = 60_000
            c.instanceFollowRedirects = false
            c.setRequestProperty("User-Agent", "RadioPost-Android")
            when (val code = c.responseCode) {
                in 300..399 -> {
                    val next = URL(url, c.getHeaderField("Location"))
                    c.disconnect()
                    if (next.protocol != "https") error("an update redirect left https")
                    url = next
                }
                200 -> return c.inputStream.use { it.readBytes() }
                else -> { c.disconnect(); error("the server answered $code") }
            }
        }
        error("too many redirects")
    }
}
