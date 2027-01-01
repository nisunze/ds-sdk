//! Proves `choices_from` on a document argument (plugin-door.md): it names one
//! of the plugin's own `read` commands, travels as written, and is refused on
//! an argument that is no document, when it names a command that changes
//! something, and when it names a command the plugin does not have.

use ds_core_door_manifest::{Manifest, check_plugin_manifest};
use serde_json::{Value, json};

fn text(en: &str) -> Value {
    json!({ "en": en, "fr": en })
}

/// A plugin with a stream, a read that answers its current documents, a
/// write, and a read whose `item` argument is shaped by the test.
fn manifest(item: Value) -> Value {
    let command = |id: &str, effect: &str, properties: Value| {
        let mut command = json!({ "id": id, "summary": text("S."), "purpose": text("P."), "output": "O.",
            "effect": effect, "confirmation": "none", "authority": "none",
            "arguments": { "type": "object", "required": ["project"], "properties": properties } });
        if effect == "write_local" {
            command["writes"] = json!(["notes.items"]);
        } else {
            command["reads"] = json!(["notes.items"]);
        }
        command
    };
    let project = json!({ "type": "string", "description": text("The project.") });
    json!({
        "plugin": "notes", "namespaces": ["notes"],
        "streams": [{ "id": "notes.items", "part": "notes", "label": text("Items") }],
        "commands": [
            command("notes.current", "read", json!({ "project": project })),
            command("notes.keep", "write_local", json!({ "project": project })),
            command("notes.refer", "read", json!({ "project": project, "item": item })),
        ]
    })
}

fn faults(manifest: Value) -> Vec<String> {
    let manifest: Manifest = serde_json::from_value(manifest).unwrap();
    match check_plugin_manifest(&manifest) {
        Ok(()) => Vec::new(),
        Err(refused) => refused.faults.iter().map(|fault| format!("{}: {}", fault.at, fault.fault)).collect(),
    }
}

const AT: &str = "commands.notes.refer.arguments.properties.item.choices_from";

#[test]
fn a_document_argument_names_a_read_of_its_own_plugin_and_it_travels_as_written() {
    let one = json!({ "type": "document", "stream": "notes.items", "description": text("One."), "choices_from": "notes.current" });
    assert_eq!(faults(manifest(one.clone())), [""; 0]);
    let parsed: Manifest = serde_json::from_value(manifest(one.clone())).unwrap();
    assert_eq!(serde_json::to_value(&parsed.commands[2].arguments.properties["item"]).unwrap(), one);
    let several = json!({ "type": "array", "items": { "type": "document" }, "stream": "notes.items",
        "description": text("Several."), "choices_from": "notes.current" });
    assert_eq!(faults(manifest(several)), [""; 0]);
    // A list of words chosen among what a read answers (people, by their addresses).
    let words = json!({ "type": "array", "items": { "type": "string" }, "description": text("Several words."), "choices_from": "notes.current" });
    assert_eq!(faults(manifest(words)), [""; 0]);
    // Control: without it, nothing is written for it.
    let plain: Manifest = serde_json::from_value(manifest(json!({ "type": "document", "stream": "notes.items", "description": text("One.") }))).unwrap();
    assert!(serde_json::to_value(&plain.commands[2].arguments.properties["item"]).unwrap().get("choices_from").is_none());
}

#[test]
fn it_is_refused_on_what_is_no_document_or_naming_a_write_or_a_command_not_its_own() {
    let string = json!({ "type": "string", "description": text("A word."), "choices_from": "notes.current" });
    assert_eq!(faults(manifest(string)), [format!("{AT}: only a document argument, or a list of documents or of words, says where its choices come from")]);
    let write = json!({ "type": "document", "stream": "notes.items", "description": text("One."), "choices_from": "notes.keep" });
    assert_eq!(faults(manifest(write)), [format!("{AT}: the command a form's choices come from is a read")]);
    let other = json!({ "type": "document", "stream": "notes.items", "description": text("One."), "choices_from": "elsewhere.list" });
    assert_eq!(faults(manifest(other)), [format!("{AT}: the command a form's choices come from is one of the plugin's own")]);
}
