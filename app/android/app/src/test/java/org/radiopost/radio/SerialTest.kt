// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The CDC-ACM port's pure parts: which interfaces it uses and what it sends. */
class SerialTest {
    private val audio = 0x01 to 0x01
    private val stream = 0x01 to 0x02
    private val acm = Serial.CLASS_COMM to Serial.SUBCLASS_ACM
    private val data = Serial.CLASS_DATA to 0x00

    @Test fun aRadioWithSoundAndSerialOnOneCable() {
        // Sound card first (control, speaker, microphone), then the IAD pair of the serial port.
        assertEquals(3 to 4, Serial.acmOf(listOf(audio, stream, stream, acm, data)))
    }

    @Test fun theDataInterfaceAfterItsControlOne() {
        assertEquals(2 to 3, Serial.acmOf(listOf(data, stream, acm, data)))
    }

    @Test fun aSoundCardAloneIsNoSerialPort() {
        assertNull(Serial.acmOf(listOf(audio, stream, stream)))
        assertNull(Serial.acmOf(listOf(acm)))
    }

    @Test fun lineCodingIs8N1AtTheSpeed() {
        assertArrayEquals(byteArrayOf(0x00, 0xc2.toByte(), 0x01, 0x00, 0, 0, 8), Serial.lineCoding(115_200))
        assertArrayEquals(byteArrayOf(0x80.toByte(), 0x25, 0x00, 0x00, 0, 0, 8), Serial.lineCoding(9_600))
    }

    @Test fun rtsIsBitOneAndDtrBitZero() {
        assertEquals(0, Serial.lineState(rts = false, dtr = false))
        assertEquals(2, Serial.lineState(rts = true, dtr = false))
        assertEquals(1, Serial.lineState(rts = false, dtr = true))
        assertEquals(3, Serial.lineState(rts = true, dtr = true))
    }
}
