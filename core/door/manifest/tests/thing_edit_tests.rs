//! Proves `Thing::edit` on `models: true` kinds: parsing, serialization round-trip,
//! optional `opens`, and the door's refusal controls (non-`models` kind, unknown command or
//! missing argument, and unknown `opens` view).

use ds_core_door_manifest::{Manifest, ThingEdit, check_plugin_manifest, take_manifest};
use serde_json::{Value, json};

fn words(en: &str, fr: &str) -> Value {
    json!({ "en": en, "fr": fr })
}

fn command(id: &str, argument: &str) -> Value {
    json!({
        "id": id,
        "summary": "S.",
        "purpose": "P.",
        "arguments": {
            "type": "object",
            "properties": {
                argument: { "type": "string", "description": "A." }
            }
        },
        "output": "O.",
        "effect": "read",
        "confirmation": "none",
        "authority": "none",
        "refusals": [
            { "code": "nothing_here", "class": "unavailable", "when": "W.", "remedy": "Bring them first." }
        ]
    })
}

fn poles_manifest(models: bool, edit: Option<Value>) -> Value {
    let mut thing = json!({
        "kind": "poles.pole",
        "label": words("Pole", "Poteau"),
        "plural": words("Poles", "Poteaux"),
        "list": "poles.list",
        "models": models,
    });
    if let Some(edit) = edit {
        thing["edit"] = edit;
    }
    json!({
        "plugin": "poles",
        "namespaces": ["poles"],
        "commands": [
            command("poles.list", "project"),
            command("poles.edit", "pole")
        ],
        "views": [
            {
                "id": "poles.runner",
                "region": "sheet",
                "label": words("Runner", "Lanceur"),
                "order": 10
            }
        ],
        "things": [thing]
    })
}

fn faults(manifest: Value) -> Vec<String> {
    let manifest: Manifest = serde_json::from_value(manifest).unwrap();
    match check_plugin_manifest(&manifest) {
        Ok(()) => Vec::new(),
        Err(refused) => refused
            .faults
            .iter()
            .map(|fault| format!("{}: {}", fault.at, fault.fault))
            .collect(),
    }
}

#[test]
fn valid_models_kind_edit_with_and_without_opens() {
    let with_opens = poles_manifest(
        true,
        Some(json!({ "command": "poles.edit", "argument": "pole", "opens": "poles.runner" })),
    );
    let parsed: Manifest = serde_json::from_value(with_opens.clone()).unwrap();
    assert_eq!(
        parsed.things[0].edit,
        Some(ThingEdit {
            command: "poles.edit".to_owned(),
            argument: "pole".to_owned(),
            opens: Some("poles.runner".to_owned()),
        })
    );
    assert_eq!(faults(with_opens), [""; 0]);
    let round_trip = serde_json::to_value(&parsed.things[0]).unwrap();
    assert_eq!(
        round_trip["edit"],
        json!({ "command": "poles.edit", "argument": "pole", "opens": "poles.runner" })
    );

    let without_opens = poles_manifest(
        true,
        Some(json!({ "command": "poles.edit", "argument": "pole" })),
    );
    let parsed: Manifest = serde_json::from_value(without_opens.clone()).unwrap();
    assert_eq!(
        parsed.things[0].edit,
        Some(ThingEdit {
            command: "poles.edit".to_owned(),
            argument: "pole".to_owned(),
            opens: None,
        })
    );
    assert_eq!(faults(without_opens), [""; 0]);
    let round_trip = serde_json::to_value(&parsed.things[0]).unwrap();
    assert_eq!(round_trip["edit"], json!({ "command": "poles.edit", "argument": "pole" }));
    assert!(round_trip["edit"].get("opens").is_none());

    let plain: Manifest = serde_json::from_value(poles_manifest(true, None)).unwrap();
    assert!(plain.things[0].edit.is_none());
    assert!(serde_json::to_value(&plain.things[0]).unwrap().get("edit").is_none());
}

#[test]
fn edit_on_non_models_kind_is_refused() {
    let manifest = poles_manifest(
        false,
        Some(json!({ "command": "poles.edit", "argument": "pole", "opens": "poles.runner" })),
    );
    let found = faults(manifest.clone());
    assert!(
        found.iter().any(|fault| fault.starts_with("things[0].edit:")),
        "{found:?}"
    );
    let taken = take_manifest(&manifest, true).unwrap();
    assert!(taken.manifest.things.is_empty(), "{:?}", taken.manifest.things);
    assert_eq!(taken.set_aside.len(), 1, "{:?}", taken.set_aside);
    assert_eq!(taken.set_aside[0].at, "things[0]");
}

#[test]
fn edit_with_unknown_command_or_missing_argument_is_refused() {
    let unknown_command = poles_manifest(
        true,
        Some(json!({ "command": "other.edit", "argument": "pole" })),
    );
    let found = faults(unknown_command);
    assert!(
        found.iter().any(|fault| fault.starts_with("things[0].edit:")),
        "{found:?}"
    );

    let missing_argument = poles_manifest(
        true,
        Some(json!({ "command": "poles.edit", "argument": "missing" })),
    );
    let found = faults(missing_argument);
    assert!(
        found.iter().any(|fault| fault.starts_with("things[0].edit:")),
        "{found:?}"
    );
}

#[test]
fn edit_with_unknown_opens_view_is_refused() {
    let unknown_view = poles_manifest(
        true,
        Some(json!({ "command": "poles.edit", "argument": "pole", "opens": "poles.missing" })),
    );
    let found = faults(unknown_view);
    assert!(
        found.iter().any(|fault| fault.starts_with("things[0].edit.opens:")),
        "{found:?}"
    );

    let empty_view = poles_manifest(
        true,
        Some(json!({ "command": "poles.edit", "argument": "pole", "opens": "" })),
    );
    let found = faults(empty_view);
    assert!(
        found.iter().any(|fault| fault.starts_with("things[0].edit.opens:")),
        "{found:?}"
    );
}
