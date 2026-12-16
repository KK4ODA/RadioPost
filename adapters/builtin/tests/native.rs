// SPDX-License-Identifier: MIT OR Apache-2.0
//! An Aether that speaks RPMI itself (its ADR-0153, 0.3.0-beta.5 or later) is reached on its own
//! port, with no adapter between. It needs that Aether running, named by `AETHER_AT`:
//!
//! `AETHER_AT=ws://127.0.0.1:8515/v1 cargo test -p radiopost-builtin --test native -- --ignored`

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rpmi::host::{Event, Host};
use rpmi::tcp::Connection;

#[test]
#[ignore = "needs AETHER_AT, an Aether of 0.3.0-beta.5 or later running on this computer"]
fn an_aether_that_speaks_rpmi_is_reached_on_its_own_port() {
    let url = std::env::var("AETHER_AT").expect("AETHER_AT names Aether's control API");
    let said = Arc::new(Mutex::new(Vec::<String>::new()));
    let kept = Arc::clone(&said);
    let at = radiopost_builtin::adapter_for(
        &url,
        move |line| kept.lock().unwrap().push(line.to_owned()),
        None,
    )
    .expect("an address")
    .expect("a port to reach");
    assert_eq!(
        radiopost_builtin::native::rpmi_port(&url),
        Some(at),
        "the port Aether's status names"
    );
    let said = said.lock().unwrap().clone();
    assert!(
        said.iter().any(|l| l.contains("speaks RPMI itself")),
        "{said:?}"
    );

    let mut conn = Connection::open(at).expect("Aether's RPMI port listens");
    conn.set_timeout(Some(Duration::from_secs(10)))
        .expect("a wait");
    conn.send(&Host::new().hello("a test")).expect("hello sent");
    let m = conn.read_message().expect("an answer").expect("not closed");
    match Event::read(&m).expect("an event") {
        Event::Hello { modem, .. } => assert!(modem.starts_with("Aether"), "{modem}"),
        other => panic!("{other:?}"),
    }
}
