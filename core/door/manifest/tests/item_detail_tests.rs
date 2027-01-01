//! Proves `RibbonItem::detail`: what an item holds, one line in each of its
//! languages, said under its label where the item is drawn as a row (an area in
//! the drop-down of areas). It parses, is written back as given, is left out
//! when not said, and the door refuses an empty, multi-line or over-long one.

use ds_core_door::Text;
use ds_core_door_manifest::{Manifest, SUMMARY_LIMIT, check_plugin_manifest};
use serde_json::{Value, json};

fn words(en: &str, fr: &str) -> Value {
    json!({ "en": en, "fr": fr })
}

fn manifest_with_detail(detail: Option<Value>) -> Value {
    let mut item = json!({
        "id": "plans.area",
        "group": "frame.areas",
        "label": words("Plans", "Plans"),
        "icon": "map",
        "order": 10,
        "invocation": { "command": "view.area", "args": { "area": "plans.area" } }
    });
    if let Some(detail) = detail {
        item["detail"] = detail;
    }
    json!({
        "plugin": "plans",
        "namespaces": ["plans"],
        "ribbon": { "items": [item] }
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
fn an_item_says_what_it_holds_and_it_is_written_back_as_given() {
    let said = words("Drawings, sheets and revisions", "Dessins, feuilles et révisions");
    let raw = manifest_with_detail(Some(said.clone()));
    let parsed: Manifest = serde_json::from_value(raw.clone()).unwrap();
    let detail: &Text = parsed.ribbon.items[0].detail.as_ref().expect("detail is read");
    assert_eq!(detail.said("fr"), "Dessins, feuilles et révisions");
    assert_eq!(faults(raw), Vec::<String>::new());
    assert_eq!(serde_json::to_value(&parsed.ribbon.items[0]).unwrap()["detail"], said);

    // Not said: nothing is written back for it.
    let bare: Manifest = serde_json::from_value(manifest_with_detail(None)).unwrap();
    assert!(bare.ribbon.items[0].detail.is_none());
    assert!(serde_json::to_value(&bare.ribbon.items[0]).unwrap().get("detail").is_none());
}

#[test]
fn an_empty_multi_line_or_over_long_detail_is_refused() {
    for (detail, at) in [
        (words("", "Dessins"), "ribbon.items[0].detail"),
        (words("Drawings", "Dessins\net feuilles"), "ribbon.items[0].detail.fr"),
        (words(&"x".repeat(SUMMARY_LIMIT + 1), "Dessins"), "ribbon.items[0].detail"),
    ] {
        let found = faults(manifest_with_detail(Some(detail.clone())));
        assert!(
            found.iter().any(|fault| fault.starts_with(&format!("{at}: "))),
            "{detail} is refused at {at}: {found:?}"
        );
    }
    // At the limit, it is one line still.
    assert_eq!(
        faults(manifest_with_detail(Some(words(&"x".repeat(SUMMARY_LIMIT), "Dessins")))),
        Vec::<String>::new()
    );
}

#[test]
fn group_small_glyph_and_item_section_round_trip_and_validate() {
    let raw = json!({
        "plugin": "plans",
        "namespaces": ["plans"],
        "ribbon": {
            "tabs": [{ "id": "plans.tab", "label": words("Plans", "Plans"), "order": 10 }],
            "groups": [{
                "id": "plans.tools",
                "tab": "plans.tab",
                "label": words("Actions", "Actions"),
                "order": 1,
                "small_glyph": "wrench"
            }],
            "items": [{
                "id": "plans.one",
                "group": "plans.tools",
                "label": words("Open", "Ouvrir"),
                "section": words("Location", "Emplacement"),
                "icon": "folder",
                "order": 1,
                "invocation": { "command": "view.area", "args": { "area": "plans.area" } }
            }]
        }
    });
    assert_eq!(faults(raw.clone()), Vec::<String>::new());
    let parsed: Manifest = serde_json::from_value(raw).unwrap();
    assert_eq!(parsed.ribbon.groups[0].small_glyph.as_deref(), Some("wrench"));
    assert_eq!(
        parsed.ribbon.items[0].section.as_ref().map(|s| s.said("fr")),
        Some("Emplacement")
    );

    let bad = json!({
        "plugin": "plans",
        "namespaces": ["plans"],
        "ribbon": {
            "tabs": [{ "id": "plans.tab", "label": words("Plans", "Plans"), "order": 10 }],
            "groups": [{
                "id": "plans.tools",
                "tab": "plans.tab",
                "label": words("Actions", "Actions"),
                "order": 1,
                "small_glyph": "Bad Glyph!"
            }],
            "items": [{
                "id": "plans.one",
                "group": "plans.tools",
                "label": words("Open", "Ouvrir"),
                "section": words("", "Emplacement"),
                "icon": "folder",
                "order": 1,
                "invocation": { "command": "view.area", "args": { "area": "plans.area" } }
            }]
        }
    });
    let found = faults(bad);
    assert!(
        found.iter().any(|f| f.starts_with("ribbon.groups[0].small_glyph: ")),
        "bad small_glyph should be refused: {found:?}"
    );
    assert!(
        found.iter().any(|f| f.starts_with("ribbon.items[0].section: ")),
        "empty section should be refused: {found:?}"
    );
}
