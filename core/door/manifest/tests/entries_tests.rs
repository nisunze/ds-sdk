//! Proves that a manifest is taken one entry at a time: a plugin is never
//! refused whole for being newer than its host. An entry this core cannot
//! read, or that breaks a rule of its check, is set aside by itself, and
//! whatever leans on it follows; the file is refused only for what is no
//! entry; and the same entries are set aside whatever order they are
//! written in.

use ds_core_door_manifest::{Manifest, SetAside, Taken, check_plugin_manifest, take_manifest};
use serde_json::{Value, json};

fn command(id: &str) -> Value {
    json!({ "id": id, "summary": "Run it.", "purpose": "Runs it.",
            "arguments": { "type": "object", "properties": {} },
            "output": "{}.", "effect": "read", "confirmation": "none", "authority": "none" })
}

fn with(mut value: Value, member: &str, to: Value) -> Value {
    value[member] = to;
    value
}

/// A plugin in good order, with an entry in every list.
fn sound() -> Value {
    let project = json!({ "type": "object", "required": ["project"],
        "properties": { "project": { "type": "string", "description": "The project." } } });
    json!({
        "plugin": "example", "namespaces": ["example"],
        "commands": [
            command("example.run"),
            with(command("example.pull"), "arguments", project.clone()),
            with(with(command("example.read"), "arguments", project), "reads", json!(["example.notes"])),
        ],
        "streams": [{ "id": "example.notes", "part": "example", "label": "Notes" }],
        "views": [{ "id": "example.panel", "region": "side", "label": "Panel", "order": 1 }],
        "shares": [{ "stream": "example.notes", "pull": "example.pull" }],
        "ribbon": {
            "tabs": [{ "id": "example.tab", "label": "Example", "order": 1 }],
            "groups": [{ "id": "example.group", "tab": "example.tab", "label": "Group", "order": 1 }],
            "items": [{ "id": "example.item", "group": "example.group", "label": "Item", "icon": "list",
                        "order": 1, "invocation": { "command": "example.run", "args": {} } }] },
        "texts": { "row.open": "Open" }
    })
}

fn taken(written: &Value) -> Taken {
    match take_manifest(written, false) {
        Ok(taken) => taken,
        Err(refused) => panic!("{refused}"),
    }
}

/// What was set aside, as where and under which id.
fn aside(taken: &Taken) -> Vec<(String, Option<String>)> {
    taken
        .set_aside
        .iter()
        .map(|aside| (aside.at.clone(), aside.id.clone()))
        .collect()
}

fn at(place: &str, id: &str) -> (String, Option<String>) {
    (place.to_owned(), Some(id.to_owned()))
}

/// Everything taken, as the ids of each list.
fn kept(manifest: &Manifest) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    ids.extend(manifest.commands.iter().map(|c| c.id.clone()));
    ids.extend(manifest.streams.iter().map(|s| s.id.clone()));
    ids.extend(manifest.views.iter().map(|v| v.id.clone()));
    ids.extend(
        manifest
            .shares
            .iter()
            .map(|s| format!("share {}", s.stream)),
    );
    ids.extend(manifest.ribbon.tabs.iter().map(|t| t.id.clone()));
    ids.extend(manifest.ribbon.groups.iter().map(|g| g.id.clone()));
    ids.extend(manifest.ribbon.items.iter().map(|i| i.id.clone()));
    ids.extend(manifest.texts.keys().map(|key| format!("text {key}")));
    ids.sort();
    ids
}

#[test]
fn a_manifest_this_core_can_serve_whole_is_taken_whole() {
    let written = sound();
    let taken = taken(&written);
    assert_eq!(taken.set_aside, Vec::<SetAside>::new());
    // It is the very manifest a whole reading gives.
    let whole: Manifest = serde_json::from_value(written).unwrap();
    assert_eq!(taken.manifest, whole);
    assert!(check_plugin_manifest(&taken.manifest).is_ok());
}

#[test]
fn an_entry_this_core_cannot_read_is_set_aside_by_itself() {
    let mut written = sound();
    // One of every list says something from a later door, or is not what
    // this door reads there.
    let lists = written.as_object_mut().unwrap();
    let later_schema = json!({ "type": "object", "properties": {
        "from": { "type": "string", "description": "A file.", "format": "uri" } } });
    lists["commands"].as_array_mut().unwrap().extend([
        with(command("example.teleport"), "effect", json!("teleport")),
        with(command("example.strict"), "arguments", later_schema),
        with(
            command("example.select"),
            "reads",
            json!([{ "stream": "example.notes", "limit": 10 }]),
        ),
        with(
            command("example.judge"),
            "authority",
            json!("project:example:judge"),
        ),
        json!({ "summary": "No id at all." }),
    ]);
    lists["streams"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "example.later", "part": "example" }));
    lists["views"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "example.odd", "region": "side", "label": 7, "order": 1 }));
    lists["shares"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "stream": "example.other" }));
    let ribbon = lists["ribbon"].as_object_mut().unwrap();
    ribbon["tabs"].as_array_mut().unwrap().push(
        json!({ "id": "example.frozen", "label": "Frozen", "order": 2, "when": "project_frozen" }),
    );
    ribbon["groups"].as_array_mut().unwrap().push(
        json!({ "id": "example.wide", "tab": "example.tab", "label": "Wide", "order": "first" }),
    );
    ribbon["items"].as_array_mut().unwrap().push(
        json!({ "id": "example.later", "group": "example.group",
        "label": "Later", "icon": "list", "order": 2, "when": "moon_full",
        "invocation": { "command": "example.run", "args": {} } }),
    );
    lists["texts"]["count"] = json!(3);

    let taken = taken(&written);
    assert_eq!(
        aside(&taken),
        [
            at("commands[3]", "example.teleport"),
            at("commands[4]", "example.strict"),
            at("commands[5]", "example.select"),
            at("commands[6]", "example.judge"),
            ("commands[7]".to_owned(), None),
            at("streams[1]", "example.later"),
            at("views[1]", "example.odd"),
            at("shares[1]", "example.other"),
            at("ribbon.tabs[1]", "example.frozen"),
            at("ribbon.groups[1]", "example.wide"),
            at("ribbon.items[1]", "example.later"),
            at("texts.count", "count"),
        ]
    );
    // Each says the reader's own reason, and a command what it is.
    for aside in &taken.set_aside {
        assert!(!aside.reason.is_empty(), "{aside:?}");
    }
    assert!(taken.set_aside[0].reason.contains("teleport"));
    assert_eq!(
        taken.set_aside[0].summary.as_ref().map(|s| s.as_str()),
        Some("Run it.")
    );
    assert_eq!(taken.set_aside[5].summary, None, "only a command has one");
    // Everything else is taken exactly as a sound manifest is, and passes
    // the check: nothing unread was let in.
    let whole: Manifest = serde_json::from_value(sound()).unwrap();
    assert_eq!(taken.manifest, whole);
    assert!(check_plugin_manifest(&taken.manifest).is_ok());
}

#[test]
fn an_entry_that_breaks_a_rule_is_set_aside_and_what_leans_on_it_follows() {
    let mut written = sound();
    let lists = written.as_object_mut().unwrap();
    // A rule this core's check knows, broken in one entry of each list.
    lists["commands"].as_array_mut().unwrap().push(with(
        command("example.long"),
        "summary",
        json!("x".repeat(121)),
    ));
    lists["views"].as_array_mut().unwrap().extend([
        json!({ "id": "example.below", "region": "below", "label": "Below", "order": 2 }),
        json!({ "id": "example.purple", "region": "sheet", "label": "Purple", "order": 3,
                "glyph": "list", "hue": "purple" }),
    ]);
    let ribbon = lists["ribbon"].as_object_mut().unwrap();
    ribbon["items"].as_array_mut().unwrap().push(
        json!({ "id": "example.shout", "group": "example.group",
        "label": "Shout", "icon": "NOT A TOKEN", "order": 2,
        "invocation": { "command": "example.run", "args": {} } }),
    );
    lists["texts"]["Bad.Key"] = json!("Words");
    // And two that others lean on. The stream is outside the plugin's own
    // namespaces, so the command that reads it cannot be served either.
    lists["streams"][0]["id"] = json!("elsewhere.notes");
    lists["commands"][2]["reads"] = json!(["elsewhere.notes"]);
    // The pull command's summary is too long, so the share that pulls with
    // it has no command to pull with.
    lists["commands"][1]["summary"] = json!("y".repeat(121));

    let taken = taken(&written);
    assert_eq!(
        aside(&taken),
        [
            at("commands[1]", "example.pull"),
            at("commands[2]", "example.read"),
            at("commands[3]", "example.long"),
            at("streams[0]", "elsewhere.notes"),
            at("views[1]", "example.below"),
            at("views[2]", "example.purple"),
            at("shares[0]", "example.notes"),
            at("ribbon.items[1]", "example.shout"),
            at("texts.Bad.Key", "Bad.Key"),
        ]
    );
    // The reason is the check's own, told of the manifest as it was written.
    let reason = |place: &str| {
        taken
            .set_aside
            .iter()
            .find(|aside| aside.at == place)
            .map(|aside| aside.reason.clone())
            .unwrap()
    };
    assert!(
        reason("commands[3]").starts_with("commands[3].summary: "),
        "{}",
        reason("commands[3]")
    );
    assert!(reason("views[1]").contains("a region is one of"));
    assert!(reason("views[2]").contains("a hue is one of"));
    // What leaned on a set-aside entry says so in the check's words.
    assert!(
        reason("commands[2]").contains("is not a stream this plugin declares"),
        "{}",
        reason("commands[2]")
    );
    assert!(
        reason("shares[0]").contains("is not a command this plugin declares"),
        "{}",
        reason("shares[0]")
    );
    assert_eq!(
        kept(&taken.manifest),
        [
            "example.group",
            "example.item",
            "example.panel",
            "example.run",
            "example.tab",
            "text row.open"
        ]
    );
    assert!(check_plugin_manifest(&taken.manifest).is_ok());
}

fn permutations(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for rest in permutations(n - 1) {
        for at in 0..=rest.len() {
            let mut order = rest.clone();
            order.insert(at, n - 1);
            all.push(order);
        }
    }
    all
}

#[test]
fn the_same_entries_are_set_aside_whatever_order_they_are_written_in() {
    // Five commands: two sound, one unreadable, one that breaks a rule, and
    // one that leans on a stream which is itself set aside. Two shares lean
    // on commands. In every order the commands can be written in, the same
    // ones are taken and the same ones set aside.
    let project = json!({ "type": "object", "required": ["project"],
        "properties": { "project": { "type": "string", "description": "The project." } } });
    let commands = [
        command("example.run"),
        with(command("example.pull"), "arguments", project.clone()),
        with(command("example.teleport"), "effect", json!("teleport")),
        with(
            with(command("example.long"), "arguments", project.clone()),
            "summary",
            json!("x".repeat(121)),
        ),
        with(
            with(command("example.read"), "arguments", project),
            "reads",
            json!(["example.gone"]),
        ),
    ];
    let mut seen: Option<(Vec<String>, Vec<String>)> = None;
    for order in permutations(commands.len()) {
        let written = json!({
            "plugin": "example", "namespaces": ["example"],
            "commands": order.iter().map(|&at| commands[at].clone()).collect::<Vec<_>>(),
            "streams": [{ "id": "example.notes", "part": "example", "label": "Notes" },
                        { "id": "example.gone", "part": "elsewhere", "label": "Gone" }],
            "shares": [{ "stream": "example.notes", "pull": "example.pull" },
                       { "stream": "example.gone", "pull": "example.long" }]
        });
        let taken = taken(&written);
        let mut set_aside: Vec<String> = taken
            .set_aside
            .iter()
            .map(|aside| format!("{} {}", aside.list, aside.id.clone().unwrap_or_default()))
            .collect();
        set_aside.sort();
        let now = (kept(&taken.manifest), set_aside);
        // Each is told at the place it was written at in this order.
        for aside in taken
            .set_aside
            .iter()
            .filter(|aside| aside.list == "commands")
        {
            let place: usize = aside.at["commands[".len()..aside.at.len() - 1]
                .parse()
                .unwrap();
            assert_eq!(
                written["commands"][place]["id"].as_str(),
                aside.id.as_deref(),
                "{order:?}"
            );
        }
        match &seen {
            None => seen = Some(now),
            Some(first) => assert_eq!(&now, first, "{order:?}"),
        }
    }
    let (kept, set_aside) = seen.unwrap();
    assert_eq!(
        kept,
        [
            "example.notes",
            "example.pull",
            "example.run",
            "share example.notes"
        ]
    );
    assert_eq!(
        set_aside,
        [
            "commands example.long",
            "commands example.read",
            "commands example.teleport",
            "shares example.gone",
            "streams example.gone"
        ]
    );
}

#[test]
fn the_file_is_refused_only_for_what_is_no_entry() {
    let refused = |written: Value| -> Vec<String> {
        take_manifest(&written, false)
            .expect_err("refused whole")
            .faults
            .into_iter()
            .map(|fault| fault.at)
            .collect()
    };
    // Not a manifest at all.
    assert_eq!(refused(json!([1, 2])), ["plugin"]);
    assert_eq!(refused(json!({ "namespaces": ["example"] })), ["plugin"]);
    // A plugin id or a namespace that is not the plugin's to hold.
    assert_eq!(
        refused(with(sound(), "plugin", json!("Not An Id"))),
        ["plugin"]
    );
    assert_eq!(refused(with(sound(), "plugin", json!("core"))), ["plugin"]);
    assert_eq!(
        refused(with(sound(), "namespaces", json!(["example", "catalog"]))),
        ["namespaces[1]"]
    );
    assert_eq!(
        refused(with(sound(), "namespaces", json!("example"))),
        ["namespaces"]
    );
    // A list that is no list.
    assert_eq!(
        refused(with(sound(), "commands", json!({ "a": 1 }))),
        ["commands"]
    );
    assert_eq!(refused(with(sound(), "texts", json!([1]))), ["texts"]);
    // A fault of the file comes with every fault the check found, so the
    // author sees them all at once.
    let mut both = with(sound(), "namespaces", json!(["example", "catalog"]));
    both["views"][0]["region"] = json!("below");
    assert_eq!(refused(both), ["namespaces[1]", "views[0].region"]);
    // Entries of an id outside the plugin's namespaces are entries: with
    // every command gone the plugin is still taken, with nothing in it.
    let mut empty = sound();
    empty["namespaces"] = json!(["other"]);
    let taken = taken(&empty);
    assert!(
        kept(&taken.manifest)
            .iter()
            .all(|id| id.starts_with("text ")),
        "{:?}",
        kept(&taken.manifest)
    );
    assert_eq!(taken.set_aside.len(), 9);
}

#[test]
fn an_offer_on_a_person_s_row_this_core_faults_is_set_aside_by_itself() {
    let words = json!({ "en": "Message", "fr": "Message" });
    let written = with(sound(), "persons", json!([
        { "id": "message", "label": words, "opens": "example.panel", "email": "to_email" },
        { "id": "elsewhere", "label": words, "opens": "other.panel", "email": "to_email" },
    ]));
    let taken = taken(&written);
    assert_eq!(aside(&taken), [at("persons[1]", "elsewhere")]);
    assert_eq!(taken.manifest.persons.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["message"]);
    // Nothing else of the plugin is set aside for it.
    assert_eq!(kept(&taken.manifest), kept(&serde_json::from_value(sound()).unwrap()));
}

#[test]
fn a_conversation_this_core_faults_is_set_aside_by_itself() {
    let words = json!({ "en": "Talk", "fr": "Parler" });
    let written = with(sound(), "conversations", json!([
        { "id": "good", "label": words, "icon": "sparkle", "ask": "example.run" },
        { "id": "bad", "label": words, "icon": "sparkle", "ask": "other.run" },
    ]));
    let taken = taken(&written);
    // example.run takes no text: both are set aside, each by itself, the plugin kept.
    assert_eq!(aside(&taken), [at("conversations[0]", "good"), at("conversations[1]", "bad")]);
    assert_eq!(kept(&taken.manifest), kept(&serde_json::from_value(sound()).unwrap()));
}
