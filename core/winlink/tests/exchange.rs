// SPDX-License-Identifier: MIT OR Apache-2.0
//! A whole exchange over TCP with a stand-in for Winlink's server.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::thread;

use radiopost_winlink::exchange::{self, Account};
use radiopost_winlink::lzhuf;
use radiopost_winlink::mailbox::{Folder, Mailbox};
use radiopost_winlink::message::{Draft, Message};

fn read_until(
    s: &mut TcpStream,
    buf: &mut Vec<u8>,
    done: impl Fn(&[u8]) -> Option<usize>,
) -> Vec<u8> {
    let mut chunk = [0u8; 512];
    loop {
        if let Some(end) = done(buf) {
            return buf.drain(..end).collect();
        }
        let n = s.read(&mut chunk).unwrap();
        assert!(n > 0, "the client closed early");
        buf.extend_from_slice(&chunk[..n]);
    }
}

fn line_ending_with(tail: &'static [u8]) -> impl Fn(&[u8]) -> Option<usize> {
    move |b: &[u8]| {
        b.windows(tail.len())
            .position(|w| w == tail)
            .map(|i| i + tail.len())
    }
}

/// The end of one binary transfer.
fn transfer_end(b: &[u8]) -> Option<usize> {
    if b.len() < 2 {
        return None;
    }
    let mut at = 2 + usize::from(b[1]);
    loop {
        match b.get(at)? {
            2 => at += 2 + usize::from(*b.get(at + 1)?),
            4 => return (b.len() >= at + 2).then_some(at + 2),
            x => panic!("unexpected byte {x}"),
        }
    }
}

fn transfer(title: &str, packed: &[u8]) -> Vec<u8> {
    let mut out = vec![1, u8::try_from(title.len() + 3).unwrap()];
    out.extend_from_slice(title.as_bytes());
    out.extend_from_slice(b"\x000\x00");
    let mut sum: u32 = 0;
    for c in packed.chunks(125) {
        out.push(2);
        out.push(u8::try_from(c.len()).unwrap());
        out.extend_from_slice(c);
        sum = c.iter().fold(sum, |s, &b| s.wrapping_add(u32::from(b)));
    }
    out.push(4);
    out.push(sum.wrapping_neg().to_le_bytes()[0]);
    out
}

fn draft(mid: &str, from: &str, to: &str, subject: &str) -> Message {
    Message::from_draft(&Draft {
        mid: mid.into(),
        from: from.into(),
        to: vec![to.into()],
        subject: subject.into(),
        body: format!("{subject}, by Winlink.\r\n"),
        date: "2026/12/22 12:00".into(),
        ..Draft::default()
    })
    .unwrap()
}

#[test]
fn an_exchange_sends_the_outbox_and_keeps_what_arrives() {
    let dir: PathBuf = std::env::temp_dir().join(format!("rp-winlink-x-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mailbox = Mailbox::open(&dir, "KK4ODA").unwrap();
    let outgoing = draft("OUT000000001", "KK4ODA", "w1aw@example.org", "Going out");
    mailbox.put(Folder::Out, &outgoing).unwrap();
    let incoming = draft("IN0000000001", "W1AW", "KK4ODA", "Coming in");
    let incoming_bytes = incoming.to_bytes();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let server = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut buf = Vec::new();
        s.write_all(b"Callsign :\r").unwrap();
        let call = read_until(&mut s, &mut buf, line_ending_with(b"\r"));
        assert_eq!(call, b"KK4ODA\r");
        s.write_all(b"Password :\r").unwrap();
        let pass = read_until(&mut s, &mut buf, line_ending_with(b"\r"));
        assert_eq!(pass, b"CMSTelnet\r");
        s.write_all(b"[WL2K-5.0-B2FWIHJM$]\r;PQ: 23753528\rCMS via KK4ODA >\r")
            .unwrap();
        let hello = read_until(&mut s, &mut buf, line_ending_with(b"F> "));
        let hello = String::from_utf8(hello).unwrap();
        assert!(hello.contains(";PR: 72768415\r"), "{hello}");
        assert!(hello.contains("FC EM OUT000000001 "), "{hello}");
        let _check = read_until(&mut s, &mut buf, line_ending_with(b"\r"));
        s.write_all(b"FS +\r").unwrap();
        let sent = read_until(&mut s, &mut buf, transfer_end);
        let len = usize::from(sent[1]);
        let mut packed = Vec::new();
        let mut at = 2 + len;
        while sent[at] == 2 {
            let n = usize::from(sent[at + 1]);
            packed.extend_from_slice(&sent[at + 2..at + 2 + n]);
            at += 2 + n;
        }
        let got = lzhuf::decompress(&packed, 1 << 20).unwrap();
        // The server's turn: one message for the client.
        let packed = lzhuf::compress(&incoming_bytes);
        let offer = format!(
            "FC EM IN0000000001 {} {} 0\r",
            incoming_bytes.len(),
            packed.len()
        );
        let sum = offer
            .bytes()
            .fold(0u32, |a, b| a.wrapping_add(u32::from(b)));
        s.write_all(offer.as_bytes()).unwrap();
        s.write_all(format!("F> {:02X}\r", sum.wrapping_neg() & 0xff).as_bytes())
            .unwrap();
        let answer = read_until(&mut s, &mut buf, line_ending_with(b"\r"));
        assert_eq!(answer, b"FS +\r");
        s.write_all(&transfer("Coming in", &packed)).unwrap();
        let ff = read_until(&mut s, &mut buf, line_ending_with(b"\r"));
        assert_eq!(ff, b"FF\r");
        s.write_all(b"FQ\r").unwrap();
        got
    });

    let account = Account {
        callsign: "kk4oda".into(),
        password: Some("FOOBAR".into()),
        locator: "EM73WT".into(),
        agent: ("RadioPost".into(), "0.5.0".into()),
    };
    let mut events = 0;
    let report = exchange::with_cms(&address, &mailbox, &account, |_| events += 1).unwrap();
    let delivered = server.join().unwrap();
    assert_eq!(delivered, outgoing.to_bytes());
    assert_eq!(report.sent, ["OUT000000001"]);
    assert_eq!(report.received, ["IN0000000001"]);
    assert_eq!(report.remote, "[WL2K-5.0-B2FWIHJM$]");
    assert!(events > 3);
    let out = mailbox.list(Folder::Out).unwrap();
    assert!(out.is_empty(), "left in the outbox: {out:?}");
    assert_eq!(mailbox.list(Folder::Sent).unwrap()[0].mid, "OUT000000001");
    assert_eq!(mailbox.get(Folder::In, "IN0000000001").unwrap(), incoming);
    std::fs::remove_dir_all(dir).unwrap();
}
