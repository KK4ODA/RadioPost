// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.spike

import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager

/**
 * The DigiRig Mobile's push-to-talk: the RTS line of its CP2102N serial chip, as Aether's
 * desktop keys it (`[ptt] kind = "serial"`, RTS). The CP210x takes its line settings as vendor
 * requests on the control endpoint (Silicon Labs AN571): IFC_ENABLE once, then SET_MHS with the
 * line's bit and its mask. No serial data is sent, so no driver is needed.
 */
class SerialKeyer private constructor(
    private val device: UsbDevice,
    private val connection: UsbDeviceConnection,
    private val intf: UsbInterface,
) {
    val name: String get() = device.productName ?: "CP210x %04x".format(device.productId)

    fun describe() = "$name, interface ${intf.id}"

    fun set(on: Boolean, line: KeyMethod): KeyResult {
        val value = when (line) {
            KeyMethod.RTS -> if (on) 0x0202 else 0x0200
            KeyMethod.DTR -> if (on) 0x0101 else 0x0100
            else -> return KeyResult(false, "not a serial line")
        }
        val t0 = System.nanoTime()
        val r = connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, value, intf.id, null, 0, 500)
        val ms = (System.nanoTime() - t0) / 1e6
        return if (r >= 0) KeyResult(true, "sent in %.1f ms".format(ms))
            else KeyResult(false, "refused (controlTransfer gave $r after %.1f ms)".format(ms))
    }

    fun close() {
        // both lines down before letting go, so the radio is never left keyed
        connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, 0x0300, intf.id, null, 0, 500)
        connection.releaseInterface(intf)
        connection.close()
    }

    companion object {
        const val VENDOR = 0x10c4
        private const val VENDOR_INTERFACE = 0x41
        private const val IFC_ENABLE = 0x00
        private const val SET_MHS = 0x07

        fun open(usb: UsbManager, device: UsbDevice): SerialKeyer {
            val connection = usb.openDevice(device) ?: error("the serial chip would not open")
            val intf = device.getInterface(0)
            if (!connection.claimInterface(intf, true)) {
                connection.close()
                error("claiming the serial chip was refused")
            }
            val enabled = connection.controlTransfer(VENDOR_INTERFACE, IFC_ENABLE, 1, intf.id, null, 0, 500)
            if (enabled < 0) {
                connection.close()
                error("the serial chip refused to start (IFC_ENABLE gave $enabled)")
            }
            // both lines down: the radio unkeyed
            connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, 0x0300, intf.id, null, 0, 500)
            return SerialKeyer(device, connection, intf)
        }
    }
}
