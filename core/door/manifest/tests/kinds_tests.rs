//! Proves the manifest's `kinds`, the one declaration of a model's and an artifact's life
//! (public-plugin-specification.md, "Kinds"): a model and an artifact declared with
//! declarations alone pass, and each member a role does not take, or a command that is not the
//! plugin's own, is refused by the same check the core runs at install.

use ds_core_door_manifest::{KindRole, Manifest, check_plugin_manifest};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/echo-part/manifest.json")).unwrap()
}

/// The echo plugin declaring a model it authors and an artifact it makes from it, with its one
/// command standing for every command a kind names.
fn declared() -> Value {
    let mut manifest = fixture();
    manifest["kinds"] = json!([
        { "id": "echo.note", "role": "model",
          "label": { "en": "Note", "fr": "Note" }, "plural": { "en": "Notes", "fr": "Notes" },
          "content": [ { "name": "text", "content_types": ["text/markdown"], "required": true },
                       { "name": "pictures", "content_types": ["image/png", "image/jpeg"], "many": true } ],
          "lock": "edit",
          "engine": { "check": "echo.say", "compare": "echo.say" },
          "importers": [ { "content_types": ["text/plain"], "command": "echo.say" } ],
          "references": [ { "kind": "echo.note", "removal": "refuse" } ],
          "preview": [ { "id": "card", "label": { "en": "Card", "fr": "Fiche" }, "artifact": "echo.sheet", "default": true } ] },
        { "id": "echo.sheet", "role": "artifact",
          "label": { "en": "Sheet", "fr": "Feuille" }, "plural": { "en": "Sheets", "fr": "Feuilles" },
          "content": [ { "name": "sheet", "content_types": ["application/pdf"], "required": true } ],
          "from": ["echo.note"], "exporter": "echo.say", "slots": "named", "sync": "offline" }
    ]);
    manifest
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
fn a_model_and_an_artifact_declared_alone_pass_and_are_read() {
    assert_eq!(faults(declared()), [""; 0]);
    let manifest: Manifest = serde_json::from_value(declared()).unwrap();
    assert_eq!(manifest.kinds.len(), 2);
    assert_eq!(manifest.kinds[0].role, KindRole::Model);
    assert_eq!(manifest.kinds[1].role, KindRole::Artifact);
    assert_eq!(manifest.kinds[0].content[1].many, true);
    // The installed form reads it as written, so a plugin declares once.
    let taken = ds_core_door_manifest::take_manifest(&declared(), false).unwrap();
    assert_eq!(taken.manifest.kinds, manifest.kinds);
}

/// A backend refuses a model of a kind it could not keep: said when the plugin is checked, where a
/// person met it at their first save.
#[test]
fn a_models_kind_is_a_name_a_backend_keeps_a_model_under() {
    let named = |id: &str| {
        let mut manifest = declared();
        for at in ["/kinds/0/id", "/kinds/0/references/0/kind", "/kinds/1/from/0"] {
            *manifest.pointer_mut(at).unwrap() = json!(id);
        }
        faults(manifest)
    };
    let refused = "kinds[0].id: a model's kind is lower-case words, each starting with a letter, no hyphen, at most 64 characters";
    for id in ["echo.site-note", "echo.2_notes", "echo._note"] {
        assert_eq!(named(id), [refused], "{id}");
    }
    assert_eq!(named("echo.site_note2"), [""; 0]);
    // Control: an artifact is kept by its own id, under any name a kind may have.
    let mut manifest = declared();
    manifest["kinds"][1]["id"] = json!("echo.site-sheet");
    manifest["kinds"][0]["preview"][0]["artifact"] = json!("echo.site-sheet");
    assert_eq!(faults(manifest), [""; 0]);
}

#[test]
fn a_model_is_always_eager_and_never_made() {
    let mut manifest = declared();
    manifest["kinds"][0]["sync"] = json!("listing");
    manifest["kinds"][0]["exporter"] = json!("echo.say");
    assert_eq!(
        faults(manifest),
        [
            "kinds[0]: a model kind declares no from, exporter, slots, scope or sync: its heads always come and its content with the sync a person selects"
        ]
    );
}

#[test]
fn an_artifact_is_made_from_named_kinds_by_the_plugins_own_command_and_never_authored() {
    let mut manifest = declared();
    manifest["kinds"][1]["from"] = json!([]);
    manifest["kinds"][1]["exporter"] = json!("other.make");
    manifest["kinds"][1]["lock"] = json!("edit");
    let found = faults(manifest);
    for expected in [
        "kinds[1]: an artifact kind declares no importers, objects, references or lock: it is made, never authored",
        "kinds[1].from: an artifact names the kinds it is made from, each <namespace>.<name>",
        "kinds[1].exporter: an artifact is made by one of the plugin's own commands",
    ] {
        assert!(
            found.contains(&expected.to_owned()),
            "{expected}: {found:?}"
        );
    }
    assert_eq!(found.len(), 3, "{found:?}");
    let mut manifest = declared();
    manifest["kinds"][1]["from"] = json!(["echo.sheet"]);
    assert_eq!(
        faults(manifest),
        ["kinds[1].from: an artifact is never made from its own kind"]
    );
}

#[test]
fn every_command_a_kind_names_is_the_plugins_own() {
    let mut manifest = declared();
    manifest["kinds"][0]["engine"] = json!({ "check": "echo.nothing", "compare": "echo.nothing" });
    manifest["kinds"][0]["importers"][0]["command"] = json!("echo.nothing");
    let found = faults(manifest);
    for expected in [
        "kinds[0].engine.check: an engine command is one of the plugin's own commands",
        "kinds[0].engine.compare: an engine command is one of the plugin's own commands",
        "kinds[0].importers[0].command: an importer is one of the plugin's own commands",
    ] {
        assert!(
            found.contains(&expected.to_owned()),
            "{expected}: {found:?}"
        );
    }
    assert_eq!(found.len(), 3, "{found:?}");
}

#[test]
fn a_kind_is_the_plugins_own_named_once_with_content_and_one_way_to_preview() {
    let mut manifest = declared();
    manifest["kinds"][1]["id"] = json!("other.sheet");
    manifest["kinds"][0]["content"] = json!([]);
    manifest["kinds"][0]["preview"][0]["command"] = json!("echo.say");
    let found = faults(manifest);
    for expected in [
        "kinds[1].id: a kind id is <namespace>.<name>, in one of the plugin's own namespaces",
        "kinds[0].content: a kind holds between one and 16 content members",
        "kinds[0].preview[0]: a preview is one of the plugin's own commands, one of its own views, or an artifact kind: exactly one",
    ] {
        assert!(
            found.contains(&expected.to_owned()),
            "{expected}: {found:?}"
        );
    }
    assert_eq!(found.len(), 3, "{found:?}");
    let mut manifest = declared();
    manifest["kinds"][1]["id"] = json!("echo.note");
    manifest["kinds"][0]["content"][1]["name"] = json!("text");
    manifest["kinds"][0]["content"][0]["content_types"] = json!(["markdown"]);
    let found = faults(manifest);
    for expected in [
        "kinds[1].id: a kind is declared once",
        "kinds[0].content[1].name: a content member is one segment, named once per kind",
        "kinds[0].content[0].content_types: a content member names at least one media type, such as application/pdf",
    ] {
        assert!(
            found.contains(&expected.to_owned()),
            "{expected}: {found:?}"
        );
    }
}

#[test]
fn a_manifest_that_does_not_say_kinds_is_refused_in_words() {
    let mut manifest = fixture();
    manifest["kinds"] = json!([{ "id": "echo.note", "role": "template" }]);
    let refused = ds_core_door_manifest::take_manifest(&manifest, false).unwrap_err();
    assert!(
        format!("{refused:?}").contains("kinds is a list of"),
        "{refused:?}"
    );
}

/// Any plugin's command may read the core's model heads, whole, by a selection on their index or
/// by a count; only the core writes them.
#[test]
fn a_plugin_reads_the_cores_model_heads_and_never_writes_them() {
    let mut manifest = fixture();
    manifest["commands"][0]["arguments"]["properties"]["project"] = json!({ "type": "string", "description": "The project." });
    manifest["commands"][0]["arguments"]["required"] = json!(["project"]);
    manifest["commands"][0]["arguments"]["properties"]["kind"] = json!({ "type": "string", "description": "A kind." });
    manifest["commands"][0]["arguments"]["properties"]["after"] = json!({ "type": "string", "description": "Where the last page ended." });
    manifest["commands"][0]["reads"] = json!([
        { "stream": "model.heads", "where": [{ "member": "kind", "is": "kind" }], "order": { "by": "sort" }, "limit": 100 },
        { "stream": "model.heads", "count": "kind", "name": "kinds" } ]);
    assert_eq!(faults(manifest.clone()), [""; 0]);
    let mut whole = manifest.clone();
    whole["commands"][0]["reads"] = json!(["model.heads"]);
    assert_eq!(
        faults(whole),
        ["commands[0].reads[0]: model.heads grows with the project: read it by a selection, a count or a document argument, never whole"]
    );
    manifest["commands"][0]["writes"] = json!(["model.heads"]);
    assert_eq!(faults(manifest), ["commands[0].writes[0]: model.heads is not a stream this plugin declares"]);
}

#[test]
fn a_plugin_reads_a_page_of_held_models_but_cannot_read_all_or_write_them() {
    let mut manifest = fixture();
    manifest["commands"][0]["arguments"]["properties"]["project"] = json!({ "type": "string", "description": "The project." });
    manifest["commands"][0]["arguments"]["required"] = json!(["project"]);
    manifest["commands"][0]["arguments"]["properties"]["after"] = json!({ "type": "string", "description": "Where the last page ended." });
    manifest["commands"][0]["reads"] = json!([{ "stream": "model.held", "limit": 1000 }]);
    assert_eq!(faults(manifest.clone()), [""; 0]);
    manifest["commands"][0]["reads"] = json!(["model.held"]);
    assert_eq!(faults(manifest.clone()), [
        "commands[0].reads[0]: model.held grows with the project: read it by a selection, a count or a document argument, never whole"
    ]);
    manifest["commands"][0]["reads"] = json!([]);
    manifest["commands"][0]["writes"] = json!(["model.held"]);
    assert_eq!(faults(manifest), ["commands[0].writes[0]: model.held is not a stream this plugin declares"]);
}

/// A command that works on several models at once names them as a list of documents that asks
/// for their bytes (each one's files handed as `<argument>.<i>.<n>`); a list of anything else
/// still cannot ask for bytes.
#[test]
fn a_list_of_documents_may_ask_for_their_bytes_and_a_list_of_text_may_not() {
    let mut manifest = fixture();
    manifest["commands"][0]["arguments"]["properties"]["project"] = json!({ "type": "string", "description": "The project." });
    manifest["commands"][0]["arguments"]["required"] = json!(["project"]);
    manifest["commands"][0]["arguments"]["properties"]["models"] = json!({ "type": "array", "items": { "type": "document" },
        "stream": "model.heads", "bytes": true, "fetch": true, "description": "The models." });
    assert_eq!(faults(manifest.clone()), [""; 0]);
    manifest["commands"][0]["arguments"]["properties"]["models"] = json!({ "type": "array", "items": { "type": "string" },
        "bytes": true, "description": "Words." });
    assert_eq!(
        faults(manifest),
        ["commands[0].arguments.properties.models.bytes: only files or documents can ask for their bytes"]
    );
}

/// A list of files may name files held on the device by their place, `{stream, key, file}`, as one
/// file argument may; a list holding anything else is refused.
#[test]
fn a_list_of_files_may_name_held_files_by_their_place() {
    let arguments: ds_core_door_manifest::Arguments = serde_json::from_value(json!({ "type": "object",
        "properties": { "files": { "type": "array", "items": { "type": "file" }, "description": "Files." } } })).unwrap();
    let held = json!({ "files": [{ "stream": "x.work", "key": "k", "file": "d1" }, "/a/path.png"] });
    assert!(ds_core_door_manifest::check_args(&arguments, held.as_object().unwrap()).is_ok());
    let odd = json!({ "files": [{ "stream": "x.work", "key": "k" }] });
    assert!(ds_core_door_manifest::check_args(&arguments, odd.as_object().unwrap()).is_err(), "the control: not a place");
}

/// Any plugin's command may read what is made from the project's models, the core's
/// artifact.records, by a selection on its index or by a count, as it reads model heads; never
/// whole, and only the core writes it.
#[test]
fn a_plugin_reads_the_cores_artifact_records_and_never_writes_them() {
    let mut manifest = fixture();
    manifest["commands"][0]["arguments"]["properties"]["project"] = json!({ "type": "string", "description": "The project." });
    manifest["commands"][0]["arguments"]["required"] = json!(["project"]);
    manifest["commands"][0]["arguments"]["properties"]["town"] = json!({ "type": "string", "description": "A source." });
    manifest["commands"][0]["arguments"]["properties"]["after"] = json!({ "type": "string", "description": "Where the last page ended." });
    manifest["commands"][0]["arguments"]["properties"]["kind"] = json!({ "type": "string", "description": "A kind." });
    manifest["commands"][0]["reads"] = json!([
        { "stream": "artifact.records", "where": [{ "member": "source", "is": "town" }, { "member": "kind", "is": "kind" }],
          "order": { "by": "made", "descending": true }, "limit": 50 },
        { "stream": "artifact.records", "where": [{ "member": "kind", "is": "kind" }], "count": "slot", "name": "slots" } ]);
    assert_eq!(faults(manifest.clone()), [""; 0]);
    let mut whole = manifest.clone();
    whole["commands"][0]["reads"] = json!(["artifact.records"]);
    assert_eq!(
        faults(whole),
        ["commands[0].reads[0]: artifact.records grows with the project: read it by a selection, a count or a document argument, never whole"]
    );
    let mut unknown = manifest.clone();
    unknown["commands"][0]["reads"][0]["where"][0]["member"] = json!("title");
    assert!(!faults(unknown).is_empty(), "the control: a member its index does not hold");
    manifest["commands"][0]["writes"] = json!(["artifact.records"]);
    assert_eq!(faults(manifest), ["commands[0].writes[0]: artifact.records is not a stream this plugin declares"]);
}

/// A document argument may name its document by a key formed from the value given (`{}` standing
/// for it), and ask for the bytes of some of its files only, by their members; a file given by its
/// place may ask to be fetched. Each refused where it means nothing.
#[test]
fn a_document_is_named_by_a_formed_key_and_hands_only_the_members_asked() {
    let mut manifest = fixture();
    let props = &mut manifest["commands"][0]["arguments"]["properties"];
    props["project"] = json!({ "type": "string", "description": "The project." });
    props["run"] = json!({ "type": "document", "stream": "artifact.records", "key": "{}/echo.sheet",
        "bytes": true, "fetch": true, "members": ["record"], "description": "The run." });
    props["figure"] = json!({ "type": "file", "fetch": true, "bytes": true, "description": "A figure." });
    manifest["commands"][0]["arguments"]["required"] = json!(["project"]);
    assert_eq!(faults(manifest.clone()), [""; 0]);
    let mut bad = manifest.clone();
    bad["commands"][0]["arguments"]["properties"]["run"]["key"] = json!("{}/{}");
    bad["commands"][0]["arguments"]["properties"]["run"]["members"] = json!([]);
    bad["commands"][0]["arguments"]["properties"]["words"] =
        json!({ "type": "string", "key": "{}/x", "description": "Words." });
    bad["commands"][0]["arguments"]["properties"]["plain"] =
        json!({ "type": "document", "stream": "artifact.records", "members": ["record"], "description": "No bytes." });
    let found = faults(bad);
    for expected in [
        "commands[0].arguments.properties.run.key: a formed key belongs to a document argument, or a list of them, and holds {} once",
        "commands[0].arguments.properties.words.key: a formed key belongs to a document argument, or a list of them, and holds {} once",
        "commands[0].arguments.properties.plain.members: members name, for a document argument that asks for its bytes, at most 16 of its files' members",
    ] {
        assert!(found.contains(&expected.to_owned()), "{expected}: {found:?}");
    }
    // The key is formed before anything is read, for one document and for each of a list.
    let arguments: ds_core_door_manifest::Arguments = serde_json::from_value(json!({ "type": "object", "properties": {
        "run": { "type": "document", "stream": "artifact.records", "key": "{}/echo.sheet", "description": "The run." },
        "runs": { "type": "array", "items": { "type": "document" }, "stream": "artifact.records", "key": "{}/echo.sheet",
                  "description": "Runs." } } })).unwrap();
    let given = json!({ "run": "town_a", "runs": ["town_a", "town_b"] });
    let checked = ds_core_door_manifest::check_args(&arguments, given.as_object().unwrap()).unwrap();
    assert_eq!(checked["run"], "town_a/echo.sheet");
    assert_eq!(checked["runs"], json!(["town_a/echo.sheet", "town_b/echo.sheet"]));
}

/// A model's kind may give the names the deployment's earlier records use for its things (the
/// object a tag is set on), read as written; a name that is no plain lowercase word, more than
/// four of them, or any on an artifact, is refused at install.
#[test]
fn a_model_gives_the_names_earlier_records_use_for_its_things() {
    let mut manifest = declared();
    manifest["kinds"][0]["objects"] = json!(["echo_note", "note2"]);
    assert_eq!(faults(manifest.clone()), [""; 0]);
    let read: Manifest = serde_json::from_value(manifest).unwrap();
    assert_eq!(read.kinds[0].objects, ["echo_note", "note2"]);
    let fault = "kinds[0].objects: a kind gives at most 4 names for its things, each lowercase letters, digits and underscores";
    for objects in [json!(["Echo Note"]), json!([""]), json!(["a", "b", "c", "d", "e"])] {
        let mut manifest = declared();
        manifest["kinds"][0]["objects"] = objects;
        assert_eq!(faults(manifest), [fault]);
    }
    let mut manifest = declared();
    manifest["kinds"][1]["objects"] = json!(["sheet"]);
    assert_eq!(
        faults(manifest),
        ["kinds[1]: an artifact kind declares no importers, objects, references or lock: it is made, never authored"]
    );
}
