//! What a manifest says, as it is written and read.

use ds_core_door::Class;
use ds_core_door_manifest::{
    Arguments, Authority, CommandDescriptor, Confirmation, Effect, Kind, Manifest, Verb, codes,
};
use serde_json::{Value, json};

fn descriptor_json() -> Value {
    json!({
        "id": "example.run",
        "summary": "Run the example.",
        "purpose": "Shows how a command is declared.",
        "arguments": {
            "type": "object",
            "properties": {
                "count": { "type": "integer", "description": "How many.", "default": 1 },
                "mode": { "type": "string", "description": "Which mode.", "enum": ["fast", "slow"] },
                "names": { "type": "array", "description": "Names.", "items": { "type": "string" } }
            },
            "required": ["mode"]
        },
        "output": "The count it ran.",
        "effect": "write_local",
        "destructive": true,
        "confirmation": "required",
        "authority": "project:example.review:write",
        "refusals": [
            { "code": "too_many", "class": "invalid_input", "when": "count is over 9", "remedy": "Use a smaller count." }
        ],
        "requires": ["command:other.thing"]
    })
}

#[test]
fn a_descriptor_reads_and_writes_the_same_json() {
    let descriptor: CommandDescriptor = serde_json::from_value(descriptor_json()).unwrap();
    assert_eq!(descriptor.effect, Effect::WriteLocal);
    assert_eq!(descriptor.confirmation, Confirmation::Required);
    assert_eq!(
        descriptor.authority,
        Authority::Project {
            part: "example.review".to_owned(),
            verb: Verb::Write
        }
    );
    assert_eq!(descriptor.arguments.properties["names"].kind, Kind::Array);
    assert_eq!(
        serde_json::to_value(&descriptor).unwrap(),
        descriptor_json()
    );
}

#[test]
fn a_manifest_tolerates_members_an_older_core_does_not_know() {
    let manifest: Manifest = serde_json::from_value(json!({
        "plugin": "example",
        "namespaces": ["example"],
        "commands": [descriptor_json()],
        "layers": [{ "id": "later" }]
    }))
    .unwrap();
    assert_eq!(manifest.commands.len(), 1);
    let bare: Manifest = serde_json::from_value(json!({ "plugin": "example" })).unwrap();
    assert!(bare.namespaces.is_empty() && bare.commands.is_empty());
}

/// A plugin written for a later door says things this one does not know. On
/// a stream, a view, a place in the dock, a dock action and a share, such a
/// member is left alone: the entry is read as if it were not said, and the
/// plugin is not refused for being newer than its host.
#[test]
fn a_member_from_a_later_door_is_left_alone_wherever_a_plugin_registers_something() {
    let mut run = descriptor_json();
    run["authority"] = json!("none");
    let mut pull = run.clone();
    pull["id"] = json!("example.pull");
    pull["arguments"] = json!({ "type": "object", "required": ["project"],
        "properties": { "project": { "type": "string", "description": "The project." } } });
    let later = json!({
        "plugin": "example",
        "namespaces": ["example"],
        "commands": [run, pull],
        "streams": [{ "id": "example.notes", "part": "example", "label": "Notes",
                      "later": { "any": ["thing"] } }],
        "views": [{ "id": "example.panel", "region": "side", "label": "Panel", "order": 1,
                    "glyph": "list", "later": true,
                    "docked": { "order": 10, "later": "x" },
                    "dock": [{ "id": "go", "label": "Go", "glyph": "play", "later": 1,
                               "invocation": { "command": "example.run", "args": {} } }] }],
        "shares": [{ "stream": "example.notes", "pull": "example.pull", "later": [1, 2] }],
        "ribbon": {
            "tabs": [{ "id": "example.tab", "label": "Example", "order": 1, "later": 1 }],
            "groups": [{ "id": "example.group", "tab": "example.tab", "label": "Group", "order": 1,
                         "later": 1 }],
            "items": [{ "id": "example.item", "group": "example.group", "label": "Item", "icon": "list",
                        "order": 1, "invocation": { "command": "example.run", "args": {} },
                        "later": 1 }] }
    });
    let manifest: Manifest =
        serde_json::from_value(later.clone()).expect("a manifest from a later door is read");
    // Everything this door knows was read, and its own check passes it.
    assert_eq!(manifest.streams.len(), 1);
    assert_eq!(manifest.views[0].dock.len(), 1);
    assert_eq!(
        manifest.views[0].docked.as_ref().map(|docked| docked.order),
        Some(10)
    );
    assert_eq!(manifest.shares[0].pull.as_deref(), Some("example.pull"));
    assert_eq!(manifest.ribbon.items.len(), 1);
    if let Err(refused) = ds_core_door_manifest::check_plugin_manifest(&manifest) {
        panic!("{refused}");
    }
    // The same manifest without those members reads as the very same thing.
    fn without(value: &Value) -> Value {
        match value {
            Value::Object(members) => Value::Object(
                members
                    .iter()
                    .filter(|(name, _)| name.as_str() != "later")
                    .map(|(name, value)| (name.clone(), without(value)))
                    .collect(),
            ),
            Value::Array(items) => Value::Array(items.iter().map(without).collect()),
            other => other.clone(),
        }
    }
    let plain: Manifest = serde_json::from_value(without(&later)).unwrap();
    assert_eq!(manifest, plain);
    // What an argument's schema says is a promise the core must enforce, so
    // there a member it does not know still refuses.
    let mut strict = later;
    strict["commands"][0]["arguments"]["properties"]["count"]["later"] = json!(1);
    assert!(serde_json::from_value::<Manifest>(strict).is_err());
}

#[test]
fn an_argument_schema_refuses_unknown_members() {
    let unknown_top = json!({ "type": "object", "properties": {}, "additionalProperties": false });
    assert!(serde_json::from_value::<Arguments>(unknown_top).is_err());
    let unknown_property = json!({
        "type": "object",
        "properties": { "a": { "type": "string", "description": "A.", "format": "uri" } }
    });
    assert!(serde_json::from_value::<Arguments>(unknown_property).is_err());
    let unknown_item = json!({
        "type": "object",
        "properties": { "a": { "type": "array", "description": "A.", "items": { "type": "string", "x": 1 } } }
    });
    assert!(serde_json::from_value::<Arguments>(unknown_item).is_err());
    let not_object = json!({ "type": "array", "properties": {} });
    assert!(serde_json::from_value::<Arguments>(not_object).is_err());
    let unknown_type =
        json!({ "type": "object", "properties": { "a": { "type": "null", "description": "A." } } });
    assert!(serde_json::from_value::<Arguments>(unknown_type).is_err());
    let no_description = json!({ "type": "object", "properties": { "a": { "type": "string" } } });
    assert!(serde_json::from_value::<Arguments>(no_description).is_err());
    assert_eq!(
        serde_json::to_value(Arguments::none()).unwrap(),
        json!({ "type": "object", "properties": {} })
    );
}

#[test]
fn authority_reads_each_form_and_refuses_anything_else() {
    for (text, authority) in [
        ("none", Authority::None),
        ("signed_in", Authority::SignedIn),
        (
            "software:example:read",
            Authority::Software {
                part: "example".to_owned(),
                verb: Verb::Read,
            },
        ),
        (
            "project:example:compute",
            Authority::Project {
                part: "example".to_owned(),
                verb: Verb::Compute,
            },
        ),
    ] {
        assert_eq!(text.parse::<Authority>(), Ok(authority.clone()));
        assert_eq!(authority.to_string(), text);
    }
    for bad in [
        "",
        "anyone",
        "software",
        "software:",
        "software:example",
        "software:example:delete",
        "project:example",
        "project:example:delete",
        "project::read",
        "signed_in:x",
        "none:x",
    ] {
        assert!(bad.parse::<Authority>().is_err(), "{bad:?} must be refused");
    }
    let descriptor = {
        let mut value = descriptor_json();
        value["authority"] = json!("project:example:delete");
        value
    };
    assert!(serde_json::from_value::<CommandDescriptor>(descriptor).is_err());
}

#[test]
fn the_core_refusal_table_matches_the_contract() {
    let expected = [
        ("unknown_command", Class::InvalidInput),
        ("command_waiting", Class::Unavailable),
        ("command_conflicted", Class::Unavailable),
        ("invalid_arguments", Class::InvalidInput),
        ("signed_out", Class::Unauthorized),
        ("right_missing", Class::Unauthorized),
        ("confirmation_required", Class::InvalidInput),
        ("undeclared_refusal", Class::Internal),
        ("rights_unknown", Class::Unavailable),
        ("part_failed", Class::Internal),
        ("store_unavailable", Class::Unavailable),
        ("documents_too_large", Class::Failed),
        ("changed_underneath", Class::Conflict),
        ("stream_unshared", Class::Unavailable),
        ("stream_read_only", Class::Conflict),
        ("stream_not_pulled", Class::Unavailable),
        ("language_unknown", Class::InvalidInput),
        ("file_unreachable", Class::Unavailable),
        ("reference_unknown", Class::InvalidInput),
        ("reference_not_held", Class::Unavailable),
        ("file_too_large", Class::InvalidInput),
        ("document_not_fetched", Class::Unavailable),
        ("consent_required", Class::Unauthorized),
        ("governed_read_only", Class::Unauthorized),
        ("plugin_version_mismatch", Class::Unavailable),
    ];
    assert_eq!(codes::CORE, expected.as_slice());
}

#[test]
fn a_file_and_a_layer_are_argument_kinds() {
    let arguments: Arguments = serde_json::from_value(json!({ "type": "object",
        "properties": { "from": { "type": "file", "description": "A file." },
                        "source": { "type": "layer", "description": "A layer." } },
        "order": ["source", "from"] }))
    .unwrap();
    assert_eq!(arguments.properties["from"].kind, Kind::File);
    assert_eq!(arguments.properties["source"].kind, Kind::Layer);
    assert_eq!(
        arguments.order,
        Some(vec!["source".to_owned(), "from".to_owned()])
    );
    assert_eq!(
        serde_json::to_value(&arguments).unwrap()["properties"]["from"]["type"],
        "file"
    );
}

#[test]
fn an_object_is_an_argument_kind() {
    let arguments: Arguments = serde_json::from_value(json!({ "type": "object",
        "properties": { "data": { "type": "object", "description": "The answers to a form." } } }))
    .unwrap();
    assert_eq!(arguments.properties["data"].kind, Kind::Object);
    assert_eq!(
        serde_json::to_value(&arguments).unwrap()["properties"]["data"]["type"],
        "object"
    );
}

#[test]
fn a_manifest_lists_the_streams_its_plugin_shares() {
    let manifest: Manifest = serde_json::from_value(json!({
        "plugin": "deployer", "namespaces": ["deployer"],
        "shares": [{ "stream": "forms.records", "pull": "deployer.records_pull",
                     "publish": "deployer.records_publish" },
                   { "stream": "forms.forms", "pull": "deployer.forms_pull" }] }))
    .unwrap();
    assert_eq!(manifest.shares[0].stream, "forms.records");
    assert_eq!(
        manifest.shares[0].publish.as_deref(),
        Some("deployer.records_publish")
    );
    assert_eq!(
        manifest.shares[1].publish, None,
        "read here, changed elsewhere"
    );
    assert_eq!(
        serde_json::to_value(&manifest).unwrap()["shares"][1],
        json!({ "stream": "forms.forms", "pull": "deployer.forms_pull" })
    );
    // A manifest that shares nothing says nothing of it.
    let plain: Manifest = serde_json::from_value(json!({ "plugin": "example" })).unwrap();
    assert!(plain.shares.is_empty());
    assert!(
        serde_json::to_value(&plain)
            .unwrap()
            .get("shares")
            .is_none()
    );
    // A member an entry does not know is left alone, as everywhere a plugin
    // registers something: a plugin is not refused for being newer.
    let later: Manifest = serde_json::from_value(json!({ "plugin": "deployer",
        "shares": [{ "stream": "forms.forms", "pull": "deployer.forms_pull", "push": "x.y" }] }))
    .unwrap();
    assert_eq!(later.shares[0].publish, None);
    assert!(ds_core_door_manifest::RESERVED_NAMESPACES.contains(&"share"));
}

#[test]
fn an_array_may_be_of_objects_which_the_command_itself_checks() {
    let arguments: Arguments = serde_json::from_value(json!({ "type": "object",
        "properties": { "items": { "type": "array", "items": { "type": "object" },
                                   "description": "What is selected." } } }))
    .unwrap();
    let args = |value: Value| serde_json::from_value(value).unwrap();
    assert!(
        ds_core_door_manifest::check_args(
            &arguments,
            &args(json!({ "items": [{ "any": 1 }, {}] }))
        )
        .is_ok()
    );
    let wrong =
        ds_core_door_manifest::check_args(&arguments, &args(json!({ "items": [{}, "text"] })))
            .unwrap_err();
    assert_eq!(wrong[0].fault, "wrong_type");
    assert_eq!(wrong[0].expected, "an array of objects");
    assert_eq!(
        serde_json::to_value(&arguments).unwrap()["properties"]["items"]["items"],
        json!({ "type": "object" })
    );
}

#[test]
fn a_text_is_the_same_words_by_language_and_a_bare_string_is_english_alone() {
    use ds_core_door::Text;
    let plain: Text = serde_json::from_value(json!("Add data")).unwrap();
    assert_eq!(plain, Text::from("Add data"));
    assert_eq!(
        serde_json::to_value(&plain).unwrap(),
        json!("Add data"),
        "written as it is read"
    );
    let both: Text =
        serde_json::from_value(json!({ "en": "Add data", "fr": "Ajouter des données" })).unwrap();
    assert_eq!(
        both,
        Text::of([("fr", "Ajouter des données"), ("en", "Add data")])
    );
    assert_eq!(
        serde_json::to_value(&both).unwrap(),
        json!({ "en": "Add data", "fr": "Ajouter des données" })
    );
    assert_eq!(both.said("fr"), "Ajouter des données");
    assert_eq!(both.said("en"), "Add data");
    // What a language lacks is answered in English.
    assert_eq!(both.said("rw"), "Add data");
    assert_eq!(plain.said("fr"), "Add data");
    assert!(both.has("fr") && !plain.has("fr"));
    // An answer shows a text as plain words in one language.
    assert_eq!(
        serde_json::to_value(both.told("fr")).unwrap(),
        json!("Ajouter des données")
    );
    assert_eq!(both.told("fr").as_str(), "Ajouter des données");
    assert_eq!(both.told("fr"), "Ajouter des données");
    assert_eq!(
        format!("{both}"),
        "Add data",
        "its English where nothing chooses"
    );
    // A text that is neither words nor words by language is not one.
    assert!(serde_json::from_value::<Text>(json!(7)).is_err());
    assert!(serde_json::from_value::<Text>(json!({ "en": 7 })).is_err());

    // A descriptor is told in one language: every text in it, plain.
    let descriptor: CommandDescriptor = serde_json::from_value(json!({
        "id": "example.add", "summary": { "en": "Add data", "fr": "Ajouter des données" },
        "purpose": { "en": "Adds.", "fr": "Ajoute." }, "output": "{}", "effect": "read",
        "confirmation": "none", "authority": "none",
        "arguments": { "type": "object", "properties": {
            "from": { "type": "string", "description": { "en": "A file.", "fr": "Un fichier." } } } },
        "refusals": [{ "code": "odd", "class": "failed",
            "when": { "en": "It is odd.", "fr": "C'est étrange." },
            "remedy": { "en": "Try again.", "fr": "Réessayez." } }] }))
    .unwrap();
    let told = serde_json::to_value(descriptor.told("fr")).unwrap();
    assert_eq!(told["summary"], "Ajouter des données");
    assert_eq!(told["purpose"], "Ajoute.");
    assert_eq!(
        told["arguments"]["properties"]["from"]["description"],
        "Un fichier."
    );
    assert_eq!(told["refusals"][0]["when"], "C'est étrange.");
    assert_eq!(told["refusals"][0]["remedy"], "Réessayez.");
    assert_eq!(told["id"], "example.add");
    // Kept as it was installed, with every language.
    assert_eq!(
        serde_json::to_value(&descriptor).unwrap()["summary"],
        json!({ "en": "Add data", "fr": "Ajouter des données" })
    );
}

#[test]
fn a_read_this_core_cannot_hold_whole_makes_its_command_unreadable() {
    use ds_core_door_manifest::{CommandDescriptor, Read};
    let command = |reads: serde_json::Value| {
        serde_json::json!({ "id": "x.list", "summary": "S.", "purpose": "P.", "output": "O.",
            "effect": "read", "confirmation": "none", "authority": "none", "reads": reads,
            "arguments": { "type": "object", "properties": {}, "required": [] } })
    };
    // A stream read whole is still written as its id.
    let whole: CommandDescriptor =
        serde_json::from_value(command(serde_json::json!(["x.items"]))).unwrap();
    assert_eq!(whole.reads, [Read::from("x.items")]);
    assert_eq!(
        serde_json::to_value(&whole).unwrap()["reads"],
        serde_json::json!(["x.items"])
    );
    let page = serde_json::json!({ "stream": "x.items", "order": { "by": "made" }, "limit": 5 });
    let read: CommandDescriptor =
        serde_json::from_value(command(serde_json::json!([page]))).unwrap();
    assert!(matches!(read.reads[0], Read::Select(ref s) if !s.held_files));
    assert!(
        serde_json::to_value(&read).unwrap()["reads"][0]
            .get("held_files")
            .is_none()
    );
    let held_page = serde_json::json!({ "stream": "x.items", "held_files": true, "limit": 5 });
    let held_count =
        serde_json::json!({ "stream": "x.items", "count": "group", "held_files": true });
    let held_read: CommandDescriptor =
        serde_json::from_value(command(serde_json::json!([held_page, held_count]))).unwrap();
    assert!(matches!(held_read.reads[0], Read::Select(ref s) if s.held_files));
    assert!(matches!(held_read.reads[1], Read::Count(ref c) if c.held_files));
    assert_eq!(
        serde_json::to_value(&held_read).unwrap()["reads"][0]["held_files"],
        true
    );
    assert_eq!(
        serde_json::to_value(&held_read).unwrap()["reads"][1]["held_files"],
        true
    );
    // A member this core does not know, in a selection, a condition, an
    // order or a count, is never ignored: the command cannot be read, and is
    // set aside by itself.
    for newer in [
        serde_json::json!({ "stream": "x.items", "limit": 5, "near": "here" }),
        serde_json::json!({ "stream": "x.items", "limit": 5, "where": [{ "member": "m", "is": "a", "like": true }] }),
        serde_json::json!({ "stream": "x.items", "limit": 5, "order": { "by": "m", "nulls": "first" } }),
        serde_json::json!({ "stream": "x.items", "count": "m", "sum": "n" }),
    ] {
        assert!(
            serde_json::from_value::<CommandDescriptor>(command(serde_json::json!(
                [newer.clone()]
            )))
            .is_err(),
            "{newer}"
        );
    }
}

#[test]
fn files_travel_in_a_call_and_a_stream_says_its_documents_hold_them() {
    use ds_core_door::ModuleCall;
    use ds_core_door_manifest::Stream;
    let call: ModuleCall = serde_json::from_value(json!({
        "command": "sample.capture", "args": { "project": "p1", "photo": "/here/pole.jpg" },
        "files": { "photo": { "digest": "d", "size": 3, "media_type": "image/jpeg", "name": "pole.jpg" } },
        "documents": { "sample.records": { "r1": { "value": { "blobs": [] }, "sha256": "s",
            "blobs": [{ "digest": "d", "held": false, "state": "absent" }] } } } }))
    .unwrap();
    let photo = &call.files["photo"];
    assert_eq!((photo.size, photo.base64.as_deref()), (3, None));
    let handed = call.documents["sample.records"]["r1"].as_ref().unwrap();
    assert_eq!(
        (handed.blobs[0].held, handed.blobs[0].state.as_str()),
        (false, "absent")
    );
    // Written back, a call carries only what it holds.
    let bare: ModuleCall =
        serde_json::from_value(json!({ "command": "sample.look", "args": {} })).unwrap();
    let written = serde_json::to_value(&bare).unwrap();
    assert!(written.get("files").is_none(), "{written}");
    let stream: Stream = serde_json::from_value(
        json!({ "id": "sample.records", "part": "sample", "label": "Records", "blobs": true }),
    )
    .unwrap();
    assert!(stream.blobs);
    let plain: Stream =
        serde_json::from_value(json!({ "id": "sample.notes", "part": "sample", "label": "Notes" }))
            .unwrap();
    assert!(!plain.blobs);
    assert!(serde_json::to_value(&plain).unwrap().get("blobs").is_none());
}

#[test]
fn a_choice_is_shown_in_words_of_each_language_and_stays_its_value() {
    let mut json = descriptor_json();
    json["arguments"]["properties"]["mode"]["choice_labels"] = json!({
        "fast": { "en": "As fast as it can", "fr": "Le plus vite possible" }
    });
    let descriptor: ds_core_door_manifest::CommandDescriptor =
        serde_json::from_value(json.clone()).unwrap();
    // Told in one language, a label is that language's words; the value is the enum's.
    let told = serde_json::to_value(descriptor.told("fr")).unwrap();
    let mode = &told["arguments"]["properties"]["mode"];
    assert_eq!(mode["enum"], json!(["fast", "slow"]));
    assert_eq!(mode["choice_labels"]["fast"], "Le plus vite possible");
    assert!(mode["choice_labels"].get("slow").is_none(), "{mode}");
    // A label names a value of the enum.
    json["arguments"]["properties"]["mode"]["choice_labels"]["other"] = json!("Another");
    let faulty = json!({ "plugin": "example", "namespaces": ["example"], "commands": [json] });
    let manifest: ds_core_door_manifest::Manifest = serde_json::from_value(faulty).unwrap();
    let refused = ds_core_door_manifest::check_manifest(&manifest, false).unwrap_err();
    assert!(
        refused
            .faults
            .iter()
            .any(|fault| fault.at.ends_with("mode.choice_labels") && fault.fault.contains("other")),
        "{:?}",
        refused.faults
    );
}
