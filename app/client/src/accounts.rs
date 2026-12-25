// SPDX-License-Identifier: MIT OR Apache-2.0
//! A computer several people share: each account's device key sealed with its own passcode, opened
//! only while its owner is signed in (design 10 §13).
//!
//! **Share this computer** ([`share`]) seals every home's seed in `device.sealed`
//! ([`radiopost_api::passcode`]) and deletes `device.key`; a marker in the first home ([`SHARED`])
//! says the computer is shared. [`open`] holds an account's seed in this program's memory, never
//! on disk, until [`close`]; [`crate::store::Store::device`] takes it from there. A user added at
//! the station ([`add_user`]) gets a home with a seed of its own, never a copy of another home's.
//!
//! Wrong passcodes are counted per account: after [`TRIES`] in a row the next try waits
//! [`FIRST_WAIT`] seconds unchecked, and each further run of wrong ones doubles the wait.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use ed25519_dalek::SigningKey;
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization as _;

use crate::callsigns::{self, FIRST};
use crate::store::{Error, Store, write};

/// The sealed seed in a home.
pub const SEALED: &str = "device.sealed";

/// The plain seed in a home, as [`Store`] keeps it while the computer is not shared.
pub const PLAIN: &str = "device.key";

/// The marker in the first home: the computer is shared.
pub const SHARED: &str = "shared";

/// What a home says of the person whose account it is: `name`, and `user` for a user added at the
/// station.
pub const PROFILE: &str = "account.json";

/// Wrong passcodes in a row before an account waits.
pub const TRIES: u32 = 5;

/// The first wait, in seconds; each later one is twice the last.
pub const FIRST_WAIT: u64 = 30;

/// The seeds of the accounts open now, by home.
static OPEN: Mutex<Vec<(PathBuf, SigningKey)>> = Mutex::new(Vec::new());

/// Wrong tries by home: in a row, how many waits so far, and until when the next is refused.
static WRONG: Mutex<Option<HashMap<PathBuf, Wrong>>> = Mutex::new(None);

#[derive(Clone, Copy, Default)]
struct Wrong {
    in_a_row: u32,
    waits: u32,
    until: u64,
}

fn key_of(home: &Path) -> PathBuf {
    fs::canonicalize(home).unwrap_or_else(|_| home.to_owned())
}

/// The PBKDF2 iterations a passcode is sealed with: [`radiopost_api::passcode::ITERATIONS`], or in a
/// debug build what `RADIOPOST_PASSCODE_ITERATIONS` says (tests and the station check, which seal
/// many times).
#[must_use]
pub fn iterations() -> u32 {
    #[cfg(debug_assertions)]
    {
        let n = FEW.load(std::sync::atomic::Ordering::Relaxed);
        if n > 0 {
            return n;
        }
    }
    #[cfg(debug_assertions)]
    if let Some(n) = std::env::var("RADIOPOST_PASSCODE_ITERATIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|&n| n > 0)
    {
        return n;
    }
    radiopost_api::passcode::ITERATIONS
}

#[cfg(debug_assertions)]
static FEW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// In a debug build, seals from now on with `n` iterations: for tests in one process, which
/// cannot set the environment safely. A release build has no such switch.
#[cfg(debug_assertions)]
pub fn seal_with_few_iterations(n: u32) {
    FEW.store(n, std::sync::atomic::Ordering::Relaxed);
}

/// A passcode as it is sealed with: NFC, so that the same characters typed on two systems match.
fn normal(passcode: &str) -> String {
    passcode.nfc().collect()
}

/// Whether the computer is shared.
#[must_use]
pub fn shared(base: &Path) -> bool {
    base.join(SHARED).exists()
}

/// Whether a home keeps its seed sealed.
#[must_use]
pub fn sealed(home: &Path) -> bool {
    home.join(SEALED).exists()
}

/// The seed of an account open now.
#[must_use]
pub fn unlocked(home: &Path) -> Option<SigningKey> {
    let k = key_of(home);
    OPEN.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(h, _)| *h == k)
        .map(|(_, s)| s.clone())
}

/// Whether a home's seed is sealed and not open: nothing can sign as it.
#[must_use]
pub fn locked(home: &Path) -> bool {
    sealed(home) && unlocked(home).is_none()
}

/// Opens an account: checks `passcode` against its sealed seed and holds the seed until [`close`].
/// Refused unchecked while the account waits after wrong tries.
///
/// # Errors
///
/// The account waits (how long is said), the passcode is wrong, or the home keeps no sealed seed.
pub fn open(home: &Path, passcode: &str, now: u64) -> Result<(), Error> {
    let k = key_of(home);
    let mut wrong = WRONG.lock().unwrap_or_else(PoisonError::into_inner);
    let entry = wrong
        .get_or_insert_with(HashMap::new)
        .entry(k.clone())
        .or_default();
    if now < entry.until {
        return Err(format!(
            "too many wrong passcodes: try again in {} s",
            entry.until - now
        ));
    }
    let file = fs::read(home.join(SEALED)).map_err(|_| "this account keeps no sealed key")?;
    let Ok(seed) = radiopost_api::passcode::open(&file, &normal(passcode)) else {
        entry.in_a_row += 1;
        if entry.in_a_row >= TRIES {
            entry.until = now + (FIRST_WAIT << entry.waits.min(16));
            entry.waits += 1;
            entry.in_a_row = 0;
        }
        return Err("that passcode is not this account's".into());
    };
    *entry = Wrong::default();
    drop(wrong);
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| "the sealed key is not a seed")?;
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    open.retain(|(h, _)| *h != k);
    open.push((k, SigningKey::from_bytes(&seed)));
    Ok(())
}

/// Drops an account's seed from memory.
pub fn close(home: &Path) {
    let k = key_of(home);
    OPEN.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|(h, _)| *h != k);
}

/// Drops every account's seed from memory.
pub fn close_all() {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

/// The name a home's profile gives, if any.
#[must_use]
pub fn name_of(home: &Path) -> Option<String> {
    profile(home)["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
}

/// Whether a home is a user's added at the station: such a home keeps its own address list.
#[must_use]
pub fn is_user(home: &Path) -> bool {
    profile(home)["user"] == true
}

fn profile(home: &Path) -> Value {
    fs::read(home.join(PROFILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null)
}

/// The accounts as **Who is using RadioPost?** shows them: number, callsign or label, address,
/// name, and whether it waits. Nothing of their mail.
#[must_use]
pub fn who(base: &Path) -> Vec<Value> {
    callsigns::list(base)
        .into_iter()
        .map(|e| {
            json!({
                "id": e.id,
                "label": e.label(),
                "operator": e.me.as_ref().map(|m| m.operator.clone()),
                "address": e.me.as_ref().map(|m| radiopost::address::lowercase(&m.address)),
                "name": name_of(&e.home),
                "user": is_user(&e.home),
            })
        })
        .collect()
}

fn seal(seed: &[u8; 32], passcode: &str) -> Result<Vec<u8>, Error> {
    radiopost_api::passcode::seal_with(seed, &normal(passcode), iterations())
}

/// Shares the computer: seals each home's seed with its passcode (`passcodes` by number; every
/// home that keeps a seed needs one), checks each opens, then deletes the plain seeds and marks
/// the computer shared. Nothing is deleted unless every home sealed.
///
/// # Errors
///
/// A home has no passcode or a too-short one, or a file cannot be written.
pub fn share(base: &Path, passcodes: &BTreeMap<u32, String>) -> Result<(), Error> {
    if shared(base) {
        return Err("this computer is shared already".into());
    }
    let mut sealed_now = Vec::new();
    for e in callsigns::list(base) {
        let Ok(seed) = Store::open(&e.home)?.device() else {
            continue;
        };
        let passcode = passcodes
            .get(&e.id)
            .ok_or_else(|| format!("{} needs a passcode", e.label()))?;
        if let Some(why) = radiopost_api::passcode::refusal(passcode) {
            return Err(format!("{}: {why}", e.label()));
        }
        let file = seal(&seed.to_bytes(), passcode)?;
        let opened = radiopost_api::passcode::open(&file, &normal(passcode))?;
        if opened != seed.to_bytes() {
            return Err("a sealed key did not open again: nothing changed".into());
        }
        sealed_now.push((e.home.clone(), file));
    }
    for (home, file) in &sealed_now {
        write(&home.join(SEALED), file)?;
    }
    for (home, _) in &sealed_now {
        fs::remove_file(home.join(PLAIN))
            .map_err(|e| format!("cannot remove {}: {e}", home.join(PLAIN).display()))?;
    }
    write(&base.join(SHARED), b"shared\n")
}

/// Stops sharing the computer: every sealed home's passcode (by number) opens its seed, which is
/// written back as `device.key`; then the sealed copies and the marker go. Nothing changes unless
/// every passcode is right.
///
/// # Errors
///
/// A passcode is missing or wrong, or a file cannot be written.
pub fn unshare(base: &Path, passcodes: &BTreeMap<u32, String>) -> Result<(), Error> {
    if !shared(base) {
        return Err("this computer is not shared".into());
    }
    let mut opened = Vec::new();
    for e in callsigns::list(base)
        .into_iter()
        .filter(|e| sealed(&e.home))
    {
        let passcode = passcodes
            .get(&e.id)
            .ok_or_else(|| format!("{} needs its passcode", e.label()))?;
        let file = fs::read(e.home.join(SEALED)).map_err(|err| err.to_string())?;
        let seed: [u8; 32] = radiopost_api::passcode::open(&file, &normal(passcode))
            .map_err(|_| format!("that passcode is not {}'s", e.label()))?
            .try_into()
            .map_err(|_| "the sealed key is not a seed")?;
        opened.push((e.home.clone(), SigningKey::from_bytes(&seed)));
    }
    fs::remove_file(base.join(SHARED)).map_err(|e| e.to_string())?;
    for (home, seed) in &opened {
        write(
            &home.join(PLAIN),
            radiopost::cbor::hex(&seed.to_bytes()).as_bytes(),
        )?;
    }
    for (home, _) in &opened {
        fs::remove_file(home.join(SEALED)).map_err(|e| e.to_string())?;
    }
    close_all();
    Ok(())
}

/// Makes a home for a user added at the station: a seed of its own sealed with `passcode`, the
/// first home's post office and the keys it trusts, and a profile with `name`. The account is
/// left open, to be enrolled; on failure the caller removes it ([`forget_user`]). Returns its
/// number.
///
/// # Errors
///
/// The computer is not shared, the passcode is too short, or a home cannot be made.
pub fn add_user(base: &Path, name: &str, passcode: &str) -> Result<u32, Error> {
    if !shared(base) {
        return Err("turn on Share this computer first".into());
    }
    if let Some(why) = radiopost_api::passcode::refusal(passcode) {
        return Err(why);
    }
    let first = Store::open(base)?;
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
    let id = callsigns::add_empty(base)?;
    let home = callsigns::home_of(base, id);
    let mut store = Store::open(&home)?;
    for (domain, keys) in first.trust()?.keys {
        for k in keys {
            store.add_trust(&domain, &k)?;
        }
    }
    store.post_office.clone_from(&first.post_office);
    store.grid.clone_from(&first.grid);
    store.save()?;
    write(&home.join(SEALED), &seal(&seed, passcode)?)?;
    let profile = json!({"name": name.trim(), "user": true});
    write(&home.join(PROFILE), profile.to_string().as_bytes())?;
    let k = key_of(&home);
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    open.retain(|(h, _)| *h != k);
    open.push((k, SigningKey::from_bytes(&seed)));
    Ok(id)
}

/// Removes a user's home made by [`add_user`] that holds no credential: an enrollment refused.
pub fn forget_user(base: &Path, id: u32) {
    if id == FIRST {
        return;
    }
    let home = callsigns::home_of(base, id);
    close(&home);
    let _ = fs::remove_dir_all(&home);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{FIRST_WAIT, PLAIN, SEALED, TRIES, add_user, close, locked, open, share, unshare};
    use crate::callsigns;
    use crate::store::Store;

    /// The open seeds are one table for the process, and `unshare` closes them all: tests that
    /// open accounts take turns, or one test's `unshare` locks another's account mid-test.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn turn() -> std::sync::MutexGuard<'static, ()> {
        ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        super::seal_with_few_iterations(1000);
        let dir =
            std::env::temp_dir().join(format!("radiopost-accounts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn seed_hex(home: &std::path::Path) -> String {
        std::fs::read_to_string(home.join(PLAIN)).expect("a plain seed")
    }

    /// Every file under `dir`, as bytes.
    fn files(dir: &std::path::Path) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files(&p));
            } else if let Ok(b) = std::fs::read(&p) {
                out.push(b);
            }
        }
        out
    }

    /// A1, A8: shared, no plain seed is left anywhere (in hex or bytes), each sealed seed opens
    /// with its passcode alone; unshared with one wrong passcode nothing changes, with all right
    /// each home holds its own seed again.
    #[test]
    fn sharing_seals_every_seed_and_unsharing_puts_each_back() {
        let _turn = turn();
        let base = scratch("share");
        let first = Store::open(&base).expect("a home");
        crate::online::device_key(&first).expect("a key");
        let second = callsigns::add(&base).expect("a second callsign");
        let homes = [base.clone(), callsigns::home_of(&base, second)];
        let before: Vec<String> = homes.iter().map(|h| seed_hex(h)).collect();
        let passcodes: BTreeMap<u32, String> = [
            (1, "first one".to_owned()),
            (second, "second one".to_owned()),
        ]
        .into();
        assert!(share(&base, &BTreeMap::new()).is_err(), "a passcode each");
        assert!(
            homes.iter().all(|h| h.join(PLAIN).exists()),
            "nothing changed"
        );
        share(&base, &passcodes).expect("shared");
        let all = files(&base);
        for hex in &before {
            let bytes = crate::store::unhex(hex.trim()).expect("hex");
            assert!(!homes.iter().any(|h| h.join(PLAIN).exists()));
            assert!(
                !all.iter().any(|f| f
                    .windows(hex.trim().len())
                    .any(|w| w == hex.trim().as_bytes())
                    || f.windows(32).any(|w| w == bytes.as_slice())),
                "a seed in plain"
            );
        }
        assert!(locked(&base));
        assert!(
            Store::open(&base).expect("home").device().is_err(),
            "locked"
        );
        assert!(open(&base, "second one", 0).is_err(), "another's passcode");
        open(&base, "first one", 0).expect("opened");
        assert_eq!(
            radiopost::cbor::hex(
                &Store::open(&base)
                    .expect("home")
                    .device()
                    .expect("key")
                    .to_bytes()
            ),
            before[0].trim()
        );
        assert!(
            crate::online::device_key(&Store::open(&homes[1]).expect("home")).is_err(),
            "a locked home makes no new key"
        );
        assert!(!homes[1].join(PLAIN).exists());
        close(&base);
        let mut wrong = passcodes.clone();
        wrong.insert(second, "not it at all".into());
        assert!(unshare(&base, &wrong).is_err());
        assert!(
            homes.iter().all(|h| h.join(SEALED).exists()),
            "nothing changed"
        );
        unshare(&base, &passcodes).expect("unshared");
        let after: Vec<String> = homes.iter().map(|h| seed_hex(h)).collect();
        assert_eq!(after, before);
        assert!(!homes.iter().any(|h| h.join(SEALED).exists()));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A6: five wrong passcodes make the sixth wait unchecked, even the right one; five more
    /// wrong ones after the wait make the next wait twice as long; the right one after it opens
    /// and starts the count again.
    #[test]
    fn wrong_passcodes_make_an_account_wait() {
        let _turn = turn();
        let base = scratch("wrong");
        crate::online::device_key(&Store::open(&base).expect("home")).expect("a key");
        share(&base, &[(1, "right passcode".to_owned())].into()).expect("shared");
        for i in 0..TRIES {
            assert!(open(&base, "wrong", 100 + u64::from(i)).is_err());
        }
        let refused = open(&base, "right passcode", 110).expect_err("waits");
        assert!(refused.contains("try again"), "{refused}");
        let t = 104 + FIRST_WAIT;
        for _ in 0..TRIES {
            assert!(open(&base, "wrong", t).is_err());
        }
        assert!(
            open(&base, "right passcode", t + FIRST_WAIT).is_err(),
            "twice as long"
        );
        open(&base, "right passcode", t + 2 * FIRST_WAIT).expect("after the wait");
        close(&base);
        let t = t + 2 * FIRST_WAIT;
        for _ in 0..TRIES {
            assert!(open(&base, "wrong", t).is_err());
        }
        assert!(open(&base, "right passcode", t + FIRST_WAIT - 1).is_err());
        open(&base, "right passcode", t + FIRST_WAIT).expect("the count started again");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A4: a user added has a seed unlike the first home's, sealed, its profile, and the first
    /// home's post office.
    #[test]
    fn a_user_added_has_a_key_of_its_own() {
        let _turn = turn();
        let base = scratch("user");
        let mut first = Store::open(&base).expect("home");
        crate::online::device_key(&first).expect("a key");
        first.post_office = Some("http://station.local:8770/rp/v1".into());
        first.save().expect("saved");
        assert!(
            add_user(&base, "Ann", "ann's passcode").is_err(),
            "not shared"
        );
        share(&base, &[(1, "first one".to_owned())].into()).expect("shared");
        open(&base, "first one", 0).expect("opened");
        let id = add_user(&base, "Ann", "ann's passcode").expect("added");
        let home = callsigns::home_of(&base, id);
        let ann = Store::open(&home).expect("home");
        let mine = Store::open(&base).expect("home").device().expect("key");
        assert_ne!(ann.device().expect("open").to_bytes(), mine.to_bytes());
        assert!(home.join(SEALED).exists() && !home.join(PLAIN).exists());
        assert_eq!(
            ann.post_office.as_deref(),
            Some("http://station.local:8770/rp/v1")
        );
        assert!(super::is_user(&home));
        assert_eq!(super::name_of(&home).as_deref(), Some("Ann"));
        close(&home);
        assert!(locked(&home));
        open(&home, "ann's passcode", 0).expect("opens");
        let _ = std::fs::remove_dir_all(&base);
    }
}
