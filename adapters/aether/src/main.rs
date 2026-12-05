// SPDX-License-Identifier: MIT OR Apache-2.0
//! `radiopost-aether`: the RPMI adapter for Aether HF.
//!
//! ```text
//! radiopost-aether [--listen 127.0.0.1:8600] [--aether ws://127.0.0.1:8515/v1] [--tokens DIR]
//! ```
//!
//! `--tokens` names the folder whose `aether-tokens.json` holds the token an Aether on another
//! computer asks for ([`radiopost_aether::tokens`]), as the client and the gateway keep it.

use std::process::ExitCode;

const USAGE: &str = "usage: radiopost-aether [--listen 127.0.0.1:8600] \
                     [--aether ws://127.0.0.1:8515/v1] [--tokens DIR]";

fn main() -> ExitCode {
    let mut listen = format!("127.0.0.1:{}", rpmi::DEFAULT_PORT);
    let mut aether = "ws://127.0.0.1:8515/v1".to_owned();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next();
        match (arg.as_str(), value) {
            ("--listen", Some(v)) => listen = v,
            ("--aether", Some(v)) => aether = v,
            ("--tokens", Some(v)) => radiopost_aether::tokens::keep_in(std::path::Path::new(&v)),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let note: radiopost_aether::serve::Note =
        std::sync::Arc::new(|line: &str| eprintln!("radiopost-aether: {line}"));
    match radiopost_aether::serve::listen_noting(&listen, &aether, note, None) {
        Ok(at) => {
            eprintln!("radiopost-aether: RPMI on {at}, Aether at {aether}");
            loop {
                std::thread::park();
            }
        }
        Err(e) => {
            eprintln!("radiopost-aether: cannot listen on {listen}: {e}");
            ExitCode::FAILURE
        }
    }
}
