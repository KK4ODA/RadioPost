// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.content.Context
import android.system.Os
import java.io.File
import java.util.zip.GZIPInputStream
import uniffi.radiopost_android.setEngine

/**
 * The VOACAP engine, set up once a version: the program is the app's own `libvoacapl.so`
 * (Android installs it executable), its data tree comes packed in the assets. Under the app's
 * files: `engine/bin/voacapl`, a link to the program, and `engine/itshfbc`.
 */
object Engine {
    @Volatile var why: String? = "not set up yet"; private set

    @Synchronized fun setUp(context: Context) {
        if (why == null) return
        why = try {
            val dir = unpack(context)
            // the engine's runs go in the app's cache; a static glibc program must not ask the
            // kernel for restartable sequences, which Android's filter refuses
            Os.setenv("TMPDIR", context.cacheDir.path, true)
            Os.setenv("GLIBC_TUNABLES", "glibc.pthread.rseq=0", true)
            setEngine(dir.path)
        } catch (e: Exception) {
            "the engine could not be unpacked: ${e.message}"
        }
    }

    private fun unpack(context: Context): File {
        val dir = context.filesDir.resolve("engine")
        val version = context.packageManager.getPackageInfo(context.packageName, 0).longVersionCode
        val stamp = dir.resolve("version")
        val program = File(context.applicationInfo.nativeLibraryDir, "libvoacapl.so")
        val link = dir.resolve("bin/voacapl")
        if (stamp.exists() && stamp.readText() == "$version" && link.exists()) return dir
        dir.deleteRecursively()
        dir.resolve("bin").mkdirs()
        context.assets.open("engine/itshfbc.tgz").use { untar(GZIPInputStream(it), dir) }
        Os.symlink(program.path, link.path)
        stamp.writeText("$version")
        return dir
    }

    /** A plain ustar reader: files and folders only, nothing outside `into`. */
    private fun untar(input: java.io.InputStream, into: File) {
        val header = ByteArray(512)
        val root = into.canonicalPath + File.separator
        while (true) {
            if (input.readNBytes(header, 0, 512) < 512) return
            if (header.all { it == 0.toByte() }) return
            fun text(from: Int, len: Int) =
                String(header, from, len, Charsets.US_ASCII).trimEnd('\u0000', ' ')
            val prefix = text(345, 155)
            val name = text(0, 100).let { if (prefix.isEmpty()) it else "$prefix/$it" }
            val size = text(124, 12).trim().ifEmpty { "0" }.toLong(8)
            val type = header[156].toInt().toChar()
            val target = File(into, name)
            if (!target.canonicalPath.startsWith(root) && target.canonicalPath + File.separator != root) {
                error("the engine's archive names $name")
            }
            when (type) {
                '5' -> target.mkdirs()
                '0', '\u0000' -> {
                    target.parentFile?.mkdirs()
                    target.outputStream().use { out ->
                        var left = size
                        val buf = ByteArray(8192)
                        while (left > 0) {
                            val n = input.read(buf, 0, minOf(buf.size.toLong(), left).toInt())
                            if (n < 0) error("the engine's archive ends early")
                            out.write(buf, 0, n)
                            left -= n
                        }
                    }
                }
                else -> input.skipNBytes(size)
            }
            val pad = (512 - size % 512) % 512
            input.skipNBytes(pad)
        }
    }
}
