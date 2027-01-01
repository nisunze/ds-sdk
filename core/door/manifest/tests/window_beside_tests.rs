//! Proves `beside` on views, kinds (`things`), and ribbon items: how a whole page or Explorer
//! place opens over the map (`"dialog"` for a wide dialog, the default; `"dock"` for the narrow
//! right side panel beside Properties). Validated at the door and omitted from JSON when unset.

use ds_core_door_manifest::{BESIDE_MODES, Manifest, check_plugin_manifest};
use serde_json::{Value, json};

fn base_manifest() -> Value {
    json!({
        "plugin": "example",
        "namespaces": ["example"],
        "commands": [
            {
                "id": "example.list",
                "summary": "List items.",
                "purpose": "List sample items.",
                "arguments": { "type": "object", "properties": {} },
                "output": "Rows.",
                "effect": "read",
                "confirmation": "none",
                "authority": "none"
            }
        ],
        "views": [
            {
                "id": "example.overview",
                "region": "cover",
                "label": { "en": "Overview", "fr": "Aperçu" },
                "order": 10,
                "place": { "section": "project", "order": 1 }
            },
            {
                "id": "example.panel",
                "region": "right",
                "label": { "en": "Inspector", "fr": "Inspecteur" },
                "order": 20
            }
        ],
        "things": [
            {
                "kind": "example.item",
                "label": { "en": "Item", "fr": "Élément" },
                "plural": { "en": "Items", "fr": "Éléments" },
                "section": "project",
                "list": "example.list"
            }
        ],
        "ribbon": {
            "tabs": [
                { "id": "example.tab", "label": { "en": "Example", "fr": "Exemple" }, "order": 20 }
            ],
            "groups": [
                { "id": "example.group", "tab": "example.tab", "label": { "en": "Views", "fr": "Vues" }, "order": 10 }
            ],
            "items": [
                {
                    "id": "example.open_overview",
                    "group": "example.group",
                    "label": { "en": "Overview", "fr": "Aperçu" },
                    "icon": "dashboard",
                    "order": 10,
                    "opens": "example.overview"
                },
                {
                    "id": "example.run_list",
                    "group": "example.group",
                    "label": { "en": "Refresh", "fr": "Actualiser" },
                    "icon": "refresh",
                    "order": 20,
                    "invocation": { "command": "example.list", "args": {} }
                }
            ]
        }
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
fn beside_accepts_dialog_and_dock_on_cover_view_thing_and_opening_item() {
    assert_eq!(BESIDE_MODES, &["dialog", "dock"]);
    for mode in BESIDE_MODES {
        let mut m = base_manifest();
        m["views"][0]["beside"] = json!(mode);
        m["things"][0]["beside"] = json!(mode);
        m["ribbon"]["items"][0]["beside"] = json!(mode);
        assert_eq!(faults(m.clone()), Vec::<String>::new(), "mode={mode}");
        let parsed: Manifest = serde_json::from_value(m).unwrap();
        assert_eq!(parsed.views[0].beside.as_deref(), Some(*mode));
        assert_eq!(parsed.things[0].beside.as_deref(), Some(*mode));
        assert_eq!(parsed.ribbon.items[0].beside.as_deref(), Some(*mode));
    }
    // Omitted when unset.
    let plain: Manifest = serde_json::from_value(base_manifest()).unwrap();
    assert!(serde_json::to_value(&plain.views[0]).unwrap().get("beside").is_none());
    assert!(serde_json::to_value(&plain.things[0]).unwrap().get("beside").is_none());
    assert!(serde_json::to_value(&plain.ribbon.items[0]).unwrap().get("beside").is_none());
}

#[test]
fn beside_rejects_unknown_mode_non_cover_view_and_non_opening_item() {
    let mut bad_view_mode = base_manifest();
    bad_view_mode["views"][0]["beside"] = json!("popup");
    assert!(
        faults(bad_view_mode)
            .iter()
            .any(|f| f.starts_with("views[0].beside:")),
        "unknown mode on cover view must be refused"
    );

    let mut non_cover = base_manifest();
    non_cover["views"][1]["beside"] = json!("dialog");
    assert!(
        faults(non_cover)
            .iter()
            .any(|f| f.starts_with("views[1].beside:")),
        "beside on non-cover view must be refused"
    );

    let mut bad_thing = base_manifest();
    bad_thing["things"][0]["beside"] = json!("floating");
    assert!(
        faults(bad_thing)
            .iter()
            .any(|f| f.starts_with("things[0].beside:")),
        "unknown mode on thing must be refused"
    );

    let mut bad_item_mode = base_manifest();
    bad_item_mode["ribbon"]["items"][0]["beside"] = json!("sheet");
    assert!(
        faults(bad_item_mode)
            .iter()
            .any(|f| f.starts_with("ribbon.items[0].beside:")),
        "unknown mode on ribbon item must be refused"
    );

    let mut non_opening_item = base_manifest();
    non_opening_item["ribbon"]["items"][1]["beside"] = json!("dock");
    assert!(
        faults(non_opening_item)
            .iter()
            .any(|f| f.starts_with("ribbon.items[1].beside:")),
        "beside without opens on ribbon item must be refused"
    );
}
