//! Reads every frozen call and answer with the door as it is now. This test is never changed to make it
//! pass: when it fails, the door broke a plugin somebody already wrote, and the door is what gets fixed.

mod frozen;

use ds_core_door::{Envelope, ModuleAnswer, ModuleCall};
use frozen::{files, is_as_listed, lost};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

#[test]
fn what_is_frozen_is_what_is_listed() {
    is_as_listed("", &["calls", "answers"], "calls.txt");
}

/// What the door reads of a call, an answer or an envelope, written back.
fn read(name: &str, said: &Value) -> Result<Value, String> {
    fn through<T: DeserializeOwned + Serialize>(said: &Value) -> Result<Value, String> {
        let read: T = serde_json::from_value(said.clone()).map_err(|fault| fault.to_string())?;
        serde_json::to_value(read).map_err(|fault| fault.to_string())
    }
    match (name.starts_with("calls/"), name.contains("/envelopes")) {
        (true, _) => through::<ModuleCall>(said),
        (_, true) => through::<Envelope>(said),
        _ => through::<ModuleAnswer>(said),
    }
}

/// The member a side that knows more says, at every place it could say one.
const NEWER: &str = "said_by_a_newer_side";

/// What is read whole or not at all: ignoring a word of these would do half of what was asked.
fn whole(at: &str) -> bool {
    at.starts_with("/edits/") || at.starts_with("/holds/then/")
}

/// The same words with one more member in every object that has members of the door's, and how many. An object
/// under names someone gave holds none (`a name`, a language), nor one that says nothing: it may be such a one.
fn grown(said: &Value, at: &str, added: &mut usize) -> Value {
    match said {
        Value::Object(members) => {
            let mut more: serde_json::Map<String, Value> = members
                .iter()
                .map(|(name, value)| (name.clone(), grown(value, &format!("{at}/{name}"), added)))
                .collect();
            let named = members.keys().any(|name| name.contains(' ') || name == "en");
            if !named && !members.is_empty() && !whole(at) {
                *added += 1;
                more.insert(NEWER.to_owned(), json!({ "it": ["knows", 1, null] }));
            }
            Value::Object(more)
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .enumerate()
                .map(|(n, item)| grown(item, &format!("{at}/{n}"), added))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A part built before a member was added is handed it, and one built after it is not: both answer as they did.
/// A call and the answers are read, every word kept, as the release that wrote them said them; as short as its
/// readers took them, so nothing may become something they had to say; and with members nobody knew.
#[test]
fn every_frozen_call_and_answer_is_read_with_and_without_what_its_reader_does_not_know() {
    let (mut added, frozen) = (0, files("", &["calls", "answers"]));
    for (name, bytes) in &frozen {
        let written: Value = serde_json::from_slice(bytes).expect("a frozen call is JSON");
        // What part-file hands a plugin's file: the call beside it, as a newer core would say it.
        if let Some(set) = name.strip_suffix("from-a-newer-core.json") {
            let known = serde_json::from_slice(&frozen[&format!("{set}every-member.json")]).expect("the call beside it");
            assert_eq!(grown(&known, "", &mut 0), written);
            continue;
        }
        let each = match written {
            Value::Array(all) => all,
            one => vec![one],
        };
        for (n, said) in each.iter().enumerate() {
            let back = read(name, said)
                .unwrap_or_else(|fault| panic!("the door no longer reads {name} ({n}): {fault}"));
            let mut found = Vec::new();
            lost(said, &back, "", &mut found);
            assert!(found.is_empty(), "the door no longer keeps what {name} ({n}) says:\n  {}", found.join("\n  "));
            // What a release wrote with every member is written the same to the letter: one added since is said only when
            // it is set, so a part that compares what it sends, or a digest of it, sees no change.
            if name.ends_with("every-member.json") || name.ends_with("/envelopes.json") {
                assert_eq!(&back, said, "{name} ({n}) is written with something it did not say");
            }
            let more = grown(said, "", &mut added);
            assert_eq!(
                read(name, &more).as_ref(),
                Ok(&back),
                "{name} ({n}) is read as it was, whatever a newer side adds to it"
            );
        }
    }
    assert!(added > 150, "a member was added wherever one could be: {added}");
}

/// The controls: what is a change is still one.
#[test]
fn a_member_gone_retyped_or_no_longer_optional_is_a_change() {
    let call = json!({ "command": "a.b", "commit_of_yesterday": { "said": true } });
    let mut found = Vec::new();
    lost(&call, &read("calls/", &call).expect("it is read"), "", &mut found);
    assert_eq!(found, ["/commit_of_yesterday is no longer kept"], "a member the door forgot is seen");
    for (said, why) in [
        (json!({ "command": "a.b", "now": "noon" }), "a member of another type"),
        (json!({ "args": {} }), "a member it cannot be without is not there"),
    ] {
        assert!(read("calls/", &said).is_err(), "{why}");
    }
    let edits = json!({ "data": null, "edits": { "a name": { "replace": [] } } });
    let holds = json!({ "data": null, "holds": { "layer": "l", "area": [0.0, 0.0, 1.0, 1.0], "made": 0,
        "then": [{ "from": 0, "length": 1, "of": "another file" }] } });
    for said in [edits, holds] {
        assert!(read("answers/", &said).is_err(), "half of it is never done: {said}");
    }
}
