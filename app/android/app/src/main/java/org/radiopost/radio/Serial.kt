// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import uniffi.radiopost_android.CatPort

/**
 * A USB serial port that keys the radio by one of its lines (RTS or DTR) and carries its CAT.
 * Two kinds: Silicon Labs' CP210x (the DigiRig Mobile, the FT5D and K1 cables, most radios'
 * own USB ports) and the USB standard's CDC-ACM, which radios with one USB cable for sound and
 * serial use when their own microcontroller makes the port (the FX-4CR, the QMX).
 */
interface SerialPort : UsbKeyer {
    /** The port's data at `baud`, 8N1, for the radio's CAT; null when the port refuses it. */
    fun cat(baud: Int): CatPort?
}

object Serial {
    const val SILABS_VENDOR = 0x10c4
    const val CLASS_COMM = 0x02
    const val SUBCLASS_ACM = 0x02
    const val CLASS_DATA = 0x0a

    /** The serial port to use: a CP210x first, then any CDC-ACM port. */
    fun find(devices: Collection<UsbDevice>): UsbDevice? =
        devices.firstOrNull { it.vendorId == SILABS_VENDOR }
            ?: devices.firstOrNull { d -> acmOf(classes(d)) != null }

    fun open(usb: UsbManager, device: UsbDevice, line: String): SerialPort =
        if (device.vendorId == SILABS_VENDOR) Cp210x.open(usb, device, line) else CdcAcm.open(usb, device, line)

    private fun classes(d: UsbDevice): List<Pair<Int, Int>> =
        (0 until d.interfaceCount).map { d.getInterface(it).let { i -> i.interfaceClass to i.interfaceSubclass } }

    /**
     * Which interfaces of a device make a CDC-ACM port, given each interface's class and
     * subclass in order: the index of its control interface (or null when the device has only
     * the data interface) and of its data interface. Null when the device has no such port.
     */
    fun acmOf(classes: List<Pair<Int, Int>>): Pair<Int?, Int>? {
        val control = classes.indexOfFirst { it.first == CLASS_COMM && it.second == SUBCLASS_ACM }
        if (control >= 0) {
            // The data interface that follows its control interface (an IAD pair); else the first.
            val after = (control + 1 until classes.size).firstOrNull { classes[it].first == CLASS_DATA }
            val data = after ?: classes.indexOfFirst { it.first == CLASS_DATA }
            return if (data >= 0) control to data else null
        }
        return null
    }

    /** CDC's SET_LINE_CODING body: the speed, one stop bit, no parity, 8 data bits. */
    fun lineCoding(baud: Int): ByteArray = byteArrayOf(
        baud.toByte(), (baud shr 8).toByte(), (baud shr 16).toByte(), (baud shr 24).toByte(), 0, 0, 8,
    )

    /** CDC's SET_CONTROL_LINE_STATE value: DTR is bit 0, RTS bit 1. */
    fun lineState(rts: Boolean, dtr: Boolean): Int = (if (dtr) 1 else 0) or (if (rts) 2 else 0)

    /** A [CatPort] over a port's bulk endpoints. */
    internal fun catPort(
        connection: UsbDeviceConnection,
        input: UsbEndpoint,
        output: UsbEndpoint,
        name: String,
        purge: () -> Unit,
    ): CatPort = object : CatPort {
        override fun write(bytes: ByteArray): String? {
            var at = 0
            while (at < bytes.size) {
                val n = connection.bulkTransfer(output, bytes, at, bytes.size - at, 1000)
                if (n <= 0) return "the serial port did not take the command (gave $n)"
                at += n
            }
            return null
        }

        override fun read(max: UInt, waitMs: UInt): ByteArray {
            val buf = ByteArray(maxOf(input.maxPacketSize, max.toInt().coerceAtMost(4096)))
            val n = connection.bulkTransfer(input, buf, buf.size, waitMs.toInt().coerceAtLeast(1))
            return if (n > 0) buf.copyOf(minOf(n, max.toInt())) else ByteArray(0)
        }

        override fun clear() {
            purge()
            val buf = ByteArray(input.maxPacketSize)
            while (connection.bulkTransfer(input, buf, buf.size, 5) > 0) Unit
        }

        override fun describe(): String = name
    }

    internal fun bulk(intf: UsbInterface): Pair<UsbEndpoint, UsbEndpoint>? {
        val endpoints = (0 until intf.endpointCount).map { intf.getEndpoint(it) }
            .filter { it.type == UsbConstants.USB_ENDPOINT_XFER_BULK }
        val input = endpoints.firstOrNull { it.direction == UsbConstants.USB_DIR_IN } ?: return null
        val output = endpoints.firstOrNull { it.direction == UsbConstants.USB_DIR_OUT } ?: return null
        return input to output
    }

    fun lineName(line: String) = if (line == "dtr") "DTR" else "RTS"
}

/**
 * Silicon Labs' CP210x: lines set by vendor requests on the control endpoint (AN571),
 * IFC_ENABLE once, then SET_MHS; the speed and format by SET_BAUDRATE and SET_LINE_CTL.
 */
class Cp210x private constructor(
    private val device: UsbDevice,
    private val connection: UsbDeviceConnection,
    private val intf: UsbInterface,
    private val line: String,
) : SerialPort {
    override fun describe() = "${Serial.lineName(line)} on ${device.productName ?: "the CP210x"}"

    override fun set(on: Boolean): String? {
        val bit = if (line == "dtr") 0x01 else 0x02
        val r = connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, (bit shl 8) or (if (on) bit else 0), intf.id, null, 0, 500)
        return if (r >= 0) null else "the serial chip refused (gave $r)"
    }

    override fun close() {
        connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, 0x0300, intf.id, null, 0, 500)
        connection.releaseInterface(intf)
        connection.close()
    }

    override fun cat(baud: Int): CatPort? {
        val rate = byteArrayOf(baud.toByte(), (baud shr 8).toByte(), (baud shr 16).toByte(), (baud shr 24).toByte())
        if (connection.controlTransfer(VENDOR_INTERFACE, SET_BAUDRATE, 0, intf.id, rate, 4, 500) < 0) return null
        if (connection.controlTransfer(VENDOR_INTERFACE, SET_LINE_CTL, 0x0800, intf.id, null, 0, 500) < 0) return null
        val (input, output) = Serial.bulk(intf) ?: return null
        return Serial.catPort(connection, input, output, "${device.productName ?: "CP210x"} at $baud Bd") {
            connection.controlTransfer(VENDOR_INTERFACE, PURGE, 0x000f, intf.id, null, 0, 500)
        }
    }

    companion object {
        private const val VENDOR_INTERFACE = 0x41
        private const val IFC_ENABLE = 0x00
        private const val SET_LINE_CTL = 0x03
        private const val SET_MHS = 0x07
        private const val PURGE = 0x12
        private const val SET_BAUDRATE = 0x1e

        fun open(usb: UsbManager, device: UsbDevice, line: String): Cp210x {
            val connection = usb.openDevice(device) ?: error("the serial chip would not open")
            val intf = device.getInterface(0)
            if (!connection.claimInterface(intf, true)) {
                connection.close()
                error("claiming the serial chip was refused")
            }
            if (connection.controlTransfer(VENDOR_INTERFACE, IFC_ENABLE, 1, intf.id, null, 0, 500) < 0) {
                connection.close()
                error("the serial chip refused to start")
            }
            connection.controlTransfer(VENDOR_INTERFACE, SET_MHS, 0x0300, intf.id, null, 0, 500)
            return Cp210x(device, connection, intf, line)
        }
    }
}

/**
 * A CDC-ACM port (USB's Communications Device Class): the lines by SET_CONTROL_LINE_STATE and
 * the speed by SET_LINE_CODING, both class requests to the control interface; data on the data
 * interface's bulk endpoints. Both lines start low, so a radio keyed by DTR is not keyed at open.
 * The radio's sound card is another interface of the same device, which Android's audio keeps.
 */
class CdcAcm private constructor(
    private val device: UsbDevice,
    private val connection: UsbDeviceConnection,
    private val control: UsbInterface?,
    private val data: UsbInterface,
    private val line: String,
) : SerialPort {
    private var rts = false
    private var dtr = false
    private val target get() = (control ?: data).id

    override fun describe() = "${Serial.lineName(line)} on ${device.productName ?: "the radio's USB port"}"

    override fun set(on: Boolean): String? {
        if (line == "dtr") dtr = on else rts = on
        return lines()
    }

    private fun lines(): String? {
        val r = connection.controlTransfer(CLASS_INTERFACE, SET_CONTROL_LINE_STATE, Serial.lineState(rts, dtr), target, null, 0, 500)
        return if (r >= 0) null else "the radio's USB port refused the line (gave $r)"
    }

    override fun close() {
        rts = false
        dtr = false
        lines()
        control?.let { connection.releaseInterface(it) }
        connection.releaseInterface(data)
        connection.close()
    }

    override fun cat(baud: Int): CatPort? {
        val coding = Serial.lineCoding(baud)
        if (connection.controlTransfer(CLASS_INTERFACE, SET_LINE_CODING, 0, target, coding, coding.size, 500) < 0) return null
        val (input, output) = Serial.bulk(data) ?: return null
        return Serial.catPort(connection, input, output, "${device.productName ?: "USB serial"} at $baud Bd") {}
    }

    companion object {
        private const val CLASS_INTERFACE = 0x21
        private const val SET_LINE_CODING = 0x20
        private const val SET_CONTROL_LINE_STATE = 0x22

        fun open(usb: UsbManager, device: UsbDevice, line: String): CdcAcm {
            val classes = (0 until device.interfaceCount).map { device.getInterface(it).let { i -> i.interfaceClass to i.interfaceSubclass } }
            val (c, d) = Serial.acmOf(classes) ?: error("the device has no serial port")
            val connection = usb.openDevice(device) ?: error("the radio's USB port would not open")
            val control = c?.let { device.getInterface(it) }
            val data = device.getInterface(d)
            for (i in listOfNotNull(control, data)) {
                if (!connection.claimInterface(i, true)) {
                    connection.close()
                    error("claiming the radio's USB serial port was refused")
                }
            }
            val port = CdcAcm(device, connection, control, data, line)
            port.lines()?.let { port.close(); error(it) }
            return port
        }
    }
}
