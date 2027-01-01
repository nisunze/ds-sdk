//! Proves generic named read sets on a manifest and its commands:
//! identifier grammar, size bounds, non-empty validation, unknown and duplicate
//! refusals, combination with inline `reads` and `optional_reads` / `by_digest` /
//! selections / counts without bypassing any door rule, backward compatibility,
//! and resolution onto `CommandDescriptor::reads`.

use ds_core_door_manifest::{
    Manifest, READ_SETS_LIMIT, READ_SET_ITEMS_LIMIT, READ_SET_NAME_LIMIT, Read,
    check_plugin_manifest, ids, take_manifest,
};
use serde_json::{Value, json};

fn base_manifest() -> Value {
    json!({
        "plugin": "example",
        "namespaces": ["example"],
        "streams": [
            {
                "id": "example.items",
                "part": "example",
                "label": "Items",
                "index": [
                    { "name": "group", "at": "/group", "kind": "text" },
                    { "name": "made", "at": "/made", "kind": "text" },
                    { "name": "done", "at": "/done", "kind": "boolean" }
                ]
            },
            {
                "id": "example.records",
                "part": "example",
                "label": "Records",
                "blobs": true,
                "index": [
                    { "name": "item", "at": "/item", "kind": "text" },
                    { "name": "kind", "at": "/kind", "kind": "text" }
                ]
            },
            {
                "id": "example.notes",
                "part": "example",
                "label": "Notes"
            },
            {
                "id": "example.choices",
                "part": "example",
                "label": "Choices"
            },
            {
                "id": "example.global",
                "part": "example",
                "label": "Global",
                "scope": "deployment"
            }
        ],
        "read_sets": {
            "base": [
                "example.items",
                {
                    "stream": "example.records",
                    "where": [{ "member": "item", "is": "item" }],
                    "order": { "by": "item" },
                    "limit": 200
                }
            ],
            "extra": [
                "example.choices",
                {
                    "stream": "example.items",
                    "count": "group",
                    "name": "by_group"
                }
            ]
        },
        "commands": [
            {
                "id": "example.inspect",
                "summary": "Inspect items.",
                "purpose": "Inspects items and records.",
                "arguments": {
                    "type": "object",
                    "required": ["project"],
                    "properties": {
                        "project": { "type": "string", "description": "The project." },
                        "item": { "type": "string", "description": "Item id." },
                        "after": { "type": "string", "description": "Page cursor." }
                    }
                },
                "output": "Summary.",
                "effect": "read",
                "confirmation": "none",
                "authority": "none",
                "read_sets": ["base"]
            },
            {
                "id": "example.combined",
                "summary": "Combined read.",
                "purpose": "Reads sets plus inline.",
                "arguments": {
                    "type": "object",
                    "required": ["project"],
                    "properties": {
                        "project": { "type": "string", "description": "The project." },
                        "item": { "type": "string", "description": "Item id." },
                        "after": { "type": "string", "description": "Page cursor." }
                    }
                },
                "output": "Summary.",
                "effect": "read",
                "confirmation": "none",
                "authority": "none",
                "read_sets": ["base", "extra"],
                "reads": ["example.notes"],
                "optional_reads": ["example.notes"],
                "memo": true,
                "by_digest": ["example.items", "example.records"]
            }
        ]
    })
}

fn faults(written: &Value) -> Vec<String> {
    let manifest: Manifest = serde_json::from_value(written.clone()).expect("manifest JSON");
    match check_plugin_manifest(&manifest) {
        Ok(()) => Vec::new(),
        Err(refused) => refused
            .faults
            .into_iter()
            .map(|f| format!("{}: {}", f.at, f.fault))
            .collect(),
    }
}

#[test]
fn positive_expansion_validation_round_trip_and_resolution() {
    let written = base_manifest();
    assert_eq!(faults(&written), Vec::<String>::new());

    let mut manifest: Manifest = serde_json::from_value(written.clone()).unwrap();
    assert_eq!(manifest.read_sets.len(), 2);
    assert_eq!(manifest.commands[0].read_sets, ["base"]);
    assert_eq!(manifest.commands[1].read_sets, ["base", "extra"]);

    // `effective_reads` preserves set order followed by inline reads.
    let eff0: Vec<Read> = manifest.commands[0]
        .effective_reads(&manifest)
        .into_iter()
        .cloned()
        .collect();
    assert_eq!(eff0.len(), 2);
    assert_eq!(eff0[0], Read::from("example.items"));
    assert_eq!(eff0[1].stream(), "example.records");

    let eff1: Vec<Read> = manifest.commands[1]
        .effective_reads(&manifest)
        .into_iter()
        .cloned()
        .collect();
    assert_eq!(eff1.len(), 5);
    assert_eq!(eff1[0], Read::from("example.items"));
    assert_eq!(eff1[1].stream(), "example.records");
    assert_eq!(eff1[2], Read::from("example.choices"));
    assert!(matches!(eff1[3], Read::Count(ref c) if c.handed_as() == "by_group"));
    assert_eq!(eff1[4], Read::from("example.notes"));

    // Round-trip preserves read_sets.
    let round_trip = serde_json::to_value(&manifest).unwrap();
    assert!(round_trip.get("read_sets").is_some());
    assert_eq!(round_trip["commands"][0]["read_sets"], json!(["base"]));

    // `take_manifest` accepts it cleanly with nothing set aside.
    let taken = take_manifest(&written, false).unwrap();
    assert!(taken.set_aside.is_empty(), "{:?}", taken.set_aside);
    assert_eq!(taken.manifest, manifest);

    // `resolve_read_sets` materializes effective reads onto `reads` and clears `read_sets`.
    manifest.resolve_read_sets();
    assert!(manifest.read_sets.is_empty());
    assert!(manifest.commands[0].read_sets.is_empty());
    assert!(manifest.commands[1].read_sets.is_empty());
    assert_eq!(manifest.commands[0].reads, eff0);
    assert_eq!(manifest.commands[1].reads, eff1);
    assert!(check_plugin_manifest(&manifest).is_ok());

    let serialized_resolved = serde_json::to_value(&manifest).unwrap();
    assert!(serialized_resolved.get("read_sets").is_none());
    assert!(serialized_resolved["commands"][0].get("read_sets").is_none());
}

#[test]
fn backward_compatible_for_manifests_without_read_sets() {
    let plain = json!({
        "plugin": "example",
        "namespaces": ["example"],
        "streams": [{ "id": "example.items", "part": "example", "label": "Items" }],
        "commands": [{
            "id": "example.all",
            "summary": "All.",
            "purpose": "Lists all.",
            "arguments": {
                "type": "object",
                "required": ["project"],
                "properties": { "project": { "type": "string", "description": "The project." } }
            },
            "output": "Items.",
            "effect": "read",
            "confirmation": "none",
            "authority": "none",
            "reads": ["example.items"]
        }]
    });
    let manifest: Manifest = serde_json::from_value(plain.clone()).unwrap();
    assert!(manifest.read_sets.is_empty());
    assert!(manifest.commands[0].read_sets.is_empty());
    assert_eq!(
        manifest.commands[0].effective_reads(&manifest),
        vec![&Read::from("example.items")]
    );
    assert!(check_plugin_manifest(&manifest).is_ok());
    let serialized = serde_json::to_value(&manifest).unwrap();
    assert!(serialized.get("read_sets").is_none());
    assert!(serialized["commands"][0].get("read_sets").is_none());
    let taken = take_manifest(&plain, false).unwrap();
    assert!(taken.set_aside.is_empty());
}

#[test]
fn unknown_read_set_is_refused_and_set_aside_per_command() {
    let mut written = base_manifest();
    written["commands"][0]["read_sets"] = json!(["missing_set"]);
    let found = faults(&written);
    assert_eq!(
        found,
        ["commands[0].read_sets[0]: the read set missing_set is not declared in read_sets"]
    );

    let taken = take_manifest(&written, false).unwrap();
    assert_eq!(taken.manifest.commands.len(), 1);
    assert_eq!(taken.manifest.commands[0].id, "example.combined");
    assert_eq!(taken.set_aside.len(), 1);
    assert_eq!(taken.set_aside[0].at, "commands[0]");
    assert_eq!(taken.set_aside[0].id.as_deref(), Some("example.inspect"));
}

#[test]
fn duplicate_and_invalid_read_set_names_are_refused() {
    for good in ["base", "model_state", "set-1", "a.b_2"] {
        assert!(ids::is_read_set_name(good), "{good} should be valid");
    }
    let too_long = "a".repeat(READ_SET_NAME_LIMIT + 1);
    for bad in ["", "BadCase", "1bad", "_bad", "bad.", "a..b", "has space", &too_long] {
        assert!(!ids::is_read_set_name(bad), "{bad} should be invalid");
        let mut written = base_manifest();
        written["read_sets"]
            .as_object_mut()
            .unwrap()
            .insert(bad.to_owned(), json!(["example.notes"]));
        let found = faults(&written);
        assert!(
            found
                .iter()
                .any(|f| f.starts_with(&format!("read_sets.{bad}:"))),
            "bad key {bad:?} -> {found:?}"
        );
        assert!(
            take_manifest(&written, false).is_err(),
            "bad key {bad:?} in manifest read_sets must refuse whole file"
        );
    }

    // Duplicate read set reference on a command.
    let mut dup_ref = base_manifest();
    dup_ref["commands"][0]["read_sets"] = json!(["base", "base"]);
    let found = faults(&dup_ref);
    assert!(
        found
            .iter()
            .any(|f| f == "commands[0].read_sets[1]: the read set base is listed twice"),
        "{found:?}"
    );
}

#[test]
fn empty_read_set_bounds_and_invalid_set_contents_are_refused_even_when_unreferenced() {
    // Empty read set.
    let mut empty = base_manifest();
    empty["read_sets"]["unused_empty"] = json!([]);
    let found = faults(&empty);
    assert_eq!(
        found,
        ["read_sets.unused_empty: a read set lists at least one read"]
    );
    assert!(take_manifest(&empty, false).is_err());

    // Too many read sets.
    let mut too_many_sets = base_manifest();
    let map = too_many_sets["read_sets"].as_object_mut().unwrap();
    for i in 0..=READ_SETS_LIMIT {
        map.insert(format!("set_{i}"), json!(["example.notes"]));
    }
    let found = faults(&too_many_sets);
    assert!(
        found.iter().any(|f| f.starts_with("read_sets:")),
        "{found:?}"
    );

    // Too many items in one read set.
    let mut too_many_items = base_manifest();
    let big: Vec<Value> = (0..=READ_SET_ITEMS_LIMIT)
        .map(|i| json!({ "stream": "example.items", "count": "group", "name": format!("c_{i}") }))
        .collect();
    too_many_items["read_sets"]["huge"] = Value::Array(big);
    let found = faults(&too_many_items);
    assert!(
        found
            .iter()
            .any(|f| f.starts_with("read_sets.huge: a read set holds at most")),
        "{found:?}"
    );

    // Unreferenced set with duplicate stream, duplicate unnamed count, undeclared stream,
    // whole model.heads, bad limit, non-indexed order/where, and held_files on non-blobs stream.
    let mut bad_set = base_manifest();
    bad_set["read_sets"]["broken"] = json!([
        "example.notes",
        "example.notes",
        "example.unknown",
        "model.heads",
        { "stream": "example.items", "count": "group" },
        { "stream": "example.items", "count": "done" },
        {
            "stream": "example.items",
            "held_files": true,
            "where": [{ "member": "missing_member", "is": "x" }],
            "order": { "by": "missing_order" },
            "limit": 0
        }
    ]);
    let found = faults(&bad_set);
    for expected in [
        "read_sets.broken[1]: example.notes is listed twice",
        "read_sets.broken[2]: example.unknown is not a stream this plugin declares",
        "read_sets.broken[3]: model.heads grows with the project: read it by a selection, a count or a document argument, never whole",
        "read_sets.broken[5]: example.items is counted twice: give each count of a stream its own name",
        "read_sets.broken[6].held_files: example.items is not declared blobs: true",
        "read_sets.broken[6].limit: a page holds 1 to 1,000 documents",
        "read_sets.broken[6].order.by: missing_order is not a member example.items indexes",
        "read_sets.broken[6].where[0].member: missing_member is not a member example.items indexes",
    ] {
        assert!(
            found.contains(&expected.to_owned()),
            "missing {expected:?} in {found:?}"
        );
    }
}

#[test]
fn combined_read_sets_and_inline_reads_enforce_all_command_rules() {
    // Set + inline duplicate whole stream.
    let mut dup_inline = base_manifest();
    dup_inline["commands"][0]["reads"] = json!(["example.items"]);
    assert_eq!(
        faults(&dup_inline),
        ["commands[0].reads[0]: example.items is listed twice"]
    );

    // Two sets overlapping on the same non-count stream.
    let mut overlap_sets = base_manifest();
    overlap_sets["read_sets"]["second"] = json!(["example.items"]);
    overlap_sets["commands"][0]["read_sets"] = json!(["base", "second"]);
    let found = faults(&overlap_sets);
    assert!(
        found.iter().any(|f| f.contains("example.items is listed twice")),
        "{found:?}"
    );

    // Set whole + inline Select on same stream is also duplicate.
    let mut whole_and_select = base_manifest();
    whole_and_select["commands"][0]["reads"] = json!([
        { "stream": "example.items", "limit": 10 }
    ]);
    assert_eq!(
        faults(&whole_and_select),
        ["commands[0].reads[0]: example.items is listed twice"]
    );

    // Set whole + inline Count on same stream IS allowed.
    let mut whole_and_count = base_manifest();
    whole_and_count["commands"][0]["reads"] = json!([
        { "stream": "example.items", "count": "group" }
    ]);
    assert_eq!(faults(&whole_and_count), Vec::<String>::new());

    // Set Count + inline Count without distinct name is refused.
    let mut dup_count = base_manifest();
    dup_count["commands"][0]["read_sets"] = json!(["extra"]);
    dup_count["commands"][0]["reads"] = json!([
        { "stream": "example.items", "count": "done", "name": "by_group" }
    ]);
    assert_eq!(
        faults(&dup_count),
        ["commands[0].reads[0]: by_group is counted twice: give each count of a stream its own name"]
    );

    // Missing required `project` on a command using a project read set.
    let mut no_project = base_manifest();
    no_project["commands"][0]["arguments"] = json!({
        "type": "object",
        "properties": {
            "item": { "type": "string", "description": "Item." },
            "after": { "type": "string", "description": "Cursor." }
        }
    });
    assert!(
        faults(&no_project)
            .iter()
            .any(|f| f == "commands[0].arguments: a command with streams to read or write takes a required string argument named project")
    );

    // Missing `after` on a command whose read set contains a selection.
    let mut no_after = base_manifest();
    no_after["commands"][0]["arguments"]["properties"]
        .as_object_mut()
        .unwrap()
        .remove("after");
    assert_eq!(
        faults(&no_after),
        ["commands[0].arguments.properties.after: a command that selects takes a text argument after, which continues its pages"]
    );

    // Wrong type / missing bound argument for a read-set selection's `where` condition.
    let mut bad_arg_type = base_manifest();
    bad_arg_type["commands"][0]["arguments"]["properties"]["item"] =
        json!({ "type": "integer", "description": "Wrong type." });
    let found = faults(&bad_arg_type);
    assert!(
        found
            .iter()
            .any(|f| f.contains("the argument item does not fit the text member item")),
        "{found:?}"
    );

    // `by_digest` for a read-set stream without `memo: true` is refused.
    let mut no_memo = base_manifest();
    no_memo["commands"][1]["memo"] = json!(false);
    let found = faults(&no_memo);
    assert!(
        found
            .iter()
            .any(|f| f.starts_with("commands[1].by_digest:")),
        "{found:?}"
    );

    // Deployment stream in a read set mixed with a project stream is refused when writing a
    // deployment stream (or without a project).
    let mut mixed_scope = base_manifest();
    mixed_scope["commands"][0]["writes"] = json!(["example.global"]);
    let found = faults(&mixed_scope);
    assert!(
        found
            .iter()
            .any(|f| f.contains("a command uses the deployment's own streams or a project's, never both")),
        "{found:?}"
    );
}

#[test]
fn held_inputs_must_be_declared_whole_reads_and_cannot_be_written() {
    let mut m = base_manifest();
    m["commands"][0]["held_reads"] = json!(["example.items"]);
    assert!(faults(&m).is_empty());
    for invalid in ["example.unknown", "example.records"] {
        m["commands"][0]["held_reads"] = json!([invalid]);
        assert!(faults(&m).iter().any(|f| f.contains("held_reads")), "{invalid}");
    }
    m["commands"][0]["held_reads"] = json!(["example.items"]);
    m["commands"][0]["level"] = json!(["example.items"]);
    assert!(faults(&m).iter().any(|f| f.contains("held_reads")));
    m["commands"][0]["level"] = json!([]);
    m["commands"][0]["writes"] = json!(["example.items"]);
    assert!(faults(&m).iter().any(|f| f.contains("held_reads")));
}
