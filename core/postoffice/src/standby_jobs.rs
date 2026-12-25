// SPDX-License-Identifier: MIT OR Apache-2.0
//! Jobs for a standby, asked for at the main post office's desk: an update and a restart.
//!
//! The main post office cannot reach its standby; the standby asks it. So the desk's request
//! waits at the main post office ([`ask`]), and the standby, which checks in every
//! [`CHECK_EVERY`] beside its hourly copy, takes it at [`JOBS_PATH`] with its token
//! ([`answer`]). It writes the job into its own `requests/new/`, where its root-owned jobs runner
//! runs it from the standby's fixed table ([`crate::jobs::standby_table`]), and says how it went
//! at its next check-in, with its version. Only the names in [`NAMES`] cross, both ways; the
//! standby takes no other ([`take`]).
//!
//! The main post office keeps what it knows of each standby's jobs in `standby-jobs.json`, apart
//! from the list of computers its backups go to, which the hourly copy writes to at the same
//! time; it is not in the backups.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{Value as Json, json};

/// Where a standby checks in for its jobs (a `POST` with its token).
pub const JOBS_PATH: &str = "/standby/jobs";

/// How often a standby checks in.
pub const CHECK_EVERY: Duration = Duration::from_secs(300);

/// The jobs a standby can be asked for: the only names that cross.
pub const NAMES: [&str; 2] = ["update", "restart"];

/// How much of a job's output the standby sends: its end, 8 kB.
pub const OUTPUT_KEPT: usize = 8192;

/// Who asks, as the standby's runner writes it down.
const ASKED_BY: &str = "the main post office";

static FILE: Mutex<()> = Mutex::new(());

fn file(dir: &Path) -> PathBuf {
    dir.join("standby-jobs.json")
}

fn load(dir: &Path) -> Json {
    std::fs::read_to_string(file(dir))
        .ok()
        .and_then(|t| serde_json::from_str::<Json>(&t).ok())
        .filter(Json::is_object)
        .unwrap_or_else(|| json!({}))
}

fn save(dir: &Path, all: &Json) -> Result<(), String> {
    let path = file(dir);
    let part = path.with_extension("part");
    std::fs::write(&part, all.to_string()).map_err(|e| e.to_string())?;
    std::fs::rename(&part, &path).map_err(|e| e.to_string())
}

fn changed<T>(dir: &Path, f: impl FnOnce(&mut Json) -> Result<T, String>) -> Result<T, String> {
    let _held = FILE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut all = load(dir);
    let out = f(&mut all)?;
    save(dir, &all)?;
    Ok(out)
}

/// The end of `text`, at most [`OUTPUT_KEPT`] bytes, cut at a character's boundary.
fn tail(text: &str) -> String {
    if text.len() <= OUTPUT_KEPT {
        return text.to_owned();
    }
    let from = (text.len() - OUTPUT_KEPT..text.len())
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(text.len());
    format!("…\n{}", &text[from..])
}

// -- the main post office ----------------------------------------------------------------------

/// Asks the standby `name` for the job `job`, by `who` at `at`. It waits for the standby's next
/// check-in.
///
/// # Errors
///
/// No such standby, a job not in [`NAMES`], or the request could not be written.
pub fn ask(dir: &Path, name: &str, job: &str, who: &str, at: u64) -> Result<(), String> {
    if !NAMES.contains(&job) {
        return Err(format!("a standby has no job called {job:?}"));
    }
    if !crate::standby::list(dir)
        .iter()
        .any(|k| k["standby"] == name)
    {
        return Err(format!("no standby called {name}"));
    }
    changed(dir, |all| {
        all[name]["asked"][job] = json!({"by": who, "at": at});
        Ok(())
    })
}

/// What the main post office knows of the standby `name`'s jobs: for each of [`NAMES`] whether
/// it is `asked` (waiting for a check-in) or `sent` (taken, not yet reported), and its `last`
/// result; the standby's `version` and when it last checked in (`seen_at`).
#[must_use]
pub fn shown(dir: &Path, name: &str) -> Json {
    let all = load(dir);
    let mine = &all[name];
    let jobs: Vec<Json> = NAMES
        .iter()
        .map(|job| {
            json!({"name": job, "asked": mine["asked"][*job], "sent": mine["sent"][*job],
                   "last": mine["done"][*job]})
        })
        .collect();
    json!({"jobs": jobs, "version": mine["version"], "seen_at": mine["seen_at"]})
}

/// Forgets the standby `name`'s jobs (it was removed).
///
/// # Errors
///
/// The file could not be written.
pub fn forget(dir: &Path, name: &str) -> Result<(), String> {
    changed(dir, |all| {
        if let Some(o) = all.as_object_mut() {
            o.remove(name);
        }
        Ok(())
    })
}

/// The main post office's answer to a standby checking in with `token` and `body` (its `version`
/// and the `done` records of its jobs): `401` to a token it does not know; otherwise the jobs
/// asked for since its last check-in (`jobs`, each `job`, `by`, `at`), which it then counts as
/// sent. A result is taken only for a job in [`NAMES`], and ends the job sent whose time it
/// names.
#[must_use]
pub fn answer(dir: &Path, token: Option<&str>, body: &Json, at: u64) -> (u16, Json) {
    let hash = token.map(crate::backup_mx::token_hash);
    let Some(standby) = crate::standby::list(dir)
        .into_iter()
        .find(|k| hash.is_some() && k["token_hash"].as_str() == hash.as_deref())
    else {
        return (401, json!({"error": "not a standby of this post office"}));
    };
    let name = standby["standby"].as_str().unwrap_or_default().to_owned();
    let result = changed(dir, |all| {
        let mine = &mut all[name.as_str()];
        mine["seen_at"] = at.into();
        if let Some(v) = body["version"].as_str() {
            mine["version"] = v.chars().take(64).collect::<String>().into();
        }
        for done in body["done"].as_array().into_iter().flatten() {
            let Some(job) = done["job"].as_str().filter(|j| NAMES.contains(j)) else {
                continue;
            };
            let record = json!({"asked": done["asked"], "started": done["started"],
                                "finished": done["finished"], "ok": done["ok"] == true,
                                "output": tail(done["output"].as_str().unwrap_or_default())});
            mine["done"][job] = record;
            if mine["sent"][job]["at"] == done["asked"] {
                mine["sent"][job] = Json::Null;
            }
        }
        let mut send = Vec::new();
        for job in NAMES {
            let asked = mine["asked"][job].clone();
            if asked.is_object() {
                send.push(json!({"job": job, "by": asked["by"], "at": asked["at"]}));
                mine["sent"][job] = json!({"by": asked["by"], "at": asked["at"], "sent_at": at});
                mine["asked"][job] = Json::Null;
            }
        }
        Ok(send)
    });
    match result {
        Ok(send) => (200, json!({"jobs": send})),
        Err(e) => (500, json!({"error": e})),
    }
}

// -- the standby -------------------------------------------------------------------------------

/// What the standby in `dir` says when it checks in: its version and how each of its jobs last
/// went, each output's end alone.
#[must_use]
pub fn report(dir: &Path) -> Json {
    let done: Vec<Json> = NAMES
        .iter()
        .filter_map(|job| crate::jobs::last(dir, job))
        .map(|mut d| {
            d["output"] = tail(d["output"].as_str().unwrap_or_default()).into();
            d
        })
        .collect();
    json!({"version": env!("CARGO_PKG_VERSION"), "done": done})
}

/// Takes the main post office's answer in: each job it names that the standby's own table holds
/// is written into `requests/new/` for the runner, with the time the main post office gave it.
/// Returns the jobs taken and those refused.
///
/// # Errors
///
/// A request could not be written.
pub fn take(dir: &Path, exe: &Path, answer: &Json) -> Result<(Vec<String>, Vec<String>), String> {
    let table = crate::jobs::standby_table(exe);
    let (mut taken, mut refused) = (Vec::new(), Vec::new());
    for asked in answer["jobs"].as_array().into_iter().flatten() {
        let job = asked["job"].as_str().unwrap_or_default();
        let at = asked["at"].as_u64().unwrap_or_default();
        if NAMES.contains(&job) && crate::jobs::request(dir, &table, job, ASKED_BY, at)? {
            taken.push(job.to_owned());
        } else {
            refused.push(job.chars().take(64).collect());
        }
    }
    Ok((taken, refused))
}

/// Checks in once with the main post office and takes the jobs it answers. Returns what to say,
/// or nothing when there was nothing to do.
///
/// # Errors
///
/// No answer, a refusal, or [`take`]'s.
pub fn check_in(
    dir: &Path,
    settings: &crate::standby::Settings,
    exe: &Path,
) -> Result<Option<String>, String> {
    if let Some(why) = crate::standby::named_here(&settings.primary) {
        return Err(why);
    }
    let url = format!("{}{JOBS_PATH}", settings.primary.trim_end_matches('/'));
    let mut reply = ureq::post(&url)
        .header("Authorization", &format!("Bearer {}", settings.token))
        .header("Content-Type", "application/json")
        .config()
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .send(report(dir).to_string())
        .map_err(|e| format!("{url}: {e}"))?;
    let status = reply.status().as_u16();
    let text = reply
        .body_mut()
        .with_config()
        .limit(1 << 20)
        .read_to_string()
        .map_err(|e| format!("{url}: {e}"))?;
    let answer: Json = match status {
        200 => serde_json::from_str(&text).map_err(|e| format!("{url}: {e}"))?,
        401 => {
            return Err(format!(
                "{url}: the main post office does not know this standby's token"
            ));
        }
        // a main post office from before the standby's jobs: nothing to take
        404 => return Ok(None),
        s => return Err(format!("{url}: {s}")),
    };
    let (accepted, refused) = take(dir, exe, &answer)?;
    let mut said = Vec::new();
    if !accepted.is_empty() {
        said.push(format!("asked for {}", accepted.join(", ")));
    }
    if !refused.is_empty() {
        said.push(format!("refused {}: no such job here", refused.join(", ")));
    }
    Ok((!said.is_empty()).then(|| said.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rp-standby-jobs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A main post office with the standby `po2`, whose token is returned.
    fn main_with_standby(dir: &Path) -> String {
        let keys = radiopost_api::sealing::KeyPair::generate().unwrap();
        crate::standby::add(
            dir,
            "po2",
            &radiopost::cbor::hex(&keys.public()),
            &[],
            &[7; 32],
            1,
        )
        .unwrap()
    }

    #[test]
    fn a_job_asked_crosses_at_the_next_check_in_and_its_result_comes_back() {
        let main = scratch("main");
        let token = main_with_standby(&main);
        ask(&main, "po2", "update", "kk4oda", 100).unwrap();
        assert_eq!(shown(&main, "po2")["jobs"][0]["asked"]["at"], 100);

        // the standby checks in: the job goes, once
        let (status, said) = answer(&main, Some(&token), &json!({"version": "9.9.9"}), 110);
        assert_eq!(status, 200);
        assert_eq!(
            said["jobs"],
            json!([{"job": "update", "by": "kk4oda", "at": 100}])
        );
        let s = shown(&main, "po2");
        assert_eq!(s["version"], "9.9.9");
        assert_eq!(s["seen_at"], 110);
        assert!(s["jobs"][0]["asked"].is_null());
        assert_eq!(s["jobs"][0]["sent"]["sent_at"], 110);
        let (_, again) = answer(&main, Some(&token), &json!({}), 120);
        assert_eq!(again["jobs"], json!([]), "a job is sent once");

        // the standby takes it, its runner runs it, and it says how it went
        let po2 = scratch("po2");
        let exe = Path::new("/nonexistent/radiopost-po");
        let (accepted, refused) = take(&po2, exe, &said).unwrap();
        assert_eq!((accepted, refused), (vec!["update".to_owned()], vec![]));
        let request: Json = serde_json::from_str(
            &std::fs::read_to_string(po2.join("requests/new/update")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            request["at"], 100,
            "the main post office's time goes with it"
        );
        let jobs = crate::jobs::standby_table(exe);
        let _ = crate::jobs::run_pending(&po2, &jobs, || 130);
        let done = crate::jobs::last(&po2, "update").unwrap();
        assert_eq!(done["asked"], 100);
        let (_, _) = answer(&main, Some(&token), &report(&po2), 140);
        let s = shown(&main, "po2");
        assert!(
            s["jobs"][0]["sent"].is_null(),
            "its result ends the job sent"
        );
        assert_eq!(s["jobs"][0]["last"]["finished"], 130);
        assert_eq!(s["version"], env!("CARGO_PKG_VERSION"));
        assert!(
            s["jobs"][0]["last"]["output"]
                .as_str()
                .unwrap()
                .contains("$ ")
        );
    }

    #[test]
    fn only_the_standbys_jobs_cross() {
        let main = scratch("names");
        let token = main_with_standby(&main);
        assert!(ask(&main, "po2", "restart-mail", "kk4oda", 1).is_err());
        assert!(ask(&main, "po2", "log", "kk4oda", 1).is_err());
        assert!(ask(&main, "nobody", "update", "kk4oda", 1).is_err());
        ask(&main, "po2", "restart", "kk4oda", 1).unwrap();

        // a standby refuses a job not in its own table, whatever the answer says
        let po2 = scratch("names-po2");
        let exe = Path::new("/usr/local/bin/radiopost-po");
        let forged = json!({"jobs": [{"job": "restart-mail", "at": 1},
                                     {"job": "../../etc/x", "at": 1},
                                     {"job": "restart", "at": 2}]});
        let (accepted, refused) = take(&po2, exe, &forged).unwrap();
        assert_eq!(accepted, vec!["restart".to_owned()]);
        assert_eq!(refused.len(), 2);
        let written: Vec<_> = std::fs::read_dir(po2.join("requests/new"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        assert_eq!(written, vec!["restart".to_owned()]);

        // and the main post office takes no result for another job
        let report = json!({"done": [{"job": "check", "asked": 1, "ok": true, "output": "x"}]});
        let _ = answer(&main, Some(&token), &report, 5);
        let all = load(&main);
        assert!(all["po2"]["done"]["check"].is_null());
    }

    #[test]
    fn a_stranger_gets_nothing() {
        let main = scratch("stranger");
        let _ = main_with_standby(&main);
        ask(&main, "po2", "update", "kk4oda", 1).unwrap();
        assert_eq!(answer(&main, Some("not-the-token"), &json!({}), 2).0, 401);
        assert_eq!(answer(&main, None, &json!({}), 2).0, 401);
        assert!(
            shown(&main, "po2")["jobs"][0]["asked"].is_object(),
            "still waiting"
        );
    }

    #[test]
    fn a_standby_never_restarts_the_post_office() {
        let exe = Path::new("/usr/local/bin/radiopost-po");
        let table = crate::jobs::standby_table(exe);
        let names: Vec<_> = table.iter().map(|j| j.name).collect();
        assert_eq!(names, NAMES);
        for job in &table {
            for c in &job.commands {
                assert!(
                    !c.iter().any(|w| w == "radiopost-po"),
                    "{}: {c:?}",
                    job.name
                );
            }
        }
        // the table a standby's runner takes, and the one after it took over
        let po2 = scratch("table");
        crate::standby::save_settings(
            &po2,
            &crate::standby::Settings {
                primary: "https://po.example/rp/v1".into(),
                token: "t".into(),
            },
        )
        .unwrap();
        let here: Vec<_> = crate::jobs::table_here(&po2, exe)
            .iter()
            .map(|j| j.name)
            .collect();
        assert_eq!(here, NAMES);
        std::fs::write(po2.join("standby/taken-over"), "5").unwrap();
        assert!(crate::jobs::table_here(&po2, exe).len() > NAMES.len());
    }

    #[test]
    fn output_is_cut_to_its_end() {
        let long = "é".repeat(OUTPUT_KEPT);
        let cut = tail(&long);
        assert!(cut.len() <= OUTPUT_KEPT + 4);
        assert!(cut.starts_with('…'));
        assert_eq!(tail("short"), "short");
    }
}
