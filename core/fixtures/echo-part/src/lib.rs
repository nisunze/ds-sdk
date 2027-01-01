//! A test fixture: the smallest plugin file. One command, `echo.say`, answers
//! its text back, or refuses `empty_text`.

use ds_core_door::{Answer, ModuleCall, Refusal, Reply};
use serde_json::{Value, json};

/// The part: from a call to an answer.
pub fn answer(call: &ModuleCall) -> Answer {
    match call.command.as_str() {
        "echo.say" => match call.args.get("text").and_then(Value::as_str) {
            Some("") | None => Err(Refusal::new(
                "empty_text",
                "There is no text to answer back.",
            )),
            Some(text) => Ok(Reply::data(json!({ "text": text }))),
        },
        _ => Err(Refusal::new("unknown", "This part has no such command.")),
    }
}

ds_core_door::ds_part!(answer, manifest = include_bytes!("../manifest.json"));
