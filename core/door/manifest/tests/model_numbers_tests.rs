//! A model's numbers as a person reads them: only what the backend returned, never a number of
//! the device's own, never a placeholder.

use ds_core_door_manifest::{model_copy_against_head, model_numbers_said};
use serde_json::json;

/// A save the backend numbered is said even before any version was published; a model the
/// backend never had says nothing at all.
#[test]
fn a_save_the_backend_numbered_is_said_before_any_version_and_a_model_it_never_had_says_nothing() {
    assert_eq!(model_numbers_said(&json!({ "version": 0, "revisions": 4 })), "r4");
    assert_eq!(model_numbers_said(&json!({ "version": 2, "revisions": 4 })), "v2 (r4)");
    assert_eq!(model_numbers_said(&json!({ "version": 2 })), "v2");
    // Control: nothing the backend returned, nothing said (never "v0", never "r?").
    assert_eq!(model_numbers_said(&json!({ "version": 0 })), "");
    assert_eq!(model_numbers_said(&json!({ "revision": "r1764930000-ab12" })), "");
    // The same on the label of a copy the device holds, in both languages.
    let head = json!({ "version": 0, "revisions": 4, "revision": "r4id" });
    let held = json!({ "version": 0, "save": 4, "revision": "r4id" });
    assert_eq!(model_copy_against_head(Some(&held), &head, "en")["said"], "r4 on this device");
    assert_eq!(model_copy_against_head(Some(&held), &head, "fr")["said"], "r4 sur cet appareil");
}
