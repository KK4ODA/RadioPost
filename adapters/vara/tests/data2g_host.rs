// SPDX-License-Identifier: MIT OR Apache-2.0
//! The adapter against real Data2G modems: two `data2g-host` processes whose audio is joined
//! through two named pipes, as Data2G's own end-to-end test joins them (`--audio-io pipe:IN,OUT`:
//! raw 8 kHz audio, written and read at the pace of the air), each with this adapter in front
//! speaking Data2G (RP-4 §9.7), pass the conformance tester's A-01 to A-04. A-04 carries
//! session-01 (RP-3 §12) across, byte for byte.
//!
//! It needs a `data2g-host` of 1.0.0-beta1 or later, named by `DATA2G`, built from Data2G's
//! repository (`native/`, with Qt 6; `cmake -S native -B build -DDATA2G_BUILD_RIG=OFF
//! -DDATA2G_BUILD_QTAUDIO=OFF -DDATA2G_BUILD_GUI=OFF -DDATA2G_BUILD_TESTS=OFF
//! -DDATA2G_BUILD_PYMODULE=OFF`, then `ninja -C build data2g-host`), and takes as long as the calls
//! take on the air (minutes):
//!
//! ```text
//! DATA2G=/path/to/data2g-host cargo test -p radiopost-vara --test data2g_host -- --ignored
//! ```
//!
//! Each Data2G writes its log, and reads an empty settings file, in the test's own directory.

#![cfg(unix)]

use std::fs::File;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use radiopost_mercury::bridge::Dialect;
use radiopost_mercury::serve::listen_speaking;
use radiopost_tester::adapter::{Plan, run};

struct Modem {
    child: Child,
    log: std::path::PathBuf,
}

impl Drop for Modem {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A free port whose next is free too (the command port and the data port), and a third for
/// Data2G's KISS port.
fn ports() -> (u16, u16) {
    for _ in 0..200 {
        let a = TcpListener::bind("127.0.0.1:0").expect("a port");
        let base = a.local_addr().expect("bound").port();
        let Some(next) = base.checked_add(1) else {
            continue;
        };
        let Ok(b) = TcpListener::bind(("127.0.0.1", next)) else {
            continue;
        };
        let c = TcpListener::bind("127.0.0.1:0").expect("a port");
        let kiss = c.local_addr().expect("bound").port();
        drop((a, b, c));
        return (base, kiss);
    }
    panic!("no two ports in a row are free");
}

fn fifo(path: &Path) {
    let made = Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("mkfifo runs");
    assert!(made.success(), "mkfifo {}", path.display());
}

impl Modem {
    fn start(binary: &str, dir: &Path, name: &str, rx: &Path, tx: &Path) -> (Modem, u16) {
        let (base, kiss) = ports();
        let conf = dir.join(format!("{name}.conf"));
        File::create(&conf).expect("an empty settings file: none of the user's is read");
        let log = dir.join(format!("{name}.log"));
        let child = Command::new(binary)
            .arg("--config")
            .arg(&conf)
            .args(["--command-port", &base.to_string()])
            .args(["--kiss-port", &kiss.to_string()])
            .arg("--audio-io")
            .arg(format!("pipe:{},{}", rx.display(), tx.display()))
            // no radio, and no real-time scheduling to ask the system for
            .args(["--no-rig", "--no-realtime", "--threads", "2"])
            .stdout(Stdio::from(File::create(&log).expect("a log")))
            .stderr(Stdio::from(
                File::create(dir.join(format!("{name}.err"))).expect("a log"),
            ))
            .spawn()
            .expect("data2g-host starts");
        (Modem { child, log }, base)
    }

    /// Waits for the command port, as long as the modem runs.
    fn ready(&mut self, base: u16) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                panic!("data2g-host exited {status}: see {}", self.log.display());
            }
            if TcpStream::connect(("127.0.0.1", base)).is_ok() {
                // that connection was a command client: let Data2G see it go
                thread::sleep(Duration::from_millis(300));
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        panic!("data2g-host's command port {base} never opened");
    }
}

#[test]
#[ignore = "needs a data2g-host binary: DATA2G=<path>"]
fn two_adapters_on_two_data2g_modems_pass_a01_to_a04() {
    let binary = std::env::var("DATA2G").expect("DATA2G names a data2g-host binary");
    let dir = std::env::temp_dir().join(format!("radiopost-data2g-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let pipe = |name: &str| {
        let p = dir.join(name);
        let _ = std::fs::remove_file(&p);
        fifo(&p);
        p
    };
    // what A sends B hears, and back
    let (ab, ba) = (pipe("ab"), pipe("ba"));
    let (mut a, a_base) = Modem::start(&binary, &dir, "a", &ba, &ab);
    let (mut b, b_base) = Modem::start(&binary, &dir, "b", &ab, &ba);
    a.ready(a_base);
    b.ready(b_base);

    let quiet: radiopost_mercury::serve::Note = Arc::new(|_: &str| {});
    let at = |base: u16| {
        listen_speaking(
            "127.0.0.1:0",
            &format!("127.0.0.1:{base}"),
            Dialect::Data2G,
            Arc::clone(&quiet),
        )
        .expect("a port")
    };
    let (near, far) = (at(a_base), at(b_base));
    let plan = Plan {
        at: near.to_string(),
        far: Some(far.to_string()),
        reach: "N1CALL-10".into(),
        only: Vec::new(),
    };
    let verdicts = run(&plan, |v| {
        eprintln!(
            "{} {} ({:.0} s)",
            v.id,
            match v.passed {
                Some(true) => "passed",
                Some(false) => "FAILED",
                // A-06 asks for an adapter that scans
                None => "does not apply",
            },
            v.seconds
        );
    })
    .expect("the tester runs");
    let failed: Vec<String> = verdicts
        .iter()
        // A-06 is for an adapter that scans (RP-4 §4.2): this one does not
        .filter(|v| v.passed != Some(true) && !(v.id == "A-06" && v.passed.is_none()))
        .map(|v| format!("{}: {}\n  {}", v.id, v.why, v.transcript.join("\n  ")))
        .collect();
    assert_eq!(
        failed,
        Vec::<String>::new(),
        "Data2G's logs are in {}",
        dir.display()
    );
    assert_eq!(verdicts.len(), 5);
    drop((a, b));
    let _ = std::fs::remove_dir_all(&dir);
}
