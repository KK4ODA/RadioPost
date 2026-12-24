// SPDX-License-Identifier: MIT OR Apache-2.0
//! The user's post office, as the gateway's engine reaches it (RP-5 §5): in this process
//! ([`InProcess`], for tests and for a gateway that runs beside its post office) or over HTTPS
//! ([`Http`]), logging in with the gateway's own credential (RP-5 §3).

use std::sync::{Arc, Mutex, PoisonError};

use radiopost::ErrorCode;
use radiopost::base64url;
use radiopost::crypto::ContentId;
use radiopost::session::gateway::{Refusal, Upstream};
use radiopost_postoffice::{PostOffice, Request};
use serde_json::{Value as Json, json};

pub use radiopost_api::{Account, Http};
use radiopost_api::{Answer, code_of, error_of};

/// How a gateway talks to one post office: one request at a time.
trait Transport: Send {
    fn request(
        &mut self,
        method: &str,
        path: &str,
        body: Option<&Json>,
    ) -> Result<Answer, ErrorCode>;
}

/// The session calls of RP-5 §5, over any transport.
struct Session<T: Transport> {
    transport: T,
    session: Option<String>,
}

impl<T: Transport> Upstream for Session<T> {
    fn open(&mut self, body: &Json) -> Result<Json, ErrorCode> {
        match self.transport.request("POST", "/sessions", Some(body))? {
            (201, Some(answer)) => {
                self.session = answer
                    .get("session")
                    .and_then(Json::as_str)
                    .map(str::to_owned);
                Ok(answer)
            }
            (status, body) => Err(error_of(status, body.as_ref())),
        }
    }

    fn fetch(&mut self, serial: u64) -> Result<Vec<u8>, ErrorCode> {
        let sid = self.session.clone().ok_or(ErrorCode::UnknownMessage)?;
        match self
            .transport
            .request("GET", &format!("/sessions/{sid}/messages/{serial}"), None)?
        {
            (200, Some(m)) => m
                .get("air")
                .and_then(Json::as_str)
                .and_then(base64url::decode)
                .ok_or(ErrorCode::Malformed),
            (status, body) => Err(error_of(status, body.as_ref())),
        }
    }

    fn hand_in(
        &mut self,
        messages: &[(ContentId, Vec<u8>)],
    ) -> Result<Vec<Result<(), ErrorCode>>, ErrorCode> {
        let sid = self.session.clone().ok_or(ErrorCode::UnknownMessage)?;
        let body = json!({"messages": messages.iter()
            .map(|(id, air)| json!({"id": id.text(), "air": base64url::encode(air)}))
            .collect::<Vec<_>>()});
        match self
            .transport
            .request("POST", &format!("/sessions/{sid}/messages"), Some(&body))?
        {
            (200, Some(answer)) => Ok(answer
                .get("results")
                .and_then(Json::as_array)
                .map(|r| {
                    r.iter()
                        .map(|x| match x.get("status").and_then(Json::as_str) {
                            Some("accepted" | "duplicate") => Ok(()),
                            _ => Err(code_of(Some(x))),
                        })
                        .collect()
                })
                .unwrap_or_default()),
            (status, body) => Err(error_of(status, body.as_ref())),
        }
    }

    fn picked_up(&mut self, serials: &[u64]) -> Result<(), ErrorCode> {
        let sid = self.session.clone().ok_or(ErrorCode::UnknownMessage)?;
        match self.transport.request(
            "POST",
            &format!("/sessions/{sid}/pickups"),
            Some(&json!({"serials": serials})),
        )? {
            (204, _) => Ok(()),
            (status, body) => Err(error_of(status, body.as_ref())),
        }
    }

    fn files(&mut self, asked: &[(u64, Vec<u8>)]) -> Result<(), ErrorCode> {
        let sid = self.session.clone().ok_or(ErrorCode::UnknownMessage)?;
        let body = json!({"files": asked.iter()
            .map(|(serial, r)| json!({"serial": serial, "ref": base64url::encode(r)}))
            .collect::<Vec<_>>()});
        match self
            .transport
            .request("POST", &format!("/sessions/{sid}/files"), Some(&body))?
        {
            (202, _) => Ok(()),
            (status, body) => Err(error_of(status, body.as_ref())),
        }
    }

    fn radio_apply(&mut self, body: &Json) -> Result<Json, Refusal> {
        match self
            .transport
            .request("POST", "/radio-applications", Some(body))?
        {
            (202, Some(answer)) => Ok(answer),
            (status, body) => Err(refusal(status, body.as_ref())),
        }
    }

    fn application(&mut self, id: &str) -> Result<Json, Refusal> {
        match self
            .transport
            .request("GET", &format!("/applications/{id}"), None)?
        {
            (200, Some(answer)) => Ok(answer),
            (status, body) => Err(refusal(status, body.as_ref())),
        }
    }

    fn close(&mut self) {
        if let Some(sid) = self.session.take() {
            let _ = self
                .transport
                .request("DELETE", &format!("/sessions/{sid}"), None);
        }
    }
}

/// A post office's refusal, with the text it gave its user (RP-5 §6.11: passed on to the caller).
fn refusal(status: u16, body: Option<&Json>) -> Refusal {
    Refusal {
        code: error_of(status, body),
        text: body
            .and_then(|b| b.get("text"))
            .and_then(Json::as_str)
            .map(str::to_owned),
    }
}

/// A post office in this process, reached with a gateway's token.
pub struct InProcess {
    office: Arc<Mutex<PostOffice>>,
    token: String,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl Transport for InProcess {
    fn request(
        &mut self,
        method: &str,
        path: &str,
        body: Option<&Json>,
    ) -> Result<Answer, ErrorCode> {
        let mut office = self.office.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = office.handle(
            (self.clock)(),
            &Request {
                method: method.into(),
                path: path.into(),
                token: Some(self.token.clone()),
                body: body.cloned(),
            },
        );
        Ok((answer.status, answer.body))
    }
}

/// The session calls to a post office in this process, as a gateway logged in with `token`.
#[must_use]
pub fn in_process(
    office: Arc<Mutex<PostOffice>>,
    token: String,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
) -> Box<dyn Upstream + Send> {
    Box::new(Session {
        transport: InProcess {
            office,
            token,
            clock,
        },
        session: None,
    })
}

/// A post office service in this process, reached through its API with a gateway's token: a
/// gateway that runs beside its own post office, as the public test service's does.
struct Served {
    running: Arc<radiopost_postoffice::serve::Running>,
    base_path: String,
    token: String,
}

impl Transport for Served {
    fn request(
        &mut self,
        method: &str,
        path: &str,
        body: Option<&Json>,
    ) -> Result<Answer, ErrorCode> {
        let bytes = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
        let (status, _, text) = self.running.api(
            method,
            &format!("{}{path}", self.base_path),
            Some(&self.token),
            &bytes,
        );
        Ok((status, serde_json::from_str(&text).ok()))
    }
}

/// The session calls to a post office service in this process, its API under `base_path`
/// (`/rp/v1`), as a gateway logged in with `token`.
#[must_use]
pub fn served(
    running: Arc<radiopost_postoffice::serve::Running>,
    base_path: &str,
    token: String,
) -> Box<dyn Upstream + Send> {
    Box::new(Session {
        transport: Served {
            running,
            base_path: base_path.to_owned(),
            token,
        },
        session: None,
    })
}

impl Transport for Http {
    fn request(
        &mut self,
        method: &str,
        path: &str,
        body: Option<&Json>,
    ) -> Result<Answer, ErrorCode> {
        self.call(method, path, body)
    }
}

/// The session calls to a post office over HTTPS.
#[must_use]
pub fn http(
    base: &str,
    account: Arc<Account>,
    token: Arc<Mutex<Option<String>>>,
) -> Box<dyn Upstream + Send> {
    Box::new(Session {
        transport: Http::new(base, account, token),
        session: None,
    })
}
