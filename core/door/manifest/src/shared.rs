//! What a manifest says once and its commands name: refusals declared at the
//! plugin's level (`refusals`, each `{code, class, when, remedy}`), which a
//! command lists by code, and argument definitions declared at the plugin's
//! level (`arguments`, by key), which a command's argument names by key.
//! And the chapters of the tree its kinds, views and lent groups sit under
//! (`chapters`, each a group `{id, label, order?}`), which an `under` names by
//! id; `design`, the chapter several plugins' kinds share and none owns, is the
//! core's own ([`core_chapter`]).
//!
//! The core expands them before it reads anything else of a manifest, so
//! every surface answers exactly what the inline declaration would answer.
//! Inline declarations stay as they are: a manifest that says nothing at
//! the plugin's level, and names nothing said there, is handed back unchanged.

use crate::{ManifestFault, ManifestRefused};
use serde_json::{Map, Value, json};

/// A chapter the core declares itself, by its id: one the kinds of several plugins sit under and
/// no plugin owns, with its words and its place among its section's chapters. A manifest names it
/// by its id and never declares it.
fn core_chapter(id: &str) -> Option<Value> {
    (id == "design").then(
        || json!({"id": "design", "label": {"en": "Design", "fr": "Conception"}, "order": 40}),
    )
}

fn refused(plugin: &str, at: String, fault: String) -> ManifestRefused {
    ManifestRefused {
        plugin: plugin.to_owned(),
        faults: vec![ManifestFault { at, fault }],
    }
}

/// A plugin-level list said once (`refusals` by `code`, `chapters` by `id`), taken out of the
/// manifest, by that member: each entry names it, and none twice.
fn said_once(
    object: &mut Map<String, Value>,
    plugin: &str,
    list: &str,
    (member, one): (&str, &str),
) -> Result<Map<String, Value>, ManifestRefused> {
    let mut said = Map::new();
    match object.remove(list) {
        None | Some(Value::Null) => {}
        Some(Value::Array(declared)) => {
            for (at, entry) in declared.into_iter().enumerate() {
                let Some(name) = entry.get(member).and_then(Value::as_str).map(str::to_owned)
                else {
                    return Err(refused(
                        plugin,
                        format!("{list}[{at}]"),
                        format!("a {one} said once names its {member}"),
                    ));
                };
                if said.insert(name.clone(), entry).is_some() {
                    return Err(refused(
                        plugin,
                        format!("{list}[{at}]"),
                        format!("the {one} {name} is declared twice"),
                    ));
                }
            }
        }
        Some(_) => {
            return Err(refused(
                plugin,
                list.to_owned(),
                format!("the plugin's {list} are a list"),
            ));
        }
    }
    Ok(said)
}

/// The manifest with every refusal named by code, every argument named by
/// key and every chapter named by id written out in full, and the
/// plugin-level `refusals`, `arguments` and `chapters` taken away. A code, a
/// key or a chapter declared nowhere, a plugin-level refusal without its code
/// or chapter without its id, one code or chapter declared twice, or a
/// chapter of the core's declared by the plugin refuses the manifest, in
/// words.
pub fn expand(written: &Value) -> Result<Value, ManifestRefused> {
    let plugin = written
        .get("plugin")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut manifest = written.clone();
    let Some(object) = manifest.as_object_mut() else {
        return Ok(written.clone());
    };

    let refusals = said_once(object, plugin, "refusals", ("code", "refusal"))?;
    let arguments: Map<String, Value> = match object.remove("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(declared)) => declared,
        Some(_) => {
            return Err(refused(
                plugin,
                "arguments".to_owned(),
                "the plugin's arguments are an object of definitions by key".to_owned(),
            ));
        }
    };

    let chapters = said_once(object, plugin, "chapters", ("id", "chapter"))?;
    if let Some((at, id)) = chapters
        .keys()
        .enumerate()
        .find(|(_, id)| core_chapter(id).is_some())
    {
        return Err(refused(
            plugin,
            format!("chapters[{at}]"),
            format!("the chapter {id} is the core's: an under names it by its id"),
        ));
    }
    for list in ["things", "views"] {
        let entries = object.get_mut(list).and_then(Value::as_array_mut);
        for (index, entry) in entries.into_iter().flatten().enumerate() {
            let (place, at) = match list {
                "views" => (entry.get_mut("place"), ".place"),
                _ => (Some(entry), ""),
            };
            if let Some(groups) = place
                .and_then(|place| place.get_mut("under"))
                .and_then(Value::as_array_mut)
            {
                write_out_chapters(
                    groups,
                    &format!("{list}[{index}]{at}.under"),
                    &chapters,
                    plugin,
                )?;
            }
        }
    }
    let sections = object.get_mut("sections").and_then(Value::as_array_mut);
    for (index, section) in sections.into_iter().flatten().enumerate() {
        let paths = section.get_mut("groups").and_then(Value::as_array_mut);
        for (nth, path) in paths.into_iter().flatten().enumerate() {
            if let Some(groups) = path.as_array_mut() {
                write_out_chapters(
                    groups,
                    &format!("sections[{index}].groups[{nth}]"),
                    &chapters,
                    plugin,
                )?;
            }
        }
    }

    let commands = object.get_mut("commands").and_then(Value::as_array_mut);
    for (index, command) in commands.into_iter().flatten().enumerate() {
        if let Some(listed) = command.get_mut("refusals").and_then(Value::as_array_mut) {
            for (at, refusal) in listed.iter_mut().enumerate() {
                let Some(code) = refusal.as_str() else {
                    continue;
                };
                let Some(declared) = refusals.get(code) else {
                    return Err(refused(
                        plugin,
                        format!("commands[{index}].refusals[{at}]"),
                        format!("the refusal {code} is not declared in the plugin's refusals"),
                    ));
                };
                *refusal = declared.clone();
            }
        }
        if let Some(properties) = command
            .get_mut("arguments")
            .and_then(|a| a.get_mut("properties"))
            .and_then(Value::as_object_mut)
        {
            for (name, property) in properties.iter_mut() {
                let Some(key) = property.as_str() else {
                    continue;
                };
                let Some(declared) = arguments.get(key) else {
                    return Err(refused(
                        plugin,
                        format!("commands[{index}].arguments.properties.{name}"),
                        format!("the argument {key} is not declared in the plugin's arguments"),
                    ));
                };
                *property = declared.clone();
            }
        }
    }
    Ok(manifest)
}

/// Each group of one `under` (or one path a section lends) that names a chapter by its id, alone or
/// beside what that place says of its own (its `offers`, a `shortcut`, what `waits`), written out as
/// the chapter is declared: in the plugin's `chapters`, or by the core. A group written out in full
/// (with its label) stays as it is written.
fn write_out_chapters(
    groups: &mut [Value],
    at: &str,
    chapters: &Map<String, Value>,
    plugin: &str,
) -> Result<(), ManifestRefused> {
    for (nth, group) in groups.iter_mut().enumerate() {
        let own = match group {
            Value::String(id) => Map::from_iter([("id".to_owned(), Value::String(id.clone()))]),
            Value::Object(own) if !own.contains_key("label") => own.clone(),
            _ => continue,
        };
        let Some(id) = own.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(mut declared) = chapters.get(id).cloned().or_else(|| core_chapter(id)) else {
            return Err(refused(
                plugin,
                format!("{at}[{nth}]"),
                format!(
                    "the chapter {id} is not declared in the plugin's chapters, nor the core's"
                ),
            ));
        };
        if let Some(written) = declared.as_object_mut() {
            written.extend(own);
        }
        *group = declared;
    }
    Ok(())
}
