// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.spike

import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager

/** The ways the spike tries to reach the CM108's GPIO; which one works is a finding. */
enum class KeyMethod(val label: String) {
    RTS("Serial RTS (DigiRig Mobile)"),
    DTR("Serial DTR"),
    CLAIM("HID SET_REPORT, interface claimed"),
    NO_CLAIM("HID SET_REPORT, interface not claimed"),
    DEVICE("SET_REPORT to the device"),
    VOX("None (the radio's VOX keys)"),
    ;

    val serial: Boolean get() = this == RTS || this == DTR
}

data class KeyResult(val ok: Boolean, val text: String) {
    override fun toString() = text
}

/**
 * The DigiRig Lite's push-to-talk: GPIO3 of its CM108 codec, set by the five-byte HID output
 * report Aether's desktop sends (`ptt.rs`'s `gpio_report`, the report ID left off here since
 * the report number goes in wValue).
 */
class Keyer private constructor(
    private val device: UsbDevice,
    private val connection: UsbDeviceConnection,
    private val hid: UsbInterface?,
) {
    private var claimed = false

    val name: String get() = device.productName ?: "C-Media %04x".format(device.productId)

    fun describe(): String =
        "$name, HID interface ${hid?.id ?: "none"}, ${device.interfaceCount} interfaces"

    fun set(on: Boolean, method: KeyMethod): KeyResult {
        val hid = hid ?: return KeyResult(false, "the device has no HID interface")
        val report = byteArrayOf(0, if (on) GPIO3 else 0, GPIO3, 0)
        if (method == KeyMethod.CLAIM && !claimed) {
            claimed = connection.claimInterface(hid, true)
            if (!claimed) return KeyResult(false, "claiming the HID interface was refused")
        }
        val (type, index) = when (method) {
            KeyMethod.DEVICE -> REQUEST_CLASS_DEVICE to 0
            else -> REQUEST_CLASS_INTERFACE to hid.id
        }
        val t0 = System.nanoTime()
        val sent = connection.controlTransfer(type, SET_REPORT, OUTPUT_REPORT, index, report, report.size, 500)
        val ms = (System.nanoTime() - t0) / 1e6
        return if (sent == report.size) {
            KeyResult(true, "sent in %.1f ms".format(ms))
        } else {
            KeyResult(false, "refused (controlTransfer gave $sent after %.1f ms)".format(ms))
        }
    }

    fun close() {
        if (claimed) hid?.let { connection.releaseInterface(it) }
        connection.close()
    }

    companion object {
        private const val GPIO3: Byte = 0x04
        private const val REQUEST_CLASS_INTERFACE = 0x21
        private const val REQUEST_CLASS_DEVICE = 0x20
        private const val SET_REPORT = 0x09
        private const val OUTPUT_REPORT = 0x0200

        fun open(usb: UsbManager, device: UsbDevice): Keyer {
            val connection = usb.openDevice(device) ?: error("the device would not open")
            val hid = (0 until device.interfaceCount)
                .map { device.getInterface(it) }
                .firstOrNull { it.interfaceClass == UsbConstants.USB_CLASS_HID }
            return Keyer(device, connection, hid)
        }
    }
}
