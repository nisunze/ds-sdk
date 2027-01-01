//! Proves that the check the core runs on a manifest when a plugin is
//! installed is the door's own, so a plugin's tests can run it: a manifest
//! in order passes, every fault it has by itself is named together, and a
//! call's arguments are checked against its schema the same way.

use ds_core_door_manifest::{Manifest, check_args, check_plugin_manifest, codes, ids};
use serde_json::{Value, json};

/// The fixture plugin's manifest, as an outside plugin's test would read
/// its own.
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

#[test]
fn a_manifest_in_order_passes() {
    assert_eq!(faults(fixture()), [""; 0]);
}

#[test]
fn no_command_declares_a_refusal_the_core_keeps_for_itself() {
    for (code, _) in codes::CORE {
        let mut manifest = fixture();
        manifest["commands"][0]["refusals"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "code": code, "class": "failed", "when": "W.", "remedy": "R." }));
        let at = manifest["commands"][0]["refusals"]
            .as_array()
            .unwrap()
            .len()
            - 1;
        assert_eq!(
            faults(manifest),
            [format!(
                "commands[0].refusals[{at}].code: {code} is a core refusal; no command may declare it"
            )],
            "{code}"
        );
    }
}

#[test]
fn every_fault_a_manifest_has_by_itself_is_named_together() {
    let mut manifest = fixture();
    manifest["namespaces"] = json!(["echo", "catalog"]);
    manifest["commands"][0]["summary"] = json!("");
    manifest["commands"][0]["id"] = json!("other.say");
    manifest["shares"] = json!([{ "stream": "forms", "pull": "echo.nothing" }]);
    let found = faults(manifest);
    for expected in [
        "namespaces[1]: the namespace catalog is reserved for the core",
        "shares[0].stream: a stream id is <namespace>.<name>",
        "shares[0].pull: echo.nothing is not a command this plugin declares",
    ] {
        assert!(
            found.contains(&expected.to_owned()),
            "{expected}: {found:?}"
        );
    }
    assert!(
        found
            .iter()
            .any(|fault| fault.starts_with("commands[0].summary")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|fault| fault.starts_with("commands[0].id")),
        "{found:?}"
    );
    // The core's own name is not a plugin's to take.
    let mut core = fixture();
    core["plugin"] = json!("core");
    assert_eq!(
        faults(core),
        ["plugin: the plugin id core is reserved for the core"]
    );
}

#[test]
fn a_calls_arguments_are_checked_against_its_schema() {
    let manifest: Manifest = serde_json::from_value(fixture()).unwrap();
    let schema = &manifest.commands[0].arguments;
    let args = |value: Value| serde_json::from_value(value).unwrap();
    assert!(check_args(schema, &args(json!({ "text": "hello" }))).is_ok());
    let wrong = check_args(schema, &args(json!({ "text": 7, "more": true }))).unwrap_err();
    let named: Vec<(&str, &str)> = wrong
        .iter()
        .map(|fault| (fault.argument.as_str(), fault.fault))
        .collect();
    assert_eq!(named, [("more", "unknown"), ("text", "wrong_type")]);
    let missing = check_args(schema, &args(json!({}))).unwrap_err();
    assert_eq!(missing[0].fault, "missing");
    // The id grammar is the door's too.
    assert!(ids::is_command_id("echo.say") && !ids::is_command_id("echo"));
    assert_eq!(ids::namespace("echo.say"), "echo");
}

#[test]
fn a_text_is_checked_in_each_language_it_has() {
    // The fixture's words in two languages pass as they do in one.
    let mut manifest = fixture();
    manifest["commands"][0]["summary"] =
        json!({ "en": "Answer the text back.", "fr": "Renvoyer le texte." });
    manifest["commands"][0]["arguments"]["properties"]["text"]["description"] =
        json!({ "en": "What to answer back.", "fr": "Ce qu'il faut renvoyer." });
    manifest["commands"][0]["refusals"][0]["when"] =
        json!({ "en": "The text is empty.", "fr": "Le texte est vide." });
    assert_eq!(faults(manifest.clone()), [""; 0]);
    // A limit holds for each language by itself, and a fault is named at
    // the language it is in: English at the text, another at its tag.
    manifest["commands"][0]["summary"] =
        json!({ "en": "Answer the text back.", "fr": "x".repeat(121) });
    assert_eq!(
        faults(manifest.clone()),
        ["commands[0].summary.fr: it is longer than 120 characters"]
    );
    manifest["commands"][0]["summary"] =
        json!({ "en": "x".repeat(121), "fr": "Renvoyer le texte." });
    assert_eq!(
        faults(manifest.clone()),
        ["commands[0].summary: it is longer than 120 characters"]
    );
    manifest["commands"][0]["summary"] = json!({ "en": "Answer the text back.", "fr": " " });
    assert_eq!(
        faults(manifest.clone()),
        ["commands[0].summary.fr: it is empty"]
    );
    // A tag is the lowercase primary subtag; a text with no words at all is
    // empty.
    manifest["commands"][0]["summary"] = json!({ "en": "Answer.", "fr-RW": "Renvoyer." });
    assert_eq!(
        faults(manifest.clone()),
        [
            "commands[0].summary.fr-RW: a language tag is the lowercase primary subtag, such as en or fr"
        ]
    );
    manifest["commands"][0]["summary"] = json!({});
    assert_eq!(faults(manifest), ["commands[0].summary: it is empty"]);
}

#[test]
fn a_plugins_own_words_are_texts_by_key() {
    let mut manifest = fixture();
    manifest["texts"] = json!({
        "empty.heading": { "en": "Nothing here yet", "fr": "Rien pour l'instant" },
        "row_open": "Open" });
    assert_eq!(faults(manifest.clone()), [""; 0]);
    let read: Manifest = serde_json::from_value(manifest.clone()).unwrap();
    assert_eq!(
        read.texts["empty.heading"].said("fr"),
        "Rien pour l'instant"
    );
    assert_eq!(
        read.texts["row_open"].said("fr"),
        "Open",
        "English where French lacks"
    );
    // A key begins with a lowercase letter; a text there is checked as any.
    manifest["texts"] = json!({ "Heading": "A", "9x": "B", "a b": "C", "ok.key_2": { "en": " " } });
    assert_eq!(
        faults(manifest),
        [
            "texts.9x: a key of texts begins with a lowercase letter and holds lowercase letters, digits, _ and .",
            "texts.Heading: a key of texts begins with a lowercase letter and holds lowercase letters, digits, _ and .",
            "texts.a b: a key of texts begins with a lowercase letter and holds lowercase letters, digits, _ and .",
            "texts.ok.key_2: it is empty",
        ]
    );
    // The namespace is the core's.
    let mut taken = fixture();
    taken["namespaces"] = json!(["echo", "language"]);
    assert_eq!(
        faults(taken),
        ["namespaces[1]: the namespace language is reserved for the core"]
    );
}

#[test]
fn a_receipt_keeps_what_its_own_upload_answered() {
    let command = |id: &str| {
        let mut command = fixture()["commands"][0].clone();
        command["id"] = json!(id);
        command["arguments"] = json!({ "type": "object", "required": ["project"], "properties": {
            "project": { "type": "string", "description": "The project." } } });
        command
    };
    let with = |share: Value| {
        let mut manifest = fixture();
        manifest["commands"] = json!([
            command("echo.pull"), command("echo.publish"), command("echo.put"), command("echo.receipt"),
        ]);
        manifest["shares"] = json!([share]);
        faults(manifest)
    };
    let share = json!({ "stream": "other.rows", "pull": "echo.pull", "publish": "echo.publish",
                        "blob_put": "echo.put", "receipt": "echo.receipt" });
    assert_eq!(with(share.clone()), [""; 0]);
    let mut unsent = share.clone();
    unsent.as_object_mut().unwrap().remove("blob_put");
    assert_eq!(with(unsent), ["shares[0].receipt: a receipt keeps what an upload answered, so receipt needs blob_put"]);
    let mut foreign = share.clone();
    foreign["receipt"] = json!("echo.elsewhere");
    assert_eq!(with(foreign), ["shares[0].receipt: echo.elsewhere is not a command this plugin declares"]);
    let mut twice = share;
    twice["receipt"] = json!("echo.put");
    assert_eq!(
        with(twice),
        ["shares[0].receipt: one command does not both keep an upload's receipt and pull, publish, settle or send a stream's files"]
    );
}

#[test]
fn a_share_settles_with_a_command_of_its_own_that_takes_the_project_and_only_after_a_publish() {
    let command = |id: &str, required: Value| {
        let mut command = fixture()["commands"][0].clone();
        command["id"] = json!(id);
        command["arguments"] = json!({ "type": "object", "required": required, "properties": {
            "project": { "type": "string", "description": "The project." },
            "form": { "type": "string", "description": "A form." } } });
        command
    };
    let with = |share: Value, settle_requires: Value| {
        let mut manifest = fixture();
        manifest["commands"] = json!([
            command("echo.pull", json!(["project"])),
            command("echo.publish", json!(["project"])),
            command("echo.settle", settle_requires),
        ]);
        manifest["shares"] = json!([share]);
        faults(manifest)
    };
    let share = json!({ "stream": "other.rows", "pull": "echo.pull", "publish": "echo.publish",
                        "settle": "echo.settle" });
    assert_eq!(with(share.clone(), json!(["project"])), [""; 0]);
    assert_eq!(
        with(share.clone(), json!(["project", "form"])),
        ["shares[0].settle: a settle command takes a string project and requires nothing else"]
    );
    let mut unpublished = share.clone();
    unpublished.as_object_mut().unwrap().remove("publish");
    assert_eq!(
        with(unpublished, json!(["project"])),
        ["shares[0].settle: a share settles only what it publishes, so settle needs publish"]
    );
    let mut foreign = share.clone();
    foreign["settle"] = json!("echo.elsewhere");
    assert_eq!(
        with(foreign, json!(["project"])),
        ["shares[0].settle: echo.elsewhere is not a command this plugin declares"]
    );
    let mut twice = share;
    twice["settle"] = json!("echo.publish");
    assert_eq!(
        with(twice, json!(["project"])),
        ["shares[0].settle: one command does not both settle a stream and pull or publish it"]
    );
}

#[test]
fn a_share_fetches_files_with_a_command_of_its_own_that_takes_the_project_of_a_stream_it_pulls() {
    let command = |id: &str, required: Value| {
        let mut command = fixture()["commands"][0].clone();
        command["id"] = json!(id);
        command["arguments"] = json!({ "type": "object", "required": required, "properties": {
            "project": { "type": "string", "description": "The project." },
            "form": { "type": "string", "description": "A form." } } });
        command
    };
    let with = |share: Value, get_requires: Value| {
        let mut manifest = fixture();
        manifest["commands"] = json!([
            command("echo.pull", json!(["project"])),
            command("echo.publish", json!(["project"])),
            command("echo.get", get_requires),
        ]);
        manifest["shares"] = json!([share]);
        faults(manifest)
    };
    // A stream that is only read may still fetch its files.
    let share = json!({ "stream": "other.rows", "pull": "echo.pull", "blob_get": "echo.get" });
    assert_eq!(with(share.clone(), json!(["project"])), [""; 0]);
    assert_eq!(
        with(share.clone(), json!(["project", "form"])),
        ["shares[0].blob_get: a blob_get command takes a string project and requires nothing else"]
    );
    let mut unpulled = share.clone();
    unpulled.as_object_mut().unwrap().remove("pull");
    unpulled["publish"] = json!("echo.publish");
    assert!(
        with(unpulled, json!([])).contains(
            &"shares[0].blob_get: a file is fetched for a document that was pulled, so blob_get needs pull"
                .to_owned()
        )
    );
    let mut foreign = share.clone();
    foreign["blob_get"] = json!("echo.elsewhere");
    assert_eq!(
        with(foreign, json!(["project"])),
        ["shares[0].blob_get: echo.elsewhere is not a command this plugin declares"]
    );
    // A stream another share's pull answers fetches its files through a share of its own.
    let answered = |also: Value| {
        let mut manifest = fixture();
        manifest["commands"] = json!([
            command("echo.pull", json!(["project"])),
            command("echo.get", json!(["project"])),
        ]);
        manifest["shares"] = json!([{ "stream": "other.rows", "pull": "echo.pull", "also": also },
                                    { "stream": "other.files", "blob_get": "echo.get" }]);
        faults(manifest)
    };
    assert_eq!(answered(json!(["other.files"])), [""; 0]);
    // The control: a stream nobody's pull answers fetches nothing.
    assert!(answered(json!([])).contains(
        &"shares[1]: a share pulls its stream, publishes it, or both, gives it by key, or fetches the files of a stream another share's pull answers"
            .to_owned()
    ));
    let mut twice = share;
    twice["blob_get"] = json!("echo.pull");
    assert_eq!(
        with(twice, json!(["project"])),
        [
            "shares[0].blob_get: one command does not both fetch a stream's files and pull, publish, settle or send them"
        ]
    );
}

#[test]
fn a_share_sends_files_with_a_command_of_its_own_that_takes_the_project_after_a_publish() {
    let command = |id: &str, required: Value| {
        let mut command = fixture()["commands"][0].clone();
        command["id"] = json!(id);
        command["arguments"] = json!({ "type": "object", "required": required, "properties": {
            "project": { "type": "string", "description": "The project." },
            "form": { "type": "string", "description": "A form." } } });
        command
    };
    let with = |share: Value, put_requires: Value| {
        let mut manifest = fixture();
        manifest["commands"] = json!([
            command("echo.pull", json!(["project"])),
            command("echo.publish", json!(["project"])),
            command("echo.put", put_requires),
        ]);
        manifest["shares"] = json!([share]);
        faults(manifest)
    };
    let share = json!({ "stream": "other.rows", "pull": "echo.pull", "publish": "echo.publish",
                        "blob_put": "echo.put" });
    assert_eq!(with(share.clone(), json!(["project"])), [""; 0]);
    assert_eq!(
        with(share.clone(), json!(["project", "form"])),
        ["shares[0].blob_put: a blob_put command takes a string project and requires nothing else"]
    );
    let mut unpublished = share.clone();
    unpublished.as_object_mut().unwrap().remove("publish");
    assert_eq!(
        with(unpublished, json!(["project"])),
        [
            "shares[0].blob_put: a file goes up after the record that names it, so blob_put needs publish"
        ]
    );
    let mut foreign = share.clone();
    foreign["blob_put"] = json!("echo.elsewhere");
    assert_eq!(
        with(foreign, json!(["project"])),
        ["shares[0].blob_put: echo.elsewhere is not a command this plugin declares"]
    );
    let mut twice = share;
    twice["blob_put"] = json!("echo.publish");
    assert_eq!(
        with(twice, json!(["project"])),
        [
            "shares[0].blob_put: one command does not both send a stream's files and pull, publish or settle it"
        ]
    );
}

#[test]
fn a_selection_or_a_count_is_refused_at_arrival_for_what_cannot_hold() {
    let with = |index: Value, reads: Value, after: bool| {
        let mut manifest = fixture();
        manifest["streams"] =
            json!([{ "id": "echo.items", "part": "echo", "label": "Items", "index": index }]);
        let command = &mut manifest["commands"][0];
        command["arguments"]["properties"]["project"] =
            json!({ "type": "string", "description": "The project." });
        command["arguments"]["properties"]["done"] =
            json!({ "type": "boolean", "description": "Done." });
        if after {
            command["arguments"]["properties"]["after"] =
                json!({ "type": "string", "description": "Where the last page ended." });
        }
        command["arguments"]["required"] = json!(["project"]);
        command["reads"] = reads;
        faults(manifest)
    };
    let index = json!([{ "name": "made", "at": "/made", "kind": "text" },
                       { "name": "done", "at": "/state/done", "kind": "boolean" }]);
    let page = json!({ "stream": "echo.items", "where": [{ "member": "made", "from": "text" }],
                       "order": { "by": "made", "descending": true }, "limit": 50 });
    let count = json!({ "stream": "echo.items", "count": "done" });
    assert_eq!(
        with(index.clone(), json!([page.clone(), count.clone()]), true),
        [""; 0]
    );
    assert_eq!(
        with(index.clone(), json!([page.clone()]), false),
        [
            "commands[0].arguments.properties.after: a command that selects takes a text argument after, which continues its pages"
        ]
    );
    let mut faulty = page.clone();
    faulty["limit"] = json!(1001);
    faulty["order"]["by"] = json!("nowhere");
    faulty["where"] = json!([
        { "member": "made", "from": "done" },
        { "member": "done", "has": "text" },
        { "member": "made", "is": "text", "to": "text" },
        { "member": "gone", "is": "text" },
        { "member": "made", "is": "absent" } ]);
    assert_eq!(
        with(index.clone(), json!([faulty]), true),
        [
            "commands[0].reads[0].limit: a page holds 1 to 1,000 documents",
            "commands[0].reads[0].order.by: nowhere is not a member echo.items indexes",
            "commands[0].reads[0].where[0]: the argument done does not fit the text member made",
            "commands[0].reads[0].where[1]: the argument text does not fit the boolean member done",
            "commands[0].reads[0].where[2]: a condition has exactly one of is, is_not, from, to, has, in and contains",
            "commands[0].reads[0].where[3].member: gone is not a member echo.items indexes",
            "commands[0].reads[0].where[4]: absent is not an argument of the command",
        ]
    );
    assert_eq!(
        with(index.clone(), json!([page.clone(), page.clone()]), true),
        ["commands[0].reads[1]: echo.items is listed twice"]
    );
    let bad_index = json!([
        { "name": "Made", "at": "made", "kind": "date" },
        { "name": "x", "at": "/a\"b", "kind": "text" },
        { "name": "x", "at": "/x", "kind": "text" },
        { "name": "c", "at": "/c", "kind": "text" }, { "name": "d", "at": "/d", "kind": "text" },
        { "name": "e", "at": "/e", "kind": "text" }, { "name": "f", "at": "/f", "kind": "text" },
        { "name": "g", "at": "/g", "kind": "text" }, { "name": "h", "at": "/h", "kind": "text" },
        { "name": "i", "at": "/i", "kind": "text" }, { "name": "j", "at": "/j", "kind": "text" },
        { "name": "k", "at": "/k", "kind": "text" }, { "name": "l", "at": "/l", "kind": "text" },
        { "name": "m", "at": "/m", "kind": "text" }, { "name": "n", "at": "/n", "kind": "text" },
        { "name": "o", "at": "/o", "kind": "text" }, { "name": "p", "at": "/p", "kind": "text" } ]);
    let found = with(bad_index, json!(["echo.items"]), true);
    for expected in [
        "streams[0].index: a stream indexes at most 16 members",
        "streams[0].index[0].name: a member's name is [a-z][a-z0-9_]*",
        "streams[0].index[0].at: a member is at a JSON Pointer, with no double quote or control character",
        "streams[0].index[0].kind: a member's kind is text, number or boolean",
        "streams[0].index[1].at: a member is at a JSON Pointer, with no double quote or control character",
        "streams[0].index[2].name: x is indexed twice",
    ] {
        assert!(
            found.contains(&expected.to_owned()),
            "{expected}: {found:?}"
        );
    }
}

#[test]
fn the_deployments_own_streams_are_used_outside_any_project_and_published_by_a_share_with_no_pull()
{
    let nothing = json!({ "type": "object", "properties": {} });
    let command = |id: &str, arguments: &Value, writes: Value| {
        let mut command = fixture()["commands"][0].clone();
        command["id"] = json!(id);
        command["arguments"] = arguments.clone();
        if writes != json!([]) {
            command["writes"] = writes;
        }
        command
    };
    let manifest = || {
        let mut manifest = fixture();
        manifest["streams"] = json!([
            { "id": "echo.sent", "part": "echo", "label": "Sent", "scope": "deployment" },
            { "id": "echo.items", "part": "echo", "label": "Items", "scope": "project" } ]);
        manifest["commands"] = json!([
            command("echo.send", &nothing, json!(["echo.sent"])),
            command("echo.publish", &nothing, json!([])),
            command("echo.settle", &nothing, json!([])),
        ]);
        manifest["shares"] = json!([{ "stream": "other.reports", "publish": "echo.publish", "settle": "echo.settle" }]);
        manifest
    };
    assert_eq!(faults(manifest()), [""; 0]);

    let mut unknown = manifest();
    unknown["streams"][0]["scope"] = json!("everywhere");
    let found = faults(unknown);
    assert!(
        found.contains(
            &"streams[0].scope: everywhere is not a scope; a stream is held in a project or for the deployment"
                .to_owned()
        ),
        "{found:?}"
    );

    let outside = "commands[0].arguments: a command of the deployment's own streams is outside any project: it \
                   takes no project, has no project authority, and takes or gives no layers";
    let mut in_a_project = manifest();
    in_a_project["commands"][0]["arguments"] = json!({ "type": "object", "required": ["project"],
        "properties": { "project": { "type": "string", "description": "The project." } } });
    assert_eq!(faults(in_a_project), [outside]);
    let mut by_authority = manifest();
    by_authority["commands"][0]["authority"] = json!("project:echo:write");
    assert!(faults(by_authority).contains(&outside.to_owned()));

    let mut both = manifest();
    both["commands"][0]["writes"] = json!(["echo.sent", "echo.items"]);
    assert_eq!(
        faults(both),
        [
            "commands[0].writes: a command uses the deployment's own streams or a project's, never both"
        ]
    );

    let mut neither = manifest();
    neither["shares"] = json!([{ "stream": "other.reports" }]);
    assert_eq!(
        faults(neither),
        ["shares[0]: a share pulls its stream, publishes it, or both, gives it by key, or fetches the files of a stream another share's pull answers"]
    );

    let mut settles_a_project = manifest();
    settles_a_project["commands"][2]["arguments"] = json!({ "type": "object", "required": ["project"],
        "properties": { "project": { "type": "string", "description": "The project." } } });
    assert_eq!(
        faults(settles_a_project),
        [
            "shares[0].settle: a settle command of a share with no pull requires nothing: its stream is held \
          outside any project"
        ]
    );
}

#[test]
fn a_projects_command_may_read_what_the_deployment_shares_beside_its_project_never_write_it() {
    let project = json!({ "type": "string", "description": "The project." });
    let manifest = || {
        let mut manifest = fixture();
        manifest["streams"] = json!([
            { "id": "echo.library", "part": "echo", "label": "Library", "scope": "deployment" },
            { "id": "echo.used", "part": "echo", "label": "Used" } ]);
        let mut command = fixture()["commands"][0].clone();
        command["id"] = json!("echo.take");
        command["arguments"] = json!({ "type": "object", "required": ["project"],
            "properties": { "project": project.clone() } });
        command["effect"] = json!("write_local");
        command["reads"] = json!(["echo.library", "echo.used"]);
        command["writes"] = json!(["echo.used"]);
        manifest["commands"] = json!([command]);
        manifest
    };
    // Read beside the project, the project's own stream written: one command.
    assert_eq!(faults(manifest()), [""; 0]);
    // The control: writing what the deployment shares stays its own commands' to do.
    let mut writes = manifest();
    writes["commands"][0]["writes"] = json!(["echo.used", "echo.library"]);
    assert_eq!(
        faults(writes),
        [
            "commands[0].arguments: a command of the deployment's own streams is outside any project: it \
             takes no project, has no project authority, and takes or gives no layers",
            "commands[0].writes: a command uses the deployment's own streams or a project's, never both",
        ]
    );
    // Nor is one of its documents taken beside a project.
    let mut document = manifest();
    document["commands"][0]["arguments"]["properties"]["thing"] =
        json!({ "type": "document", "stream": "echo.library", "description": "The thing." });
    let found = faults(document);
    assert!(
        found.iter().any(|fault| fault.contains("never both")),
        "{found:?}"
    );
}

#[test]
fn a_projects_command_may_use_what_is_held_on_the_device_outside_any_project() {
    let in_a_project = json!({ "type": "object", "required": ["project", "copy"],
        "properties": { "project": { "type": "string", "description": "The project." },
                        "copy": { "type": "document", "stream": "echo.copies", "bytes": true,
                                  "description": "The working copy." } } });
    let manifest = |device: bool| {
        let mut manifest = fixture();
        manifest["streams"] = json!([
            { "id": "echo.copies", "part": "echo", "label": "Copies", "scope": "deployment",
              "device": device, "blobs": true },
            { "id": "echo.items", "part": "echo", "label": "Items" } ]);
        let mut command = fixture()["commands"][0].clone();
        command["id"] = json!("echo.draw");
        command["arguments"] = in_a_project.clone();
        command["effect"] = json!("write_local");
        command["reads"] = json!(["echo.items"]);
        command["writes"] = json!(["echo.copies", "echo.items"]);
        command["gives_layers"] = json!(true);
        manifest["commands"] = json!([command]);
        manifest
    };
    // Held on the device: beside a project's streams and layers, in one command.
    assert_eq!(faults(manifest(true)), [""; 0]);
    // The control: a stream of the deployment's that is shared never stands
    // beside a project, in the words it was always refused in.
    assert_eq!(
        faults(manifest(false)),
        [
            "commands[0].arguments: a command of the deployment's own streams is outside any project: it \
             takes no project, has no project authority, and takes or gives no layers",
            "commands[0].writes: a command uses the deployment's own streams or a project's, never both",
        ]
    );
    // And without the project it names, a command of such a stream is still
    // outside any project: it gives no layers.
    let mut no_project = manifest(true);
    no_project["commands"][0]["arguments"] = json!({ "type": "object", "required": ["copy"],
        "properties": { "copy": in_a_project["properties"]["copy"].clone() } });
    let found = faults(no_project);
    assert!(
        found
            .iter()
            .any(|fault| fault.contains("takes or gives no layers")),
        "{found:?}"
    );
    // A project that may be left out is no project named.
    let mut optional = manifest(true);
    optional["commands"][0]["arguments"]["required"] = json!(["copy"]);
    let found = faults(optional);
    assert!(
        found.iter().any(|fault| fault.contains("never both")),
        "{found:?}"
    );
}

#[test]
fn a_file_or_document_argument_or_a_list_of_them_asks_for_bytes() {
    let mut manifest = fixture();
    manifest["commands"][0]["arguments"]["properties"]["photo"] =
        json!({ "type": "file", "description": "A photo.", "bytes": true });
    assert_eq!(faults(manifest.clone()), [""; 0]);
    manifest["commands"][0]["arguments"]["properties"]["photo"] =
        json!({ "type": "array", "items": { "type": "file" }, "description": "Pictures.", "bytes": true });
    assert!(faults(manifest.clone()).is_empty());
    manifest["commands"][0]["arguments"]["properties"]["photo"]["items"]["type"] = json!("string");
    let found = faults(manifest);
    assert!(
        found.contains(
            &"commands[0].arguments.properties.photo.bytes: only files or documents can ask for their bytes"
                .to_owned()
        ),
        "{found:?}"
    );
}

#[test]
fn a_stream_is_counted_several_ways_under_names_and_an_array_names_several_documents() {
    let with = |reads: Value, keys: Value| {
        let mut manifest = fixture();
        manifest["streams"] = json!([{ "id": "echo.items", "part": "echo", "label": "Items",
            "index": [{ "name": "made", "at": "/made", "kind": "text" },
                      { "name": "done", "at": "/done", "kind": "boolean" }] }]);
        let command = &mut manifest["commands"][0];
        command["arguments"]["properties"]["project"] =
            json!({ "type": "string", "description": "The project." });
        command["arguments"]["properties"]["keys"] = keys;
        command["arguments"]["required"] = json!(["project"]);
        command["reads"] = reads;
        faults(manifest)
    };
    let keys = json!({ "type": "array", "items": { "type": "document" }, "stream": "echo.items",
                       "description": "The items." });
    let count = |name: Option<&str>| {
        let mut count = json!({ "stream": "echo.items", "count": "done" });
        if let Some(name) = name {
            count["name"] = json!(name);
        }
        count
    };
    let page = json!({ "stream": "echo.items", "order": { "by": "made" }, "limit": 50 });
    assert_eq!(
        with(json!([count(None), count(Some("by_done"))]), keys.clone()),
        [""; 0]
    );
    assert_eq!(
        with(json!([page, count(None), count(None)]), keys.clone()),
        [
            "commands[0].arguments.properties.after: a command that selects takes a text argument after, which continues its pages",
            "commands[0].reads[2]: echo.items is counted twice: give each count of a stream its own name"
        ]
    );
    let found = with(json!([count(Some("By done"))]), keys.clone());
    assert_eq!(
        found,
        ["commands[0].reads[0].name: a count's name is [a-z][a-z0-9_]*"]
    );
    // An array of documents names its stream, one of the plugin's own, and
    // has no default; only such an array, or a document, names a stream.
    let mut without = keys.clone();
    without.as_object_mut().unwrap().remove("stream");
    let mut defaulted = keys.clone();
    defaulted["default"] = json!(["a"]);
    let mut strings = keys.clone();
    strings["items"] = json!({ "type": "string" });
    for (keys, expected) in [
        (
            without,
            "commands[0].arguments.properties.keys.stream: a document argument names the stream it is a key of",
        ),
        (
            defaulted,
            "commands[0].arguments.properties.keys.default: a document argument has no default",
        ),
        (
            strings,
            "commands[0].arguments.properties.keys.stream: only a document argument, or an array of them, names a stream",
        ),
    ] {
        assert_eq!(with(json!([count(None)]), keys), [expected]);
    }
}

#[test]
fn a_question_is_asked_only_by_a_command_that_requires_confirmation_and_each_part_is_a_line() {
    let question = json!({ "title": { "en": "Delete entry?", "fr": "Supprimer l’entrée ?" },
        "detail": "It goes for good.", "yes": "Delete", "no": "Keep" });
    let mut manifest = fixture();
    manifest["commands"][0]["question"] = question.clone();
    manifest["commands"][0]["confirmation"] = json!("none");
    assert_eq!(
        faults(manifest.clone()),
        ["commands[0].question: a question is asked only by a command that requires confirmation"]
    );
    manifest["commands"][0]["confirmation"] = json!("required");
    assert_eq!(faults(manifest.clone()), [""; 0]);
    manifest["commands"][0]["question"]["yes"] = json!({ "en": "Delete", "fr": "Sup\nprimer" });
    manifest["commands"][0]["question"]["no"] = json!("");
    assert_eq!(
        faults(manifest),
        [
            "commands[0].question.no: it is empty",
            "commands[0].question.yes.fr: it must be one line"
        ]
    );
}

#[test]
fn a_pull_command_that_takes_no_project_pulls_a_stream_held_outside_any_project() {
    // Its arguments: with or without a project member, requiring what is given.
    let command = |id: &str, project: bool, required: Value| {
        let mut command = fixture()["commands"][0].clone();
        command["id"] = json!(id);
        let mut properties = json!({ "since": { "type": "string", "description": "Since when." } });
        if project {
            properties["project"] = json!({ "type": "string", "description": "The project." });
        }
        command["arguments"] =
            json!({ "type": "object", "required": required, "properties": properties });
        command
    };
    let with = |commands: Value, share: Value| {
        let mut manifest = fixture();
        manifest["commands"] = commands;
        manifest["shares"] = json!([share]);
        faults(manifest)
    };
    let pulled = json!({ "stream": "other.offers", "pull": "echo.pull" });
    // Called with nothing, it requires nothing.
    assert_eq!(
        with(
            json!([command("echo.pull", false, json!([]))]),
            pulled.clone()
        ),
        [""; 0]
    );
    assert_eq!(
        with(
            json!([command("echo.pull", false, json!(["since"]))]),
            pulled.clone()
        ),
        [
            "shares[0].pull: a pull command of a share whose pull takes no project requires nothing: its stream is held outside any project"
        ]
    );
    // The control: one that takes a project is a project's, and requires nothing else.
    assert_eq!(
        with(
            json!([command("echo.pull", true, json!(["project", "since"]))]),
            pulled.clone()
        ),
        ["shares[0].pull: a pull command takes a string project and requires nothing else"]
    );
    // Its other commands are called with nothing too.
    let both = json!({ "stream": "other.offers", "pull": "echo.pull", "publish": "echo.publish",
                       "settle": "echo.settle" });
    let commands = |settle_requires: Value| {
        json!([
            command("echo.pull", false, json!([])),
            command("echo.publish", false, json!([])),
            command("echo.settle", true, settle_requires),
        ])
    };
    assert_eq!(with(commands(json!([])), both.clone()), [""; 0]);
    assert_eq!(
        with(commands(json!(["project"])), both),
        [
            "shares[0].settle: a settle command of a share whose pull takes no project requires nothing: its stream is held outside any project"
        ]
    );
}

/// A plugin with one tab, one group and one item that drops a menu.
fn with_a_menu(item: Value, effect: &str) -> Value {
    json!({ "plugin": "alpha", "namespaces": ["alpha"],
        "commands": [
            { "id": "alpha.menu", "summary": "S.", "purpose": "P.",
              "arguments": { "type": "object", "properties": {
                  "menu": { "type": "string", "description": "Which menu." } } },
              "output": "O.", "effect": effect, "confirmation": "none", "authority": "none" },
            { "id": "alpha.run", "summary": "S.", "purpose": "P.",
              "arguments": { "type": "object", "properties": {} },
              "output": "O.", "effect": "read", "confirmation": "none", "authority": "none" } ],
        "ribbon": {
            "tabs": [ { "id": "alpha.tab", "label": "A", "order": 20 } ],
            "groups": [ { "id": "alpha.tools", "tab": "alpha.tab", "label": "G", "order": 1 } ],
            "items": [ item ] } })
}

#[test]
fn an_item_drops_the_menu_of_a_read_command_of_its_own_plugin_and_then_needs_no_invocation() {
    let item = |more: Value| {
        let mut item = json!({ "id": "alpha.scale", "group": "alpha.tools", "label": "Scale bar",
                               "icon": "ruler", "order": 1 });
        for (name, value) in more.as_object().unwrap() {
            item[name] = value.clone();
        }
        item
    };
    let menu = json!({ "command": "alpha.menu", "args": { "menu": "scale" } });
    // Alone, beside an invocation, and beside a view it opens.
    for more in [
        json!({ "menu": menu }),
        json!({ "menu": menu, "invocation": { "command": "alpha.run" } }),
        json!({ "menu": menu, "opens": "alpha.sheet" }),
    ] {
        assert_eq!(
            faults(with_a_menu(item(more.clone()), "read")),
            [""; 0],
            "{more}"
        );
    }
    // The control: with nothing to do at all, the item is refused as before.
    assert_eq!(
        faults(with_a_menu(item(json!({})), "read")),
        [
            "ribbon.items[0]: an item has an invocation of a command or opens a view, exactly one of \
          the two, or neither when it drops a menu"
        ]
    );
    // Opening a menu changes nothing: its command reads.
    let refused = "ribbon.items[0].menu: an item's menu is an invocation of a read command of this \
                   plugin, with arguments that command takes and no confirmation";
    assert_eq!(
        faults(with_a_menu(item(json!({ "menu": menu })), "write_local")),
        [refused]
    );
    // A command of another plugin, an argument the command does not take, a
    // confirmation: each refused.
    for menu in [
        json!({ "command": "beta.menu" }),
        json!({ "command": "alpha.menu", "args": { "other": 1 } }),
        json!({ "command": "alpha.menu", "confirm": true }),
    ] {
        assert_eq!(
            faults(with_a_menu(item(json!({ "menu": menu })), "read")),
            [refused],
            "{menu}"
        );
    }
    // Only an item that invokes a command asks for arguments.
    assert_eq!(
        faults(with_a_menu(
            item(json!({ "menu": menu, "ask": true })),
            "read"
        )),
        ["ribbon.items[0].ask: only an item that invokes a command asks for its arguments"]
    );
}

/// A plugin with a ribbon item whose state is `alpha.state`, taking `properties`.
fn with_a_state(properties: Value) -> Value {
    json!({ "plugin": "alpha", "namespaces": ["alpha"],
        "streams": [ { "id": "alpha.choices", "part": "alpha", "label": "Choices", "device": true } ],
        "commands": [
            { "id": "alpha.state", "summary": "S.", "purpose": "P.",
              "arguments": { "type": "object", "properties": properties, "required": ["project"] },
              "output": "O.", "effect": "read", "confirmation": "none", "authority": "none",
              "reads": ["alpha.choices"] },
            { "id": "alpha.run", "summary": "S.", "purpose": "P.",
              "arguments": { "type": "object", "properties": {} },
              "output": "O.", "effect": "read", "confirmation": "none", "authority": "none" } ],
        "ribbon": {
            "tabs": [ { "id": "alpha.tab", "label": "A", "order": 20 } ],
            "groups": [ { "id": "alpha.tools", "tab": "alpha.tab", "label": "G", "order": 1 } ],
            "items": [ { "id": "alpha.go", "group": "alpha.tools", "label": "Go", "icon": "play", "order": 1,
                "invocation": { "command": "alpha.run" }, "state": "alpha.state" } ] } })
}

#[test]
fn a_state_takes_besides_the_project_what_the_core_fills_from_the_plugins_own_documents() {
    let project = json!({ "type": "string", "description": "The project." });
    let filled = json!({ "type": "string", "description": "The thing picked.",
        "filled_from": { "stream": "alpha.choices", "key": "picked", "at": "/thing" } });
    assert_eq!(faults(with_a_state(json!({ "project": project, "picked": filled }))), [""; 0]);
    // Control: an argument a person would have to give is refused, as before.
    let given = json!({ "type": "string", "description": "Something asked." });
    assert_eq!(
        faults(with_a_state(json!({ "project": project, "asked": given }))),
        ["ribbon.items[0].state: an item's state is a read command of this plugin whose only arguments are \
          project, an optional selection, an optional subject and what filled_from fills"]
    );
    // The thing a lent copy acts on, optional: taken; required: refused.
    let subject = json!({ "type": "object", "description": "The selected thing." });
    assert_eq!(faults(with_a_state(json!({ "project": project, "subject": subject }))), [""; 0]);
    let mut required = with_a_state(json!({ "project": project, "subject": subject }));
    required["commands"][0]["arguments"]["required"] = json!(["project", "subject"]);
    assert_eq!(faults(required).len(), 1);
}

#[test]
fn a_plugin_lends_one_of_its_own_views_to_draw_the_properties_of_any_kind() {
    let lending = |lends: Value| {
        let mut manifest = fixture();
        let namespace = manifest["namespaces"][0].as_str().unwrap().to_owned();
        manifest["views"] = json!([{ "id": format!("{namespace}.properties"), "region": "right",
            "label": { "en": "Properties", "fr": "Propriétés" }, "order": 10 }]);
        manifest["lends"] = lends.as_array().unwrap().iter().map(|lend| {
            let mut lend = lend.clone();
            if lend["part"] == "own" {
                lend["part"] = json!(format!("{namespace}.properties"));
            }
            lend
        }).collect();
        faults(manifest)
    };
    // Its own view, lent to the Properties of a thing's pane: taken.
    assert_eq!(lending(json!([{ "pane": "properties", "part": "own" }])), [""; 0]);
    // Another plugin's view, a place of the frame's that takes none, or the same place twice: refused.
    assert_eq!(lending(json!([{ "pane": "properties", "part": "other.properties" }])),
        ["lends[0].part: a lent part is one of the plugin's own views"]);
    assert_eq!(lending(json!([{ "pane": "dock", "part": "own" }])),
        ["lends[0].pane: a plugin lends one view to each of properties and table, once"]);
    assert_eq!(lending(json!([{ "pane": "properties", "part": "own" }, { "pane": "properties", "part": "own" }])),
        ["lends[1].pane: a plugin lends one view to each of properties and table, once"]);
}

#[test]
fn a_plugin_lends_one_view_to_draw_the_table_of_any_kind_whose_rows_are_one() {
    // The door's own example keeps no kind inside another: a jar of slips is added to it.
    let with_slips = |table: Option<Value>, lends: Value| {
        let mut manifest = fixture();
        let namespace = manifest["namespaces"][0].as_str().unwrap().to_owned();
        let (list, rows, write) = (manifest["commands"][0].clone(), manifest["commands"][0].clone(), manifest["commands"][0].clone());
        let named = |mut command: Value, id: &str, effect: &str| {
            command["id"] = json!(format!("{namespace}.{id}"));
            command["effect"] = json!(effect);
            command["arguments"]["properties"]["jar"] = json!({ "type": "string", "description": "The jar." });
            command
        };
        let commands = manifest["commands"].as_array_mut().unwrap();
        commands.push(named(list, "slips", "read"));
        commands.push(named(rows, "slip_rows", "read"));
        commands.push(named(write, "slip_put", "write_local"));
        let words = |en: &str, fr: &str| json!({ "en": en, "fr": fr });
        let jar = json!({ "kind": format!("{namespace}.jar"), "label": words("Jar", "Bocal"), "plural": words("Jars", "Bocaux"),
            "list": format!("{namespace}.slips") });
        let mut slip = json!({ "kind": format!("{namespace}.slip"), "label": words("Slip", "Fiche"), "plural": words("Slips", "Fiches"),
            "within": [format!("{namespace}.jar")], "list": format!("{namespace}.slips") });
        if let Some(mut table) = table {
            if let Some(command) = table["command"].as_str().map(str::to_owned) {
                table["command"] = json!(format!("{namespace}.{command}"));
            }
            slip["table"] = table;
        }
        manifest["things"] = json!([jar, slip]);
        manifest["views"] = json!([{ "id": format!("{namespace}.table"), "region": "cover",
            "label": words("Table", "Table"), "order": 10 }]);
        manifest["lends"] = lends.as_array().unwrap().iter().map(|lend| {
            let mut lend = lend.clone();
            if lend["part"] == "own" {
                lend["part"] = json!(format!("{namespace}.table"));
            }
            lend
        }).collect();
        (faults(manifest), namespace)
    };
    // Control: the jar and its slips alone are taken, so what follows is the table's.
    assert_eq!(with_slips(None, json!([])).0, [""; 0]);
    // A kind listed inside another says the read that answers its rows as a table, and the
    // argument taking the thing they are listed in; a view is lent to tables beside Properties.
    let table = json!({ "command": "slip_rows", "argument": "jar" });
    assert_eq!(with_slips(Some(table.clone()), json!([{ "pane": "table", "part": "own" }])).0, [""; 0]);
    // A command that changes something, an argument it does not take, or another plugin's: refused.
    let refused = "things[1].table: a kind's table is one of the plugin's own reads and names the argument that takes the thing its rows are listed in";
    assert_eq!(with_slips(Some(json!({ "command": "slip_put", "argument": "jar" })), json!([])).0, [refused]);
    assert_eq!(with_slips(Some(json!({ "command": "slip_rows", "argument": "bin" })), json!([])).0, [refused]);
    let (other, _) = with_slips(Some(json!({ "argument": "jar" })), json!([]));
    assert_eq!(other, [refused]);
    // The same place lent twice is refused, as for Properties.
    assert_eq!(with_slips(None, json!([{ "pane": "table", "part": "own" }, { "pane": "table", "part": "own" }])).0,
        ["lends[1].pane: a plugin lends one view to each of properties and table, once"]);
}

#[test]
fn a_table_is_only_of_a_kind_listed_inside_another() {
    // A kind at home in a section has no thing its rows are listed in: its table is refused.
    let mut manifest = fixture();
    let namespace = manifest["namespaces"][0].as_str().unwrap().to_owned();
    let list = manifest["commands"][0]["id"].as_str().unwrap().to_owned();
    let argument = manifest["commands"][0]["arguments"]["properties"].as_object().unwrap().keys().next().unwrap().clone();
    manifest["things"] = json!([{ "kind": format!("{namespace}.jar"), "label": { "en": "Jar", "fr": "Bocal" },
        "plural": { "en": "Jars", "fr": "Bocaux" }, "list": list, "table": { "command": list, "argument": argument } }]);
    assert_eq!(faults(manifest), ["things[0].table: only a kind listed inside another (within) answers its rows as a table"]);
}

/// What a kind's table read takes beside its window is the kind's to say (`takes`), so the view
/// that draws tables hands it only what it knows: the extent in sight (`within`) and only the rows
/// that hold a photo (`photos`), each an argument of that read.
#[test]
fn what_a_kind_s_table_read_takes_is_within_or_photos_each_an_argument_of_that_read() {
    let with_takes = |takes: Value, arguments: &[&str]| {
        let mut manifest = fixture();
        let namespace = manifest["namespaces"][0].as_str().unwrap().to_owned();
        let named = |mut command: Value, id: &str, more: &[&str]| {
            command["id"] = json!(format!("{namespace}.{id}"));
            command["effect"] = json!("read");
            for name in ["jar"].iter().chain(more) {
                command["arguments"]["properties"][*name] = json!({ "type": "string", "description": "The jar." });
            }
            command
        };
        let (list, rows) = (manifest["commands"][0].clone(), manifest["commands"][0].clone());
        let commands = manifest["commands"].as_array_mut().unwrap();
        commands.push(named(list, "slips", &[]));
        commands.push(named(rows, "slip_rows", arguments));
        let words = |en: &str, fr: &str| json!({ "en": en, "fr": fr });
        manifest["things"] = json!([
            { "kind": format!("{namespace}.jar"), "label": words("Jar", "Bocal"), "plural": words("Jars", "Bocaux"),
                "list": format!("{namespace}.slips") },
            { "kind": format!("{namespace}.slip"), "label": words("Slip", "Fiche"), "plural": words("Slips", "Fiches"),
                "within": [format!("{namespace}.jar")], "list": format!("{namespace}.slips"),
                "table": { "command": format!("{namespace}.slip_rows"), "argument": "jar", "takes": takes } }]);
        faults(manifest)
    };
    // Control: a table that says nothing more, and one whose read takes both.
    assert_eq!(with_takes(json!([]), &[]), [""; 0]);
    assert_eq!(with_takes(json!(["within", "photos"]), &["within", "photos"]), [""; 0]);
    // One the read does not take, and one that is neither: refused.
    let refused = "things[1].table: what a kind's table read takes beside its window is `within` or `photos`, each an argument of that read";
    assert_eq!(with_takes(json!(["within"]), &[]), [refused]);
    assert_eq!(with_takes(json!(["sorted"]), &["sorted"]), [refused]);
}

#[test]
fn a_part_of_a_kind_s_pane_may_be_drawn_by_one_of_the_plugin_s_own_views() {
    let drawing = |pane: Value| {
        let mut manifest = fixture();
        let namespace = manifest["namespaces"][0].as_str().unwrap().to_owned();
        let list = manifest["commands"][0]["id"].clone();
        manifest["views"] = json!([{ "id": format!("{namespace}.page"), "region": "cover",
            "label": { "en": "As filled", "fr": "Comme rempli" }, "order": 10 }]);
        let pane = serde_json::to_string(&pane).unwrap().replace("own", &format!("{namespace}.page"));
        manifest["things"] = json!([{ "kind": format!("{namespace}.form"), "label": { "en": "Form", "fr": "Formulaire" },
            "plural": { "en": "Forms", "fr": "Formulaires" }, "list": list,
            "pane": serde_json::from_str::<Value>(&pane).unwrap() }]);
        faults(manifest)
    };
    // Its own view draws the thing as it is seen: taken, with no read of its own.
    assert_eq!(drawing(json!({ "preview": { "view": "own" } })), [""; 0]);
    // The controls: another plugin's view, or a part with neither a read nor a view, is refused.
    let refused = "things[0].pane.preview: a part of the pane is preview, properties, glance, facts, versions, made, \
                   attached, talk or history, answered by one of the plugin's own commands that names the argument \
                   taking the thing's id, or drawn by one of the plugin's own views";
    assert_eq!(drawing(json!({ "preview": { "view": "other.page" } })), [refused]);
    assert_eq!(drawing(json!({ "preview": {} })), [refused]);
}

#[test]
fn a_plugin_asks_for_a_native_build_by_saying_what_its_kernel_needs() {
    let needing = |needs: Value| {
        let mut manifest = fixture();
        manifest["needs"] = needs;
        manifest
    };
    // Processors asked: a native build; as many as the host grants, or at most some; memory and a scratch folder. A
    // member a core does not know is left aside, so a newer plugin still installs.
    for needs in [
        json!({ "processors": 0 }),
        json!({ "processors": 8, "memory": 4096, "scratch": true }),
        json!({ "processors": 2, "gpu": true }),
    ] {
        assert_eq!(faults(needing(needs.clone())), [""; 0], "{needs}");
    }
    // Beyond reason, or no memory at all: refused.
    assert_eq!(
        faults(needing(json!({ "processors": 5000 }))),
        ["needs.processors: 0 for as many as the host grants, else at most 1024"]
    );
    assert_eq!(
        faults(needing(json!({ "processors": 1, "memory": 0 }))),
        ["needs.memory: the most memory it may hold, in MiB, more than none"]
    );
}

#[test]
fn a_stream_held_for_the_deployment_names_its_prepare_its_own_write_with_no_project() {
    let nothing = json!({ "type": "object", "properties": {} });
    let manifest = |effect: &str, writes: Value| {
        let mut manifest = fixture();
        manifest["streams"] = json!([
            { "id": "echo.sent", "part": "echo", "label": "Sent", "scope": "deployment",
              "prepare": "echo.sum" },
            { "id": "echo.items", "part": "echo", "label": "Items", "scope": "project" } ]);
        let mut sum = fixture()["commands"][0].clone();
        sum["id"] = json!("echo.sum");
        sum["arguments"] = nothing.clone();
        sum["effect"] = json!(effect);
        sum["writes"] = writes;
        manifest["commands"] = json!([sum]);
        manifest
    };
    assert_eq!(faults(manifest("write_local", json!(["echo.sent"]))), [""; 0]);
    let refused = "streams[0].prepare: prepare names one of the plugin's own commands, write_local, taking \
                   no project and writing this stream, in a stream held for the deployment"
        .to_owned();
    // Control: a read, a write of another stream, a command not its own, a project's stream.
    assert!(faults(manifest("read", json!(["echo.sent"]))).contains(&refused));
    assert!(faults(manifest("write_local", json!(["echo.items"]))).contains(&refused));
    let mut elsewhere = manifest("write_local", json!(["echo.sent"]));
    elsewhere["streams"][0]["prepare"] = json!("other.sum");
    assert!(faults(elsewhere).contains(&refused));
    let mut in_a_project = manifest("write_local", json!(["echo.sent"]));
    in_a_project["streams"][0]["scope"] = json!("project");
    assert!(faults(in_a_project).contains(&refused));
}

#[test]
fn a_shared_streams_selection_names_a_document_of_its_own_device_stream() {
    let manifest = || {
        let mut manifest = fixture();
        manifest["streams"] = json!([
            { "id": "echo.items", "part": "echo", "label": "Items",
              "selection": { "stream": "echo.choices", "key": "area" } },
            { "id": "echo.choices", "part": "echo", "label": "Choices", "device": true } ]);
        manifest
    };
    assert_eq!(faults(manifest()), [""; 0]);
    let refused = "streams[0].selection: selection names a document of one of the plugin's own streams held \
                   on the device, in a shared stream held in each project"
        .to_owned();
    // Controls: a stream not held on the device, one not declared, no key, the stream itself held
    // on the device.
    let mut shared = manifest();
    shared["streams"][1]["device"] = json!(false);
    assert!(faults(shared).contains(&refused));
    let mut elsewhere = manifest();
    elsewhere["streams"][0]["selection"]["stream"] = json!("other.choices");
    assert!(faults(elsewhere).contains(&refused));
    let mut keyless = manifest();
    keyless["streams"][0]["selection"]["key"] = json!("");
    assert!(faults(keyless).contains(&refused));
    let mut own = manifest();
    own["streams"][0]["device"] = json!(true);
    assert!(faults(own).contains(&refused));
}

#[test]
fn a_shared_streams_pulled_names_its_own_command_taking_the_project() {
    let manifest = |takes_project: bool| {
        let mut manifest = fixture();
        manifest["streams"] = json!([
            { "id": "echo.items", "part": "echo", "label": "Items", "pulled": "echo.refresh" } ]);
        let mut refresh = fixture()["commands"][0].clone();
        refresh["id"] = json!("echo.refresh");
        refresh["arguments"] = match takes_project {
            true => json!({ "type": "object", "required": ["project"],
                "properties": { "project": { "type": "string", "description": "The project." } } }),
            false => json!({ "type": "object", "properties": {} }),
        };
        manifest["commands"] = json!([refresh]);
        manifest
    };
    assert_eq!(faults(manifest(true)), [""; 0]);
    let refused =
        "streams[0].pulled: pulled names one of the plugin's own commands, taking project, in a \
                   shared stream held in each project"
            .to_owned();
    // Controls: a command taking no project, one not its own, a stream of the device, one held for
    // the deployment.
    assert!(faults(manifest(false)).contains(&refused));
    let mut elsewhere = manifest(true);
    elsewhere["streams"][0]["pulled"] = json!("other.refresh");
    assert!(faults(elsewhere).contains(&refused));
    let mut own = manifest(true);
    own["streams"][0]["device"] = json!(true);
    assert!(faults(own).contains(&refused));
    let mut outside = manifest(true);
    outside["streams"][0]["scope"] = json!("deployment");
    assert!(faults(outside).contains(&refused));
}

#[test]
fn a_count_per_day_counts_a_text_member_and_no_other_grouping_is_known() {
    let with = |count: Value| {
        let mut manifest = fixture();
        manifest["streams"] = json!([{ "id": "echo.items", "part": "echo", "label": "Items",
            "index": [{ "name": "made", "at": "/made", "kind": "text" },
                      { "name": "n", "at": "/n", "kind": "number" }] }]);
        let command = &mut manifest["commands"][0];
        command["arguments"]["properties"]["project"] =
            json!({ "type": "string", "description": "The project." });
        command["arguments"]["required"] = json!(["project"]);
        command["reads"] = json!([count]);
        faults(manifest)
    };
    let per = |member: &str, per: &str| json!({ "stream": "echo.items", "count": member, "per": per });
    assert_eq!(with(per("made", "day")), [""; 0]);
    assert_eq!(
        with(per("made", "week")),
        ["commands[0].reads[0].per: a count is grouped per one of day"]
    );
    assert_eq!(
        with(per("n", "day")),
        ["commands[0].reads[0].per: a count per day counts a text member (a timestamp)"]
    );
}

/// A stream kept by layer (a plugin's look of each layer) is read one layer at a time: a
/// condition binds a `layer` argument, the layer's id, to a text member, so a command about one
/// layer never reads the stream whole. A layer against a member that is no text is refused.
#[test]
fn a_layer_argument_binds_a_text_member_and_nothing_else() {
    let with = |member: &str| {
        let mut manifest = fixture();
        manifest["streams"] = json!([{ "id": "echo.items", "part": "echo", "label": "Items",
            "index": [{ "name": "layer", "at": "/layer", "kind": "text" },
                      { "name": "done", "at": "/done", "kind": "boolean" }] }]);
        let command = &mut manifest["commands"][0];
        command["arguments"]["properties"]["project"] =
            json!({ "type": "string", "description": "The project." });
        command["arguments"]["properties"]["layer"] =
            json!({ "type": "layer", "description": "A layer." });
        command["arguments"]["required"] = json!(["project"]);
        command["reads"] = json!([{ "stream": "echo.items",
            "where": [{ "member": member, "is": "layer" }], "limit": 1 }]);
        command["arguments"]["properties"]["after"] =
            json!({ "type": "string", "description": "Where the last page ended." });
        faults(manifest)
    };
    assert_eq!(with("layer"), [""; 0]);
    assert_eq!(
        with("done"),
        ["commands[0].reads[0].where[0]: the argument layer does not fit the boolean member done"]
    );
}

/// A group of any tab may be an area's (it is shown while that area is chosen, as a group of
/// Design is; views.md, "An area beside Design"); what it names is an item's id.
#[test]
fn a_group_of_any_tab_may_be_an_areas() {
    let with_area = |tab: &str, area: &str| {
        json!({ "plugin": "alpha", "namespaces": ["alpha"],
            "commands": [
                { "id": "alpha.run", "summary": "S.", "purpose": "P.",
                  "arguments": { "type": "object", "properties": {} },
                  "output": "O.", "effect": "read", "confirmation": "none", "authority": "none" } ],
            "ribbon": {
                "groups": [ { "id": "alpha.tools", "tab": tab, "label": "G", "order": 1, "area": area } ],
                "items": [ { "id": "alpha.run.go", "group": "alpha.tools", "label": "Run", "icon": "play", "order": 1,
                             "invocation": { "command": "alpha.run" } } ] } })
    };
    assert_eq!(faults(with_area("frame.design", "alpha.area")), [""; 0]);
    assert_eq!(faults(with_area("beta.tab", "alpha.area")), [""; 0], "a tab another plugin owns");
    assert_eq!(
        faults(with_area("beta.tab", "area")),
        ["ribbon.groups[0].area: an area is an item's id, two or more segments joined by '.'"]
    );
}

#[test]
fn a_plugin_offers_something_on_a_person_s_row_by_its_own_command_or_view() {
    let offering = |persons: Value| {
        let mut manifest = fixture();
        manifest["views"] = json!([{ "id": "echo.page", "region": "cover",
            "label": { "en": "Echo", "fr": "Écho" }, "order": 10 }]);
        manifest["persons"] = persons;
        faults(manifest)
    };
    let words = json!({ "en": "Say hello", "fr": "Dire bonjour" });
    // Its own command taking the person's address, or its own view opened with the person: taken.
    assert_eq!(offering(json!([{ "id": "hello", "label": words, "icon": "chat",
        "invocation": { "command": "echo.say" }, "email": "text" }])), [""; 0]);
    assert_eq!(offering(json!([{ "id": "page", "label": words, "opens": "echo.page",
        "with": { "compose": true }, "email": "to_email", "name": "to_name", "state": "echo.say" }])), [""; 0]);
    // Controls: a command that does not take the address, another plugin's view, both or neither,
    // a subject beside an invocation, a state that is not its own read, too many: each refused in words.
    assert_eq!(offering(json!([{ "id": "hello", "label": words, "invocation": { "command": "echo.say" }, "email": "to" }])),
        ["persons[0].invocation: an offer on a person's row invokes one of the plugin's own commands, which takes the person's address (and name) under the arguments named, never confirming by itself"]);
    assert_eq!(offering(json!([{ "id": "page", "label": words, "opens": "other.page", "email": "to" }])),
        ["persons[0].opens: an offer on a person's row opens one of the plugin's own views"]);
    assert_eq!(offering(json!([{ "id": "both", "label": words, "opens": "echo.page",
        "invocation": { "command": "echo.say" }, "email": "text" }])),
        ["persons[0]: an offer on a person's row has an invocation of a command or opens a view, exactly one of the two"]);
    assert_eq!(offering(json!([{ "id": "hello", "label": words, "invocation": { "command": "echo.say" },
        "with": { "a": 1 }, "email": "text" }])),
        ["persons[0].with: a subject is given only beside opens, to the view it opens"]);
    assert_eq!(offering(json!([{ "id": "page", "label": words, "opens": "echo.page", "email": "to", "state": "echo.write" }])),
        ["persons[0].state: what greys an offer is one of the plugin's own read commands"]);
    let one = |id: &str| json!({ "id": id, "label": words, "opens": "echo.page", "email": "to" });
    assert_eq!(offering(json!([one("a"), one("b"), one("c"), one("d"), one("e")])),
        ["persons: a plugin offers at most 4 things on a person's row"]);
    assert_eq!(offering(json!([one("a"), one("a")])),
        ["persons[0].id: an offer's id is one segment, once in the plugin", "persons[1].id: an offer's id is one segment, once in the plugin"]);
}

#[test]
fn a_plugin_holds_a_conversation_asked_through_its_own_read_taking_text() {
    let holding = |conversations: Value| {
        let mut manifest = fixture();
        manifest["conversations"] = conversations;
        faults(manifest)
    };
    let words = json!({ "en": "Echo", "fr": "Écho" });
    assert_eq!(holding(json!([{ "id": "echo", "label": words, "icon": "sparkle", "ask": "echo.say" }])), [""; 0]);
    // Controls: an ask that is not its own read taking text, a bad icon, the same id twice, too many.
    assert_eq!(holding(json!([{ "id": "echo", "label": words, "icon": "sparkle", "ask": "other.say" }])),
        ["conversations[0].ask: a conversation asks one of the plugin's own read commands, which takes what the person types as text"]);
    assert_eq!(holding(json!([{ "id": "echo", "label": words, "icon": "Spark le", "ask": "echo.say" }])),
        ["conversations[0].icon: an icon is a token name: [a-z0-9][a-z0-9_-]*"]);
    let one = |id: &str| json!({ "id": id, "label": words, "icon": "sparkle", "ask": "echo.say" });
    assert_eq!(holding(json!([one("a"), one("a")])),
        ["conversations[0].id: a conversation's id is one segment, once in the plugin", "conversations[1].id: a conversation's id is one segment, once in the plugin"]);
    assert_eq!(holding(json!([one("a"), one("b"), one("c")])), ["conversations: a plugin holds at most 2 conversations"]);
    let mut manifest = fixture();
    manifest["commands"][0]["arguments"]["properties"] = json!({ "words": { "type": "string", "description": "W." } });
    manifest["conversations"] = json!([one("a")]);
    assert_eq!(faults(manifest).last().unwrap(), "conversations[0].ask: a conversation asks one of the plugin's own read commands, which takes what the person types as text");
}

#[test]
fn a_conversation_s_own_place_is_one_of_the_plugin_s_own_views() {
    let placed = |view: &str| {
        let mut manifest = fixture();
        manifest["views"] = json!([{ "id": "echo.page", "region": "cover", "label": { "en": "Echo", "fr": "Écho" }, "order": 10 }]);
        manifest["conversations"] = json!([{ "id": "echo", "label": { "en": "Echo", "fr": "Écho" }, "icon": "sparkle", "ask": "echo.say",
            "opens": { "view": view, "label": { "en": "Model", "fr": "Modèle" } } }]);
        faults(manifest)
    };
    assert_eq!(placed("echo.page"), [""; 0]);
    // Control: another plugin's view.
    assert_eq!(placed("other.page"), ["conversations[0].opens.view: a conversation's place is one of the plugin's own views"]);
}

#[test]
fn streams_and_shares_accept_priority_and_streams_check_conflict_hooks() {
    let mut manifest = fixture();
    manifest["commands"] = json!([
        {
            "id": "echo.pull",
            "summary": "Pull.",
            "purpose": "Pull.",
            "arguments": { "type": "object", "properties": { "project": { "type": "string", "description": "P." } } },
            "output": "{}",
            "effect": "read",
            "confirmation": "none",
            "authority": "signed_in"
        },
        {
            "id": "echo.compare",
            "summary": "Compare.",
            "purpose": "Compare.",
            "arguments": { "type": "object", "properties": { "project": { "type": "string", "description": "P." } } },
            "output": "{}",
            "effect": "read",
            "confirmation": "none",
            "authority": "none"
        },
        {
            "id": "echo.resolve",
            "summary": "Resolve.",
            "purpose": "Resolve.",
            "arguments": { "type": "object", "properties": { "project": { "type": "string", "description": "P." } } },
            "output": "{}",
            "effect": "write_local",
            "confirmation": "none",
            "authority": "none"
        }
    ]);
    manifest["streams"] = json!([
        {
            "id": "echo.config",
            "part": "echo",
            "label": "Config",
            "priority": "high"
        },
        {
            "id": "echo.models",
            "part": "echo",
            "label": "Models",
            "priority": "normal",
            "conflict": { "compare": "echo.compare", "resolve": "echo.resolve" }
        },
        {
            "id": "echo.exports",
            "part": "echo",
            "label": "Exports",
            "priority": "low"
        }
    ]);
    manifest["shares"] = json!([
        { "stream": "echo.config", "pull": "echo.pull", "priority": "high" },
        { "stream": "echo.exports", "pull": "echo.pull", "priority": "low" }
    ]);
    assert_eq!(faults(manifest.clone()), [""; 0]);

    // Controls: conflict on a device stream or naming a command the plugin does not declare is refused.
    let mut bad_device = manifest.clone();
    bad_device["streams"][1]["device"] = json!(true);
    let device_faults = faults(bad_device);
    assert!(
        device_faults.iter().any(|f| f.starts_with("streams[1].conflict.compare:")),
        "{device_faults:?}"
    );
    let mut bad_cmd = manifest;
    bad_cmd["streams"][1]["conflict"]["compare"] = json!("echo.missing");
    let cmd_faults = faults(bad_cmd);
    assert!(
        cmd_faults.iter().any(|f| f.starts_with("streams[1].conflict.compare:")),
        "{cmd_faults:?}"
    );
}

#[test]
fn model_payloads_requires_shared_project_non_low_blob_stream() {
    let mut manifest = json!({
        "plugin": "echo",
        "namespaces": ["echo"],
        "commands": []
    });
    manifest["streams"] = json!([
        {
            "id": "echo.models",
            "part": "echo",
            "label": "Models",
            "blobs": true,
            "model_payloads": true,
            "priority": "normal"
        },
        {
            "id": "echo.photos",
            "part": "echo",
            "label": "Photos",
            "blobs": true,
            "priority": "normal"
        }
    ]);
    assert_eq!(faults(manifest.clone()), [""; 0]);

    // Refusal controls: no blobs, device stream, deployment scope, or low priority.
    let mut no_blobs = manifest.clone();
    no_blobs["streams"][0]["blobs"] = json!(false);
    assert!(
        faults(no_blobs).iter().any(|f| f.starts_with("streams[0].model_payloads:")),
        "model_payloads without blobs: true must be refused"
    );

    let mut device = manifest.clone();
    device["streams"][0]["device"] = json!(true);
    assert!(
        faults(device).iter().any(|f| f.starts_with("streams[0].model_payloads:")),
        "model_payloads on device stream must be refused"
    );

    let mut low = manifest;
    low["streams"][0]["priority"] = json!("low");
    assert!(
        faults(low).iter().any(|f| f.starts_with("streams[0].model_payloads:")),
        "model_payloads with priority: low must be refused"
    );
}

#[test]
fn only_a_fetched_document_of_the_project_models_can_take_a_model() {
    let takes = |argument: Value| {
        let mut manifest = fixture();
        manifest["streams"] = json!([{ "id": "echo.items", "part": "echo", "label": "Items" }]);
        let command = &mut manifest["commands"][0];
        command["arguments"]["properties"]["project"] =
            json!({ "type": "string", "description": "The project." });
        command["arguments"]["properties"]["model"] = argument;
        command["arguments"]["required"] = json!(["project"]);
        faults(manifest)
            .into_iter()
            .filter(|fault| fault.contains(".takes"))
            .collect::<Vec<_>>()
    };
    let fault = "commands[0].arguments.properties.model.takes: only a document argument of model.heads, or a list of them, that asks for it to be fetched can take a model";
    let taken = json!({ "type": "document", "stream": "model.heads", "fetch": true, "takes": true,
                        "description": "The model." });
    assert_eq!(takes(taken.clone()), [""; 0]);
    let mut several = json!({ "type": "array", "items": { "type": "document" }, "stream": "model.heads",
                              "fetch": true, "takes": true, "description": "The models." });
    assert_eq!(takes(several.clone()), [""; 0]);
    // Not fetched, of another stream, or not a document: refused at install.
    let mut unfetched = taken.clone();
    unfetched.as_object_mut().unwrap().remove("fetch");
    let mut elsewhere = taken.clone();
    elsewhere["stream"] = json!("echo.items");
    several["items"] = json!({ "type": "string" });
    several.as_object_mut().unwrap().remove("stream");
    let text = json!({ "type": "string", "takes": true, "description": "A name." });
    for argument in [unfetched, elsewhere, several, text] {
        assert_eq!(takes(argument.clone()), [fault], "{argument}");
    }
}

/// Only a `model.heads` document argument (or array of them) may name a model `kind`, which
/// must be `<namespace>.<name>` and, when in the plugin's own namespace, one of its declared
/// `role: "model"` kinds.
#[test]
fn a_model_kind_belongs_only_to_a_model_heads_argument_and_matches_declared_own_kinds() {
    let check = |argument: Value| {
        let mut manifest = fixture();
        manifest["streams"] = json!([{ "id": "echo.items", "part": "echo", "label": "Items" }]);
        manifest["kinds"] = json!([
            {
                "id": "echo.note",
                "role": "model",
                "label": { "en": "Note", "fr": "Note" },
                "plural": { "en": "Notes", "fr": "Notes" },
                "content": [{ "name": "text", "content_types": ["text/plain"], "required": true }]
            },
            {
                "id": "echo.sheet",
                "role": "artifact",
                "label": { "en": "Sheet", "fr": "Feuille" },
                "plural": { "en": "Sheets", "fr": "Feuilles" },
                "content": [{ "name": "sheet", "content_types": ["application/pdf"], "required": true }],
                "from": ["echo.note"],
                "exporter": "echo.say",
                "slots": "named",
                "sync": "offline"
            }
        ]);
        let command = &mut manifest["commands"][0];
        command["arguments"]["properties"]["project"] =
            json!({ "type": "string", "description": "The project." });
        command["arguments"]["properties"]["model"] = argument;
        command["arguments"]["required"] = json!(["project"]);
        faults(manifest)
            .into_iter()
            .filter(|fault| fault.contains(".kind"))
            .collect::<Vec<_>>()
    };

    // Valid: own declared model kind (single and array) and foreign `<namespace>.<name>` kind.
    let single = json!({
        "type": "document",
        "stream": "model.heads",
        "kind": "echo.note",
        "description": "The model."
    });
    assert_eq!(check(single.clone()), [""; 0]);
    let many = json!({
        "type": "array",
        "items": { "type": "document" },
        "stream": "model.heads",
        "kind": "echo.note",
        "description": "The models."
    });
    assert_eq!(check(many), [""; 0]);
    let foreign = json!({
        "type": "document",
        "stream": "model.heads",
        "kind": "other.widget",
        "description": "A foreign model."
    });
    assert_eq!(check(foreign), [""; 0]);

    // Refused: non-model.heads stream or non-document type.
    let not_heads = "commands[0].arguments.properties.model.kind: only a document argument of model.heads, or a list of them, names a model kind";
    let mut wrong_stream = single.clone();
    wrong_stream["stream"] = json!("echo.items");
    assert_eq!(check(wrong_stream), [not_heads]);
    let not_doc = json!({ "type": "string", "kind": "echo.note", "description": "Text." });
    assert_eq!(check(not_doc), [not_heads]);

    // Refused: malformed kind id.
    let mut bad_name = single.clone();
    bad_name["kind"] = json!("notakind");
    assert_eq!(
        check(bad_name),
        ["commands[0].arguments.properties.model.kind: a model kind is <namespace>.<name>"]
    );

    // Refused: undeclared own-namespace kind or own-namespace artifact kind.
    let own_fault = "commands.echo.say.arguments.properties.model.kind: a model kind in the plugin's own namespace is a model kind it declares";
    let mut undeclared = single.clone();
    undeclared["kind"] = json!("echo.missing");
    assert_eq!(check(undeclared), [own_fault]);
    let mut artifact = single;
    artifact["kind"] = json!("echo.sheet");
    assert_eq!(check(artifact), [own_fault]);
}

/// A stream written by the backend contract's fenced moves (`fenced`) is one shared with the
/// deployment, with no index: a move's members are not the row's, and a device's own stream is
/// never sent. Control: the same stream without the member, and a shared one with it, pass.
#[test]
fn only_a_shared_stream_with_no_index_is_written_by_fenced_moves() {
    let with = |stream: Value| {
        let mut manifest = fixture();
        manifest["streams"] = json!([stream]);
        faults(manifest)
    };
    let shared = json!({ "id": "echo.items", "part": "echo", "label": "Items", "fenced": true });
    assert_eq!(with(shared.clone()), [""; 0]);
    let mut held = shared.clone();
    held["device"] = json!(true);
    let mut indexed = shared.clone();
    indexed["index"] = json!([{ "name": "made", "at": "/made", "kind": "text" }]);
    let said = "streams[0].fenced: only a stream shared with the deployment, with no index, is written by fenced moves";
    assert_eq!(with(held.clone()), [said]);
    assert_eq!(with(indexed.clone()), [said]);
    // Control: without the member, each is in order, and a manifest that says nothing reads false.
    held["fenced"] = json!(false);
    indexed.as_object_mut().unwrap().remove("fenced");
    assert_eq!(with(held), [""; 0]);
    assert_eq!(with(indexed), [""; 0]);
    let manifest: Manifest = serde_json::from_value(fixture()).unwrap();
    assert!(manifest.streams.iter().all(|stream| !stream.fenced));
}

/// What an editing session of a kind may run (`edits`) is the plugin's own commands, each once: a
/// command that holds other plugins' sessions (`edits_things`) runs only those, naming none itself.
#[test]
fn what_an_editing_session_of_a_kind_may_run_is_the_plugin_s_own_commands() {
    let editing_asking = |edits: Value, asks: bool| {
        let mut manifest = fixture();
        let namespace = manifest["namespaces"][0].as_str().unwrap().to_owned();
        let own = manifest["commands"][0]["id"].clone();
        if asks {
            manifest["commands"][0]["confirmation"] = json!("required");
        }
        let edits = serde_json::to_string(&edits).unwrap().replace("own", own.as_str().unwrap());
        manifest["things"] = json!([{ "kind": format!("{namespace}.form"), "label": { "en": "Form", "fr": "Formulaire" },
            "plural": { "en": "Forms", "fr": "Formulaires" }, "list": own,
            "edits": serde_json::from_str::<Value>(&edits).unwrap() }]);
        faults(manifest)
    };
    let editing = |edits: Value| editing_asking(edits, false);
    assert_eq!(editing(json!(["own"])), [""; 0]);
    let refused = "things[0].edits: what an editing session of a kind may run is at most 16 of the plugin's own commands, each once and none asking a confirmation (a session runs them unasked, once its own answer is kept)";
    // The controls: another plugin's command, the same command twice, more than sixteen, and one
    // that asks a confirmation, which a session would run unasked after its own answer was kept.
    assert_eq!(editing(json!(["other.keep"])), [refused]);
    assert_eq!(editing(json!(["own", "own"])), [refused]);
    assert_eq!(editing(json!(vec!["own"; 17])), [refused]);
    let asking = editing_asking(json!(["own"]), true);
    assert!(asking.contains(&refused.to_owned()), "{asking:?}");
}

/// Selecting or counting only documents that hold files on this device (`held_files: true`) is
/// allowed only on a stream declared `blobs: true`. Control: omitted reads false, and a stream
/// with `blobs: true` passes for both selection and count.
#[test]
fn held_files_requires_a_stream_declared_blobs_true() {
    let with = |blobs: bool, read: Value| {
        let mut manifest = fixture();
        manifest["streams"] = json!([{
            "id": "echo.items",
            "part": "echo",
            "label": "Items",
            "blobs": blobs,
            "index": [{ "name": "group", "at": "/group", "kind": "text" }]
        }]);
        manifest["commands"][0]["reads"] = json!([read]);
        manifest["commands"][0]["arguments"]["properties"]["project"] =
            json!({ "type": "string", "description": "The project." });
        manifest["commands"][0]["arguments"]["properties"]["after"] =
            json!({ "type": "string", "description": "Cursor." });
        manifest["commands"][0]["arguments"]["required"] = json!(["project"]);
        faults(manifest)
    };
    let select = json!({ "stream": "echo.items", "held_files": true, "limit": 20 });
    let count = json!({ "stream": "echo.items", "count": "group", "held_files": true });
    assert_eq!(with(true, select.clone()), [""; 0]);
    assert_eq!(with(true, count.clone()), [""; 0]);
    let refused = "commands[0].reads[0].held_files: echo.items is not declared blobs: true";
    assert_eq!(with(false, select), [refused]);
    assert_eq!(with(false, count), [refused]);
    // Control: without held_files, a non-blob stream passes and parses as false.
    assert_eq!(
        with(false, json!({ "stream": "echo.items", "limit": 20 })),
        [""; 0]
    );
}

/// The approved design tints the editing tools orange (its layer selector and Draw, and the
/// editing frame around them): orange is one of the design's hues, for an item as for a view's
/// context. A word that is not one of them is still refused, in the check's words.
#[test]
fn an_item_may_be_orange_as_the_design_draws_its_editing_tools() {
    let item = |hue: &str| json!({ "id": "alpha.draw", "group": "alpha.tools", "label": "Draw",
                                   "icon": "draft", "order": 1, "hue": hue,
                                   "invocation": { "command": "alpha.run" } });
    assert_eq!(faults(with_a_menu(item("orange"), "read")), [""; 0]);
    assert!(ds_core_door_manifest::HUES.contains(&"orange"));
    // The control: a hue the design does not draw.
    let refused = faults(with_a_menu(item("magenta"), "read"));
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].starts_with("ribbon.items[0].hue: a hue is one of ") && refused[0].contains("orange"), "{refused:?}");
}

/// A view placed in the Explorer's tree (`ViewPlace::with`) may declare the default subject it
/// opens on when clicked from its tree line, bounded like a group's or item's `with` and non-empty.
#[test]
fn view_place_with_accepts_bounded_object_and_refuses_empty_or_oversized() {
    let manifest_with = |with: Value| {
        let mut manifest = fixture();
        manifest["views"] = json!([{
            "id": "echo.workspace",
            "region": "cover",
            "label": { "en": "Workspace", "fr": "Espace" },
            "order": 1,
            "place": {
                "section": "project",
                "under": [{ "id": "work", "label": { "en": "Work", "fr": "Travail" } }],
                "with": with
            }
        }]);
        manifest
    };
    let ok_manifest = manifest_with(json!({ "stage": "design", "town": true }));
    assert_eq!(faults(ok_manifest.clone()), [""; 0]);
    let parsed: ds_core_door_manifest::Manifest = serde_json::from_value(ok_manifest).unwrap();
    let place = parsed.views[0].place.as_ref().unwrap();
    let roundtrip = serde_json::to_value(place).unwrap();
    assert_eq!(
        roundtrip["with"],
        json!({ "stage": "design", "town": true }),
        "ViewPlace::with must survive manifest parse and serialization"
    );

    // Controls: empty {} and > WITH_LIMIT are refused.
    let empty = faults(manifest_with(json!({})));
    assert!(
        empty.iter().any(|f| f.contains("views[0].place.with") && f.contains("at least one member")),
        "empty place.with must be refused: {empty:?}"
    );
    let oversized = faults(manifest_with(json!({ "stage": "x".repeat(ds_core_door_manifest::WITH_LIMIT + 32) })));
    assert!(
        oversized.iter().any(|f| f.contains("views[0].place.with") && f.contains("at most")),
        "oversized place.with must be refused: {oversized:?}"
    );
}

#[test]
fn a_shortcut_accepts_a_pair_of_two_small_letters_and_refuses_every_other_spelling() {
    let item = |key: &str| {
        json!({ "id": "alpha.run_item", "group": "alpha.tools", "label": "Run",
                "icon": "play", "order": 1, "invocation": { "command": "alpha.run" },
                "shortcut": key })
    };
    for ok in [
        "a i",
        "c l",
        "z z",
        "Ctrl+S",
        "Ctrl+`",
        "Esc",
        "?",
        "Shift+F10",
        "Ctrl+Alt+Shift+Del",
    ] {
        assert_eq!(faults(with_a_menu(item(ok), "read")), [""; 0], "{ok}");
    }
    for bad in [
        "ai",
        "A I",
        "a I",
        "A i",
        "a  i",
        "a i j",
        "Ctrl+a i",
        "Shift+a i",
        "a 1",
        "1 a",
        "a",
        "a\ti",
        "é i",
        " a i",
        "a i ",
        "",
    ] {
        let found = faults(with_a_menu(item(bad), "read"));
        assert_eq!(found.len(), 1, "{bad}: {found:?}");
        assert!(
            found[0].starts_with("ribbon.items[0].shortcut: "),
            "{bad}: {found:?}"
        );
    }
}

#[test]
fn thing_menu_rules_enforce_limits_depth_group_order_unique_commands_and_no_search() {
    let text = |en: &str, fr: &str| json!({ "en": en, "fr": fr });
    let cmd = |id: &str, destructive: bool| {
        json!({
            "id": id,
            "summary": "S.",
            "purpose": "P.",
            "output": "O.",
            "effect": if destructive { "write_local" } else { "read" },
            "destructive": destructive,
            "confirmation": if destructive { "required" } else { "none" },
            "authority": "none",
            "arguments": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "description": "Mode." }
                }
            }
        })
    };
    let make = |commands: Vec<Value>, items: Vec<Value>, menu: Value| {
        let mut all_cmds = vec![cmd("alpha.list", false)];
        all_cmds.extend(commands);
        json!({
            "plugin": "alpha",
            "namespaces": ["alpha"],
            "commands": all_cmds,
            "things": [{
                "kind": "alpha.item",
                "label": text("Item", "Élément"),
                "plural": text("Items", "Éléments"),
                "list": "alpha.list",
                "menu": menu
            }],
            "ribbon": {
                "tabs": [{ "id": "alpha.tab", "label": text("Alpha", "Alpha"), "order": 1,
                           "context": { "hue": "blue", "on": "selected", "of": "alpha.item" } }],
                "groups": [{ "id": "alpha.g", "tab": "alpha.tab", "label": text("Actions", "Actions"), "order": 1 }],
                "items": items
            }
        })
    };
    let r_item = |id: &str, command: &str, args: Value, extra: Value| {
        let mut obj = json!({
            "id": id,
            "group": "alpha.g",
            "label": text("Act", "Agir"),
            "icon": "play",
            "order": 1,
            "invocation": { "command": command, "args": args }
        });
        if let Some(map) = extra.as_object() {
            for (k, v) in map {
                obj[k] = v.clone();
            }
        }
        obj
    };

    // 1. Valid: 10 always (including depth-3 branch + core.tags + core.attachments) + 2 sometimes + several-only item.
    let mut cmds = Vec::new();
    let mut items = Vec::new();
    for i in 1..=14 {
        cmds.push(cmd(&format!("alpha.c{i}"), i == 10));
    }
    for i in 1..=6 {
        items.push(r_item(&format!("alpha.i{i}"), &format!("alpha.c{i}"), json!({}), json!({ "menu_group": "do" })));
    }
    items.push(r_item("alpha.i7", "alpha.c7", json!({}), json!({ "menu_group": "arranges", "for_selected": "one" })));
    items.push(r_item("alpha.i8", "alpha.c8", json!({}), json!({ "menu_group": "undoes", "menu_when": "possible" })));
    items.push(r_item("alpha.i9", "alpha.c9", json!({}), json!({ "menu_group": "undoes", "menu_when": "possible" })));
    items.push(r_item("alpha.i10", "alpha.c10", json!({}), json!({}))); // destructive -> undoes
    items.push(r_item("alpha.i11", "alpha.c11", json!({}), json!({ "menu_group": "do", "for_selected": "several" })));
    items.push(r_item("alpha.i12", "alpha.c12", json!({}), json!({})));
    items.push(r_item("alpha.i13", "alpha.c13", json!({}), json!({})));
    items.push(r_item("alpha.i14", "alpha.c14", json!({}), json!({})));
    let valid_menu = json!([
        "alpha.i1", "alpha.i2", "alpha.i3", "alpha.i4", "alpha.i5", "alpha.i6", "alpha.i11",
        {
            "id": "export",
            "label": text("Export", "Exporter"),
            "icon": "download",
            "group": "holds",
            "items": [
                "alpha.i12",
                "-",
                {
                    "id": "shp",
                    "label": text("SHP", "SHP"),
                    "items": ["alpha.i13", "alpha.i14"]
                }
            ]
        },
        "core.tags",
        "core.attachments",
        "alpha.i7",
        "alpha.i8",
        "alpha.i9",
        "alpha.i10"
    ]);
    // 6 do (one) + export + core.tags + core.attachments + i7 (arranges) + i10 (undoes) = 11 always! Wait: drop alpha.i6 so 10 always.
    let mut ten_menu = valid_menu.as_array().unwrap().clone();
    ten_menu.retain(|v| v != &json!("alpha.i6"));
    assert_eq!(faults(make(cmds.clone(), items.clone(), Value::Array(ten_menu))), [""; 0]);

    // 2. Level 1 > 10 always (11 always) is refused.
    let too_many_always = faults(make(cmds.clone(), items.clone(), valid_menu));
    assert!(too_many_always.iter().any(|f| f.contains("at most 10")), "{too_many_always:?}");

    // 3. Level 1 > 2 sometimes (3 menu_when: "possible") is refused.
    let mut items_3_sometimes = items.clone();
    items_3_sometimes.push(r_item("alpha.i15", "alpha.c6", json!({}), json!({ "menu_group": "undoes", "menu_when": "possible" })));
    let too_many_sometimes = faults(make(
        cmds.clone(),
        items_3_sometimes,
        json!(["alpha.i1", "alpha.i8", "alpha.i9", "alpha.i15"]),
    ));
    assert!(too_many_sometimes.iter().any(|f| f.contains("at most 2")), "{too_many_sometimes:?}");

    // 4. Branch > 12 items is refused.
    let mut b_cmds = Vec::new();
    let mut b_items = Vec::new();
    let mut b_ids = Vec::new();
    for i in 1..=13 {
        b_cmds.push(cmd(&format!("alpha.b{i}"), false));
        b_items.push(r_item(&format!("alpha.bi{i}"), &format!("alpha.b{i}"), json!({}), json!({})));
        b_ids.push(json!(format!("alpha.bi{i}")));
    }
    let big_branch = faults(make(
        b_cmds,
        b_items,
        json!([{ "id": "big", "label": text("Big", "Grand"), "items": b_ids }]),
    ));
    assert!(big_branch.iter().any(|f| f.contains("at most 12")), "{big_branch:?}");

    // 5. Depth > 3 (branch inside depth-3 branch) is refused.
    let too_deep = faults(make(
        cmds.clone(),
        items.clone(),
        json!([{
            "id": "l2",
            "label": text("L2", "N2"),
            "items": [{
                "id": "l3",
                "label": text("L3", "N3"),
                "items": [{
                    "id": "l4",
                    "label": text("L4", "N4"),
                    "items": ["alpha.i1"]
                }]
            }]
        }]),
    ));
    assert!(too_deep.iter().any(|f| f.contains("3 levels")), "{too_deep:?}");

    // 6. Groups out of order (arranges before holds, or undoes/destructive before do) are refused.
    let bad_order = faults(make(
        cmds.clone(),
        items.clone(),
        json!(["alpha.i7", "core.tags"]),
    ));
    assert!(bad_order.iter().any(|f| f.contains("order")), "{bad_order:?}");
    let destructive_first = faults(make(
        cmds.clone(),
        items.clone(),
        json!(["alpha.i10", "alpha.i1"]),
    ));
    assert!(destructive_first.iter().any(|f| f.contains("order")), "{destructive_first:?}");

    // 7. Two lines with the same command and arguments are refused; different args are allowed.
    let mut dup_items = items.clone();
    dup_items.push(r_item("alpha.dup_same", "alpha.c1", json!({}), json!({})));
    dup_items.push(r_item("alpha.dup_diff", "alpha.c1", json!({ "mode": "fast" }), json!({})));
    let dup_faults = faults(make(cmds.clone(), dup_items.clone(), json!(["alpha.i1", "alpha.dup_same"])));
    assert!(dup_faults.iter().any(|f| f.contains("same command")), "{dup_faults:?}");
    assert_eq!(faults(make(cmds.clone(), dup_items, json!(["alpha.i1", "alpha.dup_diff"]))), [""; 0]);

    // 8. Search field in a menu branch is refused.
    let search_faults = faults(make(
        cmds.clone(),
        items.clone(),
        json!([{ "id": "find", "label": text("Find", "Trouver"), "search": true, "items": ["alpha.i1"] }]),
    ));
    assert!(search_faults.iter().any(|f| f.contains("search")), "{search_faults:?}");

    // 9. Invalid menu_group, for_selected, menu_when on a ribbon item are refused.
    let bad_item = r_item(
        "alpha.bad",
        "alpha.c1",
        json!({}),
        json!({ "menu_group": "other", "for_selected": "many", "menu_when": "always" }),
    );
    let item_faults = faults(make(cmds, vec![bad_item], json!([])));
    assert!(item_faults.iter().any(|f| f.contains("menu_group")), "{item_faults:?}");
    assert!(item_faults.iter().any(|f| f.contains("for_selected")), "{item_faults:?}");
    assert!(item_faults.iter().any(|f| f.contains("menu_when")), "{item_faults:?}");
}

#[test]
fn old_form_menu_keeps_old_rule_while_new_form_enforces_limits_order_and_uniqueness() {
    let text = |en: &str, fr: &str| json!({ "en": en, "fr": fr });
    let cmd = |id: &str, destructive: bool| {
        json!({
            "id": id,
            "summary": text("Summary.", "Résumé."),
            "purpose": text("Purpose.", "Objet."),
            "output": "{}",
            "effect": if destructive { "write_local" } else { "read" },
            "destructive": destructive,
            "confirmation": if destructive { "required" } else { "none" },
            "authority": "none",
            "arguments": { "type": "object", "properties": {} }
        })
    };
    let mut cmds = vec![cmd("alpha.list", false), cmd("alpha.del", true)];
    for i in 1..=11 {
        cmds.push(cmd(&format!("alpha.c{i}"), false));
    }
    // 11 old-form items (no menu_group, no for_selected, no menu_when):
    // - destructive item FIRST (groups out of order)
    // - alpha.i10 runs the exact same command+args as alpha.i1 (two items alike)
    // - 11 ids total (> 10, <= 16)
    // - alpha.i2 carries a legacy `search` field without any new menu word
    let mut items = vec![json!({
        "id": "alpha.del_item",
        "group": "alpha.g",
        "label": text("Delete", "Supprimer"),
        "icon": "trash",
        "order": 1,
        "invocation": { "command": "alpha.del", "args": {} }
    })];
    for i in 1..=9 {
        let mut it = json!({
            "id": format!("alpha.i{i}"),
            "group": "alpha.g",
            "label": text(&format!("Act {i}"), &format!("Agir {i}")),
            "icon": "play",
            "order": i + 1,
            "invocation": { "command": format!("alpha.c{i}"), "args": {} }
        });
        if i == 2 {
            it["search"] = json!(true);
        }
        items.push(it);
    }
    items.push(json!({
        "id": "alpha.i10",
        "group": "alpha.g",
        "label": text("Act 1 again", "Agir 1 encore"),
        "icon": "play",
        "order": 11,
        "invocation": { "command": "alpha.c1", "args": {} }
    }));
    items.push(json!({
        "id": "alpha.i11",
        "group": "alpha.g",
        "label": text("Extra", "Autre"),
        "icon": "play",
        "order": 12,
        "invocation": { "command": "alpha.c11", "args": {} }
    }));
    let base_menu = vec![
        json!("alpha.del_item"),
        json!("alpha.i1"),
        json!("alpha.i2"),
        json!("alpha.i3"),
        json!("alpha.i4"),
        json!("alpha.i5"),
        json!("alpha.i6"),
        json!("alpha.i7"),
        json!("alpha.i8"),
        json!("alpha.i9"),
        json!("alpha.i10"),
    ];
    let make = |menu: Value, extra_items: Vec<Value>| {
        json!({
            "plugin": "alpha",
            "namespaces": ["alpha"],
            "commands": cmds,
            "things": [{
                "kind": "alpha.item",
                "label": text("Item", "Élément"),
                "plural": text("Items", "Éléments"),
                "list": "alpha.list",
                "menu": menu
            }],
            "ribbon": {
                "tabs": [{ "id": "alpha.tab", "label": text("Alpha", "Alpha"), "order": 1,
                           "context": { "hue": "blue", "on": "selected", "of": "alpha.item" } }],
                "groups": [{ "id": "alpha.g", "tab": "alpha.tab", "label": text("Actions", "Actions"), "order": 1 }],
                "items": extra_items
            }
        })
    };

    // Old form (ids alone, no branch, no menu_group/for_selected/menu_when): ACCEPTED!
    assert_eq!(
        faults(make(Value::Array(base_menu.clone()), items.clone())),
        [""; 0],
        "old-form manifest with 11 ids, groups out of order, duplicate command, and legacy search must be accepted"
    );

    // Same menu with ONE branch added (new form): REFUSED with ALL THREE faults!
    let mut new_menu = base_menu;
    new_menu.push(json!({
        "id": "more",
        "label": text("More", "Plus"),
        "items": ["alpha.i11"]
    }));
    let new_faults = faults(make(Value::Array(new_menu), items.clone()));
    assert!(new_faults.iter().any(|f| f.contains("at most 10")), "missing >10 fault: {new_faults:?}");
    assert!(new_faults.iter().any(|f| f.contains("order")), "missing group-order fault: {new_faults:?}");
    assert!(new_faults.iter().any(|f| f.contains("same command")), "missing duplicate-command fault: {new_faults:?}");

    // `item.search` IS refused once the item uses one of the new words (`menu_group`).
    let mut new_word_items = items;
    new_word_items[2]["menu_group"] = json!("do");
    let search_faults = faults(make(json!(["alpha.i2"]), new_word_items));
    assert!(search_faults.iter().any(|f| f.contains("search")), "missing item.search fault: {search_faults:?}");
}

#[test]
fn about_may_name_a_list_of_texts_for_a_work_command() {
    let with_about = |work: bool, prop: Value| {
        let mut manifest = fixture();
        manifest["streams"] = json!([{ "id": "echo.items", "part": "echo", "label": "Items" }]);
        let command = &mut manifest["commands"][0];
        command["work"] = json!(work);
        command["about"] = json!("targets");
        command["arguments"]["properties"]["project"] =
            json!({ "type": "string", "description": "The project." });
        command["arguments"]["required"] = json!(["text", "project"]);
        command["arguments"]["properties"]["targets"] = prop;
        faults(manifest)
    };
    assert_eq!(
        with_about(
            true,
            json!({ "type": "array", "items": { "type": "string" }, "description": "Targets." })
        ),
        [""; 0]
    );
    assert_eq!(
        with_about(
            true,
            json!({ "type": "array", "items": { "type": "document" }, "stream": "echo.items", "description": "Targets." })
        ),
        [""; 0]
    );
    assert!(
        with_about(
            true,
            json!({ "type": "array", "items": { "type": "boolean" }, "description": "Flags." })
        )
        .iter()
        .any(|f| f.contains("commands[0].about"))
    );
    assert!(
        with_about(
            false,
            json!({ "type": "array", "items": { "type": "string" }, "description": "Targets." })
        )
        .iter()
        .any(|f| f.contains("commands[0].about"))
    );
}

#[test]
fn a_stream_rename_and_move_name_the_plugins_own_commands() {
    let mut manifest = fixture();
    let doc = || json!({ "type": "document", "stream": "echo.items", "description": "D." });
    let str_arg = || json!({ "type": "string", "description": "S." });
    let bool_arg = || json!({ "type": "boolean", "description": "B." });
    let cmd = |id: &str, props: Value, required: Value| {
        json!({
            "id": id,
            "summary": "S.",
            "purpose": "P.",
            "output": "O.",
            "effect": "write_local",
            "confirmation": "none",
            "authority": "none",
            "arguments": { "type": "object", "required": required, "properties": props },
            "refusals": []
        })
    };
    manifest["commands"]
        .as_array_mut()
        .unwrap()
        .extend([
            cmd(
                "echo.rename",
                json!({ "project": str_arg(), "mine": bool_arg(), "entry": doc(), "name": str_arg() }),
                json!(["entry", "name"]),
            ),
            cmd(
                "echo.move",
                json!({ "project": str_arg(), "mine": bool_arg(), "entry": doc(), "folder": doc() }),
                json!(["entry"]),
            ),
        ]);
    manifest["streams"] = json!([{
        "id": "echo.items",
        "part": "echo",
        "label": { "en": "Items", "fr": "Éléments" },
        "blobs": true,
        "rename": "echo.rename",
        "move": "echo.move"
    }]);
    assert_eq!(faults(manifest.clone()), [""; 0]);
    let parsed: Manifest = serde_json::from_value(manifest.clone()).unwrap();
    assert_eq!(parsed.streams[0].rename.as_deref(), Some("echo.rename"));
    assert_eq!(parsed.streams[0].move_to.as_deref(), Some("echo.move"));
    let roundtrip = serde_json::to_value(&parsed.streams[0]).unwrap();
    assert_eq!(roundtrip["rename"], "echo.rename");
    assert_eq!(roundtrip["move"], "echo.move");

    // Controls: unknown commands are refused.
    let mut bad = manifest.clone();
    bad["streams"][0]["rename"] = json!("echo.missing_rename");
    bad["streams"][0]["move"] = json!("echo.missing_move");
    let found = faults(bad);
    assert!(
        found.iter().any(|f| f.starts_with("streams[0].rename:")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|f| f.starts_with("streams[0].move:")),
        "{found:?}"
    );

    // Controls: commands that do not take the door's exact arguments are refused (nothing guessed).
    for (case, rename_props, rename_req, move_props, move_req, expect_fault) in [
        (
            "rename guesses key/to instead of entry/name",
            json!({ "project": str_arg(), "key": doc(), "to": str_arg() }),
            json!(["project", "key", "to"]),
            json!({ "project": str_arg(), "entry": doc(), "folder": doc() }),
            json!(["project", "entry"]),
            "streams[0].rename:",
        ),
        (
            "rename missing project and mine",
            json!({ "entry": doc(), "name": str_arg() }),
            json!(["entry", "name"]),
            json!({ "project": str_arg(), "entry": doc(), "folder": doc() }),
            json!(["project", "entry"]),
            "streams[0].rename:",
        ),
        (
            "rename requires an extra argument",
            json!({ "project": str_arg(), "entry": doc(), "name": str_arg(), "reason": str_arg() }),
            json!(["project", "entry", "name", "reason"]),
            json!({ "project": str_arg(), "entry": doc(), "folder": doc() }),
            json!(["project", "entry"]),
            "streams[0].rename:",
        ),
        (
            "move guesses folder_id instead of folder",
            json!({ "project": str_arg(), "entry": doc(), "name": str_arg() }),
            json!(["project", "entry", "name"]),
            json!({ "project": str_arg(), "entry": doc(), "folder_id": doc() }),
            json!(["project", "entry"]),
            "streams[0].move:",
        ),
        (
            "move marks folder required instead of optional for the first level",
            json!({ "project": str_arg(), "entry": doc(), "name": str_arg() }),
            json!(["project", "entry", "name"]),
            json!({ "project": str_arg(), "entry": doc(), "folder": doc() }),
            json!(["project", "entry", "folder"]),
            "streams[0].move:",
        ),
        (
            "move missing project and mine",
            json!({ "project": str_arg(), "entry": doc(), "name": str_arg() }),
            json!(["project", "entry", "name"]),
            json!({ "entry": doc(), "folder": doc() }),
            json!(["entry"]),
            "streams[0].move:",
        ),
    ] {
        let mut wrong = manifest.clone();
        let cmds = wrong["commands"].as_array_mut().unwrap();
        let last = cmds.len();
        cmds[last - 2]["arguments"] =
            json!({ "type": "object", "required": rename_req, "properties": rename_props });
        cmds[last - 1]["arguments"] =
            json!({ "type": "object", "required": move_req, "properties": move_props });
        let found = faults(wrong);
        assert!(
            found.iter().any(|f| f.starts_with(expect_fault)),
            "{case}: expected {expect_fault} in {found:?}"
        );
    }
}
