// SPDX-License-Identifier: MIT OR Apache-2.0
//! LZHUF, the compression every B2F message travels in.
//!
//! LZHUF is LZSS (Haruhiko Okumura, 1988) whose output is coded by an adaptive Huffman code
//! (Haruyasu Yoshizaki). LZSS replaces a string seen in the last 2,048 bytes by a pointer to it
//! (how far back, how long); the Huffman code then gives frequent symbols short codes, and learns
//! which are frequent as it goes, so no table is sent. The authors' licence is "use, distribute,
//! and modify this program freely" (Russell Marks's survey of them, comp.compression,
//! 15 Aug 2001). This is a new Rust implementation of their published algorithm, checked byte for
//! byte against the streams wl2k-go's coder makes (`tests/lzhuf.rs`), since Winlink's programs
//! and Pat must read what it writes.
//!
//! B2F's form puts a header before the stream: a CRC-16 (XMODEM's, polynomial 0x1021) of what
//! follows it, then the uncompressed length as 32 bits little-endian. [`compress`] and
//! [`decompress`] make and read that form.

use std::fmt;

/// The window: how far back a pointer reaches.
const N: usize = 2048;
/// The longest string one pointer stands for.
const F: usize = 60;
/// A string this long or shorter is sent as characters, not as a pointer.
const THRESHOLD: usize = 2;
/// The tree's "no node".
const NIL: usize = N;
/// The symbols: 256 characters and the lengths 3 to 60.
const N_CHAR: usize = 256 - THRESHOLD + F;
/// The Huffman tree's size.
const T: usize = N_CHAR * 2 - 1;
/// The Huffman tree's root.
const R: usize = T - 1;
/// When the root's count reaches this, every count is halved.
const MAX_FREQ: u32 = 0x8000;

/// Why a stream could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Shorter than its header.
    NoHeader,
    /// The stream ended before the length its header states.
    Truncated,
    /// The CRC does not match, or the stream decodes to another length than its header states.
    Checksum,
    /// The header states a length over the limit the caller set.
    TooLarge(u32),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoHeader => write!(f, "lzhuf: shorter than its header"),
            Error::Truncated => write!(f, "lzhuf: the stream ends early"),
            Error::Checksum => write!(f, "lzhuf: invalid checksum"),
            Error::TooLarge(n) => write!(f, "lzhuf: states {n} bytes, over the limit"),
        }
    }
}

impl std::error::Error for Error {}

/// Compresses `data` into B2F's form (CRC, length, stream).
///
/// # Panics
///
/// When `data` is 4 GiB or more, which no B2F message is.
#[must_use]
pub fn compress(data: &[u8]) -> Vec<u8> {
    let size = u32::try_from(data.len()).expect("under 4 GiB");
    let stream = Encoder::new().encode(data);
    let mut body = Vec::with_capacity(4 + stream.len());
    body.extend_from_slice(&size.to_le_bytes());
    body.extend_from_slice(&stream);
    let mut out = Vec::with_capacity(2 + body.len());
    out.extend_from_slice(&crc16(&body).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// Reads B2F's form back, refusing a stated length over `limit` bytes.
///
/// # Errors
///
/// When the header is missing, the stream is cut short, the CRC or the length disagree, or the
/// stated length is over `limit`.
pub fn decompress(data: &[u8], limit: u32) -> Result<Vec<u8>, Error> {
    if data.len() < 6 {
        return Err(Error::NoHeader);
    }
    let crc = u16::from_le_bytes([data[0], data[1]]);
    let size = u32::from_le_bytes([data[2], data[3], data[4], data[5]]);
    if size > limit {
        return Err(Error::TooLarge(size));
    }
    let out = decode(&data[6..], size as usize)?;
    if crc16(&data[2..]) != crc {
        return Err(Error::Checksum);
    }
    Ok(out)
}

/// The CRC of B2F's header: CRC-16/XMODEM, computed as its authors did, by running two zero bytes
/// through a table-driven shift register after the data.
#[must_use]
pub fn crc16(data: &[u8]) -> u16 {
    let mut sum: u16 = 0;
    for &b in data.iter().chain(&[0, 0]) {
        sum = (sum << 8) ^ CRC_TABLE[usize::from(sum >> 8)] ^ u16::from(b);
    }
    sum
}

const CRC_TABLE: [u16; 256] = {
    let mut table = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        #[allow(clippy::cast_possible_truncation)]
        let mut c = (i as u16) << 8;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000 == 0 {
                c << 1
            } else {
                (c << 1) ^ 0x1021
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

/// The adaptive Huffman tree, the same at both ends: each symbol coded moves it.
struct Huffman {
    /// Each node's count; `freq[T]` is a sentinel larger than any count.
    freq: [u32; T + 1],
    /// Each node's parent; `prnt[T + c]` is symbol `c`'s leaf.
    prnt: [usize; T + N_CHAR],
    /// Each inner node's first child (the second is the next); a leaf holds `T + symbol`.
    son: [usize; T],
}

impl Huffman {
    fn new() -> Box<Self> {
        let mut h = Box::new(Huffman {
            freq: [0; T + 1],
            prnt: [0; T + N_CHAR],
            son: [0; T],
        });
        for i in 0..N_CHAR {
            h.freq[i] = 1;
            h.son[i] = i + T;
            h.prnt[i + T] = i;
        }
        let (mut i, mut j) = (0, N_CHAR);
        while j <= R {
            h.freq[j] = h.freq[i] + h.freq[i + 1];
            h.son[j] = i;
            h.prnt[i] = j;
            h.prnt[i + 1] = j;
            i += 2;
            j += 1;
        }
        h.freq[T] = 0xffff;
        h.prnt[R] = 0;
        h
    }

    /// Halves every count and builds the tree again, keeping the nodes in count order.
    fn reconst(&mut self) {
        let mut j = 0;
        for i in 0..T {
            if self.son[i] >= T {
                self.freq[j] = self.freq[i].div_ceil(2);
                self.son[j] = self.son[i];
                j += 1;
            }
        }
        let (mut i, mut j) = (0, N_CHAR);
        while j < T {
            let f = self.freq[i] + self.freq[i + 1];
            let mut k = j;
            while f < self.freq[k - 1] {
                k -= 1;
            }
            self.freq.copy_within(k..j, k + 1);
            self.freq[k] = f;
            self.son.copy_within(k..j, k + 1);
            self.son[k] = i;
            i += 2;
            j += 1;
        }
        for i in 0..T {
            let k = self.son[i];
            self.prnt[k] = i;
            if k < T {
                self.prnt[k + 1] = i;
            }
        }
    }

    /// Counts one more of symbol `c`, swapping nodes so that counts stay in order.
    #[allow(clippy::many_single_char_names)] // the names of Okumura's algorithm
    fn update(&mut self, c: usize) {
        if self.freq[R] == MAX_FREQ {
            self.reconst();
        }
        let mut c = self.prnt[c + T];
        loop {
            self.freq[c] += 1;
            let k = self.freq[c];
            if k > self.freq[c + 1] {
                let mut l = c + 1;
                while k > self.freq[l + 1] {
                    l += 1;
                }
                self.freq[c] = self.freq[l];
                self.freq[l] = k;

                let i = self.son[c];
                self.prnt[i] = l;
                if i < T {
                    self.prnt[i + 1] = l;
                }
                let j = self.son[l];
                self.son[l] = i;
                self.prnt[j] = c;
                if j < T {
                    self.prnt[j + 1] = c;
                }
                self.son[c] = j;
                c = l;
            }
            c = self.prnt[c];
            if c == 0 {
                break;
            }
        }
    }
}

/// The codes for the upper six bits of a pointer's distance, and their lengths.
const P_CODE: [u8; 64] = [
    0x00, 0x20, 0x30, 0x40, 0x50, 0x58, 0x60, 0x68, 0x70, 0x78, 0x80, 0x88, 0x90, 0x94, 0x98, 0x9C,
    0xA0, 0xA4, 0xA8, 0xAC, 0xB0, 0xB4, 0xB8, 0xBC, 0xC0, 0xC2, 0xC4, 0xC6, 0xC8, 0xCA, 0xCC, 0xCE,
    0xD0, 0xD2, 0xD4, 0xD6, 0xD8, 0xDA, 0xDC, 0xDE, 0xE0, 0xE2, 0xE4, 0xE6, 0xE8, 0xEA, 0xEC, 0xEE,
    0xF0, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFB, 0xFC, 0xFD, 0xFE, 0xFF,
];
const P_LEN: [u8; 64] = [
    3, 4, 4, 4, 5, 5, 5, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, 7, 7,
    7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8,
];

/// The same codes read the other way: from the first byte at a pointer, its upper six bits and
/// how many bits its code took. Derived from [`P_CODE`] and [`P_LEN`].
const D_TABLES: ([u8; 256], [u8; 256]) = {
    let mut code = [0u8; 256];
    let mut len = [0u8; 256];
    let mut upper = 0;
    while upper < 64 {
        let bits = P_LEN[upper] as usize;
        let first = P_CODE[upper] as usize;
        let span = 1 << (8 - bits);
        let mut b = first;
        while b < first + span {
            #[allow(clippy::cast_possible_truncation)]
            {
                code[b] = upper as u8;
            }
            len[b] = P_LEN[upper];
            b += 1;
        }
        upper += 1;
    }
    (code, len)
};

/// LZSS's search: binary trees of the strings in the window, one tree per first character.
struct Encoder {
    huff: Box<Huffman>,
    dad: Vec<usize>,
    lson: Vec<usize>,
    rson: Vec<usize>,
    text: Vec<u8>,
    match_length: usize,
    match_position: usize,
    out: Vec<u8>,
    putbuf: u32,
    putlen: u32,
}

impl Encoder {
    fn new() -> Self {
        let mut e = Encoder {
            huff: Huffman::new(),
            dad: vec![NIL; N + 1],
            lson: vec![NIL; N + 1],
            rson: vec![NIL; N + 257],
            text: vec![0; N + F - 1],
            match_length: 0,
            match_position: 0,
            out: Vec::new(),
            putbuf: 0,
            putlen: 0,
        };
        for b in &mut e.text[..N - F] {
            *b = b' ';
        }
        e
    }

    fn encode(mut self, data: &[u8]) -> Vec<u8> {
        let mut r = N - F;
        let mut s = 0;
        let mut len = 0;
        let mut last_match = 0usize;
        let mut input = data.iter().copied();

        // The look-ahead filled first, each string ending at r inserted as it comes.
        while len < F {
            let Some(c) = input.next() else { break };
            self.text[r + len] = c;
            len += 1;
            self.insert(r - len);
            last_match = 1;
        }
        let mut advance = |e: &mut Self, c: Option<u8>, len: &mut usize| {
            if let Some(c) = c {
                e.text[s] = c;
                if s < F - 1 {
                    e.text[s + N] = c;
                }
                *len += 1;
            }
            e.insert(r);
            last_match -= 1;
            if last_match == 0 {
                last_match = e.emit(r, *len);
            }
            e.delete(s);
            s = (s + 1) & (N - 1);
            r = (r + 1) & (N - 1);
            *len -= 1;
        };
        if len == F {
            for c in input {
                advance(&mut self, Some(c), &mut len);
            }
        }
        while len > 0 {
            advance(&mut self, None, &mut len);
        }
        if self.putlen > 0 {
            self.out.push(self.putbuf.to_be_bytes()[2]);
        }
        self.out
    }

    /// Codes the string at `r`: a character, or a pointer when the match is long enough.
    /// Returns how many positions it covers.
    fn emit(&mut self, r: usize, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        if self.match_length > len {
            self.match_length = len;
        }
        if self.match_length <= THRESHOLD {
            self.match_length = 1;
            self.put_symbol(usize::from(self.text[r]));
        } else {
            self.put_symbol(255 - THRESHOLD + self.match_length);
            self.put_position(self.match_position);
        }
        self.match_length
    }

    fn put_symbol(&mut self, c: usize) {
        let mut code: u32 = 0;
        let mut bits = 0;
        let mut k = self.huff.prnt[c + T];
        loop {
            code >>= 1;
            bits += 1;
            if k & 1 != 0 {
                code += 0x8000;
            }
            k = self.huff.prnt[k];
            if k == R {
                break;
            }
        }
        self.put_code(bits, code);
        self.huff.update(c);
    }

    fn put_position(&mut self, c: usize) {
        let upper = c >> 6;
        self.put_code(u32::from(P_LEN[upper]), u32::from(P_CODE[upper]) << 8);
        #[allow(clippy::cast_possible_truncation)]
        self.put_code(6, ((c & 0x3f) as u32) << 10);
    }

    /// Appends the top `l` bits of the 16-bit `c`.
    fn put_code(&mut self, l: u32, c: u32) {
        self.putbuf |= c >> self.putlen;
        self.putlen += l;
        if self.putlen < 8 {
            return;
        }
        self.out.push(self.putbuf.to_be_bytes()[2]);
        self.putlen -= 8;
        if self.putlen >= 8 {
            self.out.push(self.putbuf.to_be_bytes()[3]);
            self.putlen -= 8;
            self.putbuf = (c << (l - self.putlen)) & 0xffff;
        } else {
            self.putbuf = (self.putbuf << 8) & 0xffff;
        }
    }

    /// Puts the string at `r` into its tree, finding the longest match on the way.
    fn insert(&mut self, r: usize) {
        let mut cmp: i32 = 1;
        let mut p = N + 1 + usize::from(self.text[r]);
        self.rson[r] = NIL;
        self.lson[r] = NIL;
        self.match_length = 0;
        loop {
            if cmp >= 0 {
                if self.rson[p] == NIL {
                    self.rson[p] = r;
                    self.dad[r] = p;
                    return;
                }
                p = self.rson[p];
            } else {
                if self.lson[p] == NIL {
                    self.lson[p] = r;
                    self.dad[r] = p;
                    return;
                }
                p = self.lson[p];
            }
            let mut i = 1;
            while i < F {
                cmp = i32::from(self.text[r + i]) - i32::from(self.text[p + i]);
                if cmp != 0 {
                    break;
                }
                i += 1;
            }
            if i > THRESHOLD {
                let distance = ((r.wrapping_sub(p)) & (N - 1)) - 1;
                if i > self.match_length {
                    self.match_position = distance;
                    self.match_length = i;
                    if i >= F {
                        break;
                    }
                }
                if i == self.match_length && distance < self.match_position {
                    self.match_position = distance;
                }
            }
        }
        // A full-length match: r takes p's place in the tree.
        self.dad[r] = self.dad[p];
        self.lson[r] = self.lson[p];
        self.rson[r] = self.rson[p];
        self.dad[self.lson[p]] = r;
        self.dad[self.rson[p]] = r;
        let up = self.dad[p];
        if self.rson[up] == p {
            self.rson[up] = r;
        } else {
            self.lson[up] = r;
        }
        self.dad[p] = NIL;
    }

    /// Takes the string at `p` out of its tree.
    fn delete(&mut self, p: usize) {
        if self.dad[p] == NIL {
            return;
        }
        let q = if self.rson[p] == NIL {
            self.lson[p]
        } else if self.lson[p] == NIL {
            self.rson[p]
        } else {
            let mut q = self.lson[p];
            if self.rson[q] != NIL {
                while self.rson[q] != NIL {
                    q = self.rson[q];
                }
                self.rson[self.dad[q]] = self.lson[q];
                self.dad[self.lson[q]] = self.dad[q];
                self.lson[q] = self.lson[p];
                self.dad[self.lson[p]] = q;
            }
            self.rson[q] = self.rson[p];
            self.dad[self.rson[p]] = q;
            q
        };
        self.dad[q] = self.dad[p];
        let up = self.dad[p];
        if self.rson[up] == p {
            self.rson[up] = q;
        } else {
            self.lson[up] = q;
        }
        self.dad[p] = NIL;
    }
}

/// Reads bits most significant first.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    buf: u32,
    have: u32,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Result<u32, Error> {
        while self.have < n {
            let b = *self.data.get(self.at).ok_or(Error::Truncated)?;
            self.at += 1;
            self.buf = (self.buf << 8) | u32::from(b);
            self.have += 8;
        }
        self.have -= n;
        Ok((self.buf >> self.have) & ((1 << n) - 1))
    }
}

fn decode(stream: &[u8], size: usize) -> Result<Vec<u8>, Error> {
    let (d_code, d_len) = &D_TABLES;
    let mut huff = Huffman::new();
    let mut bits = Bits {
        data: stream,
        at: 0,
        buf: 0,
        have: 0,
    };
    let mut text = [b' '; N];
    let mut r = N - F;
    let mut out = Vec::with_capacity(size);
    while out.len() < size {
        let mut c = huff.son[R];
        while c < T {
            c = huff.son[c + bits.take(1)? as usize];
        }
        c -= T;
        huff.update(c);
        if c < 256 {
            #[allow(clippy::cast_possible_truncation)]
            let b = c as u8;
            out.push(b);
            text[r] = b;
            r = (r + 1) & (N - 1);
            continue;
        }
        let mut i = bits.take(8)?;
        let upper = u32::from(d_code[i as usize]) << 6;
        for _ in 2..d_len[i as usize] {
            i = (i << 1) | bits.take(1)?;
        }
        let distance = (upper | (i & 0x3f)) as usize;
        let from = r.wrapping_sub(distance + 1) & (N - 1);
        for k in 0..(c - 255 + THRESHOLD) {
            let b = text[(from + k) & (N - 1)];
            out.push(b);
            text[r] = b;
            r = (r + 1) & (N - 1);
        }
    }
    if out.len() != size {
        return Err(Error::Checksum);
    }
    Ok(out)
}
