//! A person is one look everywhere, whoever else is shown, and a name reads as words.

use std::collections::{BTreeMap, BTreeSet};

use ds_core_door::person::{ANIMALS, Cast, RINGS, animal_of, display_name, look};

fn people(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("surveyor{i}@example.org")).collect()
}

fn none() -> BTreeMap<String, String> {
    BTreeMap::new()
}

#[test]
fn one_person_is_one_look_whatever_the_case_and_spaces() {
    let one = look("Ana.Engineer@Example.org");
    assert_eq!(one, look(" ana.engineer@example.org "));
    assert_eq!(one.animal.word("fr"), one.animal.fr);
    assert_eq!(one.animal.word("en"), one.animal.en);
}

/// The ring is chosen apart from the animal: one animal is drawn in several rings.
#[test]
fn a_ring_is_not_tied_to_its_animal() {
    let gorilla_rings: BTreeSet<&str> =
        (0..3000).map(|i| look(&format!("p{i}@example.org"))).filter(|one| one.animal.id == "gorilla").map(|one| one.ring.id).collect();
    assert!(gorilla_rings.len() >= 8, "{gorilla_rings:?}");
}

/// Looks spread over the whole set: among 3000 people every animal and every ring is someone's.
#[test]
fn every_animal_and_ring_is_someones() {
    let looks: Vec<_> = (0..3000).map(|i| look(&format!("p{i}@example.org"))).collect();
    let animals: BTreeSet<&str> = looks.iter().map(|one| one.animal.id).collect();
    let rings: BTreeSet<&str> = looks.iter().map(|one| one.ring.id).collect();
    assert_eq!((animals.len(), rings.len()), (ANIMALS.len(), RINGS.len()));
}

/// Two viewers hold different people; the person both hold is the same to both, and the same as
/// the look of their id alone, which a plugin that holds nobody gives.
#[test]
fn same_look_for_every_viewer() {
    let everyone = people(41);
    let one = Cast::of(everyone[..12].iter().map(String::as_str), &none());
    let other = Cast::of(everyone[5..].iter().map(String::as_str), &none());
    for person in &everyone[5..12] {
        assert_eq!(one.look(person), other.look(person), "{person}");
        assert_eq!(one.look(person), look(person), "{person}");
    }
}

#[test]
fn the_cast_is_the_same_whatever_the_order_and_spelling() {
    let everyone = people(41);
    let one = Cast::of(everyone.iter().map(String::as_str), &none());
    let shouted: Vec<String> = everyone.iter().rev().map(|one| format!("  {} ", one.to_uppercase())).collect();
    let two = Cast::of(shouted.iter().map(String::as_str), &none());
    assert!(everyone.iter().all(|person| one.look(person) == two.look(person)));
}

/// A newcomer changes nobody's look.
#[test]
fn a_newcomer_moves_nobody() {
    let everyone = people(41);
    let before = Cast::of(everyone.iter().map(String::as_str), &none());
    for k in 0..200 {
        let newcomer = format!("newcomer{k}@example.org");
        let after = Cast::of(everyone.iter().map(String::as_str).chain([newcomer.as_str()]), &none());
        assert!(everyone.iter().all(|person| before.look(person) == after.look(person)), "{newcomer}");
    }
}

/// A person's choice of animal is theirs, with their own ring; everyone else keeps their own look,
/// the one whose animal it also is included.
#[test]
fn a_persons_choice_is_theirs_and_moves_nobody_else() {
    let everyone = people(41);
    let first = Cast::of(everyone.iter().map(String::as_str), &none());
    let taken = first.look(&everyone[7]).animal.id;
    let chosen = BTreeMap::from([(everyone[0].clone(), taken.to_owned())]);
    let cast = Cast::of(everyone.iter().map(String::as_str), &chosen);
    assert_eq!(cast.look(&everyone[0]).animal.id, taken);
    assert_eq!(cast.look(&everyone[0]).ring, look(&everyone[0]).ring);
    assert!(everyone[1..].iter().all(|person| cast.look(person) == first.look(person)));
}

#[test]
fn every_animal_and_ring_has_its_words_in_both_languages() {
    assert!(ANIMALS.len() >= 90, "{}", ANIMALS.len());
    let ids: BTreeSet<&str> = ANIMALS.iter().map(|one| one.id).collect();
    let emojis: BTreeSet<&str> = ANIMALS.iter().map(|one| one.emoji).collect();
    assert_eq!(ids.len(), ANIMALS.len(), "an id twice");
    assert_eq!(emojis.len(), ANIMALS.len(), "an emoji twice");
    for one in ANIMALS {
        assert!(!one.en.is_empty() && !one.fr.is_empty() && !one.emoji.is_empty(), "{}", one.id);
        assert!(!one.emoji.contains('\u{200d}'), "{} is a joined sequence", one.id);
    }
    for ring in RINGS {
        assert!(!ring.en.is_empty() && !ring.fr.is_empty(), "{}", ring.id);
        assert!(ring.color.len() == 7 && ring.color.starts_with('#') && ring.color[1..].chars().all(|c| c.is_ascii_hexdigit()), "{}", ring.id);
    }
    assert_eq!(look("ana@example.org").said("en").split(", ").count(), 2);
}

/// Refusal control: an animal the set does not hold is refused by its name, and is no choice.
#[test]
fn an_unknown_animal_is_refused_by_name() {
    let refused = animal_of("griffin").unwrap_err();
    assert!(refused.said("en").contains("griffin") && refused.said("fr").contains("griffin"));
    assert_eq!(animal_of("gorilla").map(|one| one.emoji), Ok("🦍"));
    let chosen = BTreeMap::from([("ana@example.org".to_owned(), "griffin".to_owned())]);
    let cast = Cast::of(["ana@example.org"], &chosen);
    assert_eq!(cast.look("ana@example.org"), look("ana@example.org"));
}

#[test]
fn a_name_reads_as_words() {
    assert_eq!(display_name("ana.engineer@example.org"), "Ana Engineer");
    assert_eq!(display_name("uid-123"), "Uid 123");
    assert_eq!(display_name("  "), "Editor");
}
