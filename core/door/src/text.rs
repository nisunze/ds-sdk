//! Words a person reads, in each language they exist in.
//!
//! Wherever a manifest holds something a person reads, it holds a text: the
//! same words by language tag, `{"en": "Add data", "fr": "Ajouter des
//! données"}`. A bare string is read as English alone. An answer carries one
//! language: there a text is a plain string, and the envelope says which
//! language its words are in.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The language every word exists in, and the one a bare string is read as.
pub const ENGLISH: &str = "en";

/// The same words in each language, by language tag: the lowercase primary
/// subtag, such as `en` or `fr`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text(BTreeMap<String, String>);

impl Text {
    /// Words in English alone, as a bare string is read.
    fn plain(words: impl Into<String>) -> Self {
        let mut text = BTreeMap::new();
        text.insert(ENGLISH.to_owned(), words.into());
        Self(text)
    }

    /// Words in several languages, each `(tag, words)`.
    pub fn of<'a>(languages: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        Self(
            languages
                .into_iter()
                .map(|(tag, words)| (tag.to_owned(), words.to_owned()))
                .collect(),
        )
    }

    /// The words in a language. What that language lacks is answered in
    /// English, and a text with no English in what it has.
    pub fn said(&self, language: &str) -> &str {
        self.0
            .get(language)
            .or_else(|| self.0.get(ENGLISH))
            .or_else(|| self.0.values().next())
            .map_or("", String::as_str)
    }

    /// The words as they stand where there is no language to choose by: a
    /// text of an answer, which holds one language, or else its English.
    pub fn as_str(&self) -> &str {
        self.said(ENGLISH)
    }

    /// The text as an answer shows it: the words of one language, plain.
    pub fn told(&self, language: &str) -> Text {
        Text::plain(self.said(language))
    }

    /// Each language the text has, with its words, by tag.
    pub fn languages(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(tag, words)| (tag.as_str(), words.as_str()))
    }

    /// Whether the text has words of its own in a language.
    pub fn has(&self, language: &str) -> bool {
        self.0.contains_key(language)
    }
}

impl fmt::Display for Text {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A text is compared with plain words as it stands with no language to
/// choose by, so code that read a label as a string still reads it.
impl PartialEq<str> for Text {
    fn eq(&self, words: &str) -> bool {
        self.as_str() == words
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, words: &&str) -> bool {
        self.as_str() == *words
    }
}

impl From<&str> for Text {
    fn from(words: &str) -> Self {
        Text::plain(words)
    }
}

impl From<String> for Text {
    fn from(words: String) -> Self {
        Text::plain(words)
    }
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // English alone is written as it is read: a bare string.
        if let (1, Some(words)) = (self.0.len(), self.0.get(ENGLISH)) {
            return serializer.serialize_str(words);
        }
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (tag, words) in &self.0 {
            map.serialize_entry(tag, words)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Words;

        impl<'de> Visitor<'de> for Words {
            type Value = Text;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("words, or the same words by language tag")
            }

            fn visit_str<E: de::Error>(self, words: &str) -> Result<Text, E> {
                Ok(Text::plain(words))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Text, A::Error> {
                let mut text = BTreeMap::new();
                while let Some((tag, words)) = map.next_entry::<String, String>()? {
                    text.insert(tag, words);
                }
                Ok(Text(text))
            }
        }

        deserializer.deserialize_any(Words)
    }
}
