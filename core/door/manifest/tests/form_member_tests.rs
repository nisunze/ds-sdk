//! Proves the three members a form reads on an argument: `label` (a
//! person's name for it, both languages, a ribbon label's length), `asked:
//! false` (no form asks it) and `format: "date"` (a day, refused otherwise),
//! each refused where it cannot mean anything.

use ds_core_door_manifest::{Arguments, Manifest, check_args, check_plugin_manifest};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/echo-part/manifest.json")).unwrap()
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

fn with_text(property: Value) -> Value {
    let mut manifest = fixture();
    manifest["commands"][0]["arguments"]["properties"]["text"] = property;
    manifest
}

#[test]
fn a_label_asked_and_a_date_format_pass_and_travel_as_written() {
    let property = json!({ "type": "string", "description": "What to answer back.",
        "label": { "en": "Start", "fr": "Début" }, "asked": false, "format": "date" });
    assert_eq!(faults(with_text(property.clone())), [""; 0]);
    let manifest: Manifest = serde_json::from_value(with_text(property.clone())).unwrap();
    let text = &manifest.commands[0].arguments.properties["text"];
    assert!(!text.asked());
    assert_eq!(serde_json::to_value(text).unwrap(), property);
    // Left out, an argument is asked and nothing is written for it.
    let plain: Manifest = serde_json::from_value(fixture()).unwrap();
    let plain = serde_json::to_value(&plain.commands[0].arguments.properties["text"]).unwrap();
    assert!(plain.get("asked").is_none() && plain.get("label").is_none());
}

#[test]
fn a_label_too_long_or_a_format_on_what_is_not_a_plain_string_is_refused() {
    let long = "x".repeat(41);
    assert_eq!(
        faults(with_text(json!({ "type": "string", "description": "D.",
            "label": { "en": long, "fr": "Début" } }))),
        ["commands[0].arguments.properties.text.label: it is longer than 40 characters"]
    );
    assert_eq!(
        faults(with_text(
            json!({ "type": "integer", "description": "D.", "format": "date" })
        )),
        [
            "commands[0].arguments.properties.text.format: only a string argument without an enum says its format"
        ]
    );
    // A format the door does not know refuses the manifest at reading.
    assert!(
        serde_json::from_value::<Manifest>(with_text(
            json!({ "type": "string", "description": "D.", "format": "time" })
        ))
        .is_err()
    );
}

#[test]
fn a_date_argument_takes_a_day_of_the_calendar_alone() {
    let schema: Arguments = serde_json::from_value(json!({ "type": "object", "properties": {
        "start": { "type": "string", "description": "S.", "format": "date" } } }))
    .unwrap();
    let call = |day: &str| {
        let args = json!({ "start": day }).as_object().unwrap().clone();
        check_args(&schema, &args)
    };
    for day in ["2026-11-14", "2024-02-29", "2026-12-31"] {
        assert!(call(day).is_ok(), "{day}");
    }
    for day in [
        "2026-02-29",
        "2026-13-01",
        "2026-11-00",
        "14/11/2026",
        "2026-1-14",
        "2026-11-14T10:00",
    ] {
        let refused = call(day).unwrap_err();
        assert_eq!(
            (refused[0].fault, refused[0].expected.as_str()),
            ("not_allowed", "a day, YYYY-MM-DD"),
            "{day}"
        );
    }
}
