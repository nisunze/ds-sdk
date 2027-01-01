//! The conformance test, proven on the crate's made-up kind (`note`): its kernel conforms, and the
//! whole flow passes. Then the controls: the same kernel made to leave the path one way at a
//! time, and the same manifest made to declare less than the kernel does, must each stop the
//! test in the words that say which rule was broken.

use std::panic::{AssertUnwindSafe, catch_unwind};

use ds_core_door::{Answer, ModuleCall};
use ds_core_door_conformance::note::{COMMANDS, COUNT, Fault, KIND, kernel, manifest};
use ds_core_door_conformance::{Device, PROJECT, declared, has_a_place_in, in_both_languages};
use serde_json::{Value, json};

/// The whole flow of the note, as every kind's test goes: the fixed checks are the crate's, the
/// acts between them the kind's own.
fn flow(manifest: &Value, kernel: &dyn Fn(&ModuleCall) -> Answer) {
    declared(manifest, KIND, &COMMANDS);
    in_both_languages(manifest);
    has_a_place_in(manifest, "project.data");
    let mut device = Device::new(manifest, kernel);
    let p = |mut args: Value| {
        args["project"] = json!(PROJECT);
        args
    };
    // Made, in the active project.
    let made = device.ok("note.new", p(json!({ "name": "First note" })));
    let model = made.data["model"]
        .as_str()
        .expect("the new model")
        .to_owned();
    device.made(&model, KIND, "First note");
    // Listed by its one kind.
    let listed = device.ok("note.notes", p(json!({})));
    assert_eq!(
        listed.data["things"],
        json!([{ "id": model, "name": "First note" }])
    );
    // Edited by the kernel's own act.
    let latest = device.latest(&model);
    let edited = device.ok(
        "note.edit",
        p(json!({ "model": model, "file": latest, "text": "The one path carries every kind." })),
    );
    let draft = edited.data["file"].clone();
    assert_eq!(draft["stream"], "note.drafts");
    // Saved over the revision it rests on.
    let base = device.head(&model)["revision"].clone();
    let saved = device.ok(
        "note.save",
        p(json!({ "model": model, "file": draft, "base": base })),
    );
    assert_eq!(saved.data["saved"], true);
    device.saved_over(&model, &base);
    assert!(
        device.streams["note.drafts"].is_empty(),
        "the draft goes once saved"
    );
    // Reopened from the project's latest: the line typed is there.
    let latest = device.latest(&model);
    let text = device.ok("note.text", p(json!({ "file": latest })));
    assert_eq!(text.data["text"], "The one path carries every kind.\n");
    // Run: counted from the content, kept from that revision.
    let counted = device.ok("note.count", p(json!({ "model": model })));
    assert_eq!(counted.data["words"], 6);
    assert_eq!(
        counted.data["then"][0]["command"], "artifact.keep",
        "what the core ran is said on the answer"
    );
    assert_eq!(device.kept_from(&model, COUNT)["facts"]["words"], 6);
    // Exported to one file.
    let exported = device.ok("note.export", p(json!({ "model": model })));
    assert!(Device::exported(&exported).starts_with(b"NOTE\n"));
    // Brought from a file: a second model of the kind.
    let given = device.give(
        "note.given",
        "given",
        "Brought.txt",
        "text/plain",
        b"brought from a file\n",
    );
    let brought = device.ok(
        "note.bring",
        p(json!({ "name": "Second note", "file": given })),
    );
    let second = brought.data["model"]
        .as_str()
        .expect("the brought model")
        .to_owned();
    assert_ne!(second, model);
    device.made(&second, KIND, "Second note");
    assert_eq!(
        device.bytes_at(&device.latest(&second)),
        b"brought from a file\n"
    );
    // A save on a base that is no longer the latest is the core's refusal, answered by the
    // kernel as its own: never a panic of the device.
    let again = device.latest(&model);
    let stale = device
        .ok(
            "note.edit",
            p(json!({ "model": model, "file": again, "text": "Late." })),
        )
        .data["file"]
        .clone();
    let refused = device
        .run(
            "note.save",
            p(json!({ "model": model, "file": stale, "base": base })),
        )
        .expect_err("a base that moved");
    assert_eq!(refused.code, "model_base_moved");
    // An argument the command does not declare is refused before the kernel is called, as the
    // core refuses it.
    let unknown = device
        .run("note.notes", p(json!({ "nothing": 1 })))
        .expect_err("an unknown argument");
    assert_eq!(unknown.code, "invalid_arguments");
    device.only_the_one_path();
}

#[test]
fn a_kind_that_conforms_is_made_edited_saved_reopened_run_exported_and_brought() {
    let _one = serial();
    flow(&manifest(), &kernel(Fault::None));
}

/// What stopped a flow, in its own words; none when it ran to its end.
fn stopped(manifest: &Value, kernel: &dyn Fn(&ModuleCall) -> Answer) -> String {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let ran = catch_unwind(AssertUnwindSafe(|| flow(manifest, kernel)));
    std::panic::set_hook(hook);
    match ran {
        Ok(()) => String::new(),
        Err(why) => why
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| why.downcast_ref::<&str>().map(|said| (*said).to_owned()))
            .unwrap_or_default(),
    }
}

/// THE CONTROLS. A kernel that leaves the path one way is stopped, in the words of that rule.
#[test]
fn a_kernel_that_leaves_the_path_is_stopped_in_the_words_of_the_rule_it_broke() {
    let _one = serial();
    let conforming = manifest();
    for (fault, said) in [
        (
            Fault::WritesTheHead,
            "a model's head is the core's to write",
        ),
        (Fault::AsksARequest, "a kernel reaches nothing of a backend"),
        (Fault::AsksOffThePath, "which it does not declare (invokes)"),
        (
            Fault::AnotherProject,
            "for another project than the one it was called for",
        ),
        (
            Fault::WritesUndeclared,
            "which it does not declare (writes)",
        ),
        (
            Fault::OmitsFacts,
            "does not state manifest_model_id, model_schema_version, engine_version",
        ),
        (Fault::NumbersItself, "that numbers itself (manifest_model_revision)"),
    ] {
        let why = stopped(&conforming, &kernel(fault));
        assert!(
            why.contains(said),
            "expected \"{said}\", was stopped by: {why}"
        );
    }
}

/// THE CONTROLS of the manifest: declaring less than the kernel does is stopped too.
#[test]
fn a_manifest_that_declares_less_than_its_kernel_does_is_stopped() {
    let _one = serial();
    let change = |command: &str, member: &str, value: Value| {
        let mut changed = manifest();
        let found = changed["commands"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|declared| declared["id"] == command)
            .unwrap();
        found[member] = value;
        changed
    };
    for (changed, fault, said) in [
        // It has the core save, and says it changes nothing.
        (
            change("note.new", "effect", json!("read")),
            Fault::None,
            "changes more than its own command says it does (effect)",
        ),
        // It has the core list, and does not say so.
        (
            change("note.notes", "invokes", json!([])),
            Fault::None,
            "which it does not declare (invokes)",
        ),
        // It needs an account.
        (
            change("note.count", "authority", json!("signed_in")),
            Fault::None,
            "needs no account",
        ),
        // A command off the path, declared: the declaration does not make it the path.
        (
            change("note.notes", "invokes", json!(["model.lock"])),
            Fault::AsksOffThePath,
            "not the one path a kind takes toward a project",
        ),
    ] {
        let why = stopped(&changed, &kernel(fault));
        assert!(
            why.contains(said),
            "expected \"{said}\", was stopped by: {why}"
        );
    }
    let mut not_a_model = manifest();
    not_a_model["kinds"][0]["role"] = json!("artifact");
    assert!(stopped(&not_a_model, &kernel(Fault::None)).contains("its role is model"));
    let mut one_language = manifest();
    one_language["kinds"][0]["plural"] = json!({ "en": "Notes", "fr": "" });
    assert!(stopped(&one_language, &kernel(Fault::None)).contains("in English and in French"));
    // The kernel answers the core's refusal of a moved base as its own, and its command does not
    // declare that refusal: the core would answer it as a defect of the plugin.
    let undeclared = change("note.save", "refusals", json!([]));
    assert!(
        stopped(&undeclared, &kernel(Fault::None)).contains("which it does not declare (refusals)")
    );
    // A manifest the door would not admit is refused before anything runs.
    let mut inadmissible = manifest();
    inadmissible["plugin"] = json!("Not A Segment");
    assert!(stopped(&inadmissible, &kernel(Fault::None)).contains("not one the door admits"));
}

/// The controls quiet the panic hook while they run: one test at a time.
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A kernel that needs files on the device answers `needs.bring`: the stand-in hands it back
/// `brought`, each file it holds held and each it does not with why, in the order asked, as the
/// core does; asking for them a second time in one call, or with anything else, stops the test.
#[test]
fn files_a_kernel_needs_are_handed_back_held_or_not_in_the_order_asked() {
    let manifest = manifest();
    let conforming = kernel(Fault::None);
    let needs = |call: &ModuleCall| -> Answer {
        let stray = json!({ "stream": "note.drafts", "key": "d1", "file": "0".repeat(64) });
        let wire = match (call.command.as_str(), call.brought.is_empty()) {
            ("note.text", true) => json!({ "needs": { "bring": [call.args["file"], stray] } }),
            ("note.text", false) => json!({ "data": { "brought": call.brought } }),
            _ => return conforming(call),
        };
        Answer::from(serde_json::from_value::<ds_core_door::ModuleAnswer>(wire).unwrap())
    };
    let mut device = Device::new(&manifest, &needs);
    let given = device.give("note.drafts", "d1", "a.txt", "text/plain", b"here");
    let answered = device.ok("note.text", json!({ "project": PROJECT, "file": given }));
    let brought = &answered.data["brought"];
    assert_eq!(brought[0]["held"], true, "{brought}");
    assert_eq!(brought[0]["file"], given["file"]);
    assert_eq!(brought[1]["held"], false, "{brought}");
    assert_eq!(brought[1]["reason"]["code"], "file_not_fetched");
    // Control: a second round in one call is the kernel's defect.
    let always = |call: &ModuleCall| -> Answer {
        if call.command != "note.text" {
            return conforming(call);
        }
        let wire = json!({ "needs": { "bring": [call.args["file"]] } });
        Answer::from(serde_json::from_value::<ds_core_door::ModuleAnswer>(wire).unwrap())
    };
    let mut again = Device::new(&manifest, &always);
    let given = again.give("note.drafts", "d1", "a.txt", "text/plain", b"here");
    let ran = catch_unwind(AssertUnwindSafe(|| {
        again.run("note.text", json!({ "project": PROJECT, "file": given }))
    }));
    let said = ran
        .err()
        .and_then(|panic| {
            panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        })
        .unwrap_or_default();
    assert!(said.contains("a second time in one call"), "{said}");
}

/// A kernel that hands a file to send (`upload`) has it kept and named, with its class, in its
/// document's blobs, as the core does; a class that is not one of the three stops the test.
#[test]
fn a_file_a_kernel_hands_to_send_is_named_in_its_document_with_its_class() {
    let manifest = manifest();
    let hands = |class: &'static str| {
        move |call: &ModuleCall| -> Answer {
            if call.command != "note.new" {
                return kernel(Fault::None)(call);
            }
            let wire = json!({ "data": {}, "upload": [{ "stream": "note.work", "key": "u1", "name": "a.txt",
                "base64": "aGVyZQ==", "media_type": "text/plain", "class": class }] });
            Answer::from(serde_json::from_value::<ds_core_door::ModuleAnswer>(wire).unwrap())
        }
    };
    let file = hands("file");
    let mut device = Device::new(&manifest, &file);
    device.ok("note.new", json!({ "project": PROJECT, "name": "First note" }));
    let entry = &device.streams["note.work"]["u1"]["blobs"][0];
    assert_eq!(entry["name"], "a.txt", "{entry}");
    assert_eq!(entry["class"], "file");
    assert!(device.bytes.contains_key(entry["digest"].as_str().unwrap()), "the bytes are kept");
    // Control: a class that is not one of the three is the kernel's defect.
    let odd = hands("photo");
    let mut again = Device::new(&manifest, &odd);
    let ran = catch_unwind(AssertUnwindSafe(|| again.run("note.new", json!({ "project": PROJECT, "name": "First note" }))));
    assert!(ran.is_err(), "a class not one of the three stops the test");
}
