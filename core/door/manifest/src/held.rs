//! The copy of a model a device holds, against the project's head: one answer for every kind,
//! which the core gives on each model's row and a plugin's own row may give the same way.

use serde_json::{Value, json};

fn text<'v>(value: &'v Value, member: &str) -> &'v str {
    value.get(member).and_then(Value::as_str).unwrap_or_default()
}

/// What `model.held` keeps of a head a device now holds: its revision, version and save, its
/// content's digest, who saved it and when, and when the device took it (`taken_at`, as said).
pub fn model_held_of(head: &Value, taken_at: &str) -> Value {
    let saved = head.get("saved");
    json!({
        "revision": head.get("revision").cloned().unwrap_or(Value::Null),
        "version": head.get("version").and_then(Value::as_u64).unwrap_or(0),
        "save": save_count(head),
        "digest": head.get("digest").cloned().unwrap_or(Value::Null),
        "saved": { "by": saved.map_or("", |s| text(s, "by")), "at": saved.map_or("", |s| text(s, "at")) },
        "taken_at": taken_at,
    })
}

/// A head's save within its version, as people read it: as the Brain counts them, and nothing
/// else (never a number a kind kept of its own); none while the Brain has not said it.
fn save_count(head: &Value) -> Value {
    head.get("revisions")
        .and_then(Value::as_u64)
        .filter(|n| *n > 0)
        .map_or(Value::Null, |n| json!(n))
}

/// A model's numbers as a person reads them, "v2 (r3)", from a head or a held record.
/// Only what the backend returned is said: a save it numbered before any version was published,
/// "r3"; a model that never reached it says nothing (never "v0", never a number of its own).
fn numbers(version: u64, save: &Value) -> String {
    match (version, save.as_u64()) {
        (0, Some(save)) => format!("r{save}"),
        (0, None) => String::new(),
        (version, Some(save)) => format!("v{version} (r{save})"),
        (version, None) => format!("v{version}"),
    }
}

/// A model's numbers as a person reads them, from its head: the last the backend returned, `v3 (r9)`
/// or `v3`; empty for a model that never reached it (never an id, never a guess).
pub fn model_numbers_said(head: &Value) -> String {
    numbers(
        head.get("version").and_then(Value::as_u64).unwrap_or(0),
        &save_count(head),
    )
}

/// The one answer the label and the drawing read for a model on a device, for every kind:
/// `held` (the save the device holds, from `model.held`), `newer` (the project's head when it is
/// another save: its version, save, revision, who and when) and `said`, the label's words in the
/// person's language (`fr`, else English). A device with no copy has no `held`, and its label is
/// the head's.
pub fn model_copy_against_head(held: Option<&Value>, head: &Value, language: &str) -> Value {
    let french = language == "fr";
    let head_numbers = numbers(
        head.get("version").and_then(Value::as_u64).unwrap_or(0),
        &save_count(head),
    );
    let Some(held) = held.filter(|held| held.is_object()) else {
        return json!({ "said": head_numbers });
    };
    let held_numbers = numbers(
        held.get("version").and_then(Value::as_u64).unwrap_or(0),
        &held["save"],
    );
    let same = held.get("revision").filter(|r| r.is_string())
        == head.get("revision").filter(|r| r.is_string());
    if same {
        let said = match (held_numbers.is_empty(), french) {
            (true, true) => "Sur cet appareil".to_owned(),
            (true, false) => "On this device".to_owned(),
            (false, true) => format!("{held_numbers} sur cet appareil"),
            (false, false) => format!("{held_numbers} on this device"),
        };
        return json!({ "held": held, "said": said });
    }
    let saved = head.get("saved");
    let by = saved.map_or("", |s| text(s, "by"));
    let at = saved.map_or("", |s| text(s, "at"));
    let newer = json!({
        "revision": head.get("revision").cloned().unwrap_or(Value::Null),
        "version": head.get("version").and_then(Value::as_u64).unwrap_or(0),
        "save": save_count(head),
        "saved": { "by": by, "at": at },
    });
    // The newer save's own number where it has one, else its version; who, and the time of day.
    let mut tail = match (newer["save"].as_u64(), newer["version"].as_u64().unwrap_or(0)) {
        (Some(save), _) => vec![format!("r{save}")],
        (None, 0) => Vec::new(),
        (None, version) => vec![format!("v{version}")],
    };
    if !by.is_empty() {
        tail.push(format!("{}{by}", if french { "par " } else { "by " }));
    }
    let when = at.get(11..16).unwrap_or_default();
    if !when.is_empty() {
        tail.push(when.to_owned());
    }
    let here = match (held_numbers.is_empty(), french) {
        (true, true) => "Sur cet appareil".to_owned(),
        (true, false) => "On this device".to_owned(),
        (false, true) => format!("{held_numbers} sur cet appareil"),
        (false, false) => format!("{held_numbers} on this device"),
    };
    let newer_said = if french { "un enregistrement plus récent" } else { "a newer save" };
    let said = std::iter::once(newer_said.to_owned()).chain(tail).collect::<Vec<_>>().join(", ");
    let said = format!("{here} · {said}");
    json!({ "held": held, "newer": newer, "said": said })
}
