//! Proves `RibbonItem::pane` (`RibbonPane`): parsing, serialization round-trip,
//! `THING_PANE_PARTS` and kind/part validation, dynamic/selected targets, and
//! refusal controls for conflicting actions, disallowed modifiers, and invalid
//! part, kind, id, or name fields.

use ds_core_door_manifest::{Manifest, RibbonPane, check_plugin_manifest, take_manifest};
use serde_json::{Value, json};

fn words(en: &str, fr: &str) -> Value {
    json!({ "en": en, "fr": fr })
}

fn read_command(id: &str, arg: Option<&str>, takes_selection: bool) -> Value {
    let mut properties = json!({
        "project": { "type": "string", "description": "Project." }
    });
    if let Some(arg) = arg {
        properties[arg] = json!({ "type": "string", "description": "Thing id." });
    }
    if takes_selection {
        properties["selection"] = json!({ "type": "array", "items": { "type": "object" }, "description": "Selection." });
    }
    json!({
        "id": id,
        "summary": "S.",
        "purpose": "P.",
        "arguments": {
            "type": "object",
            "properties": properties
        },
        "output": "O.",
        "effect": "read",
        "confirmation": "none",
        "authority": "none",
        "refusals": [
            { "code": "nothing_here", "class": "unavailable", "when": "W.", "remedy": "R." }
        ]
    })
}

fn manifest_with_item(item: Value) -> Value {
    json!({
        "plugin": "poles",
        "namespaces": ["poles"],
        "commands": [
            read_command("poles.list", None, false),
            read_command("poles.versions", Some("pole"), false),
            read_command("poles.properties", Some("pole"), false),
            read_command("poles.state", None, true),
            read_command("poles.menu_read", None, false),
            read_command("poles.run", Some("pole"), false),
        ],
        "views": [
            {
                "id": "poles.panel",
                "region": "sheet",
                "label": words("Panel", "Panneau"),
                "order": 10
            }
        ],
        "things": [
            {
                "kind": "poles.pole",
                "label": words("Pole", "Poteau"),
                "plural": words("Poles", "Poteaux"),
                "list": "poles.list",
                "pane": {
                    "versions": { "command": "poles.versions", "argument": "pole" },
                    "properties": { "command": "poles.properties", "argument": "pole" }
                }
            }
        ],
        "ribbon": {
            "tabs": [
                { "id": "poles.tab", "label": words("Poles", "Poteaux"), "order": 10 }
            ],
            "groups": [
                { "id": "poles.group", "tab": "poles.tab", "label": words("Details", "Détails"), "order": 1 }
            ],
            "items": [item]
        }
    })
}

fn base_item(pane: Value) -> Value {
    json!({
        "id": "poles.versions_open",
        "group": "poles.group",
        "label": words("Versions", "Versions"),
        "icon": "history",
        "order": 10,
        "pane": pane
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
fn valid_ribbon_pane_declarations_and_round_trip() {
    let mut dynamic_item = base_item(json!({ "of": "poles.pole", "part": "versions" }));
    dynamic_item["state"] = json!("poles.state");
    let raw = manifest_with_item(dynamic_item);
    let parsed: Manifest = serde_json::from_value(raw.clone()).unwrap();
    assert_eq!(
        parsed.ribbon.items[0].pane,
        Some(RibbonPane {
            part: "versions".to_owned(),
            of: Some("poles.pole".to_owned()),
            id: None,
            name: None,
        })
    );
    assert_eq!(faults(raw), [""; 0]);
    let round_trip = serde_json::to_value(&parsed.ribbon.items[0]).unwrap();
    assert_eq!(round_trip["pane"], json!({ "of": "poles.pole", "part": "versions" }));
    assert!(round_trip["pane"].get("id").is_none());
    assert!(round_trip["pane"].get("name").is_none());

    let static_item = base_item(json!({
        "of": "poles.pole",
        "part": "versions",
        "id": "p1",
        "name": "Pole 1"
    }));
    assert_eq!(faults(manifest_with_item(static_item)), [""; 0]);

    let preview_item = base_item(json!({ "of": "poles.pole", "part": "preview" }));
    assert_eq!(
        faults(manifest_with_item(preview_item)),
        [""; 0],
        "preview is valid on an own-namespace kind even without an explicit pane.preview declaration"
    );

    let cross_plugin = base_item(json!({ "of": "other.item", "part": "history" }));
    assert_eq!(faults(manifest_with_item(cross_plugin)), [""; 0]);

    let state_supplied = base_item(json!({ "part": "properties" }));
    assert_eq!(faults(manifest_with_item(state_supplied)), [""; 0]);

    let mut from_selected = base_item(json!({ "part": "versions" }));
    from_selected["of"] = json!("poles.pole");
    from_selected["selected"] = json!({ "id": "/id", "of": "/of", "name": "/name" });
    assert_eq!(faults(manifest_with_item(from_selected)), [""; 0]);
}

#[test]
fn invalid_pane_part_and_kind_checks_refuse_and_set_aside() {
    let unknown_part = manifest_with_item(base_item(json!({ "of": "poles.pole", "part": "unknown_tab" })));
    let found = faults(unknown_part.clone());
    assert!(
        found.iter().any(|fault| fault.starts_with("ribbon.items[0].pane.part:")),
        "{found:?}"
    );
    let taken = take_manifest(&unknown_part, true).unwrap();
    assert!(taken.manifest.ribbon.items.is_empty());
    assert_eq!(taken.set_aside[0].at, "ribbon.items[0]");

    let bad_of = manifest_with_item(base_item(json!({ "of": "poles", "part": "versions" })));
    let found = faults(bad_of);
    assert!(
        found.iter().any(|fault| fault.starts_with("ribbon.items[0].pane.of:")),
        "{found:?}"
    );

    let too_many_segments = manifest_with_item(base_item(json!({ "of": "poles.pole.extra", "part": "versions" })));
    let found = faults(too_many_segments);
    assert!(
        found.iter().any(|fault| fault.starts_with("ribbon.items[0].pane.of:")),
        "{found:?}"
    );

    let unknown_own_kind = manifest_with_item(base_item(json!({ "of": "poles.missing", "part": "versions" })));
    let found = faults(unknown_own_kind);
    assert!(
        found.iter().any(|fault| fault.starts_with("ribbon.items[0].pane.of:")),
        "{found:?}"
    );

    let undeclared_part = manifest_with_item(base_item(json!({ "of": "poles.pole", "part": "history" })));
    let found = faults(undeclared_part);
    assert!(
        found.iter().any(|fault| fault.starts_with("ribbon.items[0].pane.part:")),
        "{found:?}"
    );
}

#[test]
fn conflicting_actions_modifiers_and_empty_fields_are_refused() {
    let mut with_invocation = base_item(json!({ "of": "poles.pole", "part": "versions" }));
    with_invocation["invocation"] = json!({ "command": "poles.run", "args": { "pole": "p1" } });
    assert!(!faults(manifest_with_item(with_invocation)).is_empty());

    let mut with_opens = base_item(json!({ "of": "poles.pole", "part": "versions" }));
    with_opens["opens"] = json!("poles.panel");
    assert!(!faults(manifest_with_item(with_opens)).is_empty());

    let mut with_menu = base_item(json!({ "of": "poles.pole", "part": "versions" }));
    with_menu["menu"] = json!({ "command": "poles.menu_read", "args": {} });
    assert!(!faults(manifest_with_item(with_menu)).is_empty());

    let mut with_ask = base_item(json!({ "of": "poles.pole", "part": "versions" }));
    with_ask["ask"] = json!(true);
    let found = faults(manifest_with_item(with_ask));
    assert!(found.iter().any(|fault| fault.starts_with("ribbon.items[0].ask:")), "{found:?}");

    let mut with_open = base_item(json!({ "of": "poles.pole", "part": "versions" }));
    with_open["open"] = json!(true);
    let found = faults(manifest_with_item(with_open));
    assert!(found.iter().any(|fault| fault.starts_with("ribbon.items[0].open:")), "{found:?}");

    let mut with_subject = base_item(json!({ "of": "poles.pole", "part": "versions" }));
    with_subject["with"] = json!({ "id": "p1" });
    let found = faults(manifest_with_item(with_subject));
    assert!(found.iter().any(|fault| fault.starts_with("ribbon.items[0].with:")), "{found:?}");

    let blank_id = base_item(json!({ "of": "poles.pole", "part": "versions", "id": "   " }));
    let found = faults(manifest_with_item(blank_id));
    assert!(found.iter().any(|fault| fault.starts_with("ribbon.items[0].pane.id:")), "{found:?}");

    let blank_name = base_item(json!({ "of": "poles.pole", "part": "versions", "name": " " }));
    let found = faults(manifest_with_item(blank_name));
    assert!(found.iter().any(|fault| fault.starts_with("ribbon.items[0].pane.name:")), "{found:?}");

    let long_name = base_item(json!({
        "of": "poles.pole",
        "part": "versions",
        "name": "A very long thing name that exceeds the forty character limit"
    }));
    let found = faults(manifest_with_item(long_name));
    assert!(found.iter().any(|fault| fault.starts_with("ribbon.items[0].pane.name:")), "{found:?}");
}
