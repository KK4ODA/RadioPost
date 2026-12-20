// SPDX-License-Identifier: MIT OR Apache-2.0
//! Forms (RP-2 §8) for the phone's screens: the templates the phone holds, a form as the screens
//! fill it in (each field's value as text), and back again to edit a message in the outbox.
//!
//! The text of each value is what the client's command line reads (`compose::value_from_text`):
//! a date `YYYY-MM-DD`, a time `HH:MM` UTC, a date and time `YYYY-MM-DD HH:MM`, a number without
//! its unit, a choice by its text, several choices joined by `,`, a check `yes` or `no`, a
//! position in degrees or as a grid square. A `rows` field has one entry a row, its cells in the
//! columns' order joined by `|`.

use std::path::Path;

use radiopost::cbor::Value;
use radiopost::forms::{Field, Form, Kind, Template};
use serde::{Deserialize, Serialize};

/// One field's value, as text.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record, Serialize, Deserialize)]
pub struct FormEntry {
    /// The field's number.
    pub n: u64,
    /// Its value as text; for a `rows` field, one row.
    pub text: String,
}

/// A form filled in on the phone.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record, Serialize, Deserialize)]
pub struct FormFill {
    /// The template's fingerprint, in hex.
    pub template: String,
    /// The values given, empty ones left out.
    pub entries: Vec<FormEntry>,
}

/// One column of a `rows` field.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FormColumn {
    /// Its number in the row.
    pub n: u64,
    /// As shown.
    pub label: String,
    /// Its type, by its name in a template (`line`, `date`, `choice`, ...).
    pub kind: String,
    /// A row is not whole without it.
    pub required: bool,
    /// A `choice` or `multi` column's choices.
    pub choices: Vec<String>,
    /// A number's unit.
    pub unit: Option<String>,
    /// A number's decimal places.
    pub scale: Option<u64>,
}

/// One field of a template.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FormField {
    /// Its number.
    pub n: u64,
    /// As shown.
    pub label: String,
    /// Its type, by its name in a template (`line`, `text`, `rows`, `heading`, ...).
    pub kind: String,
    /// The form is not filled in without it.
    pub required: bool,
    /// A `choice` or `multi` field's choices.
    pub choices: Vec<String>,
    /// What it takes from the message (`subject`, `date`, `time`), when it is bound: such a
    /// field is not filled in.
    pub bound: Option<String>,
    /// The most characters of a text, the most rows of a table.
    pub max: Option<u64>,
    /// A number's decimal places.
    pub scale: Option<u64>,
    /// A number's unit.
    pub unit: Option<String>,
    /// A `rows` field's columns.
    pub columns: Vec<FormColumn>,
}

/// A template the phone holds.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FormTemplate {
    /// The form's name.
    pub name: String,
    /// Where it comes from.
    pub note: Option<String>,
    /// Its fingerprint, in hex.
    pub fingerprint: String,
    /// Its fields, in the order shown.
    pub fields: Vec<FormField>,
}

/// The templates the phone holds: the published ones, then any kept in its home.
#[must_use]
pub fn templates(home: &Path) -> Vec<FormTemplate> {
    radiopost_client::templates::held(home)
        .iter()
        .map(|t| FormTemplate {
            name: t.name.clone(),
            note: t.note.clone(),
            fingerprint: radiopost::cbor::hex(&t.fingerprint()),
            fields: t.fields.iter().map(field_of).collect(),
        })
        .collect()
}

fn field_of(f: &Field) -> FormField {
    FormField {
        n: f.n,
        label: f.label.clone(),
        kind: f.kind.name().to_owned(),
        required: f.required,
        choices: f.choices.clone(),
        bound: f.bound.map(|b| b.name().to_owned()),
        max: f.max,
        scale: f.scale,
        unit: f.unit.clone(),
        columns: f
            .columns
            .iter()
            .map(|c| FormColumn {
                n: c.n,
                label: c.label.clone(),
                kind: c.kind.name().to_owned(),
                required: c.required,
                choices: c.choices.clone(),
                unit: c.unit.clone(),
                scale: c.scale,
            })
            .collect(),
    }
}

fn template_of<'a>(templates: &'a [Template], fill: &FormFill) -> Result<&'a Template, String> {
    let wanted = fill.template.to_lowercase();
    templates
        .iter()
        .find(|t| radiopost::cbor::hex(&t.fingerprint()) == wanted)
        .ok_or_else(|| "this phone does not hold that form".to_owned())
}

/// The form a fill makes, checked against its template.
///
/// # Errors
///
/// A field missing or a value that does not read as its type, in words naming the field.
pub fn form_of(templates: &[Template], fill: &FormFill) -> Result<Form, String> {
    let template = template_of(templates, fill)?;
    let mut given = Vec::new();
    for e in &fill.entries {
        let Some(field) = template.field(e.n) else {
            return Err(format!("{} has no field {}", template.name, e.n));
        };
        if field.bound.is_some() || field.kind == Kind::Heading || e.text.trim().is_empty() {
            continue;
        }
        if field.kind == Kind::Rows && e.text.split('|').all(|c| c.trim().is_empty()) {
            continue;
        }
        given.push(format!("{}={}", e.n, e.text));
    }
    if let Some(missing) = template.fields.iter().find(|f| {
        f.required
            && f.bound.is_none()
            && !given.iter().any(|g| g.starts_with(&format!("{}=", f.n)))
    }) {
        return Err(format!("fill in {}", missing.label));
    }
    let hex = radiopost::cbor::hex(&template.fingerprint());
    let mut form = radiopost_client::compose::form_from_args(&hex, &given, templates)?;
    // form_from_args reads `\n` in a text as a line break; put back what was written
    for (n, v) in &mut form.values {
        if template.field(*n).is_some_and(|f| f.kind == Kind::Text)
            && let Some(e) = fill.entries.iter().find(|e| e.n == *n)
        {
            *v = Value::text(&radiopost_client::compose::normalise(&e.text));
        }
    }
    Ok(form)
}

/// Why a fill does not make a form yet, or `None` when it does.
#[must_use]
pub fn problem(home: &Path, fill: &FormFill) -> Option<String> {
    form_of(&radiopost_client::templates::held(home), fill).err()
}

/// A form as the screens fill it in, to edit it again. `None` when the phone does not hold its
/// template.
#[must_use]
pub fn fill_of(form: &Form, templates: &[Template]) -> Option<FormFill> {
    let template = templates
        .iter()
        .find(|t| t.fingerprint() == form.template)?;
    let mut entries = Vec::new();
    for (n, v) in &form.values {
        let field = template.field(*n)?;
        if field.kind == Kind::Rows {
            for row in v.as_array().unwrap_or(&[]) {
                let cells: Vec<String> = field
                    .columns
                    .iter()
                    .map(|c| {
                        row.get(i64::try_from(c.n).unwrap_or(0))
                            .map(|cell| value_text(c, cell))
                            .unwrap_or_default()
                    })
                    .collect();
                entries.push(FormEntry {
                    n: *n,
                    text: cells.join("|"),
                });
            }
        } else {
            entries.push(FormEntry {
                n: *n,
                text: value_text(field, v),
            });
        }
    }
    Some(FormFill {
        template: radiopost::cbor::hex(&form.template),
        entries,
    })
}

/// A value as the screens write it (see the module's notes).
fn value_text(field: &Field, v: &Value) -> String {
    let clock = |minutes: u64| format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60);
    match field.kind {
        Kind::Line | Kind::Text => v.as_text().unwrap_or("").to_owned(),
        Kind::Date => v.as_u64().map(radiopost::forms::ymd).unwrap_or_default(),
        Kind::Time => v.as_u64().map(clock).unwrap_or_default(),
        Kind::Datetime => v
            .as_u64()
            .map(|m| format!("{} {}", radiopost::forms::ymd(m / 1440), clock(m % 1440)))
            .unwrap_or_default(),
        Kind::Number => v
            .as_i64()
            .map(|i| decimal(i, field.scale.unwrap_or(0)))
            .unwrap_or_default(),
        Kind::Choice => v
            .as_u64()
            .and_then(|i| field.choices.get(usize::try_from(i).ok()?))
            .cloned()
            .unwrap_or_default(),
        Kind::Multi => {
            let bits = v.as_u64().unwrap_or(0);
            field
                .choices
                .iter()
                .enumerate()
                .filter(|(i, _)| *i < 64 && bits & (1 << i) != 0)
                .map(|(_, c)| c.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
        Kind::Check => match v {
            Value::Bool(true) => "yes".to_owned(),
            Value::Bool(false) => "no".to_owned(),
            _ => String::new(),
        },
        Kind::Position => {
            let parts = v.as_array().unwrap_or(&[]);
            let at = |i: usize| parts.get(i).and_then(Value::as_i64).map(i128::from);
            match (at(0), at(1)) {
                (Some(lat), Some(lon)) => {
                    radiopost::forms::position(lat, lon, parts.get(2).and_then(Value::as_u64))
                }
                _ => String::new(),
            }
        }
        Kind::Rows | Kind::Heading => String::new(),
    }
}

/// An integer with `places` decimal places, as typed.
fn decimal(value: i64, places: u64) -> String {
    if places == 0 {
        return value.to_string();
    }
    let sign = if value < 0 { "-" } else { "" };
    let width = usize::try_from(places).unwrap_or(0);
    let digits = format!("{:0w$}", value.unsigned_abs(), w = width + 1);
    let (whole, part) = digits.split_at(digits.len() - width);
    format!("{sign}{whole}.{part}")
}

/// The text an emailed form carries, as a post office writes it (RP-6 §3.1): the form, a map link
/// for each position, then the note below it.
///
/// # Errors
///
/// The fill does not make a form, or the message cannot be made.
pub fn email_text(
    templates: &[Template],
    from: &str,
    subject: &str,
    note: &str,
    fill: &FormFill,
) -> Result<String, String> {
    let form = form_of(templates, fill)?;
    let message = radiopost_client::compose::Draft {
        from: from.to_owned(),
        to: vec![from.to_owned()],
        cc: Vec::new(),
        date: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        subject: subject.to_owned(),
        body: radiopost_client::compose::normalise(note),
        files: Vec::new(),
        priority: 0,
        reply_to: None,
        form: Some(form),
    }
    .message()?;
    radiopost::forms::email_text(&message, templates)
        .ok_or_else(|| "the form did not make a text".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_type() -> Template {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../vectors/forms.json");
        let j: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        Template::from_value(&j["every_type"]["template"]).unwrap()
    }

    #[test]
    fn a_form_of_every_type_goes_to_text_and_back() {
        let t = every_type();
        let hex = radiopost::cbor::hex(&t.fingerprint());
        let mut entries = Vec::new();
        for f in &t.fields {
            if f.bound.is_some() {
                continue;
            }
            let text = match f.kind {
                Kind::Line => "Shelter open".to_owned(),
                Kind::Text => "Two lines\nwith a \\ in them".to_owned(),
                Kind::Date => "2026-12-20".to_owned(),
                Kind::Time => "14:05".to_owned(),
                Kind::Datetime => "2026-12-20 14:05".to_owned(),
                Kind::Number => match f.scale {
                    Some(s) => format!("-1{}", ".5".to_owned() + &"0".repeat(s as usize - 1)),
                    None => "42".to_owned(),
                },
                Kind::Choice => f.choices.last().cloned().unwrap(),
                Kind::Multi => format!("{}, {}", f.choices[0], f.choices[f.choices.len() - 1]),
                Kind::Check => "yes".to_owned(),
                Kind::Position => "33.78123, -84.38765 (EM73ts) ±25 m".to_owned(),
                Kind::Rows => {
                    let cells: Vec<String> = f
                        .columns
                        .iter()
                        .map(|c| match c.kind {
                            Kind::Datetime => "2026-12-20 14:05".to_owned(),
                            Kind::Choice => c.choices[0].clone(),
                            _ => "KK4ODA".to_owned(),
                        })
                        .collect();
                    entries.push(FormEntry {
                        n: f.n,
                        text: cells.join("|"),
                    });
                    cells.join("|")
                }
                Kind::Heading => continue,
            };
            entries.push(FormEntry { n: f.n, text });
        }
        let fill = FormFill {
            template: hex,
            entries,
        };
        let templates = vec![t];
        let form = form_of(&templates, &fill).unwrap();
        let back = fill_of(&form, &templates).unwrap();
        assert_eq!(back, fill);
        assert_eq!(form_of(&templates, &back).unwrap(), form);
    }

    #[test]
    fn a_required_field_left_empty_is_named() {
        let t = every_type();
        let required = t
            .fields
            .iter()
            .find(|f| f.required && f.bound.is_none())
            .expect("every_type has a required field")
            .label
            .clone();
        let fill = FormFill {
            template: radiopost::cbor::hex(&t.fingerprint()),
            entries: Vec::new(),
        };
        assert_eq!(
            form_of(&[t], &fill).unwrap_err(),
            format!("fill in {required}")
        );
    }

    #[test]
    fn an_ics_213_goes_by_email_as_its_text() {
        let t = Template::published()
            .into_iter()
            .find(|t| t.name.starts_with("ICS-213"))
            .unwrap();
        let entries = t
            .fields
            .iter()
            .filter(|f| f.bound.is_none() && f.kind != Kind::Heading)
            .map(|f| FormEntry {
                n: f.n,
                text: match f.kind {
                    Kind::Date => "2026-12-20".to_owned(),
                    Kind::Time => "14:05".to_owned(),
                    _ => format!("{} here", f.label),
                },
            })
            .collect();
        let fill = FormFill {
            template: radiopost::cbor::hex(&t.fingerprint()),
            entries,
        };
        let text = email_text(
            &[t],
            "kk4oda@radiopost.org",
            "Shelter",
            "Sent from the field.",
            &fill,
        )
        .unwrap();
        assert!(text.contains("ICS-213"), "{text}");
        assert!(text.ends_with("Sent from the field."), "{text}");
    }
}
