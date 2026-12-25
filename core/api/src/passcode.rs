// SPDX-License-Identifier: MIT OR Apache-2.0
//! A small secret sealed with a passcode: how a device key is kept at a computer several people
//! share (the station's accounts, design 10 §13).
//!
//! The key that seals is PBKDF2-HMAC-SHA256 over the passcode with a random 16-byte salt and
//! [`ITERATIONS`]; the secret is sealed with ChaCha20-Poly1305 under it. What is written: the
//! magic line, the salt, the nonce (12 bytes), then the sealed bytes and their tag. The header is
//! bound to the seal, so a file changed anywhere does not open. A wrong passcode and a changed
//! file both fail the tag: the two cannot be told apart, and neither opens.

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};

/// The first bytes of a secret sealed with a passcode.
pub const MAGIC: &[u8] = b"RADIOPOST-PASSCODE-1\n";

/// PBKDF2's iterations: as many as a circle's key takes (RP-8), about half a second here.
pub const ITERATIONS: u32 = 600_000;

/// The fewest characters a passcode has.
pub const SHORTEST: usize = 6;

const SALT: usize = 16;
const NONCE: usize = 12;

/// Why a passcode is refused before anything is sealed with it, if it is: too short.
#[must_use]
pub fn refusal(passcode: &str) -> Option<String> {
    (passcode.chars().count() < SHORTEST)
        .then(|| format!("a passcode has at least {SHORTEST} characters"))
}

fn key(passcode: &str, salt: &[u8], iterations: u32) -> Result<LessSafeKey, String> {
    let bytes = radiopost::crypto::pbkdf2_sha256(passcode.as_bytes(), salt, iterations);
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &bytes)
        .map_err(|_| "the key could not be made".to_owned())?;
    Ok(LessSafeKey::new(unbound))
}

/// `secret` sealed with `passcode`.
///
/// # Errors
///
/// The passcode is too short ([`refusal`]), or no random numbers.
pub fn seal(secret: &[u8], passcode: &str) -> Result<Vec<u8>, String> {
    seal_with(secret, passcode, ITERATIONS)
}

/// [`seal`] with `iterations` of PBKDF2: for tests, which cannot wait half a second a seal.
///
/// # Errors
///
/// As [`seal`].
pub fn seal_with(secret: &[u8], passcode: &str, iterations: u32) -> Result<Vec<u8>, String> {
    if let Some(why) = refusal(passcode) {
        return Err(why);
    }
    let mut salt = [0u8; SALT];
    let mut nonce = [0u8; NONCE];
    getrandom::fill(&mut salt).map_err(|e| e.to_string())?;
    getrandom::fill(&mut nonce).map_err(|e| e.to_string())?;
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&iterations.to_be_bytes());
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    let mut data = secret.to_vec();
    key(passcode, &salt, iterations)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(out.as_slice()),
            &mut data,
        )
        .map_err(|_| "the secret could not be sealed".to_owned())?;
    out.extend_from_slice(&data);
    Ok(out)
}

/// What `file` holds, opened with `passcode`.
///
/// # Errors
///
/// Not sealed this way, cut short, the wrong passcode, or changed since it was sealed.
pub fn open(file: &[u8], passcode: &str) -> Result<Vec<u8>, String> {
    let rest = file
        .strip_prefix(MAGIC)
        .ok_or("not a secret sealed with a passcode")?;
    let header = 4 + SALT + NONCE;
    if rest.len() < header + 16 {
        return Err("the file is cut short".into());
    }
    let iterations = u32::from_be_bytes(rest[..4].try_into().map_err(|_| "cut short")?);
    if iterations == 0 || iterations > 10 * ITERATIONS {
        return Err("not a secret sealed with a passcode".into());
    }
    let salt = &rest[4..4 + SALT];
    let nonce =
        Nonce::try_assume_unique_for_key(&rest[4 + SALT..header]).map_err(|_| "a bad nonce")?;
    let mut data = rest[header..].to_vec();
    let opened = key(passcode, salt, iterations)?
        .open_in_place(nonce, Aad::from(&file[..MAGIC.len() + header]), &mut data)
        .map_err(|_| "the passcode is not this account's".to_owned())?;
    Ok(opened.to_vec())
}

/// Whether `file` is a secret sealed with a passcode.
#[must_use]
pub fn is_sealed(file: &[u8]) -> bool {
    file.starts_with(MAGIC)
}

#[cfg(test)]
mod tests {
    use super::{MAGIC, open, refusal, seal_with};

    /// A sealed secret opens with its passcode and no other, does not open once changed
    /// anywhere (the header too), holds nothing of the secret in plain, and a short passcode
    /// seals nothing.
    #[test]
    fn a_secret_opens_with_its_passcode_alone() {
        let secret = [7u8; 32];
        let file = seal_with(&secret, "correct horse", 1000).expect("sealed");
        assert!(file.starts_with(MAGIC));
        assert_eq!(open(&file, "correct horse").expect("opened"), secret);
        assert!(open(&file, "correct horsf").is_err(), "a wrong passcode");
        assert!(
            !file.windows(32).any(|w| w == secret),
            "the secret in plain"
        );
        for i in 0..file.len() {
            let mut changed = file.clone();
            changed[i] ^= 1;
            assert!(open(&changed, "correct horse").is_err(), "byte {i} changed");
        }
        assert!(refusal("12345").is_some());
        assert!(refusal("123456").is_none());
        assert!(seal_with(&secret, "12345", 1000).is_err());
        let again = seal_with(&secret, "correct horse", 1000).expect("sealed");
        assert_ne!(again, file, "a fresh salt and nonce each time");
    }
}
