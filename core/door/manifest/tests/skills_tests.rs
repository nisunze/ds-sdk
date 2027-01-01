//! Proves the manifest's `skills`: a plugin offers each skill as an entry of
//! its own, checked by itself and set aside by itself, within the bounds the
//! check says; and a manifest written before skills, or one an older reader
//! meets, is read as before.

use ds_core_door_manifest::{
    Manifest, SKILL_TEXT_LIMIT, SKILLS_LIMIT, check_manifest, check_plugin_manifest, take_manifest,
};
use serde_json::{Value, json};

fn skill(id: &str) -> Value {
    json!({ "id": id,
            "description": { "en": "Use it to do the job.", "fr": "Utilisez-la pour faire le travail." },
            "text": format!("---\nname: {id}\n---\n\n# The job\n") })
}

fn manifest(skills: Vec<Value>) -> Value {
    json!({ "plugin": "example", "namespaces": ["example"], "skills": skills })
}

fn read(written: &Value) -> Manifest {
    serde_json::from_value(written.clone()).expect("a manifest")
}

fn faults(written: &Value) -> Vec<(String, String)> {
    match check_plugin_manifest(&read(written)) {
        Ok(()) => Vec::new(),
        Err(refused) => refused
            .faults
            .into_iter()
            .map(|fault| (fault.at, fault.fault))
            .collect(),
    }
}

#[test]
fn a_plugin_offers_its_skills_whole() {
    let written = manifest(vec![skill("ds-example-job"), skill("ds-other")]);
    assert_eq!(faults(&written), []);
    let taken = take_manifest(&written, false).expect("taken");
    assert!(taken.set_aside.is_empty(), "{:?}", taken.set_aside);
    let ids: Vec<&str> = taken
        .manifest
        .skills
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(ids, ["ds-example-job", "ds-other"]);
    assert_eq!(
        taken.manifest.skills[0].text,
        "---\nname: ds-example-job\n---\n\n# The job\n"
    );
    assert_eq!(
        taken.manifest.skills[0].description.said("fr"),
        "Utilisez-la pour faire le travail."
    );
}

#[test]
fn a_manifest_without_skills_offers_none_and_writes_none() {
    let written = json!({ "plugin": "example", "namespaces": ["example"] });
    let manifest = read(&written);
    assert!(manifest.skills.is_empty());
    let again = serde_json::to_value(&manifest).unwrap();
    assert!(again.get("skills").is_none(), "{again}");
}

#[test]
fn an_older_reader_leaves_the_member_alone() {
    // A reader that knows no `skills` member: the door's own rule that
    // unknown members are left alone. What it reads is the plugin without
    // them, so the same file loads on a core released before skills.
    #[derive(serde::Deserialize)]
    struct Older {
        plugin: String,
    }
    let written = manifest(vec![skill("ds-example-job")]);
    let older: Older = serde_json::from_value(written).expect("left alone");
    assert_eq!(older.plugin, "example");
}

#[test]
fn a_skill_id_is_ds_and_one_segment_and_listed_once() {
    let written = manifest(vec![
        skill("example-job"),
        skill("ds-"),
        skill("ds-Job"),
        skill("ds-a.b"),
        skill("ds"),
        skill("ds-twice"),
        skill("ds-twice"),
    ]);
    let id = "a skill id is ds- and one segment: ds-[a-z0-9_-]+".to_owned();
    assert_eq!(
        faults(&written),
        [
            ("skills[0].id".to_owned(), id.clone()),
            ("skills[1].id".to_owned(), id.clone()),
            ("skills[2].id".to_owned(), id.clone()),
            ("skills[3].id".to_owned(), id.clone()),
            ("skills[4].id".to_owned(), id),
            (
                "skills[6].id".to_owned(),
                "the skill ds-twice is listed twice".to_owned()
            ),
        ]
    );
    // The core alone may offer `ds`.
    let mut core = read(&manifest(vec![skill("ds")]));
    core.plugin = "core".to_owned();
    core.namespaces.clear();
    assert!(check_manifest(&core, true).is_ok());
}

#[test]
fn a_skill_says_when_to_use_it_in_one_line() {
    let mut empty = skill("ds-a");
    empty["description"] = json!("");
    let mut two_lines = skill("ds-b");
    two_lines["description"] = json!({ "en": "One.\nTwo.", "fr": "Un." });
    let mut long = skill("ds-c");
    long["description"] = json!("x".repeat(601));
    assert_eq!(
        faults(&manifest(vec![empty, two_lines, long])),
        [
            ("skills[0].description".to_owned(), "it is empty".to_owned()),
            (
                "skills[1].description".to_owned(),
                "it must be one line".to_owned()
            ),
            (
                "skills[2].description".to_owned(),
                "it is longer than 600 characters".to_owned()
            ),
        ]
    );
}

#[test]
fn a_skill_holds_at_most_its_bound_and_a_plugin_at_most_sixteen() {
    let mut whole = skill("ds-whole");
    whole["text"] = json!("x".repeat(SKILL_TEXT_LIMIT));
    let mut over = skill("ds-over");
    over["text"] = json!("x".repeat(SKILL_TEXT_LIMIT + 1));
    let mut blank = skill("ds-blank");
    blank["text"] = json!(" \n");
    assert_eq!(
        faults(&manifest(vec![whole, over, blank])),
        [
            (
                "skills[1].text".to_owned(),
                "it is 65537 bytes, over the 65536 bytes (64 KiB) a skill may hold".to_owned()
            ),
            ("skills[2].text".to_owned(), "it is empty".to_owned()),
        ]
    );
    let many: Vec<Value> = (0..=SKILLS_LIMIT)
        .map(|n| skill(&format!("ds-job{n}")))
        .collect();
    assert_eq!(
        faults(&manifest(many.clone())),
        [(
            "skills[16]".to_owned(),
            "a plugin offers at most 16 skills".to_owned()
        )]
    );
    // On a device, the seventeenth is set aside by itself; the sixteen stay.
    let taken = take_manifest(&manifest(many), false).expect("taken");
    assert_eq!(taken.manifest.skills.len(), SKILLS_LIMIT);
    assert_eq!(taken.set_aside.len(), 1);
    assert_eq!(taken.set_aside[0].at, "skills[16]");
    assert_eq!(taken.set_aside[0].id.as_deref(), Some("ds-job16"));
    assert_eq!(taken.set_aside[0].list, "skills");
}

#[test]
fn a_skill_this_core_cannot_read_is_set_aside_by_itself() {
    let written = manifest(vec![
        json!({ "id": "ds-broken", "description": "Use it." }),
        skill("ds-good"),
        skill("nope"),
    ]);
    let taken = take_manifest(&written, false).expect("taken");
    let ids: Vec<&str> = taken
        .manifest
        .skills
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(ids, ["ds-good"]);
    let aside: Vec<(&str, Option<&str>)> = taken
        .set_aside
        .iter()
        .map(|a| (a.at.as_str(), a.id.as_deref()))
        .collect();
    assert_eq!(
        aside,
        [
            ("skills[0]", Some("ds-broken")),
            ("skills[2]", Some("nope"))
        ]
    );
}
