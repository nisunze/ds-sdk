//! Proves that a plugin command may parameterise its project scope with an optional
//! boolean `mine` argument beside an optional string `project`, while commands without
//! `mine` still require `project`.

use ds_core_door_manifest::{Manifest, check_plugin_manifest};
use serde_json::{Value, json};

fn base_manifest(arguments: Value) -> Value {
    json!({
        "plugin": "cabinet",
        "namespaces": ["cabinet"],
        "commands": [
            {
                "id": "cabinet.list",
                "summary": "List cabinet entries.",
                "purpose": "Lists entries in a project or the signed-in person's own cabinet.",
                "arguments": arguments,
                "output": "{entries}.",
                "effect": "read",
                "confirmation": "none",
                "authority": "project:cabinet:read",
                "reads": ["cabinet.entries"]
            }
        ],
        "streams": [
            {
                "id": "cabinet.entries",
                "part": "cabinet",
                "label": "Cabinet entries"
            }
        ]
    })
}

fn check(value: Value) -> Result<(), Vec<String>> {
    let manifest: Manifest = serde_json::from_value(value).unwrap();
    check_plugin_manifest(&manifest).map_err(|refused| {
        refused
            .faults
            .into_iter()
            .map(|f| format!("{}: {}", f.at, f.fault))
            .collect()
    })
}

#[test]
fn optional_project_with_boolean_mine_is_admitted() {
    let manifest = base_manifest(json!({
        "type": "object",
        "properties": {
            "project": { "type": "string", "description": "The project." },
            "mine": { "type": "boolean", "description": "Use the signed-in person's personal scope." }
        }
    }));
    assert_eq!(check(manifest), Ok(()));
}

#[test]
fn optional_project_without_mine_or_wrong_mine_kind_is_still_refused() {
    let without_mine = base_manifest(json!({
        "type": "object",
        "properties": {
            "project": { "type": "string", "description": "The project." }
        }
    }));
    let faults = check(without_mine).unwrap_err();
    assert!(
        faults.iter().any(|f| f.contains("project")),
        "expected project fault without mine: {faults:?}"
    );

    let wrong_mine_kind = base_manifest(json!({
        "type": "object",
        "properties": {
            "project": { "type": "string", "description": "The project." },
            "mine": { "type": "string", "description": "Wrong kind." }
        }
    }));
    let faults = check(wrong_mine_kind).unwrap_err();
    assert!(
        faults.iter().any(|f| f.contains("project")),
        "expected project fault when mine is not boolean: {faults:?}"
    );
}
