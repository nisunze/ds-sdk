//! Loads every frozen manifest as a manifest is read now. This test is never changed to make it pass: when
//! it fails, the door broke a plugin somebody already wrote, and the door is what gets fixed.

#[path = "../../tests/frozen/mod.rs"]
mod frozen;

use ds_core_door_manifest::{Manifest, check_plugin_manifest};
use frozen::{files, is_as_listed, lost};
use serde_json::Value;

#[test]
fn what_is_frozen_is_what_is_listed() {
    is_as_listed("manifests", &[""], "frozen.txt");
}

/// A text written as English alone reads the same whether it was written as
/// a bare string or as `{"en": …}`.
fn plain(value: &Value) -> Value {
    match value {
        Value::Object(members)
            if members.len() == 1 && members.get("en").is_some_and(Value::is_string) =>
        {
            members["en"].clone()
        }
        Value::Object(members) => Value::Object(
            members
                .iter()
                .map(|(name, value)| (name.clone(), plain(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(plain).collect()),
        other => other.clone(),
    }
}

#[test]
fn every_frozen_manifest_loads_against_the_door_as_it_is_now() {
    for (name, bytes) in files("manifests", &[""]) {
        let written: Value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|fault| panic!("{name} is not JSON: {fault}"));
        // The door reads it as a manifest.
        let manifest: Manifest = serde_json::from_value(written.clone())
            .unwrap_or_else(|fault| panic!("the door no longer reads {name}: {fault}"));
        // Everything it declared is still allowed.
        if let Err(refused) = check_plugin_manifest(&manifest) {
            panic!("the door now refuses {name}: {refused}");
        }
        // Written back, it holds every member it was written with.
        let back = serde_json::to_value(&manifest).expect("a manifest is written back");
        let mut found = Vec::new();
        lost(&plain(&written), &plain(&back), "", &mut found);
        assert!(
            found.is_empty(),
            "the door no longer keeps what {name} says:\n  {}",
            found.join("\n  ")
        );
        // And reading what was written back gives the same manifest.
        let again: Manifest = serde_json::from_value(back).expect("the door reads its own writing");
        assert_eq!(again, manifest, "{name} reads back as itself");
    }
}
