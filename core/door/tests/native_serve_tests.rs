//! Proves a kernel's native build as the door runs it (core kernel-bindings.md, "One source, two bindings"):
//! each framed call is answered, in order, with exactly the bytes a module's `ds_part_call` gives for it; the calls
//! end cleanly between two frames; bytes that are not a call are answered as the module answers them; and a frame cut
//! short or longer than any call is refused, never answered.

use std::io::{Cursor, ErrorKind};

use ds_core_door::{Answer, ModuleCall, Reply, answer_call, serve_native};
use serde_json::json;

fn handler(call: &ModuleCall) -> Answer {
    Ok(Reply::data(
        json!({ "command": call.command, "args": call.args }),
    ))
}

fn frame(bytes: &[u8]) -> Vec<u8> {
    let mut framed = (bytes.len() as u64).to_le_bytes().to_vec();
    framed.extend_from_slice(bytes);
    framed
}

/// The answers written for `input`, frame by frame, and how the serving ended.
fn served(input: Vec<u8>) -> (Vec<Vec<u8>>, std::io::Result<()>) {
    let mut output = Vec::new();
    let ended = serve_native(handler, &mut Cursor::new(input), &mut output);
    let mut answers = Vec::new();
    let mut at = 0;
    while at < output.len() {
        let length = u64::from_le_bytes(output[at..at + 8].try_into().unwrap()) as usize;
        answers.push(output[at + 8..at + 8 + length].to_vec());
        at += 8 + length;
    }
    (answers, ended)
}

fn call(command: &str, text: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({ "command": command, "args": { "text": text } })).unwrap()
}

#[test]
fn each_call_is_answered_in_order_with_the_bytes_a_module_gives() {
    let calls = [
        call("echo.say", "one"),
        call("echo.say", "two"),
        b"not a call".to_vec(),
    ];
    let (answers, ended) = served(calls.iter().flat_map(|c| frame(c)).collect());
    assert!(ended.is_ok(), "{ended:?}");
    let expected: Vec<Vec<u8>> = calls.iter().map(|c| answer_call(c, handler)).collect();
    assert_eq!(answers, expected);
    assert!(
        String::from_utf8_lossy(&answers[2]).contains("unreadable_call"),
        "bytes that are not a call are answered as the module answers them"
    );
}

#[test]
fn no_call_at_all_ends_cleanly_and_answers_nothing() {
    let (answers, ended) = served(Vec::new());
    assert!(ended.is_ok() && answers.is_empty());
}

#[test]
fn a_frame_cut_short_is_refused_never_answered() {
    let whole = frame(&call("echo.say", "one"));
    // Its length cut, then its call cut.
    for cut in [whole[..5].to_vec(), whole[..whole.len() - 3].to_vec()] {
        let (answers, ended) = served(cut);
        assert!(answers.is_empty());
        assert_eq!(ended.unwrap_err().kind(), ErrorKind::UnexpectedEof);
    }
    // A whole call answered before the cut one.
    let mut input = whole.clone();
    input.extend_from_slice(&whole[..5]);
    let (answers, ended) = served(input);
    assert_eq!(answers.len(), 1);
    assert!(ended.is_err());
}

#[test]
fn a_length_longer_than_any_call_is_refused_before_room_is_made() {
    let (answers, ended) = served(((1u64 << 32) + 1).to_le_bytes().to_vec());
    assert!(answers.is_empty());
    assert_eq!(ended.unwrap_err().kind(), ErrorKind::InvalidData);
}
