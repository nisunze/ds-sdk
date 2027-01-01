//! What reads the files of `tools/frozen`: for the calls and answers here, for the manifests in `manifest/tests`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

fn at(place: &str) -> PathBuf {
    let mut from = Path::new(env!("CARGO_MANIFEST_DIR"));
    while !from.join("tools/frozen").is_dir() {
        from = from.parent().expect("the core's folder holds tools/frozen");
    }
    from.join("tools/frozen").join(place)
}

/// Every file under some folders, by its path from `from` with `/` between
/// its parts, in order.
pub fn files(from: &str, folders: &[&str]) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders: Vec<_> = folders.iter().map(|folder| at(from).join(folder)).collect();
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(&next).expect("the folder of frozen manifests is read") {
            let path = entry.expect("an entry is read").path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path
                .strip_prefix(at(from))
                .expect("a file under the folder")
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            found.insert(
                name,
                std::fs::read(&path).expect("a frozen manifest is read"),
            );
        }
    }
    found
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// What a list holds: each file with the SHA-256 of its bytes.
fn listed(list: &str) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(at(list)).expect("the list is read");
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (digest, name) = line
                .split_once("  ")
                .expect("a line of a list is a digest, two spaces and a path");
            (name.to_owned(), digest.to_owned())
        })
        .collect()
}

/// Saying nothing: a member with this value may be left out when written
/// back, since leaving it out says the same.
fn says_nothing(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::Array(items) => items.is_empty(),
        Value::Object(members) => members.is_empty(),
        _ => false,
    }
}

/// Where a manifest as it was written says something that the manifest as
/// the door wrote it back does not say the same way.
pub fn lost(written: &Value, back: &Value, at: &str, found: &mut Vec<String>) {
    match (written, back) {
        (Value::Object(written), Value::Object(back)) => {
            for (name, value) in written {
                let here = format!("{at}/{name}");
                match back.get(name) {
                    Some(kept) => lost(value, kept, &here, found),
                    None if says_nothing(value) => {}
                    None => found.push(format!("{here} is no longer kept")),
                }
            }
        }
        (Value::Array(written), Value::Array(back)) if written.len() == back.len() => {
            for (index, (value, kept)) in written.iter().zip(back).enumerate() {
                lost(value, kept, &format!("{at}/{index}"), found);
            }
        }
        (written, back) if written == back => {}
        (written, back) => found.push(format!("{at} was {written} and is now {back}")),
    }
}

/// What is frozen is what is listed, and none has changed: a frozen file is never edited or removed.
pub fn is_as_listed(from: &str, folders: &[&str], list: &str) {
    let (files, listed) = (files(from, folders), listed(list));
    assert!(!files.is_empty(), "{list} lists what is frozen");
    for (name, bytes) in &files {
        match listed.get(name) {
            Some(digest) => assert_eq!(
                &sha256(bytes),
                digest,
                "{name} is not the file that was frozen: it is never edited"
            ),
            None => panic!("{name} is frozen and not in {list}"),
        }
    }
    for name in listed.keys() {
        assert!(
            files.contains_key(name),
            "{name} is in {list} and no longer there: what is frozen is never removed"
        );
    }
}
