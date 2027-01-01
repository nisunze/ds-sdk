//! Proves the manifest's `tutorials`: a plugin offers each tutorial as an
//! entry of its own, in English and French, checked by itself and set aside
//! by itself within the bounds the check says; and a manifest written
//! before tutorials, or one an older reader meets, is read as before.

use ds_core_door_manifest::{
    Manifest, TUTORIAL_LINE_LIMIT, TUTORIAL_TEXT_LIMIT, TUTORIALS_LIMIT, check_plugin_manifest,
    take_manifest,
};
use serde_json::{Value, json};

fn tutorial(id: &str) -> Value {
    json!({ "id": id,
            "title": { "en": "What a span is", "fr": "Ce qu’est une portée" },
            "summary": { "en": "A worked example.", "fr": "Un exemple pas à pas." },
            "text": { "en": "# What a span is\n\n1. Look.\n", "fr": "# Ce qu’est une portée\n\n1. Regardez.\n" },
            "order": 2 })
}

fn manifest(tutorials: Vec<Value>) -> Value {
    json!({ "plugin": "example", "namespaces": ["example"], "tutorials": tutorials })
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
fn a_plugin_offers_its_tutorials_whole_in_both_languages() {
    let written = manifest(vec![tutorial("spans"), tutorial("a-first-line-2")]);
    assert_eq!(faults(&written), []);
    let taken = take_manifest(&written, false).expect("taken");
    assert!(taken.set_aside.is_empty(), "{:?}", taken.set_aside);
    let first = &taken.manifest.tutorials[0];
    assert_eq!(first.id, "spans");
    assert_eq!(first.order, Some(2));
    assert_eq!(first.title.said("fr"), "Ce qu’est une portée");
    assert_eq!(first.text.said("en"), "# What a span is\n\n1. Look.\n");
    // Written back as it was read.
    let again = serde_json::to_value(&taken.manifest).unwrap();
    assert_eq!(again["tutorials"][1], tutorial("a-first-line-2"));
}

#[test]
fn a_manifest_without_tutorials_offers_none_and_writes_none() {
    let written = json!({ "plugin": "example", "namespaces": ["example"] });
    let manifest = read(&written);
    assert!(manifest.tutorials.is_empty());
    let again = serde_json::to_value(&manifest).unwrap();
    assert!(again.get("tutorials").is_none(), "{again}");
}

#[test]
fn an_older_reader_leaves_the_member_alone() {
    #[derive(serde::Deserialize)]
    struct Older {
        plugin: String,
    }
    let older: Older = serde_json::from_value(manifest(vec![tutorial("spans")])).unwrap();
    assert_eq!(older.plugin, "example");
}

#[test]
fn a_tutorial_in_one_language_is_refused_and_set_aside_alone() {
    let mut english = tutorial("english-only");
    english["text"] = json!("# Only English\n");
    english["title"] = json!({ "en": "Only English" });
    let written = manifest(vec![tutorial("spans"), english]);
    let found = faults(&written);
    assert!(
        found.contains(&(
            "tutorials[1].text".to_owned(),
            "a tutorial is written in English and French: it has no fr".to_owned()
        )),
        "{found:?}"
    );
    assert!(found.iter().any(|(at, _)| at == "tutorials[1].title"));
    // The control: the other tutorial is taken, this one set aside by
    // itself, and nothing else of the plugin.
    let taken = take_manifest(&written, false).expect("taken");
    let ids: Vec<&str> = taken
        .manifest
        .tutorials
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(ids, ["spans"]);
    assert_eq!(taken.set_aside.len(), 1);
    assert_eq!(taken.set_aside[0].at, "tutorials[1]");
    assert_eq!(taken.set_aside[0].list, "tutorials");
    assert_eq!(taken.set_aside[0].id.as_deref(), Some("english-only"));
}

#[test]
fn ids_are_one_segment_and_listed_once() {
    for bad in ["Spans", "spans_two", "-spans", "spans.two", ""] {
        let found = faults(&manifest(vec![tutorial(bad)]));
        assert!(
            found.iter().any(|(at, _)| at == "tutorials[0].id"),
            "{bad}: {found:?}"
        );
    }
    let found = faults(&manifest(vec![tutorial("spans"), tutorial("spans")]));
    assert_eq!(
        found,
        [(
            "tutorials[1].id".to_owned(),
            "the tutorial spans is listed twice".to_owned()
        )]
    );
}

#[test]
fn the_bounds_hold_in_each_language() {
    let mut long = tutorial("long");
    long["summary"]["fr"] = json!("é".repeat(TUTORIAL_LINE_LIMIT + 1));
    long["title"]["en"] = json!("Two\nlines");
    long["text"]["fr"] = json!("x".repeat(TUTORIAL_TEXT_LIMIT + 1));
    let found = faults(&manifest(vec![long]));
    let at: Vec<&str> = found.iter().map(|(at, _)| at.as_str()).collect();
    assert_eq!(
        at,
        [
            "tutorials[0].summary.fr",
            "tutorials[0].text.fr",
            "tutorials[0].title"
        ],
        "{found:?}"
    );
    // At the bounds exactly: nothing.
    let mut full = tutorial("full");
    full["summary"]["fr"] = json!("é".repeat(TUTORIAL_LINE_LIMIT));
    full["text"]["fr"] = json!("x".repeat(TUTORIAL_TEXT_LIMIT));
    assert_eq!(faults(&manifest(vec![full])), []);
}

#[test]
fn a_plugin_offers_at_most_the_limit() {
    let many: Vec<Value> = (0..=TUTORIALS_LIMIT)
        .map(|n| tutorial(&format!("t{n}")))
        .collect();
    let found = faults(&manifest(many));
    assert_eq!(
        found,
        [(
            format!("tutorials[{TUTORIALS_LIMIT}]"),
            format!("a plugin offers at most {TUTORIALS_LIMIT} tutorials")
        )]
    );
}
