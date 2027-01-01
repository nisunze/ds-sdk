//! A plugin's manifest says `needs.core` because the door stamps it as the
//! file is compiled, never because someone typed it (an application of the day
//! before once took that day's plugins and failed; nobody can reach every
//! machine ds is installed on to put it right by hand).

use ds_core_door::{
    BUILT_FOR, DOOR_CONTRACT_VERSION, Stamp, built_for_with, stamp_of, stamped_manifest,
    stamped_with,
};
use serde_json::{Value, json};

const VERSION: &str = "1.4.81";

/// The manifest read back after its stamp, and what it is with `needs.core`
/// said: the same value, whatever the text looked like.
fn read(text: &str) -> (Value, Value) {
    let stamped: Value = serde_json::from_slice(&stamped_manifest(text.as_bytes(), VERSION))
        .unwrap_or_else(|fault| panic!("{text}: not JSON once stamped: {fault}"));
    let mut wanted: Value = serde_json::from_str(text).unwrap();
    wanted["needs"]["core"] = json!(VERSION);
    (stamped, wanted)
}

#[test]
fn a_manifest_is_stamped_with_the_door_it_is_compiled_with_whatever_its_text() {
    for text in [
        // No needs of its own: the member is added.
        r#"{"plugin":"p","commands":[]}"#,
        "{}",
        "  {\n  \"plugin\": \"p\"\n}\n",
        // Needs of its own: `core` joins them.
        r#"{"plugin":"p","needs":{"plugins":["map"]},"commands":[]}"#,
        r#"{"plugin":"p","needs":{}}"#,
        "{ \"needs\" : {\n } , \"plugin\" : \"p\" }",
        "{\n  \"plugin\": \"p\",\n  \"needs\": {\n    \"processors\": 0,\n    \"memory\": 512\n  }\n}",
        // The word inside a text, in a deeper object, as a value, or beside braces in a text,
        // is not the member.
        r#"{"plugin":"p","summary":"what it \"needs\": {core}","commands":[{"needs":{"core":"9.9.9"}}]}"#,
        r#"{"plugin":"needs","texts":{"needs":"x","a}{":"}"},"list":["needs",{"k":"}"}]}"#,
        r#"{"a\\":"\\\"","plugin":"p"}"#,
        // A value someone typed is replaced, wherever it stands among the needs.
        r#"{"plugin":"p","needs":{"core":"1.4.62"}}"#,
        r#"{"needs":{"plugins":[],"core":"1.0.0"},"plugin":"p"}"#,
        "{\n  \"needs\": {\n    \"processors\": 0,\n    \"core\": \"1.4.62\",\n    \"plugins\": [\"map\"]\n  }\n}",
        r#"{"needs":{"core":""}}"#,
        r#"{"needs":{"core":"a far longer text than any version is, typed there"}}"#,
    ] {
        let (stamped, wanted) = read(text);
        assert_eq!(stamped, wanted, "{text}");
        assert_eq!(
            stamp_of(text.as_bytes(), VERSION).len(text.len()),
            stamped_manifest(text.as_bytes(), VERSION).len()
        );
    }
    // The text is kept as it was but for what went in.
    assert_eq!(
        String::from_utf8(stamped_manifest(br#"{"plugin":"p"}"#, VERSION)).unwrap(),
        r#"{"needs":{"core":"1.4.81"},"plugin":"p"}"#
    );
    assert_eq!(
        String::from_utf8(stamped_manifest(br#"{"needs":{"plugins":[]}}"#, VERSION)).unwrap(),
        r#"{"needs":{"core":"1.4.81","plugins":[]}}"#
    );
    assert_eq!(
        String::from_utf8(stamped_manifest(
            br#"{"needs":{"processors":0,"core":"1.4.62","plugins":["map"]}}"#,
            VERSION
        ))
        .unwrap(),
        r#"{"needs":{"processors":0,"core":"1.4.81","plugins":["map"]}}"#,
        "the typed value gives way, and nothing else moves"
    );
}

/// The controls: what is never stamped is given back byte for byte.
#[test]
fn what_is_not_stamped_is_left_as_it_is() {
    for (text, version, why) in [
        // A typed value that is no text is the manifest's fault, for the door's check.
        (
            r#"{"needs":{"core":14}}"#,
            VERSION,
            "a typed value that is a number",
        ),
        (
            r#"{"needs":{"core":null}}"#,
            VERSION,
            "a typed value that is null",
        ),
        (
            r#"{"needs":{"core":"1.4"#,
            VERSION,
            "a text that never closes",
        ),
        // A door whose build says no version stamps none.
        (r#"{"plugin":"p"}"#, "", "no version"),
        (
            r#"{"plugin":"p"}"#,
            "v1.4",
            "a version that is not numbers and dots",
        ),
        (
            r#"{"plugin":"p"}"#,
            "1.4\",\"x\":\"",
            "a version that would write a member",
        ),
        // What is no manifest is the plugin's fault, said by the door's check.
        (r#"["needs"]"#, VERSION, "no object"),
        ("not json", VERSION, "no JSON"),
        ("", VERSION, "nothing"),
        (r#"{"needs":null}"#, VERSION, "needs that is no object"),
        (r#"{"needs":["core"]}"#, VERSION, "needs that is a list"),
    ] {
        assert_eq!(
            stamped_manifest(text.as_bytes(), version),
            text.as_bytes(),
            "{why}"
        );
        assert_eq!(stamp_of(text.as_bytes(), version).len(text.len()), text.len(), "{why}");
    }
}

/// The stamp is made where a plugin's file is: in a constant, at compile
/// time, as `ds_part!` makes it.
const MANIFEST: &[u8; 26] = br#"{"plugin":"p","needs":{} }"#;
const SAYS: Stamp = stamp_of(MANIFEST, VERSION);
const NONE: Stamp = stamp_of(MANIFEST, "");
static STAMPED: [u8; SAYS.len(MANIFEST.len())] = stamped_with(MANIFEST, VERSION, SAYS);
static UNSTAMPED: [u8; NONE.len(MANIFEST.len())] = stamped_with(MANIFEST, "", NONE);

#[test]
fn the_stamp_is_a_constant_and_no_older_than_the_contract() {
    assert_eq!(
        std::str::from_utf8(&STAMPED).unwrap(),
        r#"{"plugin":"p","needs":{"core":"1.4.81"} }"#
    );
    assert_eq!(&UNSTAMPED, MANIFEST);
    assert_eq!(BUILT_FOR, DOOR_CONTRACT_VERSION);
    assert_eq!(built_for_with(None), BUILT_FOR);
    assert_eq!(built_for_with(Some("1.4.400")), BUILT_FOR, "a build never asks for an older core than the contract");
    assert_eq!(built_for_with(Some("v1.5.7")), "1.5.7", "and may ask for a newer one (DS_CORE_NEEDS)");
    assert_eq!(built_for_with(Some("  1.5.0  ")), "1.5.0");
    assert_eq!(built_for_with(Some("not-a-version")), BUILT_FOR);
}
