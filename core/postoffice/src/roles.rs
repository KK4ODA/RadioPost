// SPDX-License-Identifier: MIT OR Apache-2.0
//! Role mailboxes kept by their trustees (RP-5 §6.13, §7.9; wishlist W11). The operators name,
//! for an account such as `shelter3@`, which of the post office's own accounts are its trustees;
//! a trustee then gives its volunteers codes and revokes them by callsign, without the operators.
//! A trustee cannot make an operator: a code or a revocation naming an operator's callsign is
//! refused, so the operators' own credentials stay theirs to manage.

use radiopost::credential::flags;
use radiopost::{ErrorCode, address};
use serde_json::{Value as Json, json};

use crate::lists::unpercent;
use crate::office::{CODE_S, PostOffice, Response, domain_of, is_entry, problem};
use crate::operator::{callsign, operates};

/// RP-5 §7.9: a role mailbox's trustees, at most.
pub const TRUSTEES_MAX: usize = 20;

impl PostOffice {
    /// RP-5 §6.13: `me`'s role mailboxes, a volunteer's code, a volunteer revoked. `me` is the
    /// token's account; a gateway's token never reaches here.
    pub(crate) fn roles_endpoint(
        &mut self,
        me: &str,
        method: &str,
        rest: &[&str],
        body: &Json,
    ) -> Response {
        let ours = self.config.domains.iter().any(|d| domain_of(me) == d);
        if method == "GET" && rest.is_empty() {
            let held: Vec<Json> = self
                .state
                .trustees
                .iter()
                .filter(|(_, t)| ours && t.iter().any(|a| a == me))
                .map(|(a, _)| a.clone())
                .collect::<Vec<_>>()
                .iter()
                .map(|a| self.role_view(a))
                .collect();
            return Response::ok(200, json!({"roles": held}));
        }
        let (Some(at), Some(&what)) = (rest.first(), rest.get(1)) else {
            return problem(ErrorCode::UnknownMessage, Some(404));
        };
        if method != "POST" || rest.len() != 2 || !matches!(what, "codes" | "revoke") {
            return problem(ErrorCode::UnknownMessage, Some(404));
        }
        let role = address::lowercase(&unpercent(at));
        let Some(trustees) = self.state.trustees.get(&role) else {
            return problem(ErrorCode::UnknownMessage, Some(404));
        };
        if !ours || !trustees.iter().any(|a| a == me) {
            return problem(ErrorCode::NotAuthorized, None);
        }
        // the callsign in capitals, however the trustee typed it
        let operator = body
            .get("operator")
            .and_then(Json::as_str)
            .map(str::to_uppercase)
            .unwrap_or_default();
        if !callsign(&operator) {
            return problem(ErrorCode::Malformed, None);
        }
        if self.operates(&operator) {
            return operates(&operator); // never an operator's, either way
        }
        if what == "codes" {
            let code = self.new_code();
            let flags = flags::SEND | flags::RECEIVE | flags::ROLE;
            self.add_code(&code, &role, &operator, flags);
            return Response::ok(
                200,
                json!({"code": code, "address": role, "operator": operator, "flags": flags,
                       "expires": self.now() + CODE_S}),
            );
        }
        let serials: Vec<u64> = self
            .state
            .credentials
            .iter()
            .filter(|(_, c)| c.address == role && c.operator == operator)
            .map(|(s, _)| *s)
            .collect();
        for s in &serials {
            if !self.state.revoked.contains(s) {
                self.state.revoked.push(*s);
            }
        }
        self.state
            .tokens
            .retain(|_, h| !serials.contains(&h.serial));
        self.state
            .codes
            .retain(|_, c| !(c.address == role && c.operator == operator));
        Response::ok(200, json!({"revoked": serials}))
    }

    /// RP-5 §6.13: a role mailbox as its trustees see it.
    fn role_view(&self, role: &str) -> Json {
        let now = self.now();
        let account = self.account(role);
        let codes: Vec<Json> = self
            .state
            .codes
            .values()
            .filter(|c| c.address == role && c.expires > now)
            .map(|c| json!({"operator": c.operator, "expires": c.expires}))
            .collect();
        let mut view = serde_json::Map::new();
        view.insert("address".into(), json!(role));
        if let Some(name) = self.state.names.get(role) {
            view.insert("name".into(), json!(name));
        }
        view.insert("trustees".into(), json!(self.state.trustees.get(role)));
        view.insert("credentials".into(), account["credentials"].clone());
        view.insert("codes".into(), json!(codes));
        Json::Object(view)
    }

    /// RP-5 §7.9: the operators name a role mailbox's trustees; an empty list names none.
    pub(crate) fn office_trustees(&mut self, at: &str, body: &Json) -> Response {
        let role = address::lowercase(&unpercent(at));
        if !self.state.accounts.contains(&role) {
            return problem(ErrorCode::UnknownMessage, Some(404));
        }
        let Some(given) = body.get("trustees").and_then(Json::as_array) else {
            return problem(ErrorCode::Malformed, None);
        };
        if given.len() > TRUSTEES_MAX {
            return problem(ErrorCode::Malformed, None);
        }
        let mut kept: Vec<String> = Vec::new();
        for g in given {
            let Some(a) = g.as_str().map(address::lowercase) else {
                return problem(ErrorCode::Malformed, None);
            };
            let ours = self.config.domains.iter().any(|d| domain_of(&a) == d);
            if !(is_entry(&a) && !a.starts_with('@') && ours && a != role) {
                return problem(ErrorCode::Malformed, None);
            }
            if !kept.contains(&a) {
                kept.push(a);
            }
        }
        if kept.is_empty() {
            self.state.trustees.remove(&role);
        } else {
            self.state.trustees.insert(role.clone(), kept.clone());
        }
        Response::ok(200, json!({"address": role, "trustees": kept}))
    }
}
