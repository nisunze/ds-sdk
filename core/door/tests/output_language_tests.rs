//! The language an output made for a project is worded in: the project's own,
//! whoever asks, and the person's only where the project holds none.

use ds_core_door::{OutputLanguage, output_language};

const SPEAKS: [&str; 2] = ["en", "fr"];

fn held(tags: &[&str]) -> Vec<String> {
    tags.iter().map(|tag| (*tag).to_owned()).collect()
}

fn worded(output: &str, words: &str) -> Result<OutputLanguage, Vec<String>> {
    Ok(OutputLanguage {
        output: output.to_owned(),
        words: words.to_owned(),
    })
}

#[test]
fn an_output_is_in_the_projects_first_language_whoever_asks() {
    let project = held(&["fr", "en"]);
    // A person whose screen is in English makes a French project's report.
    assert_eq!(
        output_language(&project, "en", None, &SPEAKS),
        worded("fr", "fr")
    );
    assert_eq!(
        output_language(&project, "fr", None, &SPEAKS),
        worded("fr", "fr")
    );
    // The order is the project's: the first is its own.
    assert_eq!(
        output_language(&held(&["en", "fr"]), "fr", None, &SPEAKS),
        worded("en", "en")
    );
}

#[test]
fn a_project_that_holds_none_follows_the_person_as_before() {
    assert_eq!(
        output_language(&[], "fr", None, &SPEAKS),
        worded("fr", "fr")
    );
    assert_eq!(
        output_language(&[], "en", None, &SPEAKS),
        worded("en", "en")
    );
    // And takes any language a command is asked for.
    assert_eq!(
        output_language(&[], "en", Some("fr"), &SPEAKS),
        worded("fr", "fr")
    );
    // Nothing asked is nothing asked.
    assert_eq!(
        output_language(&[], "en", Some("  "), &SPEAKS),
        worded("en", "en")
    );
}

#[test]
fn a_command_may_be_asked_another_language_the_project_holds() {
    let project = held(&["fr-TD", "en", "ar-TD"]);
    assert_eq!(
        output_language(&project, "fr", Some("en"), &SPEAKS),
        worded("en", "en")
    );
    // As the project writes it, however it was typed, and by its language alone.
    assert_eq!(
        output_language(&project, "en", Some("FR-td"), &SPEAKS),
        worded("fr-TD", "fr")
    );
    assert_eq!(
        output_language(&project, "en", Some("fr"), &SPEAKS),
        worded("fr-TD", "fr")
    );
}

/// The refusal control: a language the project does not hold is never taken,
/// and the answer carries the languages it holds, for the remedy.
#[test]
fn a_language_the_project_does_not_hold_is_refused_with_those_it_holds() {
    let project = held(&["fr", "en"]);
    assert_eq!(
        output_language(&project, "en", Some("sw"), &SPEAKS),
        Err(held(&["fr", "en"]))
    );
    // Not by a region the project did not name either.
    assert_eq!(
        output_language(&held(&["fr-TD"]), "en", Some("fr-RW"), &SPEAKS),
        Err(held(&["fr-TD"]))
    );
}

#[test]
fn where_the_product_has_no_words_in_the_language_they_fall_to_one_it_speaks() {
    // The output is the project's own; the product's own words in it are in
    // the first of the project's languages the product speaks.
    assert_eq!(
        output_language(&held(&["ar-TD", "fr", "en"]), "en", None, &SPEAKS),
        worded("ar-TD", "fr")
    );
    // None of them spoken: the person's.
    assert_eq!(
        output_language(&held(&["ar", "sw"]), "fr", None, &SPEAKS),
        worded("ar", "fr")
    );
    // A region of a spoken language is that language's words.
    assert_eq!(
        output_language(&held(&["en-GB"]), "fr", None, &SPEAKS),
        worded("en-GB", "en")
    );
}
