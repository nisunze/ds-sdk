//! What a plugin brings onto a device beside its file: large files it reads (`files`) and
//! programs it runs beside the application (`programs`), each named by its address, its SHA-256,
//! its size and its licence (plugin-door.md, "Files and programs a plugin brings"). They are
//! written in the manifest, which travels inside the plugin's file, so the deployment that
//! certifies the file certifies them with it: nothing that is not listed here is ever fetched,
//! and nothing fetched is kept unless it is exactly the bytes its digest names.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// The most files one plugin may bring.
pub const FILES_LIMIT: usize = 64;

/// The most programs one plugin may bring.
pub const PROGRAMS_LIMIT: usize = 8;

/// The most builds one program may offer, one a system, architecture and interface.
pub const BUILDS_LIMIT: usize = 32;

/// The most archives one build may be made of (a program and a runtime it needs beside it).
pub const ARCHIVES_LIMIT: usize = 4;

/// How a fetched archive is laid out in its folder: a gzipped tar, a zip, or the file itself.
pub const UNPACK: [&str; 3] = ["tar.gz", "zip", "none"];

/// A file the plugin brings, held on the device under its SHA-256 and shown, with the plugin's
/// other files, under its `name` in one folder of the plugin's own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BroughtFile {
    /// One segment, unique among the plugin's files.
    pub id: String,
    /// A plain file name, as the program that reads it looks for it beside its siblings
    /// (`model-00001-of-00003.gguf`).
    pub name: String,
    /// The `https` address it is fetched from.
    pub url: String,
    /// The SHA-256 of its bytes, 64 lowercase hexadecimal digits.
    pub sha256: String,
    /// Its size in bytes.
    pub size: u64,
    /// The licence it is published under, as its publisher names it (`Apache-2.0`).
    pub licence: String,
    /// Fetched only when a person asks for it (`plugin.file.get`), never at the plugin's install
    /// or update: a large thing the person chooses among (a model, a helper a few use), shown
    /// with its size beforehand and let go again with `plugin.file.remove`. A core released
    /// before it fetches it with the others.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_demand: bool,
}

/// A program the plugin runs beside the application, in one build for each system it serves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    /// One segment, unique among the plugin's programs.
    pub id: String,
    /// The licence it is published under.
    pub licence: String,
    /// Its builds, by key: `<os>-<arch>` for one that runs on the processors
    /// (`linux-x86_64`), `<os>-<arch>-<api>` for one that runs through an interface an
    /// accelerator of the device has (`linux-x86_64-vulkan`), in the words `computer.capacity`
    /// says them.
    pub builds: BTreeMap<String, ProgramBuild>,
}

/// One build of a program: the archives it is made of, unpacked into one folder, and the file
/// in that folder that runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramBuild {
    pub archives: Vec<Archive>,
    /// The path of the program inside the folder, `/` between names (`llama/llama-server`).
    pub run: String,
}

/// One archive of a build.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archive {
    pub url: String,
    pub sha256: String,
    pub size: u64,
    /// One of [`UNPACK`].
    pub unpack: String,
}

impl ProgramBuild {
    /// Its size in bytes, all archives together.
    pub fn size(&self) -> u64 {
        self.archives.iter().map(|archive| archive.size).sum()
    }
}

/// The key of the build a device runs, from what it says it is (`computer.capacity`): the first
/// build that runs through an interface of one of its accelerators, in the order they are said,
/// else the build that runs on its processors; none when the program has neither for it.
pub fn build_for<'a>(
    program: &'a Program,
    os: &str,
    arch: &str,
    apis: &[String],
) -> Option<(&'a str, &'a ProgramBuild)> {
    let base = format!("{os}-{arch}");
    apis.iter()
        .map(|api| format!("{base}-{api}"))
        .chain(std::iter::once(base.clone()))
        .find_map(|key| program.builds.get_key_value(&key))
        .map(|(key, build)| (key.as_str(), build))
}

/// Whether an address is one a file may be fetched from: `https`, a host, no credentials, no
/// fragment, no space and no dot segment.
pub(crate) fn is_fetch_address(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    !host.is_empty()
        && !host.contains('@')
        && !url.contains('#')
        && !url.chars().any(char::is_whitespace)
        && !path
            .split(['/', '?'])
            .any(|segment| segment == "." || segment == "..")
}

/// A SHA-256 as the door writes one: 64 lowercase hexadecimal digits.
pub(crate) fn is_sha256(said: &str) -> bool {
    said.len() == 64 && said.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A licence as its publisher names it: a word of letters, digits, `.`, `-` and `+`, at most 64
/// characters (`Apache-2.0`, `MIT`, `LicenseRef-Gemma`).
pub(crate) fn is_licence(said: &str) -> bool {
    !said.is_empty()
        && said.len() <= 64
        && said
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
}

/// A plain file name: no separator, not `.` or `..`, no control character, at most 255 bytes.
pub(crate) fn is_file_name(said: &str) -> bool {
    !said.is_empty()
        && said.len() <= 255
        && said != "."
        && said != ".."
        && !said
            .chars()
            .any(|c| c == '/' || c == '\\' || c == ':' || c.is_control())
}

/// A path inside a program's folder: names joined by `/`, none of them `.` or `..`.
pub(crate) fn is_inner_path(said: &str) -> bool {
    !said.is_empty() && said.len() <= 512 && said.split('/').all(is_file_name)
}

/// A build key: `<os>-<arch>` or `<os>-<arch>-<api>`, lowercase letters, digits and `_`.
pub(crate) fn is_build_key(said: &str) -> bool {
    let parts: Vec<&str> = said.split('-').collect();
    (2..=3).contains(&parts.len())
        && parts.iter().all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

/// Every fault of what a manifest brings, as `(at, fault)`.
pub(crate) fn faults(files: &[BroughtFile], programs: &[Program]) -> Vec<(String, String)> {
    let mut faults = Vec::new();
    let mut fault = |at: String, said: &str| faults.push((at, said.to_owned()));
    if files.len() > FILES_LIMIT {
        fault("files".into(), &format!("at most {FILES_LIMIT} files"));
    }
    let (mut ids, mut names) = (BTreeSet::new(), BTreeSet::new());
    for (at, file) in files.iter().enumerate() {
        let here = |member: &str| format!("files[{at}].{member}");
        if !crate::ids::is_segment(&file.id) {
            fault(here("id"), "a file id is one segment: [a-z0-9][a-z0-9_-]*");
        } else if !ids.insert(file.id.as_str()) {
            fault(here("id"), &format!("the file {} is listed twice", file.id));
        }
        if !is_file_name(&file.name) {
            fault(
                here("name"),
                "a file's name is a plain file name: no / \\ or :, not . or ..",
            );
        } else if !names.insert(file.name.as_str()) {
            fault(here("name"), &format!("two files are named {}", file.name));
        }
        fault_of_fetch(&mut fault, here, &file.url, &file.sha256, file.size);
        if !is_licence(&file.licence) {
            fault(
                format!("files[{at}].licence"),
                "a licence is the word its publisher names it by, such as Apache-2.0",
            );
        }
    }
    if programs.len() > PROGRAMS_LIMIT {
        fault(
            "programs".into(),
            &format!("at most {PROGRAMS_LIMIT} programs"),
        );
    }
    let mut ids = BTreeSet::new();
    for (at, program) in programs.iter().enumerate() {
        let here = format!("programs[{at}]");
        if !crate::ids::is_segment(&program.id) {
            fault(
                format!("{here}.id"),
                "a program id is one segment: [a-z0-9][a-z0-9_-]*",
            );
        } else if !ids.insert(program.id.as_str()) {
            fault(
                format!("{here}.id"),
                &format!("the program {} is listed twice", program.id),
            );
        }
        if !is_licence(&program.licence) {
            fault(
                format!("{here}.licence"),
                "a licence is the word its publisher names it by, such as MIT",
            );
        }
        if program.builds.is_empty() {
            fault(format!("{here}.builds"), "a program has one build at least");
        }
        if program.builds.len() > BUILDS_LIMIT {
            fault(
                format!("{here}.builds"),
                &format!("at most {BUILDS_LIMIT} builds"),
            );
        }
        for (key, build) in &program.builds {
            let here = format!("{here}.builds.{key}");
            if !is_build_key(key) {
                fault(
                    here.clone(),
                    "a build's key is <os>-<arch> or <os>-<arch>-<api>, as computer.capacity says them",
                );
            }
            if !is_inner_path(&build.run) {
                fault(
                    format!("{here}.run"),
                    "what runs is a path inside the build's folder: names joined by /, none . or ..",
                );
            }
            if build.archives.is_empty() || build.archives.len() > ARCHIVES_LIMIT {
                fault(
                    format!("{here}.archives"),
                    &format!("a build is made of 1 to {ARCHIVES_LIMIT} archives"),
                );
            }
            for (nth, archive) in build.archives.iter().enumerate() {
                let at = |member: &str| format!("{here}.archives[{nth}].{member}");
                fault_of_fetch(&mut fault, at, &archive.url, &archive.sha256, archive.size);
                if !UNPACK.contains(&archive.unpack.as_str()) {
                    fault(
                        format!("{here}.archives[{nth}].unpack"),
                        "unpack is tar.gz, zip or none",
                    );
                }
            }
            if build.archives.len() > 1 && build.archives.iter().any(|a| a.unpack == "none") {
                fault(
                    format!("{here}.archives"),
                    "a file laid as it is (unpack none) is a build's only archive",
                );
            }
        }
    }
    faults
}

fn fault_of_fetch(
    fault: &mut impl FnMut(String, &str),
    at: impl Fn(&str) -> String,
    url: &str,
    sha256: &str,
    size: u64,
) {
    if !is_fetch_address(url) {
        fault(
            at("url"),
            "an address fetched from is https, with a host, no credentials, fragment or dot segment",
        );
    }
    if !is_sha256(sha256) {
        fault(at("sha256"), "a sha256 is 64 lowercase hexadecimal digits");
    }
    if size == 0 {
        fault(at("size"), "a size is a number of bytes, more than none");
    }
}
