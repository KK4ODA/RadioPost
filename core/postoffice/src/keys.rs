// SPDX-License-Identifier: MIT OR Apache-2.0
//! Replacing and revoking the post office's own key (RP-1 §7.4, §8): `radiopost-po key`.
//!
//! The key it signs with is `key.hex`, as before. A key replaced goes into the settings'
//! `info.former_keys` with its public key only, listed in DNS and the info document until the last
//! credential it signed expires; the private half is not kept, since nothing is signed with it
//! again. A key revoked goes into `info.revoked_keys`: it leaves the lists and its ID goes into the
//! revocation list's `kids`, so every verifier refuses what it signed, the post office included.
//! `replace` and `revoke` change the settings with no I/O; `Running::admin_keys` writes the files
//! and swaps the key in the running service, with no restart.

use std::io::Write as _;
use std::path::Path;

use ed25519_dalek::SigningKey;
use radiopost::base64url;
use serde_json::{Value as Json, json};

use crate::documents::{FormerKey, kid_hex};
use crate::office::CREDENTIAL_S;
use crate::serve::{Running, Settings};

/// The longest a credential signed now can last: a former key stays listed this long (RP-1 §7.4).
pub const LISTED_AFTER_S: u64 = CREDENTIAL_S;

/// Replaces the key `old` in `settings` at `now` (the caller writes the new one to `key.hex`): `old` becomes a former key listed
/// until the last credential it can have signed expires, the new key's validity starts now and
/// lasts as long as the old one's did, and former keys already expired are dropped.
pub fn replace(settings: &mut Settings, old: &SigningKey, now: u64) {
    let info = &mut settings.info;
    let span = info
        .not_after
        .saturating_sub(info.not_before)
        .max(2 * LISTED_AFTER_S);
    let public = old.verifying_key().to_bytes();
    info.former_keys
        .retain(|k| k.not_after > now && k.key().is_some_and(|key| key.public != public));
    info.former_keys.push(FormerKey {
        public: base64url::encode(&public),
        not_before: info.not_before,
        not_after: info.not_after.min(now + LISTED_AFTER_S),
    });
    info.not_before = now;
    info.not_after = now.saturating_add(span);
    info.updated = now;
}

/// Revokes the key whose ID is `kid` (8 hex digits) in `settings` at `now`: it goes into the
/// revocation list (RP-1 §8) and out of DNS and the info document. Its public key stays among the
/// former keys until they expire, so this post office still knows what it signed and says
/// `credential-revoked` of it rather than `credential-invalid`. The key the post office signs with cannot be
/// revoked: it is replaced first.
///
/// # Errors
///
/// `kid` is not 8 hex digits, or is the current key's.
pub fn revoke(
    settings: &mut Settings,
    current: &SigningKey,
    kid: &str,
    now: u64,
) -> Result<(), String> {
    let kid = kid.trim().to_ascii_lowercase();
    if kid.len() != 8 || !kid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{kid} is not a key ID (8 hex digits)"));
    }
    if kid == kid_hex(&current.verifying_key().to_bytes()) {
        return Err(format!(
            "{kid} is the key this post office signs with: replace it first (radiopost-po key --new), then revoke it"
        ));
    }
    let info = &mut settings.info;
    if !info.revoked_keys.contains(&kid) {
        info.revoked_keys.push(kid);
    }
    info.updated = now;
    Ok(())
}

/// Writes the signing key's seed to `key.hex`, readable by its owner alone, whole or not at all.
fn write_key(dir: &Path, key: &SigningKey) -> Result<(), String> {
    let path = dir.join("key.hex");
    let fresh = dir.join(".key.hex.new");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options
        .open(&fresh)
        .map_err(|e| format!("{}: {e}", fresh.display()))?;
    file.write_all(radiopost::cbor::hex(&key.to_bytes()).as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("{}: {e}", fresh.display()))?;
    std::fs::rename(&fresh, &path).map_err(|e| format!("{}: {e}", path.display()))
}

impl Running {
    /// The operator's port's `/keys` (`radiopost-po key`): `GET` lists the keys and the DNS
    /// records to publish; `POST {"new": true}` replaces the signing key; `POST {"revoke": KID}`
    /// revokes a former one.
    pub(crate) fn admin_keys(&self, method: &str, body: &Json) -> Result<Json, String> {
        if method == "POST" {
            let mut settings = self.settings();
            let mut office = self.office();
            let now = crate::serve::now();
            office.at(now);
            let current = office.config.key.clone();
            let mut new_key = None;
            if body["new"].as_bool() == Some(true) {
                let seed: [u8; 32] = office
                    .fresh("post office key", 32)
                    .try_into()
                    .map_err(|_| "no random bytes".to_owned())?;
                let key = SigningKey::from_bytes(&seed);
                replace(&mut settings, &current, now);
                new_key = Some(key);
            } else if let Some(kid) = body["revoke"].as_str() {
                revoke(&mut settings, &current, kid, now)?;
            } else {
                return Err("new or revoke".to_owned());
            }
            // config.json first: a crash before key.hex leaves the old key signing and listed
            self.files().write(
                "config.json",
                &serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
            )?;
            if let Some(key) = new_key {
                write_key(self.files().dir(), &key)?;
                office.config.key = key;
            }
            office.config.trust = crate::serve::trust_of(&settings, &office.config.key);
            office.know_fingerprints(crate::serve::fingerprints_of(&settings));
            drop(office);
            self.set_settings(settings);
        }
        let info = self.info();
        let office = self.office();
        let now = crate::serve::now();
        let current = office.config.key.verifying_key().to_bytes();
        let keys: Vec<Json> = office
            .listed_keys(&info, now)
            .iter()
            .map(|k| {
                json!({"kid": kid_hex(&k.public), "public": base64url::encode(&k.public),
                       "fingerprint": radiopost::crypto::fingerprint(&k.public),
                       "not_before": k.not_before, "not_after": k.not_after,
                       "signing": k.public == current})
            })
            .collect();
        Ok(json!({
            "keys": keys,
            "revoked": info.revoked_keys,
            "dns": office.dns_records(&info, now),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        serde_json::from_value(serde_json::json!({
            "domains": ["radiopost.org"], "base_url": "https://po.radiopost.org/rp/v1",
            "listen": "127.0.0.1:8770", "admin": "127.0.0.1:8771",
            "info": {"operator": "KK4ODA", "contact": "postmaster@radiopost.org", "country": "US",
                     "max_air_bytes": 1, "max_email_bytes": 1, "gateways": "any", "mail": {},
                     "updated": 0, "not_before": 1000, "not_after": 1000 + 5 * 365 * 86_400}
        }))
        .expect("settings")
    }

    #[test]
    fn a_replaced_key_is_listed_until_its_last_credential_expires() {
        let (old, new) = (
            SigningKey::from_bytes(&[1; 32]),
            SigningKey::from_bytes(&[2; 32]),
        );
        let mut s = settings();
        replace(&mut s, &old, 5000);
        assert_eq!(s.info.former_keys.len(), 1);
        let former = s.info.former_keys[0].key().expect("a key");
        assert_eq!(former.public, old.verifying_key().to_bytes());
        assert_eq!(
            (former.not_before, former.not_after),
            (1000, 5000 + CREDENTIAL_S)
        );
        assert_eq!(s.info.not_before, 5000);
        assert_eq!(s.info.not_after, 5000 + 5 * 365 * 86_400);
        // replaced again once it has expired, it goes
        replace(&mut s, &new, 5001 + CREDENTIAL_S);
        assert_eq!(s.info.former_keys.len(), 1);
        assert_eq!(
            s.info.former_keys[0].key().map(|k| k.public),
            Some(new.verifying_key().to_bytes())
        );
    }

    #[test]
    fn a_revoked_key_leaves_the_list_and_the_current_one_is_refused() {
        let (old, new) = (
            SigningKey::from_bytes(&[1; 32]),
            SigningKey::from_bytes(&[2; 32]),
        );
        let mut s = settings();
        replace(&mut s, &old, 5000);
        let kid = kid_hex(&old.verifying_key().to_bytes());
        revoke(&mut s, &new, &kid.to_uppercase(), 6000).expect("revoked");
        assert_eq!(s.info.former_keys.len(), 1, "kept, to know what it signed");
        assert_eq!(s.info.revoked_keys, std::slice::from_ref(&kid));
        revoke(&mut s, &new, &kid, 6001).expect("again, the same");
        assert_eq!(s.info.revoked_keys.len(), 1);
        let current = kid_hex(&new.verifying_key().to_bytes());
        assert!(revoke(&mut s, &new, &current, 6002).is_err());
        assert!(revoke(&mut s, &new, "xyz", 6002).is_err());
    }
}
