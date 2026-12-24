// SPDX-License-Identifier: MIT OR Apache-2.0
//! A station's backups to a folder, and its restore (design 10 §7). Each test is one or more of
//! the design's pass criteria B1 to B6 (§8). No test reaches the Internet: the gateway's resolver
//! is an address that does not answer.

mod common;

use std::io::{Cursor, Read as _};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use radiopost::credential::PostOfficeKey;
use radiopost_client::session::{self, Kind, Options};
use radiopost_client::store::Store;
use radiopost_gateway::backup;
use radiopost_gateway::home::{self, Made, Making};
use radiopost_gateway::runner::Runner;
use radiopost_gateway::station::Settings;
use radiopost_postoffice::serve::{self, Running};

use common::{draft, loopback, scratch};

const PASSPHRASE: &str = "correct horse battery";

/// 2026-12-24 at noon, Unix seconds.
const NOON: u64 = 1_798_113_600;

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("an address")
        .port()
}

/// A station made in `dir` (not started), its resolver pointed at nothing.
fn station_in(dir: &Path, modem: SocketAddr) -> Made {
    let making = Making {
        domain: "field.n0call.org".into(),
        station_name: "radiopost-station".into(),
        operator: "N0CALL".into(),
        operator_address: "n0call@field.n0call.org".into(),
        operator_name: "Station Operator".into(),
        callsign: "N0CALL-10".into(),
        country: "US".into(),
        grid: "EM73".into(),
        modem: modem.to_string(),
        operator_checks_rules: true,
        api_port: free_port(),
    };
    let made = home::make(dir, &making).expect("a station");
    let mut s = Settings::load(dir).expect("settings");
    s.resolver = "http://127.0.0.1:9/resolve".into();
    s.save(dir).expect("saved");
    made
}

/// The names in a sealed backup.
fn names_in(file: &Path) -> Vec<String> {
    let sealed = std::fs::read(file).expect("the backup");
    let zip = radiopost_postoffice::backups::open(&sealed, Some(PASSPHRASE)).expect("opens");
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).expect("a zip");
    (0..archive.len())
        .map(|i| archive.by_index(i).expect("an entry").name().to_owned())
        .collect()
}

fn ours_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("the folder")
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .collect();
    names.sort();
    names
}

/// B1, B2, B3 and B4: what a backup holds, the seven kept, the day between backups, a folder
/// that is not there, and the passphrase never given back.
#[test]
fn b1_b4_backups_go_to_the_folder_once_a_day_and_keep_seven() {
    let dir = scratch("backups-b1");
    let (_server, _at_user, at_gateway) = loopback();
    let gw = dir.join("gateway");
    station_in(&gw, at_gateway);
    std::fs::write(gw.join("gateway.log"), "a log line\n").expect("a log");
    std::fs::create_dir_all(gw.join("post-office/backups")).expect("a backups folder");
    std::fs::write(gw.join("post-office/backups/radiopost-2026-12-23.zip"), "x").expect("one");
    let folder = dir.join("stick");
    std::fs::create_dir_all(&folder).expect("the stick");
    std::fs::write(folder.join("photo.jpg"), "not ours").expect("another file");

    // B4: a short passphrase, a relative folder and no passphrase at all are refused
    let short = backup::set(&gw, folder.to_str().expect("utf-8"), Some("short"))
        .expect_err("a short passphrase");
    assert!(short.contains("12 characters"), "{short}");
    assert!(backup::set(&gw, "stick", Some(PASSPHRASE)).is_err());
    assert!(backup::set(&gw, folder.to_str().expect("utf-8"), None).is_err());
    assert!(
        !backup::due(&gw, NOON),
        "nothing is due before a folder is set"
    );
    backup::set(&gw, folder.to_str().expect("utf-8"), Some(PASSPHRASE)).expect("set");
    let state = backup::state(&gw);
    assert_eq!(state["passphrase_set"], true);
    assert!(
        !state.to_string().contains(PASSPHRASE),
        "the state never gives the passphrase back: {state}"
    );

    // B1: one sealed file, the station's files in it, no log and nothing under backups/
    let now = backup::now(&gw, NOON).expect("a backup");
    let file = folder.join("radiopost-station-N0CALL-10-2026-12-24.rpbackup");
    assert!(file.is_file(), "{now}");
    assert_eq!(
        now["last"]["file"],
        "radiopost-station-N0CALL-10-2026-12-24.rpbackup"
    );
    let names = names_in(&file);
    for needed in [
        "gateway.json",
        "key.hex",
        "post-office/key.hex",
        "post-office/state.json",
    ] {
        assert!(names.iter().any(|n| n == needed), "{needed} in {names:?}");
    }
    assert!(
        !names.iter().any(|n| std::path::Path::new(n)
            .extension()
            .is_some_and(|e| e == "log")
            || n.contains("backups/")
            || n == "backup.json"),
        "{names:?}"
    );
    assert!(
        !String::from_utf8_lossy(&std::fs::read(&file).expect("the file")).contains("gateway.json"),
        "the backup is sealed"
    );

    // B3: under a day the hourly check writes nothing; at a day it writes one
    backup::hourly(&gw, NOON + 23 * 3600);
    assert_eq!(ours_in(&folder).len(), 2, "{:?}", ours_in(&folder));
    backup::hourly(&gw, NOON + 24 * 3600);
    assert!(
        folder
            .join("radiopost-station-N0CALL-10-2026-12-25.rpbackup")
            .is_file(),
        "{:?}",
        ours_in(&folder)
    );

    // B2: eight days of backups leave the seven newest, and the other file alone
    for day in 2..=8 {
        backup::hourly(&gw, NOON + day * 24 * 3600);
    }
    let left = ours_in(&folder);
    assert!(left.contains(&"photo.jpg".to_owned()), "{left:?}");
    let backups: Vec<&String> = left.iter().filter(|n| n.ends_with(".rpbackup")).collect();
    assert_eq!(backups.len(), 7, "{left:?}");
    assert_eq!(
        backups.first().map(|s| s.as_str()),
        Some("radiopost-station-N0CALL-10-2026-12-26.rpbackup")
    );
    assert_eq!(
        backups.last().map(|s| s.as_str()),
        Some("radiopost-station-N0CALL-10-2027-01-01.rpbackup")
    );

    // B3: a folder that is not there (the stick taken out) is a failure the state names
    std::fs::rename(&folder, dir.join("stick-out")).expect("taken out");
    backup::hourly(&gw, NOON + 10 * 24 * 3600);
    let failed = backup::state(&gw);
    assert!(
        failed["failed"]["why"]
            .as_str()
            .is_some_and(|w| w.contains("not there")),
        "{failed}"
    );
    assert!(
        backup::due(&gw, NOON + 10 * 24 * 3600 + 3600),
        "tried again next hour"
    );
}

/// B5 and B6: a backup restored into an empty folder is the same station, and a user enrolled
/// before it carries mail through the restored station; a wrong passphrase or a folder set up
/// already is refused and writes nothing.
#[test]
fn b5_b6_a_restored_station_is_the_same_station() {
    let dir = scratch("backups-b5");
    let (_server, at_user, at_gateway) = loopback();
    let first = dir.join("first");
    let made = station_in(&first, at_gateway);

    // the first station's post office answers at a port of its own, as the station's base URL
    // is reached in this process, while its own port stays free for the restored one
    let po =
        Arc::new(Running::load(&first.join("post-office"), serve::system_draw()).expect("loads"));
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let (api_at, _) = serve::serve_on(po.clone(), listener, "127.0.0.1:0").expect("serves");
    radiopost_api::reach(&made.base_url, &format!("http://{api_at}/rp/v1"));
    let public = po.office().config.key.verifying_key().to_bytes();
    let mut me = Store::open(&dir.join("n0call")).expect("a home");
    me.add_trust(
        "field.n0call.org",
        &PostOfficeKey {
            public,
            not_before: 0,
            not_after: u64::MAX,
        },
    )
    .expect("trusted");
    radiopost_client::online::enroll(
        &mut me,
        Some(&made.base_url),
        "n0call@field.n0call.org",
        "N0CALL",
        &made.code,
    )
    .expect("enrolled");
    let accounts_before: Vec<String> = po.office().state.accounts.iter().cloned().collect();

    let stick = dir.join("stick");
    std::fs::create_dir_all(&stick).expect("a stick");
    backup::set(&first, stick.to_str().expect("utf-8"), Some(PASSPHRASE)).expect("set");
    backup::now(&first, NOON).expect("a backup");
    let file = std::fs::read(stick.join("radiopost-station-N0CALL-10-2026-12-24.rpbackup"))
        .expect("the backup");

    // B6: a wrong passphrase, and a folder that holds a gateway, are refused and write nothing
    let second = dir.join("second");
    std::fs::create_dir_all(&second).expect("a folder");
    let wrong = backup::restore(&second, &file, "a wrong passphrase").expect_err("refused");
    assert!(wrong.contains("passphrase"), "{wrong}");
    assert_eq!(std::fs::read_dir(&second).expect("read").count(), 0);
    let over = backup::restore(&first, &file, PASSPHRASE).expect_err("refused");
    assert!(over.contains("holds a gateway"), "{over}");

    // B5: the same key and accounts, and the operator's mail goes through the restored station
    let written = backup::restore(&second, &file, PASSPHRASE).expect("restored");
    assert!(
        written.iter().any(|n| n == "post-office/state.json"),
        "{written:?}"
    );
    assert!(
        !second.join("backup.json").exists(),
        "the passphrase stays out"
    );
    let runner = Arc::new(Runner::new(&second));
    let restored = home::running(&second).expect("the restored post office runs");
    assert_eq!(
        radiopost::crypto::fingerprint(&restored.office().config.key.verifying_key().to_bytes()),
        made.fingerprint
    );
    let accounts_after: Vec<String> = restored.office().state.accounts.iter().cloned().collect();
    assert_eq!(accounts_after, accounts_before);
    runner.start().expect("answering");
    let until = Instant::now() + Duration::from_secs(20);
    while runner.monitor().status().state != "listening" {
        assert!(
            Instant::now() < until,
            "never listening: {:?}",
            runner.monitor().log_since(0)
        );
        thread::sleep(Duration::from_millis(50));
    }
    let out = draft(
        "n0call@field.n0call.org",
        "n0call@field.n0call.org",
        "After the restore",
        "The station came back from its backup.\n",
    );
    let out_id = me.queue(&out).expect("queued");
    let report = session::call(
        &mut me,
        "N0CALL-10",
        Kind::Gateway,
        &Options::new(&at_user.to_string()),
        &mut |_| {},
    )
    .expect("a call");
    assert_eq!(report.failed, None);
    assert_eq!(report.delivered, [out_id]);
    runner.stop();
}

/// The backup's README says what it is and how to restore it.
#[test]
fn a_backup_says_how_to_restore_it() {
    let dir = scratch("backups-readme");
    let (_server, _at_user, at_gateway) = loopback();
    let gw = dir.join("gateway");
    station_in(&gw, at_gateway);
    let zip = backup::archive(&gw).expect("an archive");
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).expect("a zip");
    let mut note = String::new();
    archive
        .by_name("README.txt")
        .expect("a README")
        .read_to_string(&mut note)
        .expect("text");
    assert!(
        note.contains("radiopost-gateway --dir DIR restore FILE"),
        "{note}"
    );
}
