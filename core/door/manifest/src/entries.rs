//! Reading a manifest one entry at a time. A manifest is a plugin's id, its
//! namespaces, and lists of entries: commands, streams, views, shares, tabs,
//! groups, items, skills, tutorials, texts. A plugin is never refused whole for being newer
//! than its host: an entry this core cannot read, or that breaks a rule of
//! its check, is set aside by itself, and whatever leans on it is set aside
//! with it. The file is refused only for what is no entry.
//!
//! The check itself is not softened by this. A plugin's own tests, a
//! deployment's build and the frozen manifests read a manifest whole and
//! call [`check_plugin_manifest`](crate::check_plugin_manifest), and accept
//! nothing set aside: leniency is for the person whose device meets the
//! file, never for whoever publishes it.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::check::{ManifestFault, ManifestRefused, check_manifest};
use ds_core_door::Text;
use crate::{Manifest, Ribbon};

/// The lists of a manifest, in the order their set-aside entries are told:
/// the member a list is written under, and the member that names one entry.
const LISTS: [(&str, &str); 12] = [
    ("commands", "id"),
    ("streams", "id"),
    ("views", "id"),
    ("shares", "stream"),
    ("ribbon.tabs", "id"),
    ("ribbon.groups", "id"),
    ("ribbon.items", "id"),
    ("skills", "id"),
    ("tutorials", "id"),
    ("things", "kind"),
    ("persons", "id"),
    ("conversations", "id"),
];

/// Where a manifest's own words for its screens are written.
const TEXTS: &str = "texts";

/// What a kind or a page chooses from words this core does not know, made what it knows: an
/// unknown column kind is text, an unknown view the kind's first, an unknown section the
/// project's, an unknown part of the pane is not drawn.
fn softened(
    mut things: Vec<crate::Thing>,
    mut views: Vec<crate::View>,
) -> (Vec<crate::Thing>, Vec<crate::View>) {
    let known = |list: &[&str], word: &Option<String>| {
        word.as_deref().is_none_or(|word| list.contains(&word))
    };
    for thing in &mut things {
        for column in &mut thing.columns {
            if !known(crate::THING_COLUMN_KINDS, &column.kind) {
                column.kind = None;
            }
        }
        if !known(crate::THING_VIEWS, &thing.view) {
            thing.view = None;
        }
        if !known(crate::THING_PLACES, &thing.section) {
            thing.section = None;
        }
        if !known(crate::THING_LISTED, &thing.listed) {
            thing.listed = None;
        }
        thing
            .pane
            .retain(|part, _| crate::THING_PANE_PARTS.contains(&part.as_str()));
    }
    for view in &mut views {
        if let Some(place) = view.place.as_mut()
            && !known(crate::PLACE_SECTIONS, &place.section)
        {
            place.section = None;
        }
    }
    (things, views)
}

/// One entry of a manifest this core did not take.
#[derive(Clone, Debug, PartialEq)]
pub struct SetAside {
    /// Where it is in the manifest as it was written: `commands[3]`,
    /// `ribbon.items[0]`, `texts.row.open`.
    pub at: String,
    /// The list it is an entry of: `commands`, `streams`, `views`, `shares`,
    /// `ribbon.tabs`, `ribbon.groups`, `ribbon.items`, `skills`,
    /// `tutorials` or `texts`.
    pub list: &'static str,
    /// Its id, where it says one this core can read.
    pub id: Option<String>,
    /// For a command: its summary, where this core can read it, so the
    /// catalog can still say what the command is.
    pub summary: Option<Text>,
    /// The reader's or the check's own reason: technical, in one language,
    /// for whoever looks into it and never for a sentence a person reads.
    pub reason: String,
}

/// A manifest as this core takes it: what it can serve, and what it set
/// aside.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub manifest: Manifest,
    /// In the order of the manifest's lists, then as written.
    pub set_aside: Vec<SetAside>,
}

fn refused(plugin: &str, at: &str, fault: &str) -> ManifestRefused {
    ManifestRefused {
        plugin: plugin.to_owned(),
        faults: vec![ManifestFault {
            at: at.to_owned(),
            fault: fault.to_owned(),
        }],
    }
}

/// What is written at a dotted place of an object: `ribbon.items`.
fn written<'a>(manifest: &'a Value, place: &str) -> Option<&'a Value> {
    place
        .split('.')
        .try_fold(manifest, |value, member| value.get(member))
        .filter(|value| !value.is_null())
}

/// The entries of one list that this core can read, each with where it was
/// written; the others are set aside with the reader's reason.
fn read<T: DeserializeOwned>(
    manifest: &Value,
    plugin: &str,
    (list, names): (&'static str, &str),
    set_aside: &mut Vec<SetAside>,
) -> Result<Vec<(usize, T)>, ManifestRefused> {
    let Some(entries) = written(manifest, list) else {
        return Ok(Vec::new());
    };
    let Some(entries) = entries.as_array() else {
        return Err(refused(plugin, list, "a list of entries is a JSON array"));
    };
    let mut kept = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        match T::deserialize(entry) {
            Ok(read) => kept.push((at, read)),
            Err(fault) => set_aside.push(SetAside {
                at: format!("{list}[{at}]"),
                list,
                id: entry.get(names).and_then(Value::as_str).map(str::to_owned),
                summary: summary_of(list, entry),
                reason: fault.to_string(),
            }),
        }
    }
    Ok(kept)
}

/// A command's summary as written, where it is a text this core reads.
fn summary_of(list: &str, entry: &Value) -> Option<Text> {
    if list != "commands" {
        return None;
    }
    Text::deserialize(entry.get("summary")?).ok()
}

/// The lists of a manifest being taken: each kept entry with where it was
/// written, so that what the check says of the manifest as it now stands
/// can be told of the manifest as it was written.
struct Lists {
    /// By list, the place each kept entry was written at, in order.
    places: BTreeMap<&'static str, Vec<usize>>,
}

impl Lists {
    /// The entry a fault of the check is at: its list and where the entry
    /// stands in the manifest as it now is. A fault that is at no entry is
    /// the file's own.
    fn entry_of(&self, manifest: &Manifest, at: &str) -> Option<Entry> {
        if let Some(rest) = at.strip_prefix("texts.") {
            // A key may hold dots, and a fault may name a language after it.
            return manifest
                .texts
                .keys()
                .filter(|key| {
                    rest == key.as_str()
                        || rest
                            .strip_prefix(key.as_str())
                            .is_some_and(|more| more.starts_with('.'))
                })
                .max_by_key(|key| key.len())
                .map(|key| Entry::Text(key.clone()));
        }
        LISTS.iter().find_map(|(list, _)| {
            let rest = at.strip_prefix(list)?.strip_prefix('[')?;
            let (index, _) = rest.split_once(']')?;
            let index: usize = index.parse().ok()?;
            (index < self.places.get(list)?.len()).then_some(Entry::Listed(list, index))
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Entry {
    Listed(&'static str, usize),
    Text(String),
}

/// Takes one entry out of a list of the manifest, by where it stands now.
fn take_out(manifest: &mut Manifest, list: &str, index: usize) -> (Option<String>, Option<Text>) {
    match list {
        "commands" => {
            let command = manifest.commands.remove(index);
            (Some(command.id), Some(command.summary))
        }
        "streams" => (Some(manifest.streams.remove(index).id), None),
        "views" => (Some(manifest.views.remove(index).id), None),
        "shares" => (Some(manifest.shares.remove(index).stream), None),
        "ribbon.tabs" => (Some(manifest.ribbon.tabs.remove(index).id), None),
        "ribbon.groups" => (Some(manifest.ribbon.groups.remove(index).id), None),
        "ribbon.items" => (Some(manifest.ribbon.items.remove(index).id), None),
        "skills" => (Some(manifest.skills.remove(index).id), None),
        "tutorials" => (Some(manifest.tutorials.remove(index).id), None),
        "things" => (Some(manifest.things.remove(index).kind), None),
        "persons" => (Some(manifest.persons.remove(index).id), None),
        "conversations" => (Some(manifest.conversations.remove(index).id), None),
        _ => (None, None),
    }
}

/// Takes a manifest as it was written, one entry at a time.
///
/// What this core can serve is in the answer's manifest, which passes the
/// check; every other entry is in `set_aside` with where it was written and
/// why. The answer is the same whatever order faults are met in: each round
/// sets aside every entry the check faults, and checks what is left again,
/// until nothing is faulted. The whole is refused only for what is no entry:
/// something that is not a manifest at all, no plugin id, a namespace that
/// is not the plugin's own to hold.
pub fn take_manifest(written: &Value, core: bool) -> Result<Taken, ManifestRefused> {
    // What the manifest says once (refusals, arguments) is written out on
    // each command that names it before anything else is read.
    let expanded = crate::expand(written)?;
    let written = &expanded;
    let Some(plugin) = written.get("plugin").and_then(Value::as_str) else {
        return Err(refused(
            "",
            "plugin",
            "a manifest is a JSON object with a plugin id",
        ));
    };
    // Who may see, install and use this plugin is the file's own: a value this core cannot read
    // refuses the file whole so an unreadable authority never turns a restricted plugin public.
    let authority = match self::written(written, "authority") {
        None => None,
        Some(said) => match crate::Authority::deserialize(said) {
            Ok(authority) => Some(authority),
            Err(_) => {
                return Err(refused(
                    plugin,
                    "authority",
                    "authority is none, signed_in, or software:<part>:<verb>",
                ));
            }
        },
    };
    let namespaces: Vec<String> = match written.get("namespaces") {
        None | Some(Value::Null) => Vec::new(),
        Some(namespaces) => Vec::<String>::deserialize(namespaces)
            .map_err(|_| refused(plugin, "namespaces", "namespaces are a list of names"))?,
    };

    let mut set_aside = Vec::new();
    let commands = read(written, plugin, LISTS[0], &mut set_aside)?;
    let streams = read(written, plugin, LISTS[1], &mut set_aside)?;
    let views = read(written, plugin, LISTS[2], &mut set_aside)?;
    let shares = read(written, plugin, LISTS[3], &mut set_aside)?;
    let tabs = read(written, plugin, LISTS[4], &mut set_aside)?;
    let groups = read(written, plugin, LISTS[5], &mut set_aside)?;
    let items = read(written, plugin, LISTS[6], &mut set_aside)?;
    let skills = read(written, plugin, LISTS[7], &mut set_aside)?;
    let tutorials = read(written, plugin, LISTS[8], &mut set_aside)?;
    let things = read(written, plugin, LISTS[9], &mut set_aside)?;
    let persons = read(written, plugin, LISTS[10], &mut set_aside)?;
    let conversations = read(written, plugin, LISTS[11], &mut set_aside)?;
    let mut texts = BTreeMap::new();
    match self::written(written, TEXTS) {
        None => {}
        Some(Value::Object(members)) => {
            for (key, text) in members {
                match Text::deserialize(text) {
                    Ok(text) => {
                        texts.insert(key.clone(), text);
                    }
                    Err(fault) => set_aside.push(SetAside {
                        at: format!("{TEXTS}.{key}"),
                        list: TEXTS,
                        id: Some(key.clone()),
                        summary: None,
                        reason: fault.to_string(),
                    }),
                }
            }
        }
        Some(_) => return Err(refused(plugin, TEXTS, "texts are a JSON object")),
    }
    // What it asks an assistant to read first is the file's own: one that
    // cannot be read, or that the check faults, refuses the file.
    let guidance = match self::written(written, "guidance") {
        None => None,
        Some(said) => match Text::deserialize(said) {
            Ok(said) => Some(said),
            Err(_) => return Err(refused(plugin, "guidance", "guidance is a text")),
        },
    };

    // What it asks before a project is left: a command id, checked below.
    let leaving = match self::written(written, "leaving") {
        None => None,
        Some(said) => match said.as_str() {
            Some(command) => Some(command.to_owned()),
            None => return Err(refused(plugin, "leaving", "leaving is a command id")),
        },
    };

    // What it asks for when a project opens: commands of its own, checked
    // below.
    let on_open = match self::written(written, "on_open") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::OnOpen>::deserialize(said) {
            Ok(asked) => asked,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "on_open",
                    "on_open is a list of {command, args}",
                ));
            }
        },
    };

    // What it does with the device's pushes: commands of its own, checked
    // below.
    let push = match self::written(written, "push") {
        None => None,
        Some(said) => match crate::Push::deserialize(said) {
            Ok(push) => Some(push),
            Err(_) => {
                return Err(refused(
                    plugin,
                    "push",
                    "push is {register?, revoke?, topics?: [{topic, on}]}",
                ));
            }
        },
    };

    fn split<T>(read: Vec<(usize, T)>) -> (Vec<usize>, Vec<T>) {
        read.into_iter().unzip()
    }
    let mut lists = Lists {
        places: BTreeMap::new(),
    };
    let mut kept = |list: &'static str, places: Vec<usize>| {
        lists.places.insert(list, places);
    };
    let (places, commands) = split(commands);
    kept("commands", places);
    let (places, streams) = split(streams);
    kept("streams", places);
    let (places, views) = split(views);
    kept("views", places);
    let (places, shares) = split(shares);
    kept("shares", places);
    let (places, tabs) = split(tabs);
    kept("ribbon.tabs", places);
    let (places, groups) = split(groups);
    kept("ribbon.groups", places);
    let (places, items) = split(items);
    kept("ribbon.items", places);
    let (places, skills) = split(skills);
    kept("skills", places);
    let (places, tutorials) = split(tutorials);
    kept("tutorials", places);
    let (places, things) = split(things);
    kept("things", places);
    let (places, persons) = split(persons);
    kept("persons", places);
    let (places, conversations) = split(conversations);
    kept("conversations", places);

    // The public places it reads files from: the file's own; one that cannot
    // be read, or that the check faults, refuses the file.
    // The options it offers on the rows of its layers: one that cannot be read refuses the file;
    // one the check faults refuses it too.
    let layer_options = match self::written(written, "layer_options") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::LayerOptions>::deserialize(said) {
            Ok(options) => options,
            Err(_) => return Err(refused(plugin, "layer_options", "layer_options is a list of {key, state, choose}")),
        },
    };
    // Its own views it lends: one that cannot be read refuses the file; a lend the check
    // faults refuses it too.
    let lends = match self::written(written, "lends") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::Lend>::deserialize(said) {
            Ok(lends) => lends,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "lends",
                    "lends is a list of {pane, part}",
                ));
            }
        },
    };
    // What its kernel needs of a native host: needs that cannot be read refuse the file.
    let needs = match self::written(written, "needs") {
        None => None,
        Some(said) => match crate::HostNeeds::deserialize(said) {
            Ok(needs) => Some(needs),
            Err(_) => {
                return Err(refused(
                    plugin,
                    "needs",
                    "needs is {processors?, memory?, scratch?, core?}",
                ));
            }
        },
    };
    let reads_from = match self::written(written, "reads_from") {
        None => Vec::new(),
        Some(said) => match Vec::<String>::deserialize(said) {
            Ok(places) => places,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "reads_from",
                    "reads_from is a list of https addresses",
                ));
            }
        },
    };
    // The addresses its part may send web requests to: a list that cannot
    // be read refuses the file, as reads_from does.
    let speaks_to = match self::written(written, "speaks_to") {
        None => Vec::new(),
        Some(said) => match Vec::<String>::deserialize(said) {
            Ok(addresses) => addresses,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "speaks_to",
                    "speaks_to is a list of addresses",
                ));
            }
        },
    };

    // What it brings beside its file: lists that cannot be read refuse the file, as speaks_to
    // does, since they are what the deployment certifies with it.
    let files = match self::written(written, "files") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::BroughtFile>::deserialize(said) {
            Ok(files) => files,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "files",
                    "files is a list of {id, name, url, sha256, size, licence}",
                ));
            }
        },
    };
    let programs = match self::written(written, "programs") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::Program>::deserialize(said) {
            Ok(programs) => programs,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "programs",
                    "programs is a list of {id, licence, builds: {<os>-<arch>[-<api>]: {archives: [{url, sha256, size, unpack}], run}}}",
                ));
            }
        },
    };

    let cards = match self::written(written, "cards") {
        None => Vec::new(),
        Some(said) => match Vec::<String>::deserialize(said) {
            Ok(screens) => screens,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "cards",
                    "cards is a list of screens, shell or phone",
                ));
            }
        },
    };

    let containers = match self::written(written, "containers") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::FileContainer>::deserialize(said) {
            Ok(containers) => containers,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "containers",
                    "containers is a list of {id, label, extensions, media, folder_marks, list, read}",
                ));
            }
        },
    };

    let viewers = match self::written(written, "viewers") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::FileViewer>::deserialize(said) {
            Ok(viewers) => viewers,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "viewers",
                    "viewers is a list of {id, label, extensions, media, view}",
                ));
            }
        },
    };

    // What it lends to sections of the Explorer: one a newer door named that this core does not
    // know is left out, never the file refused for it.
    let sections = match self::written(written, "sections") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::SectionLend>::deserialize(said) {
            Ok(sections) => sections
                .into_iter()
                .filter(|lend| core || crate::THING_SECTIONS.contains(&lend.section.as_str()))
                .collect(),
            Err(_) => {
                return Err(refused(
                    plugin,
                    "sections",
                    "sections is a list of {section, offers}",
                ));
            }
        },
    };

    // A word a newer door added to a list a kind or a page chooses from (a column's kind, a
    // view, a section, a part of the pane) is not this core's: the kind is drawn with what this
    // core knows (text, its first view, the project's section, the parts it has) and never set
    // waiting whole for it. A plugin's own tests and a deployment's build check it whole.
    let (things, views) = if core {
        (things, views)
    } else {
        softened(things, views)
    };

    let capabilities = match self::written(written, "capabilities") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::PluginCapability>::deserialize(said) {
            Ok(capabilities) => capabilities,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "capabilities",
                    "capabilities is a list of {id, api_version, kind?, summary?}",
                ));
            }
        },
    };

    let previews = match self::written(written, "previews") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::PreviewDeclaration>::deserialize(said) {
            Ok(previews) => previews,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "previews",
                    "previews is a list of {id, kind, label, command?, argument?, view?, default?, order?}",
                ));
            }
        },
    };

    let kinds = match self::written(written, "kinds") {
        None => Vec::new(),
        Some(said) => match Vec::<crate::KindDeclaration>::deserialize(said) {
            Ok(kinds) => kinds,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "kinds",
                    "kinds is a list of {id, role, label, plural, content, sync?, lock?, engine?, importers?, references?, earlier?, from?, exporter?, slots?, scope?, preview?}",
                ));
            }
        },
    };

    let read_sets = match self::written(written, "read_sets") {
        None => BTreeMap::new(),
        Some(said) => match BTreeMap::<String, Vec<crate::Read>>::deserialize(said) {
            Ok(read_sets) => read_sets,
            Err(_) => {
                return Err(refused(
                    plugin,
                    "read_sets",
                    "read_sets is an object mapping read set names to lists of reads",
                ));
            }
        },
    };

    let mut manifest = Manifest {
        plugin: plugin.to_owned(),
        authority,
        namespaces,
        commands,
        ribbon: Ribbon {
            tabs,
            groups,
            items,
        },
        streams,
        views,
        shares,
        guidance,
        texts,
        skills,
        leaving,
        on_open,
        push,
        tutorials,
        things,
        sections,
        reads_from,
        speaks_to,
        lends,
        persons,
        layer_options,
        conversations,
        needs,
        cards,
        viewers,
        containers,
        files,
        programs,
        capabilities,
        previews,
        kinds,
        read_sets,
    };

    // Each round sets aside every entry the check faults, so the set is the
    // same whichever fault is met first; what leaned on one of them is
    // faulted by the next round.
    while let Err(faulted) = check_manifest(&manifest, core) {
        let mut entries: BTreeMap<Entry, Vec<String>> = BTreeMap::new();
        for fault in &faulted.faults {
            match lists.entry_of(&manifest, &fault.at) {
                Some(entry) => entries
                    .entry(entry)
                    .or_default()
                    .push(format!("{}: {}", fault.at, fault.fault)),
                // A fault of the file itself: nothing of it is taken.
                None => return Err(faulted),
            }
        }
        // From the end of each list, so that where the others stand holds.
        for (entry, reasons) in entries.into_iter().rev() {
            match entry {
                Entry::Listed(list, index) => {
                    let place = lists
                        .places
                        .get_mut(list)
                        .map(|places| places.remove(index))
                        .unwrap_or(index);
                    let (id, summary) = take_out(&mut manifest, list, index);
                    // Told of the manifest as it was written.
                    let now = format!("{list}[{index}]");
                    let then = format!("{list}[{place}]");
                    set_aside.push(SetAside {
                        at: then.clone(),
                        list,
                        id,
                        summary,
                        reason: reasons
                            .iter()
                            .map(|reason| reason.replacen(&now, &then, 1))
                            .collect::<Vec<_>>()
                            .join("; "),
                    });
                }
                Entry::Text(key) => {
                    manifest.texts.remove(&key);
                    set_aside.push(SetAside {
                        at: format!("{TEXTS}.{key}"),
                        list: TEXTS,
                        id: Some(key),
                        summary: None,
                        reason: reasons.join("; "),
                    });
                }
            }
        }
    }

    // In the order of the manifest's lists, then as written.
    let order: BTreeMap<&str, usize> = LISTS
        .iter()
        .map(|(list, _)| *list)
        .chain([TEXTS])
        .enumerate()
        .map(|(at, list)| (list, at))
        .collect();
    let written_at = |aside: &SetAside| -> usize {
        aside
            .at
            .rsplit_once('[')
            .and_then(|(_, index)| index.trim_end_matches(']').parse().ok())
            .unwrap_or(0)
    };
    set_aside.sort_by(|a, b| {
        (order.get(a.list), written_at(a), &a.at).cmp(&(order.get(b.list), written_at(b), &b.at))
    });
    Ok(Taken {
        manifest,
        set_aside,
    })
}
