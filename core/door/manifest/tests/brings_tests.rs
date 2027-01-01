//! Proves what a plugin may bring beside its file (core/docs/plugin-door.md, "Files and programs
//! a plugin brings"): every file and archive an https address, a SHA-256 and a size, with a
//! licence, ids and names once each, a build named by system, architecture and interface; a
//! manifest that breaks any of it is refused whole, every fault named together, on the device
//! as by a plugin's own tests; and the build a device takes is the first that runs through an
//! interface of its accelerators, else the one for its processors.

use ds_core_door_manifest::{Manifest, Program, build_for, check_plugin_manifest, take_manifest};
use serde_json::{Value, json};

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn archive(name: &str) -> Value {
    json!({ "url": format!("https://example.org/{name}"), "sha256": SHA, "size": 10, "unpack": "tar.gz" })
}

fn sample() -> Value {
    json!({
        "plugin": "sample", "namespaces": ["sample"],
        "files": [
            { "id": "first", "name": "weights-00001-of-00002.bin", "url": "https://example.org/a",
              "sha256": SHA, "size": 10, "licence": "Apache-2.0" },
            { "id": "second", "name": "weights-00002-of-00002.bin", "url": "https://example.org/b",
              "sha256": SHA, "size": 10, "licence": "Apache-2.0" }
        ],
        "programs": [{ "id": "server", "licence": "MIT", "builds": {
            "linux-x86_64": { "archives": [archive("cpu.tar.gz")], "run": "bin/server" },
            "linux-x86_64-vulkan": { "archives": [archive("vulkan.tar.gz")], "run": "bin/server" },
            "linux-x86_64-cuda": { "archives": [archive("cuda.tar.gz"), archive("cudart.tar.gz")],
                                   "run": "bin/server" }
        } }]
    })
}

fn faults(manifest: Value) -> Vec<String> {
    let manifest: Manifest = serde_json::from_value(manifest).unwrap();
    match check_plugin_manifest(&manifest) {
        Ok(()) => Vec::new(),
        Err(refused) => refused
            .faults
            .iter()
            .map(|fault| fault.at.clone())
            .collect(),
    }
}

#[test]
fn a_plugin_that_brings_files_and_a_program_in_order_passes_and_reads_back_whole() {
    assert_eq!(faults(sample()), Vec::<String>::new());
    let taken = take_manifest(&sample(), false).expect("taken");
    assert_eq!(taken.manifest.files.len(), 2);
    assert_eq!(taken.manifest.programs[0].builds.len(), 3);
    let written = serde_json::to_value(&taken.manifest).unwrap();
    assert_eq!(written["files"], sample()["files"]);
    assert_eq!(written["programs"], sample()["programs"]);
}

#[test]
fn every_fault_of_what_it_brings_is_named_together_and_refuses_the_file() {
    let mut manifest = sample();
    manifest["files"][0]["url"] = json!("http://example.org/a");
    manifest["files"][0]["sha256"] = json!("abc");
    manifest["files"][0]["size"] = json!(0);
    manifest["files"][0]["licence"] = json!("");
    manifest["files"][1]["name"] = json!("../weights.bin");
    manifest["files"][1]["id"] = json!("first");
    let builds = &mut manifest["programs"][0]["builds"];
    builds["linux"] = json!({ "archives": [archive("x")], "run": "../server" });
    builds["linux-x86_64"]["archives"][0]["unpack"] = json!("rar");
    builds["linux-x86_64-vulkan"]["archives"] = json!([]);
    builds["linux-x86_64-cuda"]["archives"][1]["url"] = json!("https://user@example.org/x");
    let found = faults(manifest.clone());
    for at in [
        "files[0].url",
        "files[0].sha256",
        "files[0].size",
        "files[0].licence",
        "files[1].id",
        "files[1].name",
        "programs[0].builds.linux",
        "programs[0].builds.linux.run",
        "programs[0].builds.linux-x86_64.archives[0].unpack",
        "programs[0].builds.linux-x86_64-vulkan.archives",
        "programs[0].builds.linux-x86_64-cuda.archives[1].url",
    ] {
        assert!(
            found.iter().any(|fault| fault == at),
            "{at} not in {found:?}"
        );
    }
    // On a device the file is refused whole: what it brings is certified with it, never taken
    // in part.
    assert!(take_manifest(&manifest, false).is_err());
    // A list that cannot be read refuses it too.
    let mut unreadable = sample();
    unreadable["programs"] = json!("server");
    assert!(take_manifest(&unreadable, false).is_err());
}

#[test]
fn a_device_takes_the_build_of_its_accelerators_first_else_the_processors_one() {
    let program: Program = serde_json::from_value(sample()["programs"][0].clone()).unwrap();
    let apis = |list: &[&str]| list.iter().map(|api| api.to_string()).collect::<Vec<_>>();
    let key = |os: &str, arch: &str, list: &[&str]| {
        build_for(&program, os, arch, &apis(list)).map(|(key, _)| key.to_owned())
    };
    assert_eq!(
        key("linux", "x86_64", &["vulkan"]).as_deref(),
        Some("linux-x86_64-vulkan")
    );
    // In the order the device says its interfaces.
    assert_eq!(
        key("linux", "x86_64", &["cuda", "vulkan"]).as_deref(),
        Some("linux-x86_64-cuda")
    );
    assert_eq!(
        key("linux", "x86_64", &["sycl"]).as_deref(),
        Some("linux-x86_64")
    );
    assert_eq!(key("linux", "x86_64", &[]).as_deref(), Some("linux-x86_64"));
    assert_eq!(key("windows", "x86_64", &["vulkan"]), None);
    assert_eq!(key("linux", "aarch64", &[]), None);
}
