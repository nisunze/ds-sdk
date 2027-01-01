//! The door's number is looked at whenever the door changes: what crosses (`src/`), what a manifest may say
//! (`manifest/src/`), or what a page offers a part. Both crates run this file, so a change of either is seen.

use std::path::{Path, PathBuf};

use ds_core_door::DOOR_CONTRACT_VERSION;

/// What the door's code was when [`DOOR_CONTRACT_VERSION`] was last looked at.
///
/// When it changes, the test below fails until this is recorded again, and the one who records it decides
/// first. A compiled plugin may emit or expect what changed (a type that crosses, a member of a manifest, a
/// value of a closed list, an install check): the number becomes the release it lands in, with what it is in
/// the line above it (`src/stamp.rs`). Or it may not (a helper, a library a plugin only compiles in, as
/// `person` is), and the commit says why. The number is never left to be remembered.
const LOOKED_AT: &str = "268de5347592d14d";

fn core() -> PathBuf {
    let mut at = Path::new(env!("CARGO_MANIFEST_DIR"));
    while !at.join("core/door/src").is_dir() {
        at = at.parent().expect("the core's folder holds the door");
    }
    at.to_owned()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).expect("a file of the door")
}

/// The files of the door in order, but the one that holds the number, then the page's frame offer: a part
/// that imports one of its modules is refused by a page without it. Each line trimmed, comments and blank
/// lines left out (FNV-1a, 64 bits).
fn door_code() -> String {
    let mut said = Vec::new();
    for folder in ["core/door/src", "core/door/manifest/src"] {
        let mut files: Vec<_> = std::fs::read_dir(core().join(folder))
            .expect("a src folder of the door")
            .map(|entry| entry.expect("a file of src").path())
            .filter(|path| path.extension().is_some_and(|e| e == "rs"))
            .filter(|path| path.file_name().is_some_and(|n| n != "stamp.rs"))
            .collect();
        files.sort();
        said.extend(files.iter().map(|path| {
            (
                format!("{folder}/{}", path.file_name().unwrap().to_string_lossy()),
                read(path),
            )
        }));
    }
    let page = read(&core().join("shells/web/runtime.mjs"));
    let frame = page
        .split("export const FRAME = {")
        .nth(1)
        .and_then(|rest| rest.split("};").next());
    said.push((
        "FRAME".to_owned(),
        frame.expect("the page's FRAME offer").to_owned(),
    ));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (name, text) in &said {
        let code = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with("//"));
        for byte in std::iter::once(name.as_str())
            .chain(code)
            .flat_map(|piece| piece.bytes().chain([b'\n']))
        {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

#[test]
fn the_doors_number_is_looked_at_when_the_door_changes() {
    let now = door_code();
    assert_eq!(
        now, LOOKED_AT,
        "the door's code changed since its number ({DOOR_CONTRACT_VERSION}) was last looked at. Decide as LOOKED_AT \
         (core/door/tests/looked_at_tests.rs) says, then record LOOKED_AT = \"{now}\"."
    );
}

#[test]
fn what_is_said_above_the_number_is_of_that_number() {
    let stamp = read(&core().join("core/door/src/stamp.rs"));
    assert!(stamp.contains(&format!(
        "Last door contract change: `v{DOOR_CONTRACT_VERSION}`"
    )));
}
