// SPDX-License-Identifier: MIT OR Apache-2.0
//! Aether's own RPMI port (RP-4 §9.1, Aether's ADR-0153, from Aether 0.3.0-beta.5): an Aether on
//! this computer that listens for RPMI hosts itself is reached there, with no adapter in between.
//! Its control API says where in `status.rpmi`; an older Aether says nothing of it, and one on
//! another computer is never asked, since its RPMI port is on its own loopback only.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::{Value, json};

/// How long Aether has to accept the connection: on this computer it answers at once, and a
/// closed port is refused at once on Linux and in about 2 s on Windows.
const CONNECT: Duration = Duration::from_millis(1500);
/// How long a one-shot request waits for its answer.
const ANSWER: Duration = Duration::from_secs(3);

/// The control API's address in `url` (`ws://host:port/…`) when it is on this computer.
fn local_control(url: &str) -> Option<SocketAddr> {
    let rest = url.strip_prefix("ws://")?;
    let authority = rest.split('/').next()?;
    if let Ok(at) = authority.parse::<SocketAddr>() {
        return at.ip().is_loopback().then_some(at);
    }
    let (host, port) = authority.rsplit_once(':')?;
    if !host.eq_ignore_ascii_case("localhost") {
        return None;
    }
    Some(SocketAddr::new(
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        port.parse().ok()?,
    ))
}

/// `POST /v1/<method>` with `params` to the control API at `at`, and the result it answers with.
fn call(at: SocketAddr, method: &str, params: &Value) -> Option<Value> {
    let mut stream = TcpStream::connect_timeout(&at, CONNECT).ok()?;
    stream.set_read_timeout(Some(ANSWER)).ok()?;
    stream.set_write_timeout(Some(ANSWER)).ok()?;
    let body = params.to_string();
    let request = format!(
        "POST /v1/{method} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut answer = Vec::new();
    // Aether closes the connection after its answer (`Connection: close`)
    stream.take(1 << 20).read_to_end(&mut answer).ok()?;
    let text = String::from_utf8(answer).ok()?;
    let (_, body) = text.split_once("\r\n\r\n")?;
    let value: Value = serde_json::from_str(body).ok()?;
    (value.get("ok") == Some(&Value::Bool(true))).then(|| value.get("result").cloned())?
}

/// Where the Aether whose control API is `url` listens for RPMI hosts itself, if it is on this
/// computer and does. `None` sends the program through the adapter, as for an older Aether.
#[must_use]
pub fn rpmi_port(url: &str) -> Option<SocketAddr> {
    rpmi_of(&call(local_control(url)?, "status", &json!({}))?)
}

/// The RPMI port a `status` result names, on loopback and listening.
fn rpmi_of(status: &Value) -> Option<SocketAddr> {
    let rpmi = status.get("rpmi")?;
    if rpmi.get("listening") != Some(&Value::Bool(true)) {
        return None;
    }
    let at: SocketAddr = rpmi.get("address")?.as_str()?.parse().ok()?;
    at.ip().is_loopback().then_some(at)
}

/// Offers the program's log to the Aether at `url` for the files a station shares when
/// something went wrong (Aether's `share.include`), as the adapter's bridge does once a host has
/// said hello. Nothing waits on it: an Aether that refuses it shares the files it has.
pub fn offer_log(url: &str, log: &str) {
    if let Some(at) = local_control(url) {
        let _ = call(at, "share.include", &json!({"path": log}));
    }
}

#[cfg(test)]
mod tests {
    use super::{call, local_control, rpmi_of, rpmi_port};
    use serde_json::json;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{SocketAddr, TcpListener};
    use std::thread;

    #[test]
    fn only_an_aether_on_this_computer_is_asked() {
        let here: SocketAddr = "127.0.0.1:8515".parse().expect("an address");
        assert_eq!(local_control("ws://127.0.0.1:8515/v1"), Some(here));
        assert_eq!(local_control("ws://localhost:8515/v1"), Some(here));
        assert_eq!(
            local_control("ws://[::1]:8525/v1"),
            Some("[::1]:8525".parse().expect("an address"))
        );
        assert_eq!(local_control("ws://192.168.1.20:8515/v1"), None);
        assert_eq!(local_control("ws://barn-pi:8515/v1"), None);
        assert_eq!(local_control("mercury://127.0.0.1:8300"), None);
    }

    #[test]
    fn the_port_is_taken_only_when_aether_says_it_listens_on_loopback() {
        let listening =
            json!({"rpmi": {"listening": true, "address": "127.0.0.1:8600", "hosts": 0}});
        assert_eq!(rpmi_of(&listening), "127.0.0.1:8600".parse().ok());
        let not = json!({"rpmi": {"listening": false, "address": null, "error": "in use"}});
        assert_eq!(rpmi_of(&not), None);
        let elsewhere = json!({"rpmi": {"listening": true, "address": "10.0.0.2:8600"}});
        assert_eq!(rpmi_of(&elsewhere), None);
        // an Aether from before ADR-0153
        assert_eq!(rpmi_of(&json!({"state": "Idle"})), None);
    }

    /// A stand-in for Aether's control API: answers one `POST` with `answer` and keeps the
    /// request it read.
    fn aether_answering(answer: &'static str) -> (SocketAddr, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = listener.local_addr().expect("its address");
        let served = thread::spawn(move || {
            let (stream, _) = listener.accept().expect("a request");
            let mut reader = BufReader::new(stream.try_clone().expect("a copy"));
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).expect("a line");
                if let Some(n) = line.strip_prefix("Content-Length: ") {
                    length = n.trim().parse().expect("a length");
                }
                head.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).expect("the body");
            let mut stream = stream;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            )
            .expect("answered");
            head + &String::from_utf8(body).expect("text")
        });
        (at, served)
    }

    #[test]
    fn aether_s_status_names_its_rpmi_port() {
        let (at, served) = aether_answering(
            r#"{"ok":true,"result":{"rpmi":{"listening":true,"address":"127.0.0.1:8610","hosts":1}}}"#,
        );
        assert_eq!(
            rpmi_port(&format!("ws://{at}/v1")),
            "127.0.0.1:8610".parse().ok()
        );
        let request = served.join().expect("served");
        assert!(request.starts_with("POST /v1/status HTTP/1.1"), "{request}");
    }

    #[test]
    fn a_refusal_or_nobody_sends_the_program_through_the_adapter() {
        let (at, served) =
            aether_answering(r#"{"ok":false,"error":{"code":"unknown_method","message":"no"}}"#);
        assert_eq!(call(at, "status", &json!({})), None);
        served.join().expect("served");
        let nobody = TcpListener::bind("127.0.0.1:0")
            .expect("a port")
            .local_addr()
            .expect("its address");
        assert_eq!(rpmi_port(&format!("ws://{nobody}/v1")), None);
    }
}
