// SPDX-License-Identifier: MIT OR Apache-2.0
//! APRS through a radio's own TNC: a Kenwood TH-D74 or TH-D75, a Vero VR-N76 or VR-N7600, a
//! BTECH UV-PRO, any radio that offers KISS over Bluetooth. The radio makes and hears the
//! 1200 Bd packet itself; the app hands it AX.25 frames in KISS and takes back what it heard.
//! The Bluetooth socket is the app's (Kotlin); here is what goes through it, sans-IO.

use aetherd::kiss::framing::{Decoded, Decoder, encode};

use crate::aprs::{self, Book};

/// The longest KISS frame taken from the radio, type byte included: an AX.25 frame of 256 bytes
/// of information with eight digipeaters is under 330.
const KISS_LIMIT: usize = 1024;

/// What the radio's TNC sent, read: lines for the log, and the KISS frames to write back.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Heard {
    pub said: Vec<String>,
    pub replies: Vec<Vec<u8>>,
    /// Every AX.25 frame heard, for a connected-mode link running beside APRS.
    pub frames: Vec<Vec<u8>>,
}

/// The stream from one radio's TNC.
#[derive(Debug)]
pub struct Link {
    decoder: Decoder,
}

impl Default for Link {
    fn default() -> Self {
        Self {
            decoder: Decoder::new(KISS_LIMIT),
        }
    }
}

impl Link {
    /// Takes the next bytes from the radio (empty when nothing came: a tick), as `me`: frames
    /// heard go into `book`, a message to `me` is acknowledged, and messages not yet
    /// acknowledged go again when due.
    pub fn heard(&mut self, bytes: &[u8], book: &mut Book, me: &str, now: u64) -> Heard {
        let mut out = Heard::default();
        for d in self.decoder.push(bytes) {
            let frame = match d {
                // command 0 is a data frame; the others (TXDELAY and so on) go only to a TNC
                Decoded::Frame(f) if f.command == 0 => f.data,
                Decoded::Frame(_) => continue,
                Decoded::Malformed(why) => {
                    out.said.push(format!("TNC sent a frame not read: {why}"));
                    continue;
                }
            };
            out.frames.push(frame.clone());
            out.said.push(match aether_packet::ax25::decode(&frame) {
                Ok(f) => format!("Packet heard: {}", f.monitor()),
                Err(_) => format!("Packet heard: {} bytes, not read as AX.25", frame.len()),
            });
            if let Some((to, ack)) = book.take(&frame, me, now) {
                let info = format!(":{:<9}:{ack}", to.to_ascii_uppercase());
                match frame_of(me, &info) {
                    Ok(f) => out.replies.push(f),
                    Err(e) => out.said.push(format!("APRS acknowledgement not sent: {e}")),
                }
            }
        }
        for info in book.due(now) {
            match frame_of(me, &info) {
                Ok(f) => out.replies.push(f),
                Err(e) => out.said.push(format!("APRS message not sent again: {e}")),
            }
        }
        out
    }
}

/// An APRS frame with `info` from `me`, in KISS for the radio's TNC (port 0, data).
///
/// # Errors
/// When `me` cannot be an AX.25 source address.
pub fn frame_of(me: &str, info: &str) -> Result<Vec<u8>, String> {
    let frame = aether_packet::ax25::ui_frame(me, aprs::TOCALL, info.as_bytes(), &aprs::PATH)
        .map_err(|e| format!("{me} cannot be an APRS source: {e:?}"))?;
    Ok(encode(0, 0, &frame))
}

/// An AX.25 frame in KISS for the radio's TNC (port 0, data).
#[must_use]
pub fn kiss_of(frame: &[u8]) -> Vec<u8> {
    encode(0, 0, frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aprs::message_info;

    fn kiss(source: &str, info: &str) -> Vec<u8> {
        let f = aether_packet::ax25::ui_frame(source, aprs::TOCALL, info.as_bytes(), &["WIDE1-1"])
            .expect("frame");
        encode(0, 0, &f)
    }

    #[test]
    fn a_message_heard_through_the_tnc_is_acknowledged_through_it() {
        let mut book = Book::default();
        let mut link = Link::default();
        let me = "KK4ODA-7";
        let bytes = kiss("N0CALL", &message_info(me, "hello", "12"));
        // the socket hands the stream over in pieces
        let (a, b) = bytes.split_at(9);
        let first = link.heard(a, &mut book, me, 100);
        assert_eq!(first, Heard::default());
        let got = link.heard(b, &mut book, me, 100);
        assert_eq!(got.said.len(), 1);
        assert!(got.said[0].starts_with("Packet heard: N0CALL>APZRPA,WIDE1-1:"));
        assert_eq!(
            got.replies,
            vec![frame_of(me, &format!(":{:<9}:ack12", "N0CALL")).expect("ack")]
        );
        assert_eq!(book.heard[0].callsign, "N0CALL");
    }

    #[test]
    fn an_unacknowledged_message_goes_again_on_a_tick() {
        let mut book = Book::default();
        let mut link = Link::default();
        let me = "KK4ODA-7";
        let (id, info) = book.outgoing(me, "N0CALL", "back", 200);
        assert!(link.heard(&[], &mut book, me, 210).replies.is_empty());
        let again = link.heard(&[], &mut book, me, 231);
        assert_eq!(again.replies, vec![frame_of(me, &info).expect("frame")]);
        let ack = kiss("N0CALL", &format!(":{me:<9}:ack{id}"));
        assert!(link.heard(&ack, &mut book, me, 240).replies.is_empty());
        assert!(link.heard(&[], &mut book, me, 400).replies.is_empty());
    }

    #[test]
    fn a_tnc_parameter_frame_and_noise_are_not_packets() {
        let mut book = Book::default();
        let mut link = Link::default();
        let mut bytes = vec![0x55, 0xAA]; // before the first FEND: skipped
        bytes.extend(encode(0, 1, &[50])); // TXDELAY
        let got = link.heard(&bytes, &mut book, "KK4ODA-7", 1);
        assert_eq!(got, Heard::default());
        assert!(book.heard.is_empty());
    }
}
