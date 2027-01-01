//! Proves `CommandDescriptor::question_by`: optional per-value confirmation
//! questions picked by one string argument's value, falling back to `question`.
//! It parses, localizes with `told`, is written back as given, is left out
//! when not said, and the door refuses invalid argument names, empty cases,
//! unknown enum values, or invalid case questions.

use ds_core_door_manifest::{Manifest, SUMMARY_LIMIT, check_plugin_manifest};
use serde_json::{Value, json};

fn words(en: &str, fr: &str) -> Value {
    json!({ "en": en, "fr": fr })
}

fn question(en_title: &str, fr_title: &str, en_yes: &str, fr_yes: &str) -> Value {
    json!({
        "title": words(en_title, fr_title),
        "yes": words(en_yes, fr_yes),
        "no": words("Cancel", "Annuler")
    })
}

fn manifest_with_question_by(confirmation: &str, question_by: Option<Value>) -> Value {
    let mut cmd = json!({
        "id": "forms.lifecycle",
        "summary": words("Manage a form.", "Gérer un formulaire."),
        "purpose": words("Changes a form's state.", "Change l'état d'un formulaire."),
        "arguments": {
            "type": "object",
            "properties": {
                "form": { "type": "string", "description": words("Form slug.", "Identifiant.") },
                "action": {
                    "type": "string",
                    "enum": ["archive", "publish"],
                    "description": words("Step.", "Étape.")
                },
                "count": { "type": "integer", "description": words("Count.", "Nombre.") }
            },
            "required": ["form", "action"]
        },
        "output": "{form}",
        "effect": "write_remote",
        "confirmation": confirmation,
        "authority": "signed_in",
        "refusals": []
    });
    if confirmation == "required" {
        cmd["question"] = question(
            "Continue for {form}?",
            "Poursuivre pour {form} ?",
            "Continue",
            "Continuer",
        );
    }
    if let Some(by) = question_by {
        cmd["question_by"] = by;
    }
    json!({
        "plugin": "forms",
        "namespaces": ["forms"],
        "commands": [cmd]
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
fn question_by_parses_localizes_and_round_trips_and_is_omitted_when_absent() {
    let by = json!({
        "argument": "action",
        "cases": {
            "archive": question("Archive form {form}?", "Archiver le formulaire {form} ?", "Archive", "Archiver"),
            "publish": question("Publish form {form}?", "Publier le formulaire {form} ?", "Publish", "Publier")
        }
    });
    let raw = manifest_with_question_by("required", Some(by.clone()));
    assert_eq!(faults(raw.clone()), Vec::<String>::new());
    let parsed: Manifest = serde_json::from_value(raw).unwrap();
    let written = serde_json::to_value(&parsed.commands[0]).unwrap();
    assert_eq!(written["question_by"], by);

    let fr = serde_json::to_value(parsed.commands[0].told("fr")).unwrap();
    assert_eq!(
        fr["question_by"]["cases"]["archive"]["title"],
        "Archiver le formulaire {form} ?"
    );
    assert_eq!(fr["question_by"]["cases"]["publish"]["yes"], "Publier");

    // Control: when not declared, nothing is written back.
    let bare: Manifest = serde_json::from_value(manifest_with_question_by("required", None)).unwrap();
    assert!(serde_json::to_value(&bare.commands[0]).unwrap().get("question_by").is_none());
}

#[test]
fn invalid_question_by_declarations_are_refused() {
    let valid_cases = json!({
        "archive": question("Archive {form}?", "Archiver {form} ?", "Archive", "Archiver")
    });
    // Without confirmation: required.
    let no_confirm = faults(manifest_with_question_by(
        "none",
        Some(json!({ "argument": "action", "cases": valid_cases })),
    ));
    assert!(
        no_confirm.iter().any(|f| f.starts_with("commands[0].question_by: ")),
        "{no_confirm:?}"
    );
    // Unknown argument, and non-string argument.
    for arg in ["missing", "count"] {
        let found = faults(manifest_with_question_by(
            "required",
            Some(json!({ "argument": arg, "cases": valid_cases })),
        ));
        assert!(
            found.iter().any(|f| f.starts_with("commands[0].question_by.argument: ")),
            "{arg}: {found:?}"
        );
    }
    // Empty cases map.
    let empty = faults(manifest_with_question_by(
        "required",
        Some(json!({ "argument": "action", "cases": {} })),
    ));
    assert!(
        empty.iter().any(|f| f.starts_with("commands[0].question_by.cases: ")),
        "{empty:?}"
    );
    // Case value not in enum choices.
    let unknown_case = faults(manifest_with_question_by(
        "required",
        Some(json!({
            "argument": "action",
            "cases": {
                "delete": question("Delete {form}?", "Supprimer {form} ?", "Delete", "Supprimer")
            }
        })),
    ));
    assert!(
        unknown_case.iter().any(|f| f.starts_with("commands[0].question_by.cases.delete: ")),
        "{unknown_case:?}"
    );
    // Over-long case title.
    let long_title = faults(manifest_with_question_by(
        "required",
        Some(json!({
            "argument": "action",
            "cases": {
                "archive": question(&"x".repeat(SUMMARY_LIMIT + 1), "Archiver ?", "Archive", "Archiver")
            }
        })),
    ));
    assert!(
        long_title
            .iter()
            .any(|f| f.starts_with("commands[0].question_by.cases.archive.title: ")),
        "{long_title:?}"
    );
}
