//! Refusals and argument definitions a manifest says once, at the plugin's
//! level, and its commands name: the manifest is taken exactly as if each
//! were written out on every command, and a name declared nowhere is refused
//! in words.

use ds_core_door_manifest::{expand, take_manifest};
use serde_json::{Value, json};

fn project() -> Value {
    json!({"type": "string", "description": {"en": "The project.", "fr": "Le projet."}})
}

fn missing() -> Value {
    json!({"code": "missing_input", "class": "invalid_input",
        "when": {"en": "The project is not named.", "fr": "Le projet n’est pas nommé."},
        "remedy": {"en": "Name the project.", "fr": "Nommez le projet."}})
}

fn command(id: &str, property: Value, refusal: Value) -> Value {
    json!({"id": id, "summary": "Run it.", "purpose": "Runs it.",
        "arguments": {"type": "object", "required": ["project"], "properties": {"project": property}},
        "output": "{}.", "effect": "read", "confirmation": "none", "authority": "none",
        "refusals": [refusal]})
}

fn inline() -> Value {
    json!({"plugin": "example", "namespaces": ["example"], "commands": [
        command("example.run", project(), missing()),
        command("example.read", project(), missing()),
    ]})
}

fn said_once() -> Value {
    json!({"plugin": "example", "namespaces": ["example"],
    "refusals": [missing()], "arguments": {"project": project()},
    "commands": [
        command("example.run", json!("project"), json!("missing_input")),
        command("example.read", json!("project"), missing()),
    ]})
}

#[test]
fn what_is_said_once_is_taken_as_if_written_on_every_command() {
    assert_eq!(expand(&said_once()).unwrap(), inline());
    let once = take_manifest(&said_once(), false).unwrap();
    let written = take_manifest(&inline(), false).unwrap();
    assert_eq!(once, written);
    assert!(once.set_aside.is_empty());
    // A manifest that says nothing once is handed back unchanged.
    assert_eq!(expand(&inline()).unwrap(), inline());
}

#[test]
fn a_name_declared_nowhere_is_refused_in_words() {
    let mut unknown_code = said_once();
    unknown_code["commands"][0]["refusals"][0] = json!("no_such_refusal");
    let refused = take_manifest(&unknown_code, false).unwrap_err();
    assert_eq!(refused.faults[0].at, "commands[0].refusals[0]");
    assert!(
        refused.faults[0]
            .fault
            .contains("no_such_refusal is not declared"),
        "{refused}"
    );

    let mut unknown_key = said_once();
    unknown_key["commands"][1]["arguments"]["properties"]["project"] = json!("site");
    let refused = take_manifest(&unknown_key, false).unwrap_err();
    assert_eq!(
        refused.faults[0].at,
        "commands[1].arguments.properties.project"
    );
    assert!(
        refused.faults[0].fault.contains("site is not declared"),
        "{refused}"
    );

    let mut twice = said_once();
    twice["refusals"] = json!([missing(), missing()]);
    let refused = take_manifest(&twice, false).unwrap_err();
    assert!(
        refused.faults[0].fault.contains("declared twice"),
        "{refused}"
    );

    let mut nameless = said_once();
    nameless["refusals"] = json!([{"class": "invalid_input"}]);
    assert!(take_manifest(&nameless, false).is_err());
}

/// The echo fixture with two kinds under chapters: `design`, the core's, and `lines`, the
/// plugin's own, either said once (the plugin's `chapters`, each under naming them by id) or
/// written out on every kind. The second kind lends its group an empty list of offers, a
/// member of its own beside the chapter's.
fn with_chapters(said_once: bool) -> Value {
    let mut manifest: Value =
        serde_json::from_str(include_str!("../../../fixtures/echo-part/manifest.json")).unwrap();
    let namespace = manifest["namespaces"][0].as_str().unwrap().to_owned();
    let list = manifest["commands"][0]["id"].as_str().unwrap().to_owned();
    let lines = json!({"id": "lines", "label": {"en": "Lines", "fr": "Lignes"}, "order": 70});
    let (design, own, lent) = if said_once {
        manifest["chapters"] = json!([lines]);
        (
            json!("design"),
            json!("lines"),
            json!({"id": "lines", "offers": []}),
        )
    } else {
        let design =
            json!({"id": "design", "label": {"en": "Design", "fr": "Conception"}, "order": 40});
        let lent = json!({"id": "lines", "label": {"en": "Lines", "fr": "Lignes"}, "order": 70, "offers": []});
        (design, lines, lent)
    };
    manifest["things"] = json!([
        {"kind": format!("{namespace}.line"), "label": {"en": "Line", "fr": "Ligne"},
            "plural": {"en": "Lines", "fr": "Lignes"}, "list": list, "under": [design, own]},
        {"kind": format!("{namespace}.pole"), "label": {"en": "Pole", "fr": "Poteau"},
            "plural": {"en": "Poles", "fr": "Poteaux"}, "list": list, "under": [design, lent]},
    ]);
    manifest
}

#[test]
fn a_chapter_said_once_is_taken_as_if_written_out_under_every_kind() {
    assert_eq!(expand(&with_chapters(true)).unwrap(), with_chapters(false));
    let once = take_manifest(&with_chapters(true), false).unwrap();
    let written = take_manifest(&with_chapters(false), false).unwrap();
    assert_eq!(once, written);
    assert!(once.set_aside.is_empty(), "{:?}", once.set_aside);
    // `design` named by its id alone is the core's chapter: its words and its place.
    let design = &once.manifest.things[0].under[0];
    assert_eq!(
        (design.id.as_str(), design.label.said("fr"), design.order),
        ("design", "Conception", Some(40))
    );
    // A manifest that writes its chapters out is read as before.
    assert_eq!(expand(&with_chapters(false)).unwrap(), with_chapters(false));
}

#[test]
fn a_chapter_declared_nowhere_twice_or_the_core_s_is_refused_in_words() {
    let refused = |manifest: Value| {
        let refused = take_manifest(&manifest, false).unwrap_err();
        format!("{}: {}", refused.faults[0].at, refused.faults[0].fault)
    };
    let mut nowhere = with_chapters(true);
    nowhere["things"][0]["under"][1] = json!("poles");
    assert_eq!(
        refused(nowhere),
        "things[0].under[1]: the chapter poles is not declared in the plugin's chapters, nor the core's"
    );
    let mut twice = with_chapters(true);
    twice["chapters"] = json!([twice["chapters"][0], twice["chapters"][0]]);
    assert_eq!(
        refused(twice),
        "chapters[1]: the chapter lines is declared twice"
    );
    let mut core = with_chapters(true);
    let design = json!({"id": "design", "label": {"en": "Design", "fr": "Conception"}});
    core["chapters"] = json!([core["chapters"][0], design]);
    assert_eq!(
        refused(core),
        "chapters[1]: the chapter design is the core's: an under names it by its id"
    );
    let mut nameless = with_chapters(true);
    nameless["chapters"][0] = json!({"label": {"en": "Lines", "fr": "Lignes"}});
    assert_eq!(
        refused(nameless),
        "chapters[0]: a chapter said once names its id"
    );
}
