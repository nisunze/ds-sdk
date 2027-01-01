//! The fixture through the door's helper, natively: the same bytes in and out
//! as the module exports carry.

use ds_core_door::{ModuleAnswer, answer_call};
use ds_core_fixture_echo_part::answer;
use serde_json::{from_slice, json};

fn call(bytes: &[u8]) -> ModuleAnswer {
    from_slice(&answer_call(bytes, answer)).unwrap()
}

#[test]
fn a_call_is_answered_with_data() {
    // Read as the wire, so a member the door gains later changes nothing here.
    match call(br#"{"command":"echo.say","args":{"text":"hello"}}"#) {
        ModuleAnswer::Data {
            data, more, layers, ..
        } => {
            assert_eq!(data, json!({ "text": "hello" }));
            assert_eq!(more, None);
            assert!(layers.is_empty());
        }
        other => panic!("{other:?}"),
    }
    let bytes = answer_call(br#"{"command":"echo.say","args":{"text":"hi"}}"#, answer);
    assert_eq!(bytes, br#"{"data":{"text":"hi"}}"#);
}

#[test]
fn a_refusal_is_answered_as_a_refusal() {
    let bytes = answer_call(br#"{"command":"echo.say","args":{"text":""}}"#, answer);
    assert_eq!(
        bytes,
        br#"{"refusal":{"code":"empty_text","message":"There is no text to answer back."}}"#
    );
}

#[test]
fn bytes_that_are_not_a_call_are_refused() {
    match call(b"not json") {
        ModuleAnswer::Refused { refusal } => {
            assert_eq!(refusal.code, ds_core_door::UNREADABLE_CALL)
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_manifest_is_one_the_core_accepts() {
    let manifest: ds_core_door_manifest::Manifest =
        from_slice(include_bytes!("../manifest.json")).unwrap();
    assert_eq!(manifest.plugin, "echo");
    assert_eq!(manifest.commands[0].id, "echo.say");
    // The check the core runs when the plugin is installed, run here: a
    // plugin's own tests refuse a manifest the core would refuse.
    ds_core_door_manifest::check_plugin_manifest(&manifest).unwrap();
}
