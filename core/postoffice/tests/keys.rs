// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-1 §7.4 and §8: a post office replaces its key and revokes a stolen one
//! (`radiopost-po key`, design 11 K1 to K4). Two post offices in one process: `other.example`
//! replaces its key; credentials it signed before stay good at home and at `test.example`, which
//! knows it, while its new ones are signed with the new key and both keys are listed. Revoked,
//! the old key leaves DNS and the info document, goes into the revocation list, and its
//! credentials are refused at home at once (as revoked) and at `test.example` once it fetches
//! again (as signed by no key it holds).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use ed25519_dalek::SigningKey;
use radiopost::base64url;
use radiopost::credential::Body;
use radiopost::crypto::{self, context};
use radiopost_postoffice::documents::Info;
use radiopost_postoffice::known::{self, Found};
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use serde_json::{Value as Json, json};

const HERE: &str = "https://po.test.example/rp/v1";
const THERE: &str = "https://po.other.example/rp/v1";

fn settings(domain: &str, base: &str, operator: &str) -> Settings {
    Settings {
        domains: vec![domain.into()],
        base_url: base.into(),
        listen: "127.0.0.1:0".into(),
        admin: "127.0.0.1:0".into(),
        info: Info {
            operator: operator.into(),
            contact: format!("postmaster@{domain}"),
            country: "US".into(),
            max_air_bytes: 65_536,
            max_email_bytes: 10_485_760,
            gateways: "any".into(),
            mail: json!({}),
            updated: 0,
            not_before: 0,
            not_after: u64::MAX,
            post_offices: Vec::new(),
            applications: None,
            approval: None,
            device_grants: None,
            former_keys: Vec::new(),
            revoked_keys: Vec::new(),
        },
        known: Vec::new(),
        blocked: Vec::new(),
        // nothing listens here: a refresh fails, as when DNS does not answer
        resolver: Some("http://127.0.0.1:9/resolve".into()),
        hooks: None,
        hook_token: None,
        smtp: None,
        operators: Vec::new(),
        lookups: radiopost_postoffice::lookups::LookupSettings::default(),
        mailboxes: radiopost_postoffice::mailboxes::MailboxSettings::default(),
        health: radiopost_postoffice::serve::HealthSettings::default(),
        mail_server: true,
        compress: true,
    }
}

fn office(name: &str, s: &Settings, key: u8) -> (Running, PathBuf) {
    let dir = std::env::temp_dir().join(format!("radiopost-keys-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let files = Files::new(&dir);
    files
        .write("key.hex", &format!("{key:02x}").repeat(32))
        .expect("written");
    files
        .write("config.json", &serde_json::to_string(s).expect("JSON"))
        .expect("written");
    (load(&dir), dir)
}

fn load(dir: &Path) -> Running {
    Running::load(dir, serve::system_draw()).expect("loaded")
}

fn call(r: &Running, method: &str, path: &str, token: Option<&str>, body: &Json) -> (u16, Json) {
    let bytes = if body.is_null() {
        Vec::new()
    } else {
        body.to_string().into_bytes()
    };
    let (status, _, text) = r.api(method, &format!("/rp/v1{path}"), token, &bytes);
    (
        status,
        serde_json::from_str(&text).unwrap_or(Json::String(text)),
    )
}

fn admin(r: &Running, method: &str, path: &str, body: &Json) -> (u16, Json) {
    let (status, text) = r.admin(method, path, body.to_string().as_bytes());
    (status, serde_json::from_str(&text).expect("JSON"))
}

/// A device of `other.example` enrolled with a code: its credential.
fn enroll(there: &Running, address: &str, device: &SigningKey) -> String {
    let (_, made) = admin(
        there,
        "POST",
        "/code",
        &json!({"address": address, "operator": "N0CALL"}),
    );
    let code = made["code"].as_str().expect("a code");
    let signed = format!("{code}{THERE}");
    let body = json!({"address": address, "operator": "N0CALL", "code": code,
        "device": base64url::encode(&device.verifying_key().to_bytes()),
        "signature": base64url::encode(&crypto::sign(context::API_ENROLL, signed.as_bytes(), device))});
    let (status, answer) = call(there, "POST", "/enroll", None, &body);
    assert_eq!(status, 200, "{answer}");
    answer["credential"]
        .as_str()
        .expect("a credential")
        .to_owned()
}

/// Logs in at a post office whose base URL is `base`: the status and the error's name, `ok`, or
/// `renew-only` for a token that serves renewal alone (RP-5 §3.2).
fn login_at(here: &Running, base: &str, credential: &str, device: &SigningKey) -> String {
    match token_at(here, base, credential, device) {
        Ok((_, true)) => "renew-only".into(),
        Ok((_, false)) => "ok".into(),
        Err(e) => e,
    }
}

/// Logs in: the token and whether it serves renewal alone, or the status and the error's name.
fn token_at(
    here: &Running,
    base: &str,
    credential: &str,
    device: &SigningKey,
) -> Result<(String, bool), String> {
    let (_, c) = call(here, "POST", "/auth/challenge", None, &Json::Null);
    let nonce = c["nonce"].as_str().expect("a nonce").to_owned();
    let mut signed = base64url::decode(&nonce).expect("base64url");
    signed.extend_from_slice(base.as_bytes());
    let body = json!({"credential": credential, "nonce": nonce,
        "signature": base64url::encode(&crypto::sign(context::API_LOGIN, &signed, device))});
    let (status, answer) = call(here, "POST", "/auth/token", None, &body);
    if status == 200 {
        let token = answer["token"].as_str().expect("a token").to_owned();
        Ok((token, answer["renew_only"] == json!(true)))
    } else {
        Err(format!(
            "{status} {}",
            answer["name"].as_str().unwrap_or("?")
        ))
    }
}

/// What a post office would find of `there` in DNS and at its API, checked.
fn found_of(
    there: &Running,
    domain: &str,
) -> (Vec<BTreeMap<String, String>>, Found, Option<String>) {
    let info = there.info();
    let records: Vec<_> = there
        .office()
        .dns_records(&info, serve::now())
        .iter()
        .filter_map(|line| {
            line.split_once('"')
                .map(|(_, t)| t.trim_end_matches('"').to_owned())
        })
        .filter_map(|t| radiopost::dns::parse(&t))
        .collect();
    let (_, _, info) = there.api("GET", "/rp/v1/info", None, &[]);
    let (_, _, revocations) = there.api("GET", "/rp/v1/revocations", None, &[]);
    let (found, error) = known::assemble(
        domain,
        &records,
        true,
        Some(&info),
        Some(&revocations),
        serve::now(),
    )
    .expect("an API record");
    (records, found, error)
}

fn login(here: &Running, credential: &str, device: &SigningKey) -> String {
    login_at(here, HERE, credential, device)
}

/// The key ID (hex) a credential was signed with: COSE_Sign1's header (RP-1 §4.1).
fn kid_of(credential: &str) -> String {
    let bytes = base64url::decode(credential).expect("base64url");
    let credential = radiopost::credential::Credential::decode(&bytes).expect("a credential");
    radiopost::cbor::hex(&credential.sign1.kid)
}

fn kid(key: &SigningKey) -> String {
    radiopost::cbor::hex(&crypto::kid(&key.verifying_key().to_bytes()))
}

/// The keys an info document lists, by ID, checked with `keys`.
fn info_kids(r: &Running, keys: &HashMap<String, [u8; 32]>) -> Vec<String> {
    let (_, _, info) = r.api("GET", "/rp/v1/info", None, &[]);
    let info = radiopost::jws::verify(&info, keys).expect("signed by a listed key");
    info["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .map(|k| k["kid"].as_str().expect("kid").to_owned())
        .collect()
}

#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn a_post_office_replaces_its_key_and_revokes_the_old_one() {
    let (here, _here_dir) = office("here", &settings("test.example", HERE, "KK4ODA"), 7);
    let (there, there_dir) = office("there", &settings("other.example", THERE, "N1CALL"), 9);
    let old = SigningKey::from_bytes(&[9; 32]);
    let ana = SigningKey::from_bytes(&[21; 32]);
    let bob = SigningKey::from_bytes(&[23; 32]);
    let before = enroll(&there, "ana@other.example", &ana);
    assert_eq!(kid_of(&before), kid(&old));
    let (_, found, _) = found_of(&there, "other.example");
    admin(
        &here,
        "POST",
        "/post-offices",
        &json!({"accept": "other.example"}),
    );
    here.learned("other.example", found);
    assert_eq!(login(&here, &before, &ana), "ok");

    // K1: replaced, the old key's credentials still log in, at home and at the other post office
    let (status, keys) = admin(&there, "POST", "/keys", &json!({"new": true}));
    assert_eq!(status, 200, "{keys}");
    let listed: Vec<&str> = keys["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .map(|k| k["kid"].as_str().expect("kid"))
        .collect();
    assert_eq!(listed.len(), 2, "{keys}");
    assert_eq!(
        listed[1],
        kid(&old),
        "the old key is listed after the new one"
    );
    assert_eq!(keys["keys"][0]["signing"], true);
    assert_eq!(keys["keys"][1]["signing"], false);
    assert!(
        keys["keys"][1]["not_after"].as_u64().expect("a time")
            <= serve::now() + radiopost_postoffice::keys::LISTED_AFTER_S
    );
    let new_kid = listed[0].to_owned();
    assert_eq!(keys["dns"].as_array().expect("records").len(), 3, "{keys}");
    assert_eq!(login_at(&there, THERE, &before, &ana), "ok");
    let (_, fresh, error) = found_of(&there, "other.example");
    assert_eq!(error, None);
    assert_eq!(fresh.keys.len(), 2, "both keys in DNS");
    here.learned("other.example", fresh);
    assert_eq!(login(&here, &before, &ana), "ok");

    // new credentials are signed with the new key, and the documents too
    let after = enroll(&there, "bob@other.example", &bob);
    assert_eq!(kid_of(&after), new_kid);
    assert_eq!(login(&here, &after, &bob), "ok");
    let new_public: [u8; 32] = std::fs::read_to_string(there_dir.join("key.hex"))
        .map(|t| {
            let seed: Vec<u8> = (0..64)
                .step_by(2)
                .map(|i| u8::from_str_radix(&t.trim()[i..i + 2], 16).expect("hex"))
                .collect();
            SigningKey::from_bytes(&seed.try_into().expect("32 bytes"))
                .verifying_key()
                .to_bytes()
        })
        .expect("key.hex");
    let only_new: HashMap<String, [u8; 32]> = [(new_kid.clone(), new_public)].into();
    assert_eq!(info_kids(&there, &only_new), [new_kid.clone(), kid(&old)]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(there_dir.join("key.hex"))
            .expect("key.hex")
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "key.hex is its owner's alone");
    }

    // the key it signs with cannot be revoked; a former one can
    let (status, _) = admin(&there, "POST", "/keys", &json!({"revoke": new_kid}));
    assert_eq!(status, 400);
    let (status, keys) = admin(&there, "POST", "/keys", &json!({"revoke": kid(&old)}));
    assert_eq!(status, 200, "{keys}");
    assert_eq!(keys["keys"].as_array().expect("keys").len(), 1);
    assert_eq!(keys["revoked"], json!([kid(&old)]));
    assert_eq!(keys["dns"].as_array().expect("records").len(), 2);

    // K2: revoked, its credentials are refused at home at once: a credential it issued itself
    // logs in for renewal alone (RP-5 §3.2, K3)...
    assert_eq!(login_at(&there, THERE, &before, &ana), "renew-only");
    assert_eq!(login_at(&there, THERE, &after, &bob), "ok");
    let (token, _) = token_at(&there, THERE, &before, &ana).expect("a token");
    let (status, answer) = call(&there, "GET", "/settings", Some(&token), &Json::Null);
    assert_eq!(
        (status, answer["name"].as_str()),
        (422, Some("credential-revoked")),
        "nothing but renewal: {answer}"
    );
    let (status, renewed) = call(&there, "POST", "/credentials", Some(&token), &Json::Null);
    assert_eq!(status, 200, "{renewed}");
    let renewed = renewed["credential"]
        .as_str()
        .expect("a credential")
        .to_owned();
    assert_eq!(kid_of(&renewed), new_kid, "signed with the key in use");
    assert_eq!(login_at(&there, THERE, &renewed, &ana), "ok");
    // a thief with the old key makes credentials it never issued: refused
    let forged = forge(&before, &old, |b| b.serial += 1_000);
    assert_eq!(
        login_at(&there, THERE, &forged, &ana),
        "422 credential-revoked"
    );
    let forged = forge(&before, &old, |b| b.device = bob.verifying_key().to_bytes());
    assert_eq!(
        login_at(&there, THERE, &forged, &bob),
        "422 credential-revoked",
        "a record names another device"
    );
    assert_eq!(info_kids(&there, &only_new), std::slice::from_ref(&new_kid));
    let (_, _, revocations) = there.api("GET", "/rp/v1/revocations", None, &[]);
    let revocations = radiopost::jws::verify(&revocations, &only_new).expect("signed");
    assert_eq!(revocations["kids"], json!([kid(&old)]), "{revocations}");

    // ...and at the other post office at its next fetch (every six hours, RP-1 §7.3)
    let (_, fresh, error) = found_of(&there, "other.example");
    assert_eq!(error, None);
    assert_eq!(fresh.kids, [kid(&old)]);
    assert_eq!(fresh.keys.len(), 1);
    here.learned("other.example", fresh);
    // it finds the key nowhere now, so to it the credential is signed by no key of the domain
    assert_eq!(login(&here, &before, &ana), "422 credential-invalid");
    assert_eq!(login(&here, &after, &bob), "ok");

    // restarted, it keeps it all
    let again = load(&there_dir);
    assert_eq!(login_at(&again, THERE, &before, &ana), "renew-only");
    assert_eq!(login_at(&again, THERE, &after, &bob), "ok");
    assert_eq!(info_kids(&again, &only_new), [new_kid]);
    // a device the operators revoked is not renewed, whatever key signed its credential
    let (status, _) = admin(
        &again,
        "POST",
        "/revoke",
        &json!({"device": base64url::encode(&ana.verifying_key().to_bytes())}),
    );
    assert_eq!(status, 200);
    assert_eq!(
        login_at(&again, THERE, &before, &ana),
        "422 credential-revoked"
    );
}

/// `credential` with its body changed by `change` and signed again with `key`: what a thief who
/// holds a post office's revoked key can make.
fn forge(credential: &str, key: &SigningKey, change: impl FnOnce(&mut Body)) -> String {
    let bytes = base64url::decode(credential).expect("base64url");
    let c = radiopost::credential::Credential::decode(&bytes).expect("a credential");
    let mut body = c.body;
    change(&mut body);
    base64url::encode(&radiopost::credential::Credential::issue(&body, key).encode())
}
