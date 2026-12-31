// SPDX-License-Identifier: MIT OR Apache-2.0
//! A B2F session against a scripted Winlink server.

use std::collections::HashSet;

use radiopost_winlink::b2f::{Config, Error, Event, Outgoing, Session};
use radiopost_winlink::lzhuf;

const BANNER: &[u8] = b"[WL2K-5.0-B2FWIHJM$]\r;PQ: 23753528\rCMS via KK4ODA >\r";

fn config(outbound: Vec<Outgoing>) -> Config {
    Config {
        mycall: "kk4oda".into(),
        targetcall: "wl2k".into(),
        locator: "EM73WT".into(),
        password: Some("FOOBAR".into()),
        agent: ("RadioPost".into(), "0.5.0".into()),
        outbound,
        have: HashSet::from(["OLDMID000001".to_string()]),
    }
}

fn events(s: &mut Session) -> Vec<Event> {
    std::iter::from_fn(|| s.next_event()).collect()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The proposal lines and their checksum line, as a server writes them.
fn proposals(lines: &[String]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut sum: u32 = 0;
    for l in lines {
        let l = format!("{l}\r");
        sum = l.bytes().fold(sum, |s, b| s.wrapping_add(u32::from(b)));
        out.extend_from_slice(l.as_bytes());
    }
    out.extend_from_slice(format!("F> {:02X}\r", sum.wrapping_neg() & 0xff).as_bytes());
    out
}

/// A message's binary transfer, as a server writes it.
fn transfer(title: &str, packed: &[u8]) -> Vec<u8> {
    let mut out = vec![1, u8::try_from(title.len() + 3).unwrap()];
    out.extend_from_slice(title.as_bytes());
    out.extend_from_slice(b"\x000\x00");
    let mut sum: u32 = 0;
    for c in packed.chunks(250) {
        out.push(2);
        out.push(u8::try_from(c.len()).unwrap());
        out.extend_from_slice(c);
        sum = c.iter().fold(sum, |s, &b| s.wrapping_add(u32::from(b)));
    }
    out.push(4);
    out.push(sum.wrapping_neg().to_le_bytes()[0]);
    out
}

/// Reads a binary transfer the session wrote; returns the title and the compressed bytes.
fn read_transfer(b: &[u8]) -> (String, Vec<u8>, usize) {
    assert_eq!(b[0], 1);
    let len = usize::from(b[1]);
    let fields = &b[2..2 + len];
    let title = text(&fields[..fields.iter().position(|&x| x == 0).unwrap()]);
    let mut at = 2 + len;
    let mut data = Vec::new();
    let mut sum: u32 = 0;
    while b[at] == 2 {
        let n = usize::from(b[at + 1]);
        assert!(n <= 125, "blocks of at most 125 bytes");
        data.extend_from_slice(&b[at + 2..at + 2 + n]);
        sum = b[at + 2..at + 2 + n]
            .iter()
            .fold(sum, |s, &x| s.wrapping_add(u32::from(x)));
        at += 2 + n;
    }
    assert_eq!(b[at], 4);
    assert_eq!((sum + u32::from(b[at + 1])) & 0xff, 0, "checksum");
    (title, data, at + 2)
}

#[test]
fn the_login_answers_the_challenge_and_an_empty_session_ends() {
    let mut s = Session::new(config(vec![]));
    s.feed(BANNER).unwrap();
    let out = text(&s.take_output());
    assert_eq!(
        out,
        ";FW: KK4ODA\r[RadioPost-0.5.0-B2FHM$]\r;PR: 72768415\r; wl2k DE KK4ODA (EM73WT)\rFF\r"
    );
    assert_eq!(
        events(&mut s),
        vec![Event::Remote("[WL2K-5.0-B2FWIHJM$]".into())]
    );
    s.feed(b"FQ\r").unwrap();
    assert!(s.is_done());
    assert_eq!(events(&mut s), vec![Event::Done]);
}

#[test]
fn a_message_from_the_server_is_taken_and_one_already_held_is_refused() {
    let body = b"Mid: NEWMID000001\r\nSubject: Hello\r\nBody: 5\r\n\r\nHello".to_vec();
    let packed = lzhuf::compress(&body);
    let mut s = Session::new(config(vec![]));
    s.feed(BANNER).unwrap();
    s.take_output();
    let offers = proposals(&[
        format!("FC EM NEWMID000001 {} {} 0", body.len(), packed.len()),
        "FC EM OLDMID000001 100 80 0".into(),
    ]);
    s.feed(b";PM: KK4ODA NEWMID000001 52 W1AW@winlink.org Hello\r")
        .unwrap();
    s.feed(&offers).unwrap();
    assert_eq!(text(&s.take_output()), "FS +-\r");
    // Arrives in pieces, as a radio link delivers it.
    for piece in transfer("Hello", &packed).chunks(7) {
        s.feed(piece).unwrap();
    }
    let got = events(&mut s);
    assert!(got.contains(&Event::Pending {
        mid: "NEWMID000001".into(),
        size: 52,
        from: "W1AW@winlink.org".into(),
        subject: "Hello".into(),
    }));
    assert!(got.contains(&Event::Received {
        mid: "NEWMID000001".into(),
        data: body
    }));
    // Our turn, nothing to send.
    assert_eq!(text(&s.take_output()), "FF\r");
    s.feed(b"FQ\r").unwrap();
    assert!(s.is_done());
}

#[test]
fn a_message_goes_and_counts_as_sent_once_the_server_goes_on() {
    let data = b"Mid: OUTMID000001\r\nSubject: Test\r\nBody: 2\r\n\r\nHi".repeat(20);
    let mut s = Session::new(config(vec![Outgoing {
        mid: "OUTMID000001".into(),
        subject: "Test".into(),
        data: data.clone(),
    }]));
    s.feed(BANNER).unwrap();
    let out = text(&s.take_output());
    let mut lines: Vec<&str> = out.split('\r').filter(|l| !l.is_empty()).collect();
    let check = lines.pop().unwrap();
    let offer = lines.pop().unwrap();
    assert!(offer.starts_with(&format!("FC EM OUTMID000001 {} ", data.len())));
    let sum = format!("{offer}\r")
        .bytes()
        .fold(0u32, |s, b| s.wrapping_add(u32::from(b)));
    assert_eq!(check, format!("F> {:02X}", sum.wrapping_neg() & 0xff));

    s.feed(b"FS +\r").unwrap();
    let sent = s.take_output();
    let (title, packed, end) = read_transfer(&sent);
    assert_eq!(end, sent.len());
    assert_eq!(title, "Test");
    assert_eq!(lzhuf::decompress(&packed, 1 << 20).unwrap(), data);
    assert!(
        !events(&mut s)
            .iter()
            .any(|e| matches!(e, Event::Sent { .. }))
    );

    // The server has nothing for us: both have said FF, so we end.
    s.feed(b"FF\r").unwrap();
    assert_eq!(text(&s.take_output()), "FQ\r");
    let got = events(&mut s);
    assert_eq!(
        got,
        vec![
            Event::Sent {
                mid: "OUTMID000001".into()
            },
            Event::Done
        ]
    );
    assert!(s.is_done());
}

#[test]
fn a_refused_login_says_so() {
    let mut s = Session::new(config(vec![]));
    s.feed(BANNER).unwrap();
    s.take_output();
    let err = s
        .feed(b"*** Secure login failed - account password does not match.\r")
        .unwrap_err();
    assert!(matches!(err, Error::LoginFailed(_)));
    assert!(s.is_done());
}

#[test]
fn a_program_not_on_winlinks_list_is_said_plainly() {
    let mut s = Session::new(config(vec![]));
    s.feed(BANNER).unwrap();
    s.take_output();
    let err = s
        .feed(b"*** Unknown client types are not allowed on production servers\r")
        .unwrap_err();
    assert!(matches!(err, Error::ClientNotListed(_)));
    let said = err.to_string();
    assert!(
        said.starts_with("Winlink does not accept RadioPost yet."),
        "{said}"
    );
    assert!(said.contains("Unknown client types"), "{said}");
    assert!(s.is_done());
}

#[test]
fn a_challenge_without_a_password_is_refused_before_anything_goes() {
    let mut c = config(vec![]);
    c.password = None;
    let mut s = Session::new(c);
    assert_eq!(s.feed(BANNER).unwrap_err(), Error::PasswordNeeded);
    let out = s.take_output();
    assert!(out.is_empty(), "output after the end: {out:?}");
}

#[test]
fn a_damaged_proposal_checksum_ends_the_session() {
    let mut s = Session::new(config(vec![]));
    s.feed(BANNER).unwrap();
    s.take_output();
    let err = s.feed(b"FC EM NEWMID000001 10 8 0\rF> 00\r").unwrap_err();
    assert!(matches!(err, Error::Protocol(_)));
}

#[test]
fn a_station_that_does_not_speak_b2f_is_refused() {
    let mut s = Session::new(config(vec![]));
    let err = s.feed(b"[RMS-1.0-HM$]\r>\r").unwrap_err();
    assert!(matches!(err, Error::NotB2f(_)));
}
