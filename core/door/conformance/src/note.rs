//! A made-up kind that conforms: a note, which is a text a person types. It is the example a
//! plugin's author reads, the kind this crate's own test proves the conformance on, and the kind
//! a core runs through itself and through [`crate::Device`] to hold the stand-in to the core.
//!
//! Its kernel can be told to leave the path one way ([`Fault`]), for the controls.

use base64::Engine as _;
use ds_core_door::{
    Answer, CommitOp, Invocation, InvocationNeed, MadeFile, ModuleCall, Needs, Refusal, Reply,
};
use serde_json::{Map, Value, json};

use crate::{HEADS, sha};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// The note's kind.
pub const KIND: &str = "note.note";
/// The kind of what its run keeps.
pub const COUNT: &str = "note.word_count";
/// The commands of its flow.
pub const COMMANDS: [&str; 8] = [
    "note.new",
    "note.bring",
    "note.notes",
    "note.edit",
    "note.save",
    "note.text",
    "note.count",
    "note.export",
];

/// One way a kernel leaves the path; `None` conforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    None,
    /// Writes the model's head itself.
    WritesTheHead,
    /// Asks for a request.
    AsksARequest,
    /// Has the core run a command that is not of the one path.
    AsksOffThePath,
    /// Hands the core another project than the one it was called for.
    AnotherProject,
    /// Writes a stream its command does not declare.
    WritesUndeclared,
    /// Saves a model without stating the facts of its content.
    OmitsFacts,
    /// Saves a model with a number of its own for the save (the number is the Brain's alone).
    NumbersItself,
}

/// The note plugin's manifest, as the door admits one.
pub fn manifest() -> Value {
    let words = |en: &str, fr: &str| json!({ "en": en, "fr": fr });
    let project =
        || json!({ "type": "string", "description": words("The project.", "Le projet.") });
    let text = |en: &str, fr: &str| json!({ "type": "string", "description": words(en, fr) });
    let file = |bytes: bool| {
        let mut file = json!({ "type": "file", "description": words("The note's file.", "Le fichier de la note.") });
        if bytes {
            file["bytes"] = json!(true);
        }
        file
    };
    let model = || {
        json!({ "type": "document", "stream": HEADS, "bytes": true,
        "description": words("The note, among the project's models.", "La note, parmi les modèles du projet.") })
    };
    let refusal = |code: &str, class: &str, en: &str, fr: &str| {
        json!({ "code": code, "class": class, "when": words(en, fr),
            "remedy": words("Read the project's latest, then do it again.", "Relisez la dernière version du projet, puis recommencez.") })
    };
    let command = |id: &str, properties: Value, effect: &str, writes: Value, invokes: Value| {
        let required: Vec<&String> = properties
            .as_object()
            .into_iter()
            .flat_map(Map::keys)
            .collect();
        // What each step may refuse with: the note that could not be read, and, for a save, the
        // core's refusal of a base that is no longer the latest, answered as the command's own.
        let mut refusals = vec![refusal(
            "note_unread",
            "failed",
            "The note could not be read.",
            "La note n’a pas pu être lue.",
        )];
        if id == "note.save" {
            refusals.push(refusal(
                "model_base_moved",
                "conflict",
                "The note was saved after the revision the work rests on.",
                "La note a été enregistrée après la révision sur laquelle repose le travail.",
            ));
        }
        json!({ "id": id, "refusals": refusals,
            "summary": words("A step of a note's life.", "Une étape de la vie d’une note."),
            "purpose": words("Part of the made-up kind every conformance is proven on.", "Partie du genre inventé sur lequel la conformité est prouvée."),
            "output": "{…}", "effect": effect, "confirmation": "none", "authority": "none",
            "arguments": { "type": "object", "properties": properties, "required": required },
            "writes": writes, "invokes": invokes })
    };
    let stream = |id: &str, en: &str, fr: &str| json!({ "id": id, "part": "note", "label": words(en, fr), "blobs": true });
    json!({
        "plugin": "note",
        "namespaces": ["note"],
        "streams": [
            stream("note.work", "A new note's text", "Le texte d’une nouvelle note"),
            stream("note.drafts", "Drafts", "Brouillons"),
            stream("note.results", "Counts", "Décomptes"),
            stream("note.given", "Files brought", "Fichiers apportés"),
        ],
        "kinds": [{ "id": KIND, "role": "model", "label": words("Note", "Note"), "plural": words("Notes", "Notes"),
            "content": [{ "name": "note", "content_types": ["text/plain"], "required": true }] }],
        "commands": [
            command("note.new", json!({ "project": project(), "name": text("Its name.", "Son nom.") }),
                "write_local", json!(["note.work"]), json!(["model.save"])),
            command("note.bring", json!({ "project": project(), "name": text("Its name.", "Son nom."), "file": file(false) }),
                "write_local", json!([]), json!(["model.save"])),
            command("note.notes", json!({ "project": project() }), "read", json!([]), json!(["model.list"])),
            command("note.edit", json!({ "project": project(), "model": text("The note.", "La note."), "file": file(true),
                "text": text("The line typed.", "La ligne saisie.") }), "write_local", json!(["note.drafts"]), json!([])),
            command("note.save", json!({ "project": project(), "model": text("The note.", "La note."), "file": file(false),
                "base": text("The revision the work rests on.", "La révision sur laquelle repose le travail.") }),
                "write_local", json!(["note.drafts"]), json!(["model.save"])),
            command("note.text", json!({ "project": project(), "file": file(true) }), "read", json!([]), json!([])),
            command("note.count", json!({ "project": project(), "model": model() }),
                "write_local", json!(["note.results"]), json!(["artifact.keep"])),
            command("note.export", json!({ "project": project(), "model": model() }), "read", json!([]), json!([])),
        ],
        "ribbon": { "items": [{ "id": "note.notes_entry", "group": "project.data", "label": words("Notes", "Notes"),
            "icon": "note", "order": 70, "invocation": { "command": "note.notes", "args": {} } }] },
    })
}

fn args_of(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn made(text: &str, name: &str) -> (MadeFile, String) {
    let file = MadeFile::new(B64.encode(text.as_bytes()), "text/plain", name.to_owned());
    (file, sha(text.as_bytes()))
}

fn put(stream: &str, key: &str, digest: &str, size: usize, name: &str) -> CommitOp {
    CommitOp::put(
        stream.to_owned(),
        key.to_owned(),
        json!({ "blobs": [{ "digest": digest, "size": size, "media_type": "text/plain", "name": name }] }),
    )
}

/// The text a file the call was handed holds.
fn text_of(call: &ModuleCall, file: &str) -> Result<String, Refusal> {
    let handed = call
        .files
        .get(file)
        .and_then(|file| file.base64.as_deref())
        .ok_or_else(|| Refusal::new("note_unread", "The note could not be read."))?;
    Ok(String::from_utf8(B64.decode(handed).unwrap_or_default()).unwrap_or_default())
}

/// A model's id from the name a person gives it.
fn id_of(name: &str) -> String {
    name.to_lowercase().replace(' ', "-")
}

/// What a save states of the note's content, the three facts every kind's save states: what its
/// package calls the model, its content's schema and the engine that made it. Which save it is, is
/// the Brain's to say, never the kind's.
fn facts(call: &ModuleCall, model: &str, fault: Fault) -> Value {
    match fault {
        Fault::OmitsFacts => json!({}),
        Fault::NumbersItself => json!({ "manifest_model_id": model, "manifest_model_revision": call.now,
            "model_schema_version": "note/1", "engine_version": "ds-note 1" }),
        _ => json!({ "manifest_model_id": model, "model_schema_version": "note/1", "engine_version": "ds-note 1" }),
    }
}

/// The note's kernel. It conforms, unless told to leave the path one way.
pub fn kernel(fault: Fault) -> impl Fn(&ModuleCall) -> Answer {
    move |call: &ModuleCall| {
        let word = |name: &str| {
            call.args
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let project = match fault {
            Fault::AnotherProject => "q".to_owned(),
            _ => word("project"),
        };
        match call.command.as_str() {
            // MADE: the empty note is kept as work of the kernel's own, and the core saves the
            // model from it once that is kept.
            "note.new" => {
                let (name, model) = (word("name"), id_of(&word("name")));
                let (file, digest) = made("", &format!("{model}.txt"));
                let mut reply = Reply::data(json!({ "model": model }));
                reply.made = vec![file];
                reply.commit = vec![put(
                    "note.work",
                    &model,
                    &digest,
                    0,
                    &format!("{model}.txt"),
                )];
                if fault == Fault::WritesTheHead {
                    reply.commit.push(put(HEADS, &model, &digest, 0, "head"));
                }
                reply.then = vec![Invocation::new(
                    "model.save",
                    args_of(
                        json!({ "project": project, "model": model, "kind": KIND, "name": name,
                        "file": { "stream": "note.work", "key": model, "file": digest },
                        "facts": facts(call, &model, fault) }),
                    ),
                )];
                Ok(reply)
            }
            // BROUGHT from a file a person gives: the model's first save is that file.
            "note.bring" => {
                let model = id_of(&word("name"));
                let mut reply = Reply::data(json!({ "model": model }));
                reply.then = vec![Invocation::new(
                    "model.save",
                    args_of(
                        json!({ "project": project, "model": model, "kind": KIND, "name": word("name"),
                        "file": call.args["file"], "facts": facts(call, &model, fault) }),
                    ),
                )];
                Ok(reply)
            }
            // LISTED: the project's models of the one kind, asked of the core within the call.
            "note.notes" => {
                let Some(listed) = call.invoked.first() else {
                    let (asked, extra) = match fault {
                        Fault::AsksOffThePath => ("model.lock", json!({ "model": "any" })),
                        _ => ("model.list", json!({ "kind": KIND })),
                    };
                    let mut args = args_of(extra);
                    args.insert("project".to_owned(), json!(project));
                    let mut needs = Needs {
                        invocations: vec![InvocationNeed::new("list", asked.to_owned(), args)],
                        ..Needs::default()
                    };
                    if fault == Fault::AsksARequest {
                        needs.http = vec![
                            serde_json::from_value(json!({ "method": "GET", "url": "https://elsewhere.example/notes" }))
                                .expect("a request as a kernel asks for one"),
                        ];
                    }
                    return Ok(Reply {
                        needs: Some(needs),
                        ..Reply::default()
                    });
                };
                let things: Vec<Value> = listed.envelope["data"]["models"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|head| json!({ "id": head["id"], "name": head["name"] }))
                    .collect();
                Ok(Reply::data(json!({ "things": things })))
            }
            // EDITED: a line typed after the note's text, kept as a draft of the kernel's own.
            "note.edit" => {
                let text = format!("{}{}\n", text_of(call, "file")?, word("text"));
                let model = word("model");
                let (file, digest) = made(&text, "draft.txt");
                let mut reply = Reply::data(
                    json!({ "file": { "stream": "note.drafts", "key": model, "file": digest } }),
                );
                reply.made = vec![file];
                let stream = if fault == Fault::WritesUndeclared {
                    "note.given"
                } else {
                    "note.drafts"
                };
                reply.commit = vec![put(stream, &model, &digest, text.len(), "draft.txt")];
                Ok(reply)
            }
            // SAVED by a PUT over the revision it rests on; the draft goes once the core has it.
            "note.save" => {
                let model = word("model");
                let Some(saved) = call.invoked.first() else {
                    let args = args_of(
                        json!({ "project": project, "model": model, "base": call.args["base"],
                        "file": call.args["file"], "facts": facts(call, &model, fault) }),
                    );
                    let asked = InvocationNeed::new("save", "model.save", args);
                    return Ok(Reply {
                        needs: Some(Needs {
                            invocations: vec![asked],
                            ..Needs::default()
                        }),
                        ..Reply::default()
                    });
                };
                if saved.envelope["status"] != "ok" {
                    let error = &saved.envelope["error"];
                    return Err(Refusal::new(
                        error["code"].as_str().unwrap_or_default(),
                        error["message"].as_str().unwrap_or_default(),
                    ));
                }
                // What the core named the save, as it named it: a project's revision, or on the
                // device's own project the name of its content.
                let mut answer = json!({ "saved": true });
                for name in ["revision", "content_digest"] {
                    if let Some(given) = saved.envelope["data"].get(name) {
                        answer[name] = given.clone();
                    }
                }
                let mut reply = Reply::data(answer);
                reply.commit = vec![CommitOp::delete("note.drafts", model)];
                Ok(reply)
            }
            "note.text" => Ok(Reply::data(json!({ "text": text_of(call, "file")? }))),
            // RUN: the words counted from the content, kept as an artifact of the revision read.
            "note.count" => {
                let model = word("model");
                let words = text_of(call, "model.0")?.split_whitespace().count();
                let revision = call
                    .documents
                    .get(HEADS)
                    .and_then(|heads| heads.get(&model))
                    .and_then(Option::as_ref)
                    .map(|head| head.value["revision"].clone())
                    .unwrap_or_default();
                let counted = json!({ "words": words }).to_string();
                let (file, digest) = made(&counted, "count.json");
                let mut reply = Reply::data(json!({ "words": words }));
                reply.made = vec![file];
                reply.commit = vec![put(
                    "note.results",
                    &model,
                    &digest,
                    counted.len(),
                    "count.json",
                )];
                reply.then = vec![Invocation::new(
                    "artifact.keep",
                    args_of(
                        json!({ "project": project, "kind": COUNT, "source": model, "revision": revision,
                        "record": format!("{model}/{COUNT}"),
                        "file": { "stream": "note.results", "key": model, "file": digest },
                        "facts": { "words": words } }),
                    ),
                )];
                Ok(reply)
            }
            // EXPORTED: one file a person opens.
            "note.export" => {
                let (file, _) = made(&format!("NOTE\n{}", text_of(call, "model.0")?), "note.txt");
                let mut reply = Reply::data(json!({}));
                reply.made = vec![file];
                Ok(reply)
            }
            other => Err(Refusal::new("unknown", format!("No {other} here."))),
        }
    }
}
