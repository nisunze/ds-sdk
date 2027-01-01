//! The conformance of a kind: one test every kind is held to, so that a new kind proves itself
//! by saying only what is its own.
//!
//! A kind is something a plugin lets a person author: it is made, edited, saved, reopened, run
//! and exported. Toward a project its kernel only PUTS: it hands the core `model.save` and
//! `artifact.keep`, and reads the project's models by `model.list`, in the project the command
//! names. It keeps no version list, lock, queue or send of its own, asks for no request, and
//! never writes a model's head itself.
//!
//! [`Device`] stands in for the core on a device with no account and no connection: the streams
//! it keeps, the bytes it holds by their checksum, and the three commands of that one path, each
//! answered as the core answers it. It runs a kernel's command as the core does, round after
//! round, and STOPS THE TEST, in words, the moment the kernel leaves the path:
//!
//! | What the kernel did | What the device says |
//! | --- | --- |
//! | saved a model with no facts (`facts` of `model.save`) | every kind states four: what its content's package calls the model, which save of it this is, its content's schema and the engine that made it |
//! | asked for a request | it reaches nothing of a backend |
//! | wrote `model.heads` itself | the head is the core's to write |
//! | wrote a stream its command does not declare (`writes`) | it writes only what it declares |
//! | had the core run a command its own does not declare (`invokes`) | it invokes only what it declares |
//! | handed the core a command that changes more than its own says (`effect`) | as the core refuses it |
//! | asked the core for anything but the three commands | it is not the one path |
//! | named another project than the one it was called for | into the active project and no other |
//! | its command needs an account (`authority`) | a kind's life needs none |
//! | refused with a code its command does not declare (`refusals`) | the core answers it as a defect of the plugin |
//!
//! A kernel's own refusal is not a fault: [`Device::run`] answers it, so a test may hold a kind to
//! its refusals too.
//!
//! The flow's fixed checks are functions of their own ([`Device::made`], [`Device::saved_over`],
//! [`Device::kept_from`], [`declared`], [`in_both_languages`], [`has_a_place_in`],
//! [`Device::only_the_one_path`]); a
//! kind's test calls them between the acts only it knows: its edit, what proves the reopening,
//! its run's figure, its export.
//!
//! This is a stand-in, not the core: it answers the three commands as the core does and hands a
//! call the files its test names. What it does not carry is said where it stops (a read by
//! selection, a layer). The core's own tests hold it to the core: the same made-up kind is run
//! through both and must come to the same heads, records and refusals.

use std::collections::BTreeMap;

use base64::Engine as _;
use ds_core_door::{Answer, ModuleCall, Refusal, Reply};
use ds_core_door_manifest::{
    Authority, CommandDescriptor, Effect, ItemKind, Kind, Manifest, check_args,
    check_plugin_manifest,
};
use serde_json::{Map, Value, json};
use sha2::Digest as _;

mod budget;
pub mod note;

pub use budget::{judged, within};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// The one project of the device: the active one, which every command is called for.
pub const PROJECT: &str = "p";
/// The core's stream of every kind's heads.
pub const HEADS: &str = "model.heads";
/// The core's stream of what was made from a model.
pub const RECORDS: &str = "artifact.records";

/// The commands a kernel may hand the core toward a project, each with how much it changes, as
/// the core declares it. A command may have the core run one only if its own effect is at least
/// that one's.
pub const ONE_PATH: [(&str, Effect); 3] = [
    ("model.save", Effect::WriteLocal),
    ("model.list", Effect::Read),
    ("artifact.keep", Effect::WriteLocal),
];

/// What the core is asked by, when a person's own line asks it.
const PERSON: &str = "a person";
/// When the stand-in says a head was made or saved: the time every call is handed, in UTC.
const NOW_SAID: &str = "2026-11-06T21:20:00Z";

/// Which of the three facts every kind's save states are missing from `facts`: what its content's
/// package calls the model (text, at most 256 characters, with no space around it), its content's
/// schema and the engine that made it (text). Which save it is, is the Brain's to say.
fn facts_missing(facts: &Value) -> Vec<&'static str> {
    let stated = |name: &str| facts[name].as_str().is_some_and(|said| !said.trim().is_empty());
    let mut missing = Vec::new();
    if !facts["manifest_model_id"].as_str().is_some_and(|id| !id.is_empty() && id.trim() == id && id.len() <= 256) {
        missing.push("manifest_model_id");
    }
    for name in ["model_schema_version", "engine_version"] {
        if !stated(name) {
            missing.push(name);
        }
    }
    missing
}

/// How much an effect changes, for comparing two.
fn weight(effect: Effect) -> u8 {
    match effect {
        Effect::Read => 0,
        Effect::WriteLocal => 1,
        Effect::WriteRemote => 2,
    }
}

/// An effect as a manifest writes it.
fn written(effect: Effect) -> &'static str {
    match effect {
        Effect::Read => "read",
        Effect::WriteLocal => "write_local",
        Effect::WriteRemote => "write_remote",
    }
}

/// The SHA-256 of some bytes, lowercase hex, as the core names a file.
pub fn sha(bytes: &[u8]) -> String {
    format!("{:x}", sha2::Sha256::digest(bytes))
}

/// A name folded for ordering and searching, as every head's `sort` is: lowercase, each run of
/// characters that are neither letters nor digits read as one space.
fn fold(name: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in name.chars() {
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.extend(c.to_lowercase());
        } else {
            gap = true;
        }
    }
    out
}

/// A refusal as the core's envelope carries it.
fn refused(code: &str, message: &str, detail: Value) -> Value {
    json!({ "status": "error", "error": { "code": code, "message": message, "detail": detail } })
}

fn ok(data: Value) -> Value {
    json!({ "status": "ok", "data": data })
}

/// The core, stood in for: what one device with no account holds of its one project, and the
/// kernel it runs.
pub struct Device<'a> {
    manifest: Manifest,
    answer: &'a dyn Fn(&ModuleCall) -> Answer,
    /// Each stream's documents, by key.
    pub streams: BTreeMap<String, Map<String, Value>>,
    /// The bytes of every file the device holds, by their checksum.
    pub bytes: BTreeMap<String, Vec<u8>>,
    /// What the kernel asked of the core, in order: the command and its arguments.
    pub asked: Vec<(String, Value)>,
    next_id: u64,
}

impl<'a> Device<'a> {
    /// A device that holds nothing, running the kernel `answer` of the plugin `manifest`
    /// declares. The manifest is admitted first as the core admits one when a plugin is
    /// installed: every fault it has stops the test.
    pub fn new(manifest: &Value, answer: &'a dyn Fn(&ModuleCall) -> Answer) -> Self {
        let mut manifest: Manifest = serde_json::from_value(manifest.clone())
            .unwrap_or_else(|error| panic!("the manifest is not one the door reads: {error}"));
        if let Err(refused) = check_plugin_manifest(&manifest) {
            let faults: Vec<String> = refused
                .faults
                .iter()
                .map(|fault| format!("{}: {}", fault.at, fault.fault))
                .collect();
            panic!(
                "the manifest is not one the door admits:\n{}",
                faults.join("\n")
            );
        }
        manifest.resolve_read_sets();
        Self {
            manifest,
            answer,
            streams: BTreeMap::new(),
            bytes: BTreeMap::new(),
            asked: Vec::new(),
            next_id: 1,
        }
    }

    /// Allocates a unique 20-character opaque base62 model identifier in this stand-in device.
    fn allocate_model_id(&mut self) -> String {
        loop {
            let seed = self.next_id;
            self.next_id += 1;
            let mut salt = 0u64;
            let candidate = ds_core_door_manifest::ids::opaque_model_id_with(|_| {
                salt += 1;
                sha2::Sha256::digest(format!("standin-model-id-{seed}-{salt}").as_bytes()).to_vec()
            })
            .expect("sha256 yields unbiased opaque id");
            let taken = self
                .streams
                .get(HEADS)
                .is_some_and(|heads| heads.contains_key(&candidate));
            if !taken {
                return candidate;
            }
        }
    }

    /// A command as the manifest declares it.
    fn descriptor(&self, command: &str) -> CommandDescriptor {
        self.manifest
            .commands
            .iter()
            .find(|declared| declared.id == command)
            .unwrap_or_else(|| panic!("{command} is not declared by the manifest"))
            .clone()
    }

    /// A document as a call is handed it.
    fn handed(value: &Value) -> Value {
        json!({ "value": value, "sha256": sha(value.to_string().as_bytes()) })
    }

    /// The documents a call of `declared` is handed: those of the streams it reads, and those of
    /// the streams its `document` arguments name. A document an argument names and the device
    /// does not hold is handed as none.
    fn documents(&self, declared: &CommandDescriptor, args: &Map<String, Value>) -> Value {
        let mut streams: Vec<&str> = declared.reads.iter().map(|read| read.stream()).collect();
        let mut named: Vec<(&str, &str)> = Vec::new();
        for (name, property) in &declared.arguments.properties {
            let Some(stream) = property.stream.as_deref() else {
                continue;
            };
            let of_documents = property.kind == Kind::Document
                || property
                    .items
                    .as_ref()
                    .is_some_and(|item| item.kind == ItemKind::Document);
            if !of_documents {
                continue;
            }
            streams.push(stream);
            match args.get(name) {
                Some(Value::String(key)) => named.push((stream, key)),
                Some(Value::Array(keys)) => {
                    named.extend(
                        keys.iter()
                            .filter_map(Value::as_str)
                            .map(|key| (stream, key)),
                    );
                }
                _ => {}
            }
        }
        let mut handed = Map::new();
        for stream in streams {
            let documents: Map<String, Value> = self
                .streams
                .get(stream)
                .into_iter()
                .flatten()
                .map(|(key, value)| (key.clone(), Self::handed(value)))
                .collect();
            handed
                .entry(stream.to_owned())
                .or_insert(Value::Object(documents));
        }
        for (stream, key) in named {
            if handed[stream].get(key).is_none() {
                handed[stream][key] = Value::Null;
            }
        }
        Value::Object(handed)
    }

    /// A file by its place, `{stream, key, file}`, as the core hands it: the document must name
    /// it. Its bytes go with it only where the argument asks for them (`bytes`).
    fn file_in(&self, place: &Value, bytes: bool) -> Value {
        let word = |member: &str| {
            place[member]
                .as_str()
                .unwrap_or_else(|| panic!("a file's place says its {member}: {place}"))
        };
        let (stream, key, digest) = (word("stream"), word("key"), word("file"));
        let blob = self
            .streams
            .get(stream)
            .and_then(|documents| documents.get(key))
            .and_then(|document| document["blobs"].as_array())
            .and_then(|blobs| blobs.iter().find(|blob| blob["digest"] == digest))
            .unwrap_or_else(|| panic!("{stream}/{key} names no file {digest}"));
        self.file_of(blob, bytes)
    }

    /// A file a document's `blobs` names, as the core hands it.
    fn file_of(&self, blob: &Value, bytes: bool) -> Value {
        let digest = blob["digest"].as_str().unwrap_or_default();
        let held = self
            .bytes
            .get(digest)
            .unwrap_or_else(|| panic!("the device holds no bytes of {digest}"));
        let mut file = json!({ "digest": digest, "size": held.len(),
            "media_type": blob["media_type"].as_str().unwrap_or("application/octet-stream"),
            "name": blob["name"].as_str().unwrap_or_default() });
        if bytes {
            file["base64"] = json!(B64.encode(held));
        }
        file
    }

    /// The files a call of `declared` is handed, by its arguments: a `file` argument given by
    /// its place, under the argument's name; a `document` argument that asks for bytes, each
    /// file its document names and the device holds, as `<argument>.<n>` (a list of documents:
    /// `<argument>.<i>.<n>`).
    fn files(&self, declared: &CommandDescriptor, args: &Map<String, Value>) -> Map<String, Value> {
        let mut files = Map::new();
        let of_document =
            |files: &mut Map<String, Value>, under: String, stream: &str, key: &str| {
                let blobs = self
                    .streams
                    .get(stream)
                    .and_then(|documents| documents.get(key))
                    .and_then(|document| document["blobs"].as_array().cloned())
                    .unwrap_or_default();
                for (n, blob) in blobs.iter().enumerate() {
                    if blob["digest"]
                        .as_str()
                        .is_some_and(|digest| self.bytes.contains_key(digest))
                    {
                        files.insert(format!("{under}.{n}"), self.file_of(blob, true));
                    }
                }
            };
        for (name, property) in &declared.arguments.properties {
            let stream = property.stream.as_deref().unwrap_or_default();
            match (property.kind, args.get(name)) {
                (Kind::File, Some(place)) if place.is_object() => {
                    files.insert(name.clone(), self.file_in(place, property.bytes));
                }
                (Kind::File, Some(given)) => panic!(
                    "{}: this stand-in hands a file by its place {{stream, key, file}}, not {given}",
                    declared.id
                ),
                (Kind::Document, Some(Value::String(key))) if property.bytes => {
                    of_document(&mut files, name.clone(), stream, key);
                }
                (Kind::Array, Some(Value::Array(keys)))
                    if property.bytes
                        && property
                            .items
                            .as_ref()
                            .is_some_and(|item| item.kind == ItemKind::Document) =>
                {
                    for (i, key) in keys.iter().filter_map(Value::as_str).enumerate() {
                        of_document(&mut files, format!("{name}.{i}"), stream, key);
                    }
                }
                _ => {}
            }
        }
        files
    }

    /// The bytes of the file a place names.
    pub fn bytes_at(&self, place: &Value) -> &[u8] {
        let digest = place["file"].as_str().unwrap_or_default();
        self.bytes
            .get(digest)
            .unwrap_or_else(|| panic!("the device holds no bytes of {place}"))
    }

    /// A file a person brings, kept in a stream of the device under `key`: its place, to hand a
    /// command that brings a model from a file.
    pub fn give(
        &mut self,
        stream: &str,
        key: &str,
        name: &str,
        media_type: &str,
        bytes: &[u8],
    ) -> Value {
        let digest = sha(bytes);
        self.bytes.insert(digest.clone(), bytes.to_vec());
        self.streams.entry(stream.to_owned()).or_default().insert(
            key.to_owned(),
            json!({ "blobs": [{ "digest": digest, "media_type": media_type, "name": name }] }),
        );
        json!({ "stream": stream, "key": key, "file": digest })
    }

    /// A model's head as the project holds it.
    pub fn head(&self, model: &str) -> Value {
        self.streams
            .get(HEADS)
            .and_then(|heads| heads.get(model))
            .cloned()
            .unwrap_or_else(|| panic!("the project holds no model {model}"))
    }

    /// The place of a model's latest content, among the heads.
    pub fn latest(&self, model: &str) -> Value {
        json!({ "stream": HEADS, "key": model, "file": self.head(model)["digest"] })
    }

    /// The core's answer to one of the three commands a kernel may hand it, as the core answers:
    /// a save is the model's next revision over the base it names, a list is the heads of one
    /// kind, a keep is a record made from its source's latest revision.
    fn core(&mut self, from: &str, command: &str, args: &Value) -> Value {
        assert!(
            ONE_PATH.iter().any(|(known, _)| *known == command),
            "{from} asked the core for {command}: not the one path a kind takes toward a project \
             (model.save, model.list, artifact.keep)"
        );
        assert_eq!(
            args["project"], PROJECT,
            "{from} asked {command} for another project than the one it was called for"
        );
        self.asked.push((command.to_owned(), args.clone()));
        let word = |member: &str| args[member].as_str().unwrap_or_default().to_owned();
        match command {
            "model.save" => {
                let base = args
                    .get("base")
                    .and_then(Value::as_str)
                    .filter(|base| !base.is_empty());
                let raw_model = word("model");
                let model = if raw_model.is_empty() {
                    if base.is_some() {
                        return refused(
                            "invalid_arguments",
                            "The arguments do not fit the command.",
                            json!({ "faults": [{ "argument": "model", "fault": "missing",
                                "expected": "a model id when saving over a base" }] }),
                        );
                    }
                    self.allocate_model_id()
                } else {
                    raw_model
                };
                // A kernel's save states the facts of its content; a person's own line to the core
                // states what they choose and the core takes it.
                let missing = if from == PERSON { Vec::new() } else { facts_missing(&args["facts"]) };
                assert!(
                    missing.is_empty(),
                    "{from} handed the core a save of {model} that does not state {}: every kind's save states three facts of its \
                     content (manifest_model_id, model_schema_version, engine_version), and a shared project refuses a save \
                     without them",
                    missing.join(", ")
                );
                // The number of a save is the Brain's alone, every kind alike: a kind that counts its
                // saves itself is stopped.
                assert!(
                    args["facts"].get("manifest_model_revision").is_none(),
                    "{from} handed the core a save of {model} that numbers itself (manifest_model_revision): which save it \
                     is, is the Brain's to say, never a kind's"
                );
                let held = self
                    .streams
                    .get(HEADS)
                    .and_then(|heads| heads.get(&model))
                    .cloned();
                let mut head = match (held, base) {
                    (None, Some(base)) => {
                        return refused(
                            "model_unknown",
                            "This device holds no such model in the project.",
                            json!({ "model": model, "base": base }),
                        );
                    }
                    (Some(held), None) => {
                        if held.pointer("/metadata/is_deleted") == Some(&Value::Bool(true)) {
                            return refused(
                                "model_deleted",
                                "This model is deleted and cannot be saved.",
                                json!({ "model": model, "deleted": true }),
                            );
                        }
                        return refused(
                            "model_exists",
                            "A model with this id is already in the project.",
                            json!({ "model": model, "latest": { "revision": held["revision"] } }),
                        );
                    }
                    (Some(held), Some(base)) => {
                        if held.pointer("/metadata/is_deleted") == Some(&Value::Bool(true)) {
                            return refused(
                                "model_deleted",
                                "This model is deleted and cannot be saved.",
                                json!({ "model": model, "deleted": true }),
                            );
                        }
                        // What this copy last sent is the head's content: nobody's change is lost.
                        let own =
                            !word("sent").is_empty() && held["digest"] == word("sent").as_str();
                        if held["revision"] != base && !own {
                            return refused(
                                "model_base_moved",
                                "This model was saved after the revision your work rests on. Your work is kept on this device.",
                                json!({ "model": model, "mine": { "base": base },
                                        "latest": { "revision": held["revision"] } }),
                            );
                        }
                        held
                    }
                    (None, None) => {
                        json!({ "id": model, "kind": args["kind"], "name": args["name"],
                        "version": 0, "tags": [], "lock": null,
                        "made": { "by": "", "at": NOW_SAID } })
                    }
                };
                let file = self.file_in(&args["file"], false);
                if let Some(name) = args
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|name| !name.is_empty())
                {
                    head["name"] = json!(name);
                }
                head["saved"] = json!({ "by": "", "at": NOW_SAID });
                let rests_on = head.get("revision").cloned().unwrap_or(Value::Null);
                // The device's own project has no backend: a save is named by its bytes, as the
                // core names it (the same bytes, the same name), and nothing counts it.
                let digest = file["digest"].as_str().unwrap_or_default();
                let revision = format!("c{}", &sha(format!("{digest}\n").as_bytes())[..24]);
                let mut version_of = args
                    .get("facts")
                    .filter(|facts| facts.is_object())
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                version_of["revision_id"] = json!(revision);
                if base.is_some() {
                    version_of["expected_head_revision_id"] = rests_on;
                }
                head["revision"] = json!(revision);
                head["version_of"] = version_of;
                head["digest"] = file["digest"].clone();
                head["size"] = file["size"].clone();
                head["sort"] = json!(fold(head["name"].as_str().unwrap_or_default()));
                head["blobs"] = json!([{ "digest": file["digest"], "size": file["size"],
                    "media_type": file["media_type"], "name": file["name"],
                    "version_of": head["version_of"] }]);
                let kept = json!([{ "stream": HEADS, "key": model, "sha256": sha(head.to_string().as_bytes()) }]);
                // The device holds what it saved, as the core records it beside the head.
                self.streams
                    .entry(ds_core_door::MODEL_HELD.to_owned())
                    .or_default()
                    .insert(model.clone(), ds_core_door_manifest::model_held_of(&head, NOW_SAID));
                self.streams
                    .entry(HEADS.to_owned())
                    .or_default()
                    .insert(model.clone(), head);
                ok(
                    // No backend numbers it: its content's name, nothing that reads as a revision
                    // or a version.
                    json!({ "model": model, "content_digest": revision, "state": "waiting",
                           "documents": kept, "saved_over": false }),
                )
            }
            "model.list" => {
                let kind = args.get("kind").and_then(Value::as_str);
                let models: Vec<Value> = self
                    .streams
                    .get(HEADS)
                    .into_iter()
                    .flat_map(Map::values)
                    .filter(|head| {
                        head.pointer("/metadata/is_deleted") != Some(&Value::Bool(true)) && kind.is_none_or(|kind| head["kind"] == kind)
                    })
                    .map(|head| {
                        // A row as the core answers it: what a list shows, and the content with
                        // whether this device holds it.
                        let content: Vec<Value> = head["blobs"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|blob| {
                                json!({ "name": blob["name"], "media_type": blob["media_type"],
                                    "size": blob["size"], "digest": blob["digest"], "held": true })
                            })
                            .collect();
                        let mut row = json!({ "id": head["id"], "kind": head["kind"], "name": head["name"],
                            "content_digest": head["revision"], "saved": head["saved"],
                            "tags": head["tags"], "lock": head["lock"], "deleted": head.pointer("/metadata/is_deleted") == Some(&Value::Bool(true)),
                            "here": true, "content": content });
                        // Its size is said where it has one.
                        if head["size"].as_u64().is_some_and(|size| size > 0) {
                            row["size"] = head["size"].clone();
                        }
                        // The copy this device holds against the head, and the label's words.
                        let held = self
                            .streams
                            .get(ds_core_door::MODEL_HELD)
                            .and_then(|held| held.get(head["id"].as_str().unwrap_or_default()));
                        if let (Some(row), Value::Object(copy)) = (
                            row.as_object_mut(),
                            ds_core_door_manifest::model_copy_against_head(held, head, "en"),
                        ) {
                            row.extend(copy);
                        }
                        // The device's own project: no version, no number, nothing said of them.
                        if let Some(row) = row.as_object_mut() {
                            for member in ["version", "revisions", "said", "held", "newer"] {
                                row.remove(member);
                            }
                        }
                        row
                    })
                    .collect();
                ok(json!({ "models": models, "matching": models.len() }))
            }
            _ => {
                let source = word("source");
                if !source.is_empty() {
                    let Some(head) = self.streams.get(HEADS).and_then(|heads| heads.get(&source))
                    else {
                        return refused(
                            "model_unknown",
                            "This device holds no such model in the project.",
                            json!({ "source": source }),
                        );
                    };
                    if head.pointer("/metadata/is_deleted") == Some(&Value::Bool(true)) {
                        return refused(
                            "artifact_source_stale",
                            "It was made from a model that has been deleted.",
                            json!({ "source": source, "deleted": true }),
                        );
                    }
                    if head["revision"] != args["revision"] {
                        return refused(
                            "artifact_source_stale",
                            "It was made from a revision that is no longer the source's latest.",
                            json!({ "source": source, "made_from": args["revision"], "latest": head["revision"] }),
                        );
                    }
                }
                let record = word("record");
                assert!(
                    !record.is_empty() && !word("kind").is_empty(),
                    "{from} keeps an artifact with its record and its kind: {args}"
                );
                let mut blobs = Vec::new();
                if args.get("file").is_some_and(Value::is_object) {
                    let file = self.file_in(&args["file"], false);
                    blobs.push(json!({ "digest": file["digest"], "size": file["size"],
                        "media_type": file["media_type"], "name": file["name"] }));
                }
                let records = self.streams.entry(RECORDS.to_owned()).or_default();
                let edition = records
                    .get(&record)
                    .and_then(|held| held["edition"].as_u64())
                    .unwrap_or(0)
                    + 1;
                let under = record
                    .split('/')
                    .next()
                    .filter(|first| !first.is_empty())
                    .unwrap_or("project")
                    .to_owned();
                let mut value = json!({ "kind": args["kind"], "source": under, "edition": edition, "blobs": blobs,
                    "sources": if source.is_empty() { json!([]) } else { json!([{ "model": source, "revision": args["revision"] }]) } });
                if args.get("facts").is_some_and(Value::is_object) {
                    value["facts"] = args["facts"].clone();
                }
                let kept = json!([{ "stream": RECORDS, "key": record, "sha256": sha(value.to_string().as_bytes()) }]);
                records.insert(record.clone(), value);
                ok(
                    json!({ "record": record, "kind": args["kind"], "source": under, "edition": edition,
                        "state": "waiting", "documents": kept }),
                )
            }
        }
    }

    /// One of the path's three commands asked of the core as a person's line asks it, with no
    /// kernel between: its envelope. Not counted among what the kernel asked.
    pub fn ask(&mut self, command: &str, args: Value) -> Value {
        let envelope = self.core(PERSON, command, &args);
        self.asked.pop();
        envelope
    }

    /// Holds a command the kernel has the core run to what its own command declares: named among
    /// its `invokes`, and changing no more than it says it does.
    fn may_invoke(declared: &CommandDescriptor, invoked: &str) {
        let command = &declared.id;
        assert!(
            declared.invokes.iter().any(|named| named == invoked),
            "{command} has the core run {invoked}, which it does not declare (invokes)"
        );
        if let Some((_, theirs)) = ONE_PATH.iter().find(|(known, _)| *known == invoked) {
            assert!(
                weight(*theirs) <= weight(declared.effect),
                "{command} ({}) has the core run {invoked} ({}), which changes more than its own command says it does (effect)",
                written(declared.effect),
                written(*theirs)
            );
        }
    }

    /// One command as the core runs it, round after round, for the active project. Its
    /// arguments are checked against what it declares, as the core checks them before it calls;
    /// it is handed the documents of the streams it reads and of its `document` arguments, and
    /// the files its arguments name; the file parts and the core's own commands it asks for are
    /// answered, what it commits is kept, what it asks next is run. The kernel's own refusal is
    /// answered as it is; leaving the path stops the test.
    pub fn run(&mut self, command: &str, args: Value) -> Answer {
        let declared = self.descriptor(command);
        assert!(
            declared.authority == Authority::None,
            "{command} needs no account: a kind's life is whole on a device with none"
        );
        assert_eq!(
            args["project"], PROJECT,
            "{command} is called for the active project"
        );
        let given = args.as_object().cloned().unwrap_or_default();
        let args = match check_args(&declared.arguments, &given) {
            Ok(args) => args,
            Err(faults) => {
                let mut refusal =
                    Refusal::new("invalid_arguments", "The arguments do not fit the command.");
                let faults: Vec<Value> = faults.iter().map(|fault| fault.to_json()).collect();
                refusal.detail = Some(json!({ "faults": faults }));
                return Err(refusal);
            }
        };
        let mut call: ModuleCall =
            serde_json::from_value(json!({ "command": command, "args": args,
            "documents": self.documents(&declared, &args), "files": self.files(&declared, &args),
            "language": "en", "now": 1_794_000_000u64, "nonce": "n" }))
            .unwrap_or_else(|error| panic!("{command}: its call could not be made: {error}"));
        for _ in 0..16 {
            let reply = match (self.answer)(&call) {
                Ok(reply) => reply,
                Err(refusal) => {
                    assert!(
                        declared
                            .refusals
                            .iter()
                            .any(|known| known.code == refusal.code),
                        "{command} refused with {}, which it does not declare (refusals): the core answers such a refusal as a defect of the plugin",
                        refusal.code
                    );
                    return Err(refusal);
                }
            };
            let Some(needs) = reply.needs.clone() else {
                return self.keep(&declared, reply);
            };
            assert!(
                needs.http.is_empty(),
                "{command} asked for a request: a kernel reaches nothing of a backend"
            );
            assert!(
                needs.layers.is_empty()
                    && needs.documents.is_empty()
                    && needs.layer_ranges.is_empty()
                    && needs.public_ranges.is_empty(),
                "{command} asked for something this stand-in does not carry (a layer, a document by key, a range)"
            );
            if needs.file_parts.is_empty() && needs.invocations.is_empty() && needs.bring.is_empty() {
                return self.keep(&declared, reply);
            }
            // Files it needs on the device: this stand-in holds what it was given and brings
            // nothing more, so a file it does not hold comes back not held, with why. As the core
            // holds it: one round in a call, asked with nothing else.
            if !needs.bring.is_empty() {
                assert!(
                    needs.file_parts.is_empty() && needs.invocations.is_empty(),
                    "{command} asked for files to be brought and for something else in one answer"
                );
                assert!(call.brought.is_empty(), "{command} asked for files to be brought a second time in one call");
                assert!(needs.bring.len() <= ds_core_door::BRING_LIMIT, "{command} asked for more than 1,000 files");
            }
            for wanted in &needs.bring {
                let held = self.bytes.contains_key(&wanted.file);
                call.brought.push(
                    serde_json::from_value(json!({ "stream": wanted.stream, "key": wanted.key,
                        "file": wanted.file, "held": held,
                        "reason": (!held).then(|| json!({ "code": "file_not_fetched",
                            "message": "This stand-in device does not hold the file." })) }))
                    .expect("a file brought as a call is handed it"),
                );
            }
            for part in &needs.file_parts {
                let bytes = self.bytes.get(&part.digest).unwrap_or_else(|| {
                    panic!(
                        "{command} asked for bytes the device does not hold: {}",
                        part.digest
                    )
                });
                let from = (part.from as usize).min(bytes.len());
                let to = bytes.len().min(from + part.length as usize);
                call.file_parts.push(
                    serde_json::from_value(json!({ "digest": part.digest, "from": part.from,
                        "base64": B64.encode(&bytes[from..to]) }))
                    .expect("a part as a call is handed it"),
                );
            }
            for asked in &needs.invocations {
                Self::may_invoke(&declared, &asked.command);
                let envelope =
                    self.core(command, &asked.command, &Value::Object(asked.args.clone()));
                call.invoked.push(
                    serde_json::from_value(json!({ "key": asked.key, "envelope": envelope }))
                        .expect("an answer as a call is handed it"),
                );
            }
            call.kept = needs.kept.clone();
            call.documents = serde_json::from_value(self.documents(&declared, &args))
                .expect("documents as a call is handed them");
        }
        panic!("{command} kept asking after 16 rounds");
    }

    /// [`Device::run`], for a command that must answer: its refusal stops the test in its words.
    pub fn ok(&mut self, command: &str, args: Value) -> Reply {
        self.run(command, args)
            .unwrap_or_else(|refusal| panic!("{command}: {}: {}", refusal.code, refusal.message))
    }

    /// Keeps what an answer made and committed, then runs what it hands the core (`then`), as
    /// the core does: the first of those refused becomes the command's answer.
    fn keep(&mut self, declared: &CommandDescriptor, mut reply: Reply) -> Answer {
        let command = declared.id.as_str();
        // Files it hands to be sent: as the core does, each kept (made, or held already) and named
        // with its class in its document's blobs, in a stream its command writes.
        for upload in std::mem::take(&mut reply.upload) {
            assert!(
                declared.writes.contains(&upload.stream),
                "{command} hands a file to send in {}, which it does not declare (writes)",
                upload.stream
            );
            assert!(
                ds_core_door::UPLOAD_CLASSES.contains(&upload.class.as_str()),
                "{command} hands a file of class {:?}: model, file or artifact",
                upload.class
            );
            let (digest, size) = match (&upload.base64, &upload.digest) {
                (Some(base64), None) => {
                    let bytes = B64
                        .decode(base64)
                        .unwrap_or_else(|_| panic!("{command} handed a file to send that is not base64"));
                    let digest = sha(&bytes);
                    let size = bytes.len();
                    self.bytes.insert(digest.clone(), bytes);
                    (digest, size)
                }
                (None, Some(digest)) => {
                    let size = self
                        .bytes
                        .get(digest)
                        .unwrap_or_else(|| panic!("{command} handed a file to send the device does not hold"))
                        .len();
                    (digest.clone(), size)
                }
                _ => panic!("{command} handed a file to send with its bytes and a digest, or neither"),
            };
            let document = self
                .streams
                .entry(upload.stream.clone())
                .or_default()
                .entry(upload.key.clone())
                .or_insert_with(|| json!({}));
            let mut blobs: Vec<Value> = document["blobs"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|named| named["digest"] != json!(digest))
                .collect();
            blobs.push(json!({ "digest": digest, "size": size, "media_type": upload.media_type,
                "name": upload.name, "class": upload.class }));
            document["blobs"] = json!(blobs);
        }
        for made in &reply.made {
            let bytes = B64
                .decode(&made.base64)
                .unwrap_or_else(|_| panic!("{command} made a file that is not base64"));
            self.bytes.insert(sha(&bytes), bytes);
        }
        for op in &reply.commit {
            assert_ne!(
                op.stream, HEADS,
                "{command} wrote {HEADS} itself: a model's head is the core's to write, by model.save"
            );
            assert!(
                declared.writes.contains(&op.stream),
                "{command} wrote {}, which it does not declare (writes)",
                op.stream
            );
            let stream = self.streams.entry(op.stream.clone()).or_default();
            if let Some(put) = &op.put {
                stream.insert(put.key.clone(), put.value.clone());
            }
            if let Some(delete) = &op.delete {
                stream.remove(&delete.key);
            }
        }
        let mut ran = Vec::new();
        for then in &reply.then {
            Self::may_invoke(declared, &then.command);
            let envelope = self.core(command, &then.command, &Value::Object(then.args.clone()));
            if envelope["status"] != "ok" {
                let error = &envelope["error"];
                let mut refusal = Refusal::new(
                    error["code"].as_str().unwrap_or_default(),
                    error["message"].as_str().unwrap_or_default(),
                );
                let mut detail = error["detail"].clone();
                detail["then"] = json!(then.command);
                detail["kept"] = json!(true);
                refusal.detail = Some(detail);
                return Err(refusal);
            }
            ran.push(json!({ "command": then.command, "envelope": envelope }));
        }
        if !ran.is_empty() && reply.data.is_object() {
            reply.data["then"] = json!(ran);
        }
        Ok(reply)
    }

    /// MADE: the project holds the model, of the kind, under the name given.
    pub fn made(&self, model: &str, kind: &str, name: &str) {
        let head = self.head(model);
        assert_eq!(head["kind"], kind, "the model made is of the kind: {head}");
        assert_eq!(head["name"], name, "under the name given: {head}");
        assert_ne!(head.pointer("/metadata/is_deleted"), Some(&Value::Bool(true)), "{head}");
    }

    /// SAVED: the model's head is its next revision over `base`, the revision the work rested on.
    pub fn saved_over(&self, model: &str, base: &Value) {
        let head = self.head(model);
        assert_ne!(
            head["revision"], *base,
            "a save is the model's next revision"
        );
        assert_eq!(
            head["version_of"]["expected_head_revision_id"], *base,
            "over the revision it rested on: {head}"
        );
        let (_, save) = self
            .asked
            .iter()
            .rev()
            .find(|(command, _)| command == "model.save")
            .expect("saved by the core's model.save");
        assert_eq!(save["base"], *base, "the save named its base: {save}");
    }

    /// RUN: the last thing kept is an artifact of `kind`, made from `model` at its latest
    /// revision. Its arguments, for the kind's own checks.
    pub fn kept_from(&self, model: &str, kind: &str) -> Value {
        let (_, keep) = self
            .asked
            .iter()
            .rev()
            .find(|(command, _)| command == "artifact.keep")
            .expect("kept by the core's artifact.keep");
        assert_eq!(keep["kind"], kind, "{keep}");
        assert_eq!(keep["source"], model, "made from the model: {keep}");
        assert_eq!(
            keep["revision"],
            self.head(model)["revision"],
            "from its latest revision: {keep}"
        );
        keep.clone()
    }

    /// EXPORTED: the answer made one file a person opens. Its bytes, for the kind's own check.
    pub fn exported(reply: &Reply) -> Vec<u8> {
        let made = reply.made.first().expect("an export makes one file");
        B64.decode(&made.base64).expect("a made file is base64")
    }

    /// The whole flow asked the core for the one path only, and something of it: at least one
    /// save and one keep.
    pub fn only_the_one_path(&self) {
        let asked: Vec<&str> = self
            .asked
            .iter()
            .map(|(command, _)| command.as_str())
            .collect();
        assert!(
            asked
                .iter()
                .all(|command| ONE_PATH.iter().any(|(known, _)| known == command)),
            "{asked:?}"
        );
        for needed in ["model.save", "artifact.keep"] {
            assert!(
                asked.contains(&needed),
                "the flow never asked {needed}: {asked:?}"
            );
        }
    }
}

/// DECLARED: the manifest declares the kind as a model, and each command of its flow needs no
/// account.
pub fn declared(manifest: &Value, kind: &str, commands: &[&str]) {
    let found = manifest["kinds"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|declared| declared["id"] == kind)
        .unwrap_or_else(|| panic!("the manifest declares no kind {kind}"));
    assert_eq!(
        found["role"], "model",
        "{kind} is what a person authors: its role is model"
    );
    for command in commands {
        let declared = manifest["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|declared| declared["id"] == *command)
            .unwrap_or_else(|| panic!("the manifest declares no command {command}"));
        assert_eq!(declared["authority"], "none", "{command} needs no account");
    }
}

/// BOTH LANGUAGES: every kind says its name and its plural in English and in French.
pub fn in_both_languages(manifest: &Value) {
    for kind in manifest["kinds"]
        .as_array()
        .expect("the manifest declares its kinds")
    {
        both(&kind["label"], &format!("{}'s name", kind["id"]));
        both(&kind["plural"], &format!("{}'s plural", kind["id"]));
    }
}

/// ITS PLACE: the plugin has an entry in the ribbon group named (one of the reserved places),
/// worded in both languages.
pub fn has_a_place_in(manifest: &Value, group: &str) {
    let item = manifest["ribbon"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["group"] == group)
        .unwrap_or_else(|| panic!("the plugin has no entry in the ribbon's {group}"));
    both(&item["label"], "its entry in the ribbon");
}

fn both(words: &Value, what: &str) {
    assert!(
        words["en"].as_str().is_some_and(|said| !said.is_empty())
            && words["fr"].as_str().is_some_and(|said| !said.is_empty()),
        "{what} is said in English and in French: {words}"
    );
}
