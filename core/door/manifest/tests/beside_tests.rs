//! Proves `beside` on an argument: an `enum` drawn at the end of a `string` field of the same
//! command, as what ends what is typed there (a file name's ending chosen beside its name, so a
//! name is never refused for its ending). A form's drawing only; refused where it cannot mean
//! anything.

use ds_core_door_manifest::{Manifest, check_plugin_manifest};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/echo-part/manifest.json")).unwrap()
}

fn faults(manifest: Value) -> Vec<String> {
    let manifest: Manifest = serde_json::from_value(manifest).unwrap();
    match check_plugin_manifest(&manifest) {
        Ok(()) => Vec::new(),
        Err(refused) => refused.faults.iter().map(|fault| format!("{}: {}", fault.at, fault.fault)).collect(),
    }
}

/// The echo command with a second argument, `ending`, as given.
fn with_ending(ending: Value) -> Value {
    let mut manifest = fixture();
    manifest["commands"][0]["arguments"]["properties"]["ending"] = ending;
    manifest
}

const AT: &str = "commands[0].arguments.properties.ending.beside";

#[test]
fn an_enum_beside_a_string_passes_and_travels_as_written() {
    let ending = json!({ "type": "string", "description": "Its ending.", "enum": ["docx", "xlsx"], "beside": "text" });
    assert_eq!(faults(with_ending(ending.clone())), [""; 0]);
    let manifest: Manifest = serde_json::from_value(with_ending(ending.clone())).unwrap();
    let property = &manifest.commands[0].arguments.properties["ending"];
    assert_eq!(property.beside.as_deref(), Some("text"));
    assert_eq!(serde_json::to_value(property).unwrap(), ending);
    // Left out, nothing is written for it.
    let plain: Manifest = serde_json::from_value(fixture()).unwrap();
    assert!(serde_json::to_value(&plain.commands[0].arguments.properties["text"]).unwrap().get("beside").is_none());
}

#[test]
fn beside_what_is_not_a_string_of_the_command_or_on_what_is_not_an_enum_is_refused() {
    let refused = |ending: Value| faults(with_ending(ending));
    assert_eq!(
        refused(json!({ "type": "string", "description": "D.", "beside": "text" })),
        [format!("{AT}: only an argument with an enum is drawn beside another")]
    );
    assert_eq!(
        refused(json!({ "type": "string", "description": "D.", "enum": ["a"], "beside": "title" })),
        [format!("{AT}: title is not an argument of the command")]
    );
    assert_eq!(
        refused(json!({ "type": "string", "description": "D.", "enum": ["a"], "beside": "ending" })),
        [format!("{AT}: ending is not a string argument without an enum")]
    );
    let mut manifest = with_ending(json!({ "type": "string", "description": "D.", "enum": ["a"], "beside": "text" }));
    manifest["commands"][0]["arguments"]["properties"]["text"] = json!({ "type": "integer", "description": "D." });
    assert_eq!(faults(manifest), [format!("{AT}: text is not a string argument without an enum")]);
}
