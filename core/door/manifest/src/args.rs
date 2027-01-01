//! Checks a call's arguments against its schema and fills defaults.

use crate::{Arguments, ItemKind, Kind, Property};
use ds_core_door::Args;
use serde_json::{Value, json};

/// One argument and what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ArgFault {
    pub argument: String,
    /// `unknown`, `missing`, `wrong_type` or `not_allowed`.
    pub fault: &'static str,
    pub expected: String,
}

impl ArgFault {
    pub fn to_json(&self) -> Value {
        json!({ "argument": self.argument, "fault": self.fault, "expected": self.expected })
    }
}

/// The validated arguments with defaults filled in, or every fault sorted.
pub fn check_args(schema: &Arguments, args: &Args) -> Result<Args, Vec<ArgFault>> {
    let mut faults = Vec::new();
    for name in args.keys() {
        if !schema.properties.contains_key(name) {
            faults.push(ArgFault {
                argument: name.clone(),
                fault: "unknown",
                expected: "no such argument".to_owned(),
            });
        }
    }
    let mut checked = args.clone();
    for (name, property) in &schema.properties {
        match args.get(name) {
            Some(value) => {
                if let Err((fault, expected)) = check_value_detail(property, value) {
                    faults.push(ArgFault {
                        argument: name.clone(),
                        fault,
                        expected,
                    });
                }
            }
            None if schema.required.contains(name) => faults.push(ArgFault {
                argument: name.clone(),
                fault: "missing",
                expected: describe(property),
            }),
            None => {
                if let Some(default) = &property.default {
                    checked.insert(name.clone(), default.clone());
                }
            }
        }
    }
    if faults.is_empty() {
        // A document named by a formed key: each value given becomes the key it names.
        for (name, property) in &schema.properties {
            let (Some(form), Some(value)) = (&property.key, checked.get_mut(name)) else {
                continue;
            };
            let formed = |given: &str| form.replacen("{}", given, 1);
            match value {
                Value::String(given) => *given = formed(given),
                Value::Array(items) => {
                    for item in items.iter_mut() {
                        if let Value::String(given) = item {
                            *given = formed(given);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(checked)
    } else {
        faults.sort();
        Err(faults)
    }
}

/// Whether `value` names a file this device holds: as file.save takes one, exactly
/// `{stream, key, file}`, each a string that is not empty; or an installed reference dataset of
/// the call's project by its catalogue id, exactly `{reference}`, a string that is not empty.
pub fn held_file(value: &Value) -> bool {
    value.as_object().is_some_and(|held| {
        let named = |members: &[&str]| {
            held.len() == members.len()
                && members.iter().all(|member| {
                    held.get(*member)
                        .and_then(Value::as_str)
                        .is_some_and(|text| !text.is_empty())
                })
        };
        named(&["stream", "key", "file"]) || named(&["reference"])
    })
}

/// Whether `value` fits `property`; the error says what was expected.
pub fn check_value(property: &Property, value: &Value) -> Result<(), String> {
    check_value_detail(property, value).map_err(|(_, expected)| expected)
}

fn check_value_detail(property: &Property, value: &Value) -> Result<(), (&'static str, String)> {
    let fits = match property.kind {
        Kind::String => value.is_string(),
        Kind::Integer => value.is_i64() || value.is_u64(),
        Kind::Number => value.is_number(),
        Kind::Boolean => value.is_boolean(),
        Kind::Array => value.is_array(),
        Kind::Layer | Kind::Folder | Kind::Document => value.is_string(),
        // A path or an address; or a file this device holds, named as file.save names one.
        Kind::File => value.is_string() || held_file(value),
        Kind::Object => value.is_object(),
    };
    if !fits {
        return Err(("wrong_type", describe(property)));
    }
    if let (Some(choices), Some(text)) = (&property.choices, value.as_str())
        && !choices.iter().any(|c| c == text)
    {
        return Err(("not_allowed", describe(property)));
    }
    if let (Some(format), Some(text)) = (property.format, value.as_str())
        && !format.fits(text)
    {
        return Err(("not_allowed", describe(property)));
    }
    if let (Some(item), Some(values)) = (&property.items, value.as_array()) {
        for value in values {
            let fits = match item.kind {
                ItemKind::String => value.is_string(),
                ItemKind::Integer => value.is_i64() || value.is_u64(),
                ItemKind::Number => value.is_number(),
                ItemKind::Boolean => value.is_boolean(),
                ItemKind::Object => value.is_object(),
                ItemKind::Document => value.is_string(),
                ItemKind::Layer => value.is_string(),
                ItemKind::File => value.is_string() || held_file(value),
            };
            if !fits {
                return Err(("wrong_type", describe(property)));
            }
            if let (Some(choices), Some(text)) = (&item.choices, value.as_str())
                && !choices.iter().any(|c| c == text)
            {
                return Err(("not_allowed", describe(property)));
            }
        }
    }
    Ok(())
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::String => "a string",
        Kind::Integer => "an integer",
        Kind::Number => "a number",
        Kind::Boolean => "a boolean",
        Kind::Array => "an array",
        Kind::Layer => "a layer id",
        Kind::File => "a file",
        Kind::Folder => "a folder",
        Kind::Document => "a document key",
        Kind::Object => "an object",
    }
}

fn item_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::String => "strings",
        ItemKind::Integer => "integers",
        ItemKind::Number => "numbers",
        ItemKind::Boolean => "booleans",
        ItemKind::Object => "objects",
        ItemKind::Document => "document keys",
        ItemKind::Layer => "layer ids",
        ItemKind::File => "files",
    }
}

/// What a property expects, in a few words.
fn describe(property: &Property) -> String {
    let mut text = kind_name(property.kind).to_owned();
    if let Some(choices) = &property.choices {
        text = format!("one of {}", choices.join(", "));
    }
    if property.format == Some(crate::Format::Date) {
        text = "a day, YYYY-MM-DD".to_owned();
    }
    if let Some(item) = &property.items {
        text = format!("an array of {}", item_name(item.kind));
        if let Some(choices) = &item.choices {
            text.push_str(&format!(", each one of {}", choices.join(", ")));
        }
    }
    text
}
