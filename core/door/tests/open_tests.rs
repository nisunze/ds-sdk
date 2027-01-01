//! A member added to a type of a call or an answer changes nothing in what is written with it: `core/door/src/call.rs`.

/// What stands between a line that begins with `opens` and the first one that is `closes`, for each such line.
fn bodies<'a>(text: &'a str, opens: &'a str, closes: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    text.split("\n").enumerate().filter_map(move |(at, line)| {
        let name = line.strip_prefix(opens)?.strip_suffix(" {")?;
        let from = text.split_inclusive('\n').take(at + 1).map(str::len).sum::<usize>();
        Some((name, &text[from..from + text[from..].find(closes)?]))
    })
}

#[test]
fn every_type_of_a_call_and_an_answer_is_open() {
    let text = include_str!("../src/call.rs");
    let types: Vec<_> = bodies(text, "pub struct ", "\n}").collect();
    assert!(types.len() > 60, "{} types", types.len());
    for (name, members) in types {
        assert!(members.ends_with("\n    pub dot_dot: (),"), "{name} is written whole outside the door");
    }
    // A variant that carries one thing stays as it is: what is added goes in that thing.
    for (name, variants) in bodies(text, "pub enum ", "\n}") {
        for (variant, members) in bodies(variants, "    ", "\n    }").filter(|(v, _)| !v.starts_with(' ')) {
            let many = members.lines().filter(|l| l.starts_with("        ") && l[8..].starts_with(|c: char| c.is_ascii_lowercase())).count() > 1;
            assert!(!many || members.ends_with("\n        dot_dot: (),"), "{name}::{variant} is written whole outside the door");
        }
    }
}
