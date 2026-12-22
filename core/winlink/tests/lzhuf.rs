// SPDX-License-Identifier: MIT OR Apache-2.0
//! LZHUF against wl2k-go's streams (`tests/data/README.md`).

use radiopost_winlink::lzhuf::{self, Error};

const SAMPLES: [(&[u8], &[u8]); 2] = [
    (
        include_bytes!("data/gettysburg.txt"),
        include_bytes!("data/gettysburg.txt.lzh"),
    ),
    (
        include_bytes!("data/pi.txt"),
        include_bytes!("data/pi.txt.lzh"),
    ),
];

#[test]
fn compresses_byte_for_byte_as_wl2k_go() {
    for (plain, packed) in SAMPLES {
        assert_eq!(lzhuf::compress(plain), packed);
    }
}

#[test]
fn reads_wl2k_go_streams() {
    for (plain, packed) in SAMPLES {
        assert_eq!(lzhuf::decompress(packed, u32::MAX).unwrap(), plain);
    }
}

#[test]
fn round_trips_short_and_empty_inputs() {
    for plain in [
        &b""[..],
        b"a",
        b"ab",
        b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ] {
        assert_eq!(
            lzhuf::decompress(&lzhuf::compress(plain), u32::MAX).unwrap(),
            plain
        );
    }
    let all: Vec<u8> = (0..20_000u32).map(|i| (i * 7919 % 251) as u8).collect();
    assert_eq!(
        lzhuf::decompress(&lzhuf::compress(&all), u32::MAX).unwrap(),
        all
    );
}

#[test]
fn refuses_damaged_streams() {
    let packed = SAMPLES[0].1;
    assert_eq!(
        lzhuf::decompress(&packed[..5], u32::MAX),
        Err(Error::NoHeader)
    );
    assert_eq!(
        lzhuf::decompress(&packed[..10], u32::MAX),
        Err(Error::Truncated)
    );
    let mut flipped = packed.to_vec();
    flipped[0] ^= 1;
    assert_eq!(lzhuf::decompress(&flipped, u32::MAX), Err(Error::Checksum));
    assert_eq!(lzhuf::decompress(packed, 100), Err(Error::TooLarge(1548)));
    // Damage anywhere is refused, never a panic.
    for at in 6..packed.len() {
        let mut bad = packed.to_vec();
        bad[at] ^= 0x55;
        assert!(lzhuf::decompress(&bad, u32::MAX).is_err(), "byte {at}");
    }
}
