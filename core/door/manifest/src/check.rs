//! Faults a manifest has by itself. Nothing here depends on what else is
//! installed, so a plugin's own tests run the same check the core runs when
//! the plugin is installed, and refuse what the core would refuse.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ds_core_door::{ENGLISH, Text};
use serde_json::Value;
use crate::{
    Arguments, Authority, CommandDescriptor, Confirmation, INDEX_LIMIT, Kind, MEMBER_KINDS,
    Manifest, Property, RESERVED_NAMESPACES, Read, SCOPES, SELECTION_LIMIT, SKILLS_LIMIT,
    SKILL_TEXT_LIMIT, TUTORIALS_LIMIT, TUTORIAL_LINE_LIMIT, TUTORIAL_TEXT_LIMIT, codes,
};

use crate::args::check_value;

/// The most of a file's start a part may be handed.
pub const HEAD_LIMIT: u32 = 64 * 1024;
use crate::ids::{
    is_command_id, is_dotted, is_read_set_name, is_registry_key, is_segment, is_snake, namespace,
};

/// The owner name under which the core registers its own commands.
pub const CORE_OWNER: &str = "core";

/// Property names a shell keeps for its own flags.
pub const SHELL_PROPERTIES: &[&str] = &["output", "confirm", "help", "mcp", "language", "wait"];

pub const SUMMARY_LIMIT: usize = 120;
pub const PURPOSE_LIMIT: usize = 600;

/// One fault: where in the manifest, and what is wrong there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ManifestFault {
    /// A path into the manifest, such as `commands[0].summary`.
    pub at: String,
    pub fault: String,
}

/// A refused manifest: every fault, sorted. Nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestRefused {
    pub plugin: String,
    pub faults: Vec<ManifestFault>,
}

impl fmt::Display for ManifestRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the manifest of {:?} was refused and nothing changed",
            self.plugin
        )?;
        for fault in &self.faults {
            write!(f, "; {}: {}", fault.at, fault.fault)?;
        }
        Ok(())
    }
}

impl std::error::Error for ManifestRefused {}

struct Faults(BTreeSet<ManifestFault>);

impl Faults {
    fn add(&mut self, at: impl Into<String>, fault: impl Into<String>) {
        self.0.insert(ManifestFault {
            at: at.into(),
            fault: fault.into(),
        });
    }
}

/// Checks a plugin's manifest as the core does when the plugin is installed:
/// every fault it has by itself, together, or nothing. A plugin's own tests
/// call this on the manifest they ship.
pub fn check_plugin_manifest(manifest: &Manifest) -> Result<(), ManifestRefused> {
    check_manifest(manifest, false)
}

/// The screens a plugin may draw its own features' cards on (`cards`).
pub const CARD_SCREENS: [&str; 2] = ["shell", "phone"];

/// The same check, for the core runtime: `core` is true only for the core's
/// own manifest, which may use the reserved namespaces. A plugin's tests use
/// [`check_plugin_manifest`].
#[doc(hidden)]
pub fn check_manifest(manifest: &Manifest, core: bool) -> Result<(), ManifestRefused> {
    let mut faults = Faults(BTreeSet::new());

    if !is_segment(&manifest.plugin) {
        faults.add("plugin", "a plugin id is one segment: [a-z0-9][a-z0-9_-]*");
    } else if !core && manifest.plugin == CORE_OWNER {
        faults.add("plugin", "the plugin id core is reserved for the core");
    }

    if let Some(authority) = &manifest.authority {
        match authority {
            Authority::None | Authority::SignedIn => {}
            Authority::Software { part, .. } if is_dotted(part) => {}
            Authority::Software { .. } => {
                faults.add(
                    "authority",
                    "a part is one or more segments joined by '.'",
                );
            }
            Authority::Project { .. } => {
                faults.add(
                    "authority",
                    "a plugin's authority is outside any project: use none, signed_in, or software:<part>:<verb>",
                );
            }
        }
    }

    let mut namespaces = BTreeSet::new();
    for (at, ns) in manifest.namespaces.iter().enumerate() {
        let here = format!("namespaces[{at}]");
        if !is_segment(ns) {
            faults.add(&here, "a namespace is one segment: [a-z0-9][a-z0-9_-]*");
        }
        if !core && RESERVED_NAMESPACES.contains(&ns.as_str()) {
            faults.add(
                &here,
                format!("the namespace {ns} is reserved for the core"),
            );
        }
        if !namespaces.insert(ns.as_str()) {
            faults.add(&here, format!("the namespace {ns} is listed twice"));
        }
    }

    // The public places it reads files from by range: an https address of a
    // host, ending in `/`, so a file under it is all it can name.
    if manifest.reads_from.len() > crate::READS_FROM_LIMIT {
        faults.add(
            "reads_from",
            format!("at most {} places", crate::READS_FROM_LIMIT),
        );
    }
    let mut places = BTreeSet::new();
    for (at, place) in manifest.reads_from.iter().enumerate() {
        let here = format!("reads_from[{at}]");
        if !is_public_place(place) {
            faults.add(
                &here,
                "a place read from is an https address of a host, ending in /, with no query, fragment, credentials or dot segment",
            );
        }
        if !places.insert(place.as_str()) {
            faults.add(&here, format!("{place} is listed twice"));
        }
    }

    // The addresses it may send web requests to: an https address of a
    // host, or http on this machine's loopback, ending in `/`, so a request
    // under it is all it can name.
    if manifest.speaks_to.len() > crate::SPEAKS_TO_LIMIT {
        faults.add(
            "speaks_to",
            format!("at most {} addresses", crate::SPEAKS_TO_LIMIT),
        );
    }
    let mut addresses = BTreeSet::new();
    for (at, address) in manifest.speaks_to.iter().enumerate() {
        let here = format!("speaks_to[{at}]");
        if !is_spoken_address(address) {
            faults.add(
                &here,
                "an address spoken to is an https address of a host, or http on this machine's loopback (127.0.0.1, [::1], localhost), ending in /, with no query, fragment, credentials or dot segment",
            );
        }
        if !addresses.insert(address.as_str()) {
            faults.add(&here, format!("{address} is listed twice"));
        }
    }

    // What it brings beside its file: each file and archive an https address, a sha256 and a
    // size, with a licence; names and ids once each.
    for (at, fault) in crate::brings::faults(&manifest.files, &manifest.programs) {
        faults.add(at, fault);
    }

    // The streams this plugin holds for the deployment, outside any project.
    let deployments: BTreeSet<&str> = manifest
        .streams
        .iter()
        .filter(|stream| stream.deployments())
        .map(|stream| stream.id.as_str())
        .collect();
    // Those of them held on the device: never shared, the person's own
    // outside any project, which a project's command may use beside it.
    let outside: BTreeSet<&str> = manifest
        .streams
        .iter()
        .filter(|stream| stream.deployments() && stream.device)
        .map(|stream| stream.id.as_str())
        .collect();
    let mut ids = BTreeSet::new();
    for (at, descriptor) in manifest.commands.iter().enumerate() {
        let here = format!("commands[{at}]");
        if !ids.insert(descriptor.id.as_str()) {
            faults.add(
                format!("{here}.id"),
                format!("the command {} is listed twice", descriptor.id),
            );
        }
        check_descriptor(
            manifest,
            descriptor,
            &namespaces,
            (&deployments, &outside),
            &here,
            &mut faults,
        );
    }
    check_ribbon(manifest, &namespaces, &mut faults);
    check_streams(manifest, &namespaces, &mut faults);
    check_stream_use(manifest, &mut faults);
    check_views(manifest, &namespaces, &mut faults);
    check_shares(manifest, &mut faults);
    check_skills(manifest, core, &mut faults);
    check_tutorials(manifest, &mut faults);
    check_things(manifest, &namespaces, &mut faults);
    check_page_tabs(manifest, &mut faults);
    check_kinds(manifest, &namespaces, &mut faults);
    check_viewers(manifest, &mut faults);
    check_containers(manifest, &mut faults);
    check_lends(manifest, &mut faults);
    check_layer_options(manifest, &mut faults);
    check_persons(manifest, &mut faults);
    check_conversations(manifest, &mut faults);
    check_needs(manifest, &mut faults);
    // The screens it draws its own features' cards on: each a screen, once.
    let mut screens = BTreeSet::new();
    for (at, screen) in manifest.cards.iter().enumerate() {
        if !CARD_SCREENS.contains(&screen.as_str()) {
            faults.add(format!("cards[{at}]"), "a screen is shell or phone");
        } else if !screens.insert(screen) {
            faults.add(format!("cards[{at}]"), "a screen is named once");
        }
    }
    // What it answers before a project is left: a read of its own.
    if let Some(leaving) = &manifest.leaving {
        match manifest.commands.iter().find(|c| &c.id == leaving) {
            Some(command) if command.effect == crate::Effect::Read => {}
            Some(_) => faults.add("leaving", "the command asked before leaving is a read"),
            None => faults.add(
                "leaving",
                "the command asked before leaving is one of the plugin's own",
            ),
        }
    }
    // What a form offers for a document argument, when its plugin says: a read of its own.
    for descriptor in &manifest.commands {
        for (name, property) in &descriptor.arguments.properties {
            let Some(from) = &property.choices_from else {
                continue;
            };
            let here = format!("commands.{}.arguments.properties.{name}.choices_from", descriptor.id);
            let chosen = property.kind == crate::Kind::Document
                || (property.kind == crate::Kind::Array
                    && property.items.as_ref().is_some_and(|item| {
                        item.kind == crate::ItemKind::Document || item.kind == crate::ItemKind::String
                    }));
            if !chosen {
                faults.add(&here, "only a document argument, or a list of documents or of words, says where its choices come from");
            }
            match manifest.commands.iter().find(|c| &c.id == from) {
                Some(command) if command.effect == crate::Effect::Read => {}
                Some(_) => faults.add(&here, "the command a form's choices come from is a read"),
                None => faults.add(&here, "the command a form's choices come from is one of the plugin's own"),
            }
        }
    }
    // A model kind in one of the plugin's own namespaces must be a model kind it declares.
    let own_model_kinds: BTreeSet<&str> = manifest
        .kinds
        .iter()
        .filter(|kind| kind.role == crate::KindRole::Model)
        .map(|kind| kind.id.as_str())
        .collect();
    for descriptor in &manifest.commands {
        for (name, property) in &descriptor.arguments.properties {
            let Some(model_kind) = &property.model_kind else {
                continue;
            };
            let own = model_kind
                .split_once('.')
                .is_some_and(|(ns, _)| namespaces.contains(ns));
            if own && !own_model_kinds.contains(model_kind.as_str()) {
                faults.add(
                    format!("commands.{}.arguments.properties.{name}.kind", descriptor.id),
                    "a model kind in the plugin's own namespace is a model kind it declares",
                );
            }
        }
    }
    // What it asks for when a project opens: a few commands of its own.
    if manifest.on_open.len() > crate::ON_OPEN_LIMIT {
        faults.add(
            "on_open",
            "at most eight commands are asked when a project opens",
        );
    }
    for asked in &manifest.on_open {
        if !manifest.commands.iter().any(|c| c.id == asked.command) {
            faults.add(
                "on_open",
                "a command asked when a project opens is one of the plugin's own",
            );
        }
    }
    // What it does with pushes: commands of its own, a few topics, each a
    // short dotted name.
    if let Some(push) = &manifest.push {
        let own = |command: &str| manifest.commands.iter().any(|c| c.id == command);
        for (named, place) in [(&push.register, "push.register"), (&push.revoke, "push.revoke")] {
            if named.as_deref().is_some_and(|command| !own(command)) {
                faults.add(place, "a push command is one of the plugin's own");
            }
        }
        if push.topics.len() > crate::PUSH_TOPICS_LIMIT {
            faults.add("push.topics", "a plugin reacts to at most eight push topics");
        }
        for topic in &push.topics {
            if !crate::ids::is_command_id(&topic.topic) {
                faults.add("push.topics", "a push topic is a short dotted name, as a command id is");
            }
            if !own(&topic.on) {
                faults.add("push.topics", "the command reacting to a push topic is one of the plugin's own");
            }
        }
    }
    if let Some(guidance) = &manifest.guidance {
        check_long_text(guidance, PURPOSE_LIMIT, "guidance", &mut faults);
    }
    for (key, text) in &manifest.texts {
        let here = format!("texts.{key}");
        let mut letters = key.chars();
        let begins = letters.next().is_some_and(|c| c.is_ascii_lowercase());
        if !(begins
            && letters
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'))
        {
            faults.add(
                &here,
                "a key of texts begins with a lowercase letter and holds lowercase letters, digits, _ and .",
            );
        }
        check_long_text(text, PURPOSE_LIMIT, &here, &mut faults);
    }

    if faults.0.is_empty() {
        Ok(())
    } else {
        Err(ManifestRefused {
            plugin: manifest.plugin.clone(),
            faults: faults.0.into_iter().collect(),
        })
    }
}

/// The skills a manifest offers: each id `ds-` and one segment (the core's
/// own may be `ds`), listed once; at most [`SKILLS_LIMIT`] of them, each
/// described in one line and its text at most [`SKILL_TEXT_LIMIT`] bytes.
/// A fault is the skill's own, so it is set aside by itself.
fn check_skills(manifest: &Manifest, core: bool, faults: &mut Faults) {
    let mut ids = BTreeSet::new();
    for (at, skill) in manifest.skills.iter().enumerate() {
        let here = format!("skills[{at}]");
        if at >= SKILLS_LIMIT {
            faults.add(
                &here,
                format!("a plugin offers at most {SKILLS_LIMIT} skills"),
            );
        }
        let named = skill
            .id
            .strip_prefix("ds-")
            .is_some_and(|rest| !rest.is_empty() && is_segment(&skill.id));
        if !(named || (core && skill.id == "ds")) {
            faults.add(
                format!("{here}.id"),
                "a skill id is ds- and one segment: ds-[a-z0-9_-]+",
            );
        }
        if !ids.insert(skill.id.as_str()) {
            faults.add(
                format!("{here}.id"),
                format!("the skill {} is listed twice", skill.id),
            );
        }
        check_text(
            &skill.description,
            Some(PURPOSE_LIMIT),
            &format!("{here}.description"),
            faults,
        );
        if skill.text.trim().is_empty() {
            faults.add(format!("{here}.text"), "it is empty");
        } else if skill.text.len() > SKILL_TEXT_LIMIT {
            faults.add(
                format!("{here}.text"),
                format!(
                    "it is {} bytes, over the {SKILL_TEXT_LIMIT} bytes (64 KiB) a skill may hold",
                    skill.text.len()
                ),
            );
        }
    }
}

/// The languages every tutorial is written in, each member of it.
const TUTORIAL_LANGUAGES: [&str; 2] = ["en", "fr"];

/// The kinds of thing a manifest declares: each named in its own
/// namespace once, its words, its place, and commands of its own that take
/// the argument it names.
/// What a manifest lends: each a place of the frame's own, at most once, and one of the
/// plugin's own views.
/// The containers a manifest opens: at most [`crate::CONTAINERS_LIMIT`], each id one segment
/// once, its words, what it opens (an extension, a media type or a folder mark at least, plain
/// lowercase extensions), and its `list` and `read` among the plugin's own reads.
fn check_containers(manifest: &Manifest, faults: &mut Faults) {
    if manifest.containers.len() > crate::CONTAINERS_LIMIT {
        faults.add("containers", format!("at most {} containers", crate::CONTAINERS_LIMIT));
    }
    let own_read = |id: &str| {
        manifest
            .commands
            .iter()
            .any(|command| command.id == id && command.effect == crate::Effect::Read)
    };
    let plain = |ext: &String| {
        !ext.is_empty() && ext.len() <= 16 && ext.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    for (at, container) in manifest.containers.iter().enumerate() {
        let here = format!("containers[{at}]");
        let segment = !container.id.is_empty()
            && container.id.len() <= 40
            && container.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        if !segment || manifest.containers[..at].iter().any(|before| before.id == container.id) {
            faults.add(format!("{here}.id"), "a container's id is one segment, once");
        }
        check_text(&container.label, Some(60), &format!("{here}.label"), faults);
        if container.extensions.is_empty() && container.media.is_empty() && container.folder_marks.is_empty() {
            faults.add(&here, "a container opens an extension, a media type or a folder mark at least");
        }
        if !container.extensions.iter().all(plain) {
            faults.add(format!("{here}.extensions"), "an extension is lowercase letters and digits, without the dot");
        }
        if !container.folder_marks.iter().all(plain) {
            faults.add(format!("{here}.folder_marks"), "a folder mark is an extension: lowercase letters and digits, without the dot");
        }
        if container.media.iter().any(|media| !media.contains('/') || media.chars().any(|c| c.is_ascii_uppercase() || c.is_whitespace())) {
            faults.add(format!("{here}.media"), "a media type is type/subtype, or a family ending in /");
        }
        if !own_read(&container.list) {
            faults.add(format!("{here}.list"), "a container's list is one of the plugin's own reads");
        }
        if container.read.as_deref().is_some_and(|read| !own_read(read)) {
            faults.add(format!("{here}.read"), "a container's read is one of the plugin's own reads");
        }
    }
}

/// The file viewers a manifest registers: at most [`crate::VIEWERS_LIMIT`], each id one segment
/// once, its words, what it reads (an extension or a media type at least), and one of the
/// plugin's own views.
fn check_viewers(manifest: &Manifest, faults: &mut Faults) {
    if manifest.viewers.len() > crate::VIEWERS_LIMIT {
        faults.add("viewers", format!("at most {} viewers", crate::VIEWERS_LIMIT));
    }
    for (at, viewer) in manifest.viewers.iter().enumerate() {
        let here = format!("viewers[{at}]");
        let segment = !viewer.id.is_empty()
            && viewer.id.len() <= 40
            && viewer.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        if !segment || manifest.viewers[..at].iter().any(|before| before.id == viewer.id) {
            faults.add(format!("{here}.id"), "a viewer's id is one segment, once");
        }
        check_text(&viewer.label, Some(60), &format!("{here}.label"), faults);
        if viewer.extensions.is_empty() && viewer.media.is_empty() {
            faults.add(&here, "a viewer reads an extension or a media type at least");
        }
        if viewer.extensions.iter().any(|ext| ext.is_empty() || ext.len() > 16 || !ext.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())) {
            faults.add(format!("{here}.extensions"), "an extension is lowercase letters and digits, without the dot");
        }
        if viewer.media.iter().any(|media| !media.contains('/') || media.chars().any(|c| c.is_ascii_uppercase() || c.is_whitespace())) {
            faults.add(format!("{here}.media"), "a media type is type/subtype, or a family ending in /");
        }
        match manifest.views.iter().find(|view| view.id == viewer.view) {
            None => faults.add(format!("{here}.view"), "a viewer is one of the plugin's own views"),
            // Mounted only on the Explorer's canvas, handed its file: a view of the region `main` is
            // always mounted over the map, with no file (a viewer seen there, asking for nothing).
            Some(view) if view.region != "cover" => {
                faults.add(format!("{here}.view"), "a viewer's view is of the region cover: the Explorer mounts it on its canvas with the file, never as a region of its own")
            }
            Some(_) => {}
        }
    }
}

fn check_lends(manifest: &Manifest, faults: &mut Faults) {
    for (at, lend) in manifest.lends.iter().enumerate() {
        let here = format!("lends[{at}]");
        if !crate::LEND_PANES.contains(&lend.pane.as_str())
            || manifest.lends[..at].iter().any(|before| before.pane == lend.pane)
        {
            faults.add(format!("{here}.pane"), "a plugin lends one view to each of properties and table, once");
        }
        if !manifest.views.iter().any(|view| view.id == lend.part) {
            faults.add(format!("{here}.part"), "a lent part is one of the plugin's own views");
        }
    }
}

/// The options a plugin offers on the rows of its layers: at most [`crate::LAYER_OPTIONS_LIMIT`],
/// each key once and fit to be a layer's key; `state` one of its own reads and `choose` one of its
/// own commands that changes nothing beyond the device, both taking `project`.
fn check_layer_options(manifest: &Manifest, faults: &mut Faults) {
    if manifest.layer_options.len() > crate::LAYER_OPTIONS_LIMIT {
        faults.add("layer_options", format!("at most {} layers offer options", crate::LAYER_OPTIONS_LIMIT));
    }
    for (at, options) in manifest.layer_options.iter().enumerate() {
        let here = format!("layer_options[{at}]");
        let key_fits = (1..=200).contains(&options.key.chars().count()) && !options.key.chars().any(char::is_control);
        if !key_fits || manifest.layer_options[..at].iter().any(|before| before.key == options.key) {
            faults.add(format!("{here}.key"), "a layer's key, 1 to 200 characters, none a control character, once");
        }
        let command = |id: &str| manifest.commands.iter().find(|command| command.id == id);
        let takes_project = |command: &crate::CommandDescriptor| command.arguments.properties.contains_key("project");
        match command(&options.state) {
            Some(state) if state.effect == crate::Effect::Read && takes_project(state) => {}
            _ => faults.add(format!("{here}.state"), "one of the plugin's own read commands, taking project"),
        }
        match command(&options.choose) {
            Some(choose) if matches!(choose.effect, crate::Effect::Read | crate::Effect::WriteLocal) && takes_project(choose) => {}
            _ => faults.add(format!("{here}.choose"), "one of the plugin's own commands that changes nothing beyond the device, taking project"),
        }
    }
}

/// What a manifest needs of a native host: processors within reason, and memory more than none.
fn check_needs(manifest: &Manifest, faults: &mut Faults) {
    let Some(needs) = &manifest.needs else {
        return;
    };
    let mut plugins = BTreeSet::new();
    for plugin in &needs.plugins {
        if !crate::ids::is_segment(plugin) || plugin == &manifest.plugin || !plugins.insert(plugin)
        {
            faults.add(
                "needs.plugins",
                "distinct plugin ids other than this plugin's own id",
            );
        }
    }
    if needs
        .processors
        .is_some_and(|n| n > crate::NEEDS_PROCESSORS_LIMIT)
    {
        faults.add(
            "needs.processors",
            format!(
                "0 for as many as the host grants, else at most {}",
                crate::NEEDS_PROCESSORS_LIMIT
            ),
        );
    }
    if needs.memory == Some(0) {
        faults.add(
            "needs.memory",
            "the most memory it may hold, in MiB, more than none",
        );
    }
    let numbers = |version: &str| {
        let parts: Vec<&str> = version.split('.').collect();
        parts.len() == 3
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    };
    if needs.core.as_deref().is_some_and(|core| !numbers(core)) {
        faults.add(
            "needs.core",
            "the oldest platform version this file runs on: three numbers, such as 1.3.68",
        );
    }
}

/// `kinds`: the one declaration of what a plugin authors (a model) and makes (an artifact).
/// Each member a role does not take is refused, so a declaration never says what the core will
/// not do; every command named is the plugin's own.
fn check_kinds(manifest: &Manifest, namespaces: &BTreeSet<&str>, faults: &mut Faults) {
    use crate::KindRole;
    if manifest.kinds.len() > crate::KINDS_LIMIT {
        faults.add(
            "kinds",
            format!("a plugin declares at most {} kinds", crate::KINDS_LIMIT),
        );
    }
    let segment = |id: &str| {
        !id.is_empty()
            && id.len() <= 40
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    };
    let kind_named = |kind: &str| {
        kind.split_once('.')
            .is_some_and(|(namespace, name)| segment(namespace) && segment(name))
    };
    let own = |command: &str| manifest.commands.iter().any(|c| c.id == command);
    let media = |t: &str| {
        t.split_once('/').is_some_and(|(a, b)| {
            !a.is_empty() && !b.is_empty() && t.len() <= 128 && !t.contains(char::is_whitespace)
        })
    };
    let mut ids = BTreeSet::new();
    for (nth, kind) in manifest.kinds.iter().enumerate() {
        let here = format!("kinds[{nth}]");
        if !kind_named(&kind.id)
            || !namespaces.contains(crate::ids::namespace(&kind.id))
        {
            faults.add(
                format!("{here}.id"),
                "a kind id is <namespace>.<name>, in one of the plugin's own namespaces",
            );
        }
        // A backend keeps a model under its kind, and takes no other name for one: refused here, not
        // at a person's first save.
        if kind.role == KindRole::Model && kind_named(&kind.id) && !model_kind_kept(&kind.id) {
            faults.add(
                format!("{here}.id"),
                "a model's kind is lower-case words, each starting with a letter, no hyphen, at most 64 characters",
            );
        }
        if !ids.insert(kind.id.as_str()) {
            faults.add(format!("{here}.id"), "a kind is declared once");
        }
        check_text(&kind.label, Some(LABEL_LIMIT), &format!("{here}.label"), faults);
        check_text(&kind.plural, Some(LABEL_LIMIT), &format!("{here}.plural"), faults);
        if kind.content.is_empty() || kind.content.len() > crate::CONTENT_LIMIT {
            faults.add(
                format!("{here}.content"),
                format!(
                    "a kind holds between one and {} content members",
                    crate::CONTENT_LIMIT
                ),
            );
        }
        let mut names = BTreeSet::new();
        for (m, content) in kind.content.iter().enumerate() {
            let at = format!("{here}.content[{m}]");
            if !segment(&content.name) || !names.insert(content.name.as_str()) {
                faults.add(
                    format!("{at}.name"),
                    "a content member is one segment, named once per kind",
                );
            }
            if content.content_types.is_empty() || !content.content_types.iter().all(|t| media(t)) {
                faults.add(
                    format!("{at}.content_types"),
                    "a content member names at least one media type, such as application/pdf",
                );
            }
        }
        if let Some(engine) = &kind.engine {
            for (member, command) in [("check", &engine.check), ("compare", &engine.compare)] {
                if let Some(command) = command
                    && !own(command)
                {
                    faults.add(
                        format!("{here}.engine.{member}"),
                        "an engine command is one of the plugin's own commands",
                    );
                }
            }
        }
        let mut preview_ids = BTreeSet::new();
        for (m, preview) in kind.preview.iter().enumerate() {
            let at = format!("{here}.preview[{m}]");
            if !segment(&preview.id) || !preview_ids.insert(preview.id.as_str()) {
                faults.add(format!("{at}.id"), "a preview id is one segment, listed once per kind");
            }
            check_text(&preview.label, Some(LABEL_LIMIT), &format!("{at}.label"), faults);
            let ways = [
                preview.command.is_some(),
                preview.view.is_some(),
                preview.artifact.is_some(),
            ]
            .iter()
            .filter(|said| **said)
            .count();
            let answered = ways == 1
                && preview.command.as_deref().is_none_or(own)
                && preview
                    .view
                    .as_ref()
                    .is_none_or(|view| manifest.views.iter().any(|v| v.id == *view))
                && preview.artifact.as_deref().is_none_or(kind_named);
            if !answered {
                faults.add(
                    at,
                    "a preview is one of the plugin's own commands, one of its own views, or an artifact kind: exactly one",
                );
            }
        }
        let named = |name: &String| {
            !name.is_empty() && name.len() <= 64
                && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        };
        if kind.objects.len() > crate::KIND_OBJECTS_LIMIT || !kind.objects.iter().all(named) {
            faults.add(format!("{here}.objects"),
                "a kind gives at most 4 names for its things, each lowercase letters, digits and underscores");
        }
        let model_only = !kind.importers.is_empty()
            || !kind.objects.is_empty()
            || !kind.references.is_empty()
            || kind.lock.is_some()
            || kind.takes.is_some();
        let artifact_only = !kind.from.is_empty()
            || kind.exporter.is_some()
            || kind.slots.is_some()
            || kind.scope.is_some()
            || kind.sync.is_some();
        match kind.role {
            KindRole::Model => {
                if artifact_only {
                    faults.add(
                        here.clone(),
                        "a model kind declares no from, exporter, slots, scope or sync: its heads always come and its content with the sync a person selects",
                    );
                }
                for (m, importer) in kind.importers.iter().enumerate() {
                    let at = format!("{here}.importers[{m}]");
                    if !own(&importer.command) {
                        faults.add(format!("{at}.command"), "an importer is one of the plugin's own commands");
                    }
                    if importer.content_types.is_empty() || !importer.content_types.iter().all(|t| media(t)) {
                        faults.add(format!("{at}.content_types"), "an importer names at least one media type");
                    }
                }
                if kind.takes.as_deref().is_some_and(|takes| !own(takes)) {
                    faults.add(format!("{here}.takes"), "a model is taken back by one of the plugin's own commands");
                }
                for (m, reference) in kind.references.iter().enumerate() {
                    if !kind_named(&reference.kind) {
                        faults.add(
                            format!("{here}.references[{m}].kind"),
                            "a reference names a kind, <namespace>.<name>",
                        );
                    }
                }
            }
            KindRole::Artifact => {
                if model_only {
                    faults.add(
                        here.clone(),
                        "an artifact kind declares no importers, objects, references or lock: it is made, never authored",
                    );
                }
                if kind.from.is_empty() || !kind.from.iter().all(|k| kind_named(k)) {
                    faults.add(
                        format!("{here}.from"),
                        "an artifact names the kinds it is made from, each <namespace>.<name>",
                    );
                }
                if kind.from.iter().any(|k| *k == kind.id) {
                    faults.add(format!("{here}.from"), "an artifact is never made from its own kind");
                }
                if !kind.exporter.as_deref().is_some_and(own) {
                    faults.add(
                        format!("{here}.exporter"),
                        "an artifact is made by one of the plugin's own commands",
                    );
                }
            }
        }
    }
}

/// The project page's tabs ([`crate::View::tab`], [`crate::Thing::tab`], frame-port.md K4): a tab is a
/// whole page (a view of the region `cover`) or a kind at home in the section `project`; its `count` is
/// one of its own plugin's reads taking `project`.
fn check_page_tabs(manifest: &Manifest, faults: &mut Faults) {
    let counts = |tab: &crate::PageTab, at: &str, faults: &mut Faults| {
        if let Some(count) = &tab.count {
            let fits = manifest.commands.iter().any(|command| {
                command.id == *count
                    && command.effect == crate::Effect::Read
                    && command.arguments.properties.contains_key("project")
            });
            if !fits {
                faults.add(format!("{at}.tab.count"), "a tab's count is one of the plugin's own read commands, taking project");
            }
        }
    };
    for (at, view) in manifest.views.iter().enumerate() {
        if let Some(tab) = &view.tab {
            let here = format!("views[{at}]");
            if view.region != "cover" {
                faults.add(format!("{here}.tab"), "only a whole page (region cover) is a tab of the project's page");
            }
            counts(tab, &here, faults);
        }
    }
    for (at, thing) in manifest.things.iter().enumerate() {
        if let Some(tab) = &thing.tab {
            let here = format!("things[{at}]");
            let at_home = thing.within.is_empty() || thing.section.is_some();
            if !at_home || thing.section.as_deref().unwrap_or("project") != "project" {
                faults.add(format!("{here}.tab"), "only a kind at home in the section project is a tab of the project's page");
            }
            counts(tab, &here, faults);
        }
    }
}

fn check_things(manifest: &Manifest, namespaces: &BTreeSet<&str>, faults: &mut Faults) {
    for (nth, lend) in manifest.sections.iter().enumerate() {
        let here = format!("sections[{nth}]");
        if !crate::THING_SECTIONS.contains(&lend.section.as_str())
            || manifest.sections.iter().filter(|other| other.section == lend.section).count() > 1
        {
            faults.add(
                format!("{here}.section"),
                "a section lent to is project, library, mine, system or computer, named once",
            );
        }
        check_offers(&lend.offers, &here, manifest, faults, false);
        if lend.groups.len() > 8 {
            faults.add(format!("{here}.groups"), "a section is lent at most eight groups");
        }
        for (path_at, path) in lend.groups.iter().enumerate() {
            let at = format!("{here}.groups[{path_at}]");
            let one = |id: &str| !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
            // A kind's id, `<namespace>.<name>`, each part as a group's id is written.
            let kind_named = |id: &str| id.split_once('.').is_some_and(|(namespace, name)| one(namespace) && one(name));
            if path.is_empty() || path.len() > 3 || path.iter().any(|group| !one(&group.id)) {
                faults.add(at.clone(), "a group lent to a section is a path of one to three groups, each id one segment");
            }
            for (nth, group) in path.iter().enumerate() {
                check_text(&group.label, Some(LABEL_LIMIT), &format!("{at}[{nth}].label"), faults);
                let last = nth + 1 == path.len();
                if let Some(waits) = &group.waits {
                    check_long_text(waits, PURPOSE_LIMIT, &format!("{at}[{nth}].waits"), faults);
                    // Its reason is said to whoever presses it, in English and in French alike.
                    let said = |tag: &str| waits.languages().any(|(language, words)| language == tag && !words.trim().is_empty());
                    if !said("en") || !said("fr") {
                        faults.add(format!("{at}[{nth}].waits"), "a place that waits says why in English and in French");
                    }
                    if !last || group.shortcut.is_some() {
                        faults.add(format!("{at}[{nth}].waits"), "only the last group of a lent path waits, and never beside a shortcut");
                    }
                }
                match &group.shortcut {
                    Some(_) if !last => faults.add(format!("{at}[{nth}].shortcut"), "only the last group of a lent path is a shortcut"),
                    Some(shortcut) => {
                        // Its home: a chapter (its groups' ids), or a kind's own place (the kind last).
                        let segments: Vec<&str> = shortcut.home.split('/').collect();
                        let (end, groups) = segments[1..].split_last().unwrap_or((&"", &[]));
                        if segments.len() < 2
                            || !crate::THING_SECTIONS.contains(&segments[0])
                            || !groups.iter().all(|s| one(s))
                            || !(one(end) || kind_named(end))
                        {
                            faults.add(format!("{at}[{nth}].shortcut.home"), "a shortcut's home is a chapter: its section, then its groups' ids, such as project/archive/letters, or a kind's place, the kind last, such as project/pm.context");
                        }
                    }
                    None if last && group.waits.is_none() => faults.add(format!("{at}[{nth}]"), "the last group of a lent path is a shortcut naming its home, or a place that waits saying why"),
                    None => {}
                }
            }
        }
    }
    if manifest.things.len() > crate::THINGS_LIMIT {
        faults.add(
            "things",
            format!(
                "a plugin declares at most {} kinds of thing",
                crate::THINGS_LIMIT
            ),
        );
    }
    let segment = |id: &str| {
        !id.is_empty()
            && id.len() <= 40
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    };
    let kind_named = |kind: &str| {
        kind.split_once('.')
            .is_some_and(|(namespace, name)| segment(namespace) && segment(name))
    };
    let takes = |act: &crate::ThingAct| {
        manifest
            .commands
            .iter()
            .find(|command| command.id == act.command)
            .is_some_and(|command| command.arguments.properties.contains_key(&act.argument))
    };
    let mut kinds = BTreeSet::new();
    for (at, thing) in manifest.things.iter().enumerate() {
        let here = format!("things[{at}]");
        let own = thing
            .kind
            .split_once('.')
            .is_some_and(|(namespace, _)| namespaces.contains(namespace));
        if !kind_named(&thing.kind) || !own || !kinds.insert(thing.kind.as_str()) {
            faults.add(
                format!("{here}.kind"),
                "a kind is <namespace>.<name> in the plugin's own namespace, declared once",
            );
        }
        check_text(
            &thing.label,
            Some(LABEL_LIMIT),
            &format!("{here}.label"),
            faults,
        );
        check_text(
            &thing.plural,
            Some(LABEL_LIMIT),
            &format!("{here}.plural"),
            faults,
        );
        if thing
            .section
            .as_deref()
            .is_some_and(|section| !crate::THING_PLACES.contains(&section))
        {
            faults.add(
                format!("{here}.section"),
                "a section is project, library, mine, system, computer or settings",
            );
        }
        // In Settings, a kind stands inside a chapter the core declares, never beside them, and is
        // a place of its own: never inside another kind.
        if thing.section.as_deref() == Some("settings")
            && (!thing
                .under
                .first()
                .is_some_and(|chapter| crate::SETTINGS_CHAPTERS.contains(&chapter.id.as_str()))
                || !thing.within.is_empty())
        {
            faults.add(
                format!("{here}.under"),
                "a kind in settings stands under one of the core's chapters: device, plugins, templates, organization or operations",
            );
        }
        if thing
            .view
            .as_deref()
            .is_some_and(|view| !crate::THING_VIEWS.contains(&view))
        {
            faults.add(
                format!("{here}.view"),
                "a view is list, table or thumbnails",
            );
        }
        if thing.under.len() > 3 || thing.under.iter().any(|group| !segment(&group.id)) {
            faults.add(
                format!("{here}.under"),
                "a kind sits under at most three groups, each id one segment",
            );
        }
        for (nth, group) in thing.under.iter().enumerate() {
            check_text(
                &group.label,
                Some(LABEL_LIMIT),
                &format!("{here}.under[{nth}].label"),
                faults,
            );
            if group.shortcut.is_some() {
                faults.add(format!("{here}.under[{nth}].shortcut"), "a kind never sits under a shortcut: it has one home");
            }
            if group.waits.is_some() {
                faults.add(format!("{here}.under[{nth}].waits"), "a kind never sits under a place that waits: it holds nothing yet");
            }
        }
        if thing.within.len() > 8
            || thing
                .within
                .iter()
                .any(|kind| kind != "*" && !kind_named(kind))
        {
            faults.add(
                format!("{here}.within"),
                "a kind is listed inside at most eight kinds, each <namespace>.<name> or * for any thing",
            );
        }
        if let Some(held) = &thing.in_place
            && !manifest
                .things
                .iter()
                .any(|inner| &inner.kind == held && inner.within.iter().any(|w| w == &thing.kind))
        {
            faults.add(
                format!("{here}.in_place"),
                "the kind held in place is one of the plugin's own, listed within this one",
            );
        }
        if thing.rows_as_places
            && (thing.tree_depth != crate::TreeDepth::Leaf || thing.in_place.is_none())
        {
            faults.add(
                format!("{here}.rows_as_places"),
                "only a kind whose tree ends at its rows (tree_depth leaf) and that holds a kind in place unfolds into its rows",
            );
        }
        if !manifest.commands.iter().any(|c| c.id == thing.list) {
            faults.add(
                format!("{here}.list"),
                "the command that lists a kind is one of the plugin's own",
            );
        }
        if thing.columns.len() > crate::THING_COLUMNS_LIMIT {
            faults.add(
                format!("{here}.columns"),
                format!(
                    "a kind declares at most {} columns",
                    crate::THING_COLUMNS_LIMIT
                ),
            );
        }
        for (nth, column) in thing.columns.iter().enumerate() {
            let at = format!("{here}.columns[{nth}]");
            if !segment(&column.fact) {
                faults.add(format!("{at}.fact"), "a fact is one segment");
            }
            check_text(
                &column.label,
                Some(LABEL_LIMIT),
                &format!("{at}.label"),
                faults,
            );
            if column
                .kind
                .as_deref()
                .is_some_and(|kind| !crate::THING_COLUMN_KINDS.contains(&kind))
            {
                faults.add(
                    format!("{at}.kind"),
                    "a column is text, number, date, size, tags or state",
                );
            }
        }
        if thing
            .listed
            .as_ref()
            .is_some_and(|listed| !crate::THING_LISTED.contains(&listed.as_str()))
        {
            faults.add(format!("{here}.listed"), "a kind is listed on_ask, or with the tree when left out");
        }
        if thing.page.as_ref().is_some_and(|page| {
            !manifest
                .commands
                .iter()
                .any(|command| &command.id == page && command.effect == crate::Effect::Read)
        }) {
            faults.add(format!("{here}.page"), "a kind's page is one of the plugin's own reads");
        }
        if let Some(table) = &thing.table {
            let read = manifest.commands.iter().find(|command| command.id == table.command).is_some_and(|command| {
                command.effect == crate::Effect::Read && command.arguments.properties.contains_key(&table.argument)
            });
            if thing.within.is_empty() {
                faults.add(format!("{here}.table"), "only a kind listed inside another (within) answers its rows as a table");
            } else if !read {
                faults.add(
                    format!("{here}.table"),
                    "a kind's table is one of the plugin's own reads and names the argument that takes the thing its rows are listed in",
                );
            } else if table.takes.iter().any(|taken| {
                !crate::TABLE_TAKES.contains(&taken.as_str())
                    || !manifest
                        .commands
                        .iter()
                        .any(|command| command.id == table.command && command.arguments.properties.contains_key(taken))
            }) {
                faults.add(
                    format!("{here}.table"),
                    "what a kind's table read takes beside its window is `within` or `photos`, each an argument of that read",
                );
            }
        }
        if thing.open.as_ref().is_some_and(|act| !takes(act)) {
            faults.add(
                format!("{here}.open"),
                "what opens a thing is one of the plugin's own commands and names the argument that takes its id",
            );
        }
        if thing.open.as_ref().is_some_and(|act| {
            act.args.keys().any(|name| {
                *name == act.argument || !takes(&crate::ThingAct { argument: name.clone(), ..act.clone() })
            })
        }) {
            faults.add(
                format!("{here}.open.args"),
                "what an Open is given beside the thing's id are other arguments of its command",
            );
        }
        if thing.choose.as_ref().is_some_and(|act| !takes(act)) {
            faults.add(
                format!("{here}.choose"),
                "what chooses a model is one of the plugin's own commands and names the argument that takes its id",
            );
        }
        if thing.choose.is_some() && !thing.models {
            faults.add(
                format!("{here}.choose"),
                "only a kind whose rows are the map's models (models: true) chooses one",
            );
        }
        if let Some(edit) = &thing.edit {
            let takes_edit = manifest
                .commands
                .iter()
                .find(|command| command.id == edit.command)
                .is_some_and(|command| command.arguments.properties.contains_key(&edit.argument));
            if !takes_edit {
                faults.add(
                    format!("{here}.edit"),
                    "what edits a model is one of the plugin's own commands and names the argument that takes its id",
                );
            }
            if !thing.models {
                faults.add(
                    format!("{here}.edit"),
                    "only a kind whose rows are the map's models (models: true) declares an edit",
                );
            }
            if edit
                .opens
                .as_ref()
                .is_some_and(|view| !manifest.views.iter().any(|own| own.id == *view))
            {
                faults.add(
                    format!("{here}.edit.opens"),
                    "what an edit opens is one of the plugin's own views",
                );
            }
        }
        if let Some(dropped) = &thing.takes {
            let fits = manifest
                .commands
                .iter()
                .find(|command| command.id == dropped.command)
                .is_some_and(|command| {
                    let properties = &command.arguments.properties;
                    properties
                        .get(&dropped.argument)
                        .is_some_and(|property| property.kind == crate::Kind::File)
                        && dropped
                            .into
                            .as_ref()
                            .is_none_or(|into| properties.contains_key(into))
                });
            if !fits {
                faults.add(
                    format!("{here}.takes"),
                    "what a dropped file is handed to is one of the plugin's own commands, naming its file argument and the argument that takes the thing it is dropped inside of",
                );
            }
        }
        if thing.edits.len() > crate::THING_EDITS_LIMIT
            || thing.edits.iter().enumerate().any(|(nth, edit)| {
                thing.edits[..nth].contains(edit)
                    || !manifest.commands.iter().any(|command| &command.id == edit && command.confirmation != crate::Confirmation::Required)
            })
        {
            faults.add(
                format!("{here}.edits"),
                format!(
                    "what an editing session of a kind may run is at most {} of the plugin's own commands, each once and none asking a confirmation (a session runs them unasked, once its own answer is kept)",
                    crate::THING_EDITS_LIMIT
                ),
            );
        }
        if let Some(menu) = &thing.menu {
            check_menu(menu, &here, manifest, faults);
        }
        check_offers(&thing.offers, &here, manifest, faults, true);
        for (nth, group) in thing.under.iter().enumerate() {
            check_offers(
                &group.offers,
                &format!("{here}.under[{nth}]"),
                manifest,
                faults,
                false,
            );
        }
        if thing.views.len() > crate::THING_OWN_VIEWS_LIMIT {
            faults.add(
                format!("{here}.views"),
                format!("a kind offers at most {} views of its own", crate::THING_OWN_VIEWS_LIMIT),
            );
        }
        for (nth, own) in thing.views.iter().enumerate() {
            let at = format!("{here}.views[{nth}]");
            let named = !own.id.is_empty()
                && own.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
                && !["list", "details", "table", "thumbnails"].contains(&own.id.as_str());
            let unique = thing.views.iter().filter(|other| other.id == own.id).count() == 1;
            if !named || !unique {
                faults.add(
                    format!("{at}.id"),
                    "a view's id is one segment, once in the kind, and none of list, details, table or thumbnails",
                );
            }
            check_text(&own.label, Some(LABEL_LIMIT), &format!("{at}.label"), faults);
            let drawn = manifest.views.iter().any(|view| view.id == own.part && view.region == "cover");
            if !drawn {
                faults.add(format!("{at}.part"), "a view of a kind is drawn by one of the plugin's own whole-page views");
            }
        }
        for (part, act) in &thing.pane {
            // Drawn by one of the plugin's own views, with or without a read; else answered by a
            // read of its own.
            let drawn = act.view.as_ref().map(|view| manifest.views.iter().any(|own| own.id == *view));
            let read = act.command.is_empty() && act.argument.is_empty() || takes(act);
            let answered = match drawn {
                Some(drawn) => drawn && read,
                None => takes(act),
            };
            if !crate::THING_PANE_PARTS.contains(&part.as_str()) || !answered {
                faults.add(
                    format!("{here}.pane.{part}"),
                    "a part of the pane is preview, properties, glance, facts, versions, made, attached, talk or history, answered by one of the plugin's own commands that names the argument taking the thing's id, or drawn by one of the plugin's own views",
                );
            }
        }
        if thing.previews.len() > crate::PREVIEWS_LIMIT {
            faults.add(
                format!("{here}.previews"),
                format!("a kind declares at most {} previews", crate::PREVIEWS_LIMIT),
            );
        }
        let mut preview_ids = BTreeSet::new();
        for (nth, preview) in thing.previews.iter().enumerate() {
            let at = format!("{here}.previews[{nth}]");
            if !segment(&preview.id) || !preview_ids.insert(preview.id.as_str()) {
                faults.add(
                    format!("{at}.id"),
                    "a preview id is one segment, listed once per kind",
                );
            }
            check_text(&preview.label, Some(LABEL_LIMIT), &format!("{at}.label"), faults);
            let act = crate::ThingAct {
                command: preview.command.clone(),
                argument: preview.argument.clone(),
                view: preview.view.clone(),
                ..Default::default()
            };
            let drawn = act.view.as_ref().map(|view| manifest.views.iter().any(|own| own.id == *view));
            let read = act.command.is_empty() && act.argument.is_empty() || takes(&act);
            let answered = match drawn {
                Some(drawn) => drawn && read,
                None => takes(&act),
            };
            if !answered {
                faults.add(
                    at,
                    "a preview is answered by one of the plugin's own commands that names the argument taking the thing's id, or drawn by one of the plugin's own views",
                );
            }
        }
        if thing.artifact_slots.len() > crate::ARTIFACT_SLOTS_LIMIT {
            faults.add(
                format!("{here}.artifact_slots"),
                format!("a kind declares at most {} artifact slots", crate::ARTIFACT_SLOTS_LIMIT),
            );
        }
        let mut slot_ids = BTreeSet::new();
        for (nth, slot) in thing.artifact_slots.iter().enumerate() {
            let at = format!("{here}.artifact_slots[{nth}]");
            if !segment(&slot.slot) || !slot_ids.insert(slot.slot.as_str()) {
                faults.add(
                    format!("{at}.slot"),
                    "an artifact slot is one segment, listed once per kind",
                );
            }
            check_text(&slot.label, Some(LABEL_LIMIT), &format!("{at}.label"), faults);
            if let Some(stream) = &slot.stream
                && !kind_named(stream)
            {
                faults.add(
                    format!("{at}.stream"),
                    "an artifact slot stream is <namespace>.<name>",
                );
            }
        }
        if let Some(beside) = &thing.beside
            && !crate::BESIDE_MODES.contains(&beside.as_str())
        {
            faults.add(
                format!("{here}.beside"),
                format!("a kind's beside mode is one of {}", crate::BESIDE_MODES.join(", ")),
            );
        }
    }
    if manifest.capabilities.len() > crate::CAPABILITIES_LIMIT {
        faults.add(
            "capabilities",
            format!(
                "a plugin declares at most {} capabilities",
                crate::CAPABILITIES_LIMIT
            ),
        );
    }
    let mut cap_keys = BTreeSet::new();
    for (nth, cap) in manifest.capabilities.iter().enumerate() {
        let at = format!("capabilities[{nth}]");
        if !kind_named(&cap.id) {
            faults.add(format!("{at}.id"), "a capability id is <namespace>.<name>");
        }
        if !segment(&cap.api_version) {
            faults.add(format!("{at}.api_version"), "an api_version is one segment, such as v1");
        }
        if let Some(kind) = &cap.kind
            && !kind_named(kind)
        {
            faults.add(format!("{at}.kind"), "a capability kind is <namespace>.<name>");
        }
        if !cap_keys.insert((cap.id.as_str(), cap.api_version.as_str(), cap.kind.as_deref())) {
            faults.add(at, "the same capability declaration is listed twice");
        }
    }
    if manifest.previews.len() > crate::PREVIEWS_LIMIT {
        faults.add(
            "previews",
            format!("a plugin declares at most {} previews", crate::PREVIEWS_LIMIT),
        );
    }
    let mut manifest_preview_keys = BTreeSet::new();
    for (nth, preview) in manifest.previews.iter().enumerate() {
        let at = format!("previews[{nth}]");
        if !(segment(&preview.id) || kind_named(&preview.id)) {
            faults.add(
                format!("{at}.id"),
                "a preview id is one segment or <namespace>.<name>",
            );
        }
        if !kind_named(&preview.kind) {
            faults.add(format!("{at}.kind"), "a preview target kind is <namespace>.<name>");
        }
        if !manifest_preview_keys.insert((preview.kind.as_str(), preview.id.as_str())) {
            faults.add(
                format!("{at}.id"),
                "the same preview id is listed twice for that kind",
            );
        }
        check_text(&preview.label, Some(LABEL_LIMIT), &format!("{at}.label"), faults);
        let act = crate::ThingAct {
            command: preview.command.clone(),
            argument: preview.argument.clone(),
            view: preview.view.clone(),
            ..Default::default()
        };
        let drawn = act.view.as_ref().map(|view| manifest.views.iter().any(|own| own.id == *view));
        let read = act.command.is_empty() && act.argument.is_empty() || takes(&act);
        let answered = match drawn {
            Some(drawn) => drawn && read,
            None => takes(&act),
        };
        if !answered {
            faults.add(
                at,
                "a manifest preview is answered by one of the plugin's own commands that names the argument taking the thing's id, or drawn by one of the plugin's own views",
            );
        }
    }
}

/// The tutorials a manifest offers: each id one segment of lowercase
/// letters, digits and dashes, listed once; at most [`TUTORIALS_LIMIT`] of
/// them; its title and summary one line of at most
/// [`TUTORIAL_LINE_LIMIT`] characters and its text at most
/// [`TUTORIAL_TEXT_LIMIT`] bytes, each in English and French. A fault is
/// the tutorial's own, so it is set aside by itself.
fn check_tutorials(manifest: &Manifest, faults: &mut Faults) {
    let mut ids = BTreeSet::new();
    for (at, tutorial) in manifest.tutorials.iter().enumerate() {
        let here = format!("tutorials[{at}]");
        if at >= TUTORIALS_LIMIT {
            faults.add(
                &here,
                format!("a plugin offers at most {TUTORIALS_LIMIT} tutorials"),
            );
        }
        let id = &tutorial.id;
        let named = id
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !named {
            faults.add(
                format!("{here}.id"),
                "a tutorial id is one segment: [a-z0-9][a-z0-9-]*",
            );
        }
        if !ids.insert(id.as_str()) {
            faults.add(
                format!("{here}.id"),
                format!("the tutorial {id} is listed twice"),
            );
        }
        for (member, text) in [("title", &tutorial.title), ("summary", &tutorial.summary)] {
            check_text(
                text,
                Some(TUTORIAL_LINE_LIMIT),
                &format!("{here}.{member}"),
                faults,
            );
        }
        check_each(&tutorial.text, &format!("{here}.text"), faults, |words| {
            if words.trim().is_empty() {
                Some("it is empty".to_owned())
            } else if words.len() > TUTORIAL_TEXT_LIMIT {
                Some(format!(
                    "it is {} bytes, over the {TUTORIAL_TEXT_LIMIT} bytes (64 KiB) a tutorial may hold",
                    words.len()
                ))
            } else {
                None
            }
        });
        for (member, text) in [
            ("title", &tutorial.title),
            ("summary", &tutorial.summary),
            ("text", &tutorial.text),
        ] {
            for language in TUTORIAL_LANGUAGES {
                if !text.has(language) {
                    faults.add(
                        format!("{here}.{member}"),
                        format!(
                            "a tutorial is written in English and French: it has no {language}"
                        ),
                    );
                }
            }
        }
    }
}

/// Checks a text one language at a time: each is one line, and a limit holds
/// for each language by itself. A fault in English is named at the text; one
/// in another language at the text and its tag.
fn check_text(text: &Text, limit: Option<usize>, here: &str, faults: &mut Faults) {
    check_each(text, here, faults, |words| one_line(words, limit));
}

/// Checks a text that may run over several lines, such as a purpose.
fn check_long_text(text: &Text, limit: usize, here: &str, faults: &mut Faults) {
    check_each(text, here, faults, |words| {
        if words.trim().is_empty() {
            Some("it is empty".to_owned())
        } else if words.chars().count() > limit {
            Some(format!("it is longer than {limit} characters"))
        } else {
            None
        }
    });
}

fn check_each(
    text: &Text,
    here: &str,
    faults: &mut Faults,
    fault_of: impl Fn(&str) -> Option<String>,
) {
    let mut any = false;
    for (tag, words) in text.languages() {
        any = true;
        let at = if tag == ENGLISH {
            here.to_owned()
        } else {
            format!("{here}.{tag}")
        };
        let lowercase = tag.chars().all(|c| c.is_ascii_lowercase());
        if !(lowercase && (2..=3).contains(&tag.len())) {
            faults.add(
                &at,
                "a language tag is the lowercase primary subtag, such as en or fr",
            );
        }
        if let Some(fault) = fault_of(words) {
            faults.add(at, fault);
        }
    }
    if !any {
        faults.add(here, "it is empty");
    }
}

fn one_line(text: &str, limit: Option<usize>) -> Option<String> {
    if text.trim().is_empty() {
        return Some("it is empty".to_owned());
    }
    if text.contains('\n') || text.contains('\r') {
        return Some("it must be one line".to_owned());
    }
    match limit {
        Some(limit) if text.chars().count() > limit => {
            Some(format!("it is longer than {limit} characters"))
        }
        _ => None,
    }
}

/// The streams a command reads, writes or takes a document of, each once.
fn streams_of<'a>(manifest: &'a Manifest, descriptor: &'a CommandDescriptor) -> BTreeSet<&'a str> {
    descriptor
        .effective_reads(manifest)
        .into_iter()
        .map(Read::stream)
        .chain(descriptor.writes.iter().map(String::as_str))
        .chain(
            descriptor
                .arguments
                .properties
                .values()
                .filter(|p| p.kind == Kind::Document)
                .filter_map(|p| p.stream.as_deref()),
        )
        .collect()
}

/// `deployments` are the plugin's streams held for the deployment: a
/// command of those takes no project, and none of a project's beside them.
/// `outside` are those of them held on the device: a command whose
/// deployment streams are all of these may take a project, and then uses a
/// project's streams, layers and authority beside them. A project's command
/// may also READ the deployment's shared streams beside its project (a
/// library every project reads); it never writes one nor takes a document
/// of one, which stays the deployment's own commands' to do.
fn check_descriptor(
    manifest: &Manifest,
    descriptor: &CommandDescriptor,
    namespaces: &BTreeSet<&str>,
    (deployments, outside): (&BTreeSet<&str>, &BTreeSet<&str>),
    here: &str,
    faults: &mut Faults,
) {
    let id = &descriptor.id;
    if !is_command_id(id) {
        faults.add(
            format!("{here}.id"),
            "a command id is two or more segments joined by '.'",
        );
    } else if !namespaces.contains(namespace(id)) {
        faults.add(
            format!("{here}.id"),
            format!("{id} is outside the plugin's own namespaces"),
        );
    }
    check_text(
        &descriptor.summary,
        Some(SUMMARY_LIMIT),
        &format!("{here}.summary"),
        faults,
    );
    check_long_text(
        &descriptor.purpose,
        PURPOSE_LIMIT,
        &format!("{here}.purpose"),
        faults,
    );
    if let Some(fault) = one_line(&descriptor.output, None) {
        faults.add(format!("{here}.output"), fault);
    }
    if descriptor.destructive && descriptor.confirmation != Confirmation::Required {
        faults.add(
            format!("{here}.confirmation"),
            "a destructive command must require confirmation",
        );
    }
    if descriptor.invokes.len() > ds_core_door::INVOKES_LIMIT {
        faults.add(
            format!("{here}.invokes"),
            format!("a command invokes at most {} others", ds_core_door::INVOKES_LIMIT),
        );
    }
    for (nth, invoked) in descriptor.invokes.iter().enumerate() {
        let named = invoked
            .split_once('.')
            .is_some_and(|(namespace, name)| !namespace.is_empty() && !name.is_empty());
        if !named || *invoked == descriptor.id || descriptor.invokes[..nth].contains(invoked) {
            faults.add(
                format!("{here}.invokes"),
                format!("{invoked} is not another command's id (<namespace>.<name>), named once"),
            );
        }
    }
    if descriptor.invokes_reads && descriptor.effect != crate::Effect::Read {
        faults.add(
            format!("{here}.invokes_reads"),
            "only a command whose effect is read may invoke any command that reads",
        );
    }
    if descriptor.quiet && !descriptor.work {
        faults.add(
            format!("{here}.quiet"),
            "quiet is for a command that declares work",
        );
    }
    if let Some(about) = &descriptor.about {
        let names = descriptor
            .arguments
            .properties
            .get(about)
            .is_some_and(|property| {
                matches!(
                    property.kind,
                    Kind::String | Kind::Integer | Kind::Number | Kind::Document | Kind::Folder
                ) || (property.kind == Kind::Array
                    && property.items.as_ref().is_some_and(|item| {
                        matches!(item.kind, crate::ItemKind::String | crate::ItemKind::Document)
                    }))
            });
        if !descriptor.work || !names {
            faults.add(
                format!("{here}.about"),
                "about names a text, number, document, folder, or list of texts or documents argument of a command that declares work",
            );
        }
    }
    let check_question = |question: &crate::Question, at: &str, faults: &mut Faults| {
        for (part, text) in [
            ("title", Some(&question.title)),
            ("detail", question.detail.as_ref()),
            ("yes", Some(&question.yes)),
            ("no", Some(&question.no)),
        ] {
            if let Some(text) = text {
                check_text(text, Some(SUMMARY_LIMIT), &format!("{at}.{part}"), faults);
            }
        }
    };
    if let Some(question) = &descriptor.question {
        if descriptor.confirmation != Confirmation::Required {
            faults.add(
                format!("{here}.question"),
                "a question is asked only by a command that requires confirmation",
            );
        }
        check_question(question, &format!("{here}.question"), faults);
    }
    if let Some(by) = &descriptor.question_by {
        if descriptor.confirmation != Confirmation::Required {
            faults.add(
                format!("{here}.question_by"),
                "a question is asked only by a command that requires confirmation",
            );
        }
        let property = descriptor.arguments.properties.get(&by.argument);
        if !property.is_some_and(|property| property.kind == Kind::String) {
            faults.add(
                format!("{here}.question_by.argument"),
                "question_by.argument names a string argument of this command",
            );
        }
        if by.cases.is_empty() {
            faults.add(
                format!("{here}.question_by.cases"),
                "question_by.cases holds at least one case",
            );
        }
        let choices = property.and_then(|property| property.choices.as_ref());
        for (value, question) in &by.cases {
            if value.trim().is_empty() {
                faults.add(
                    format!("{here}.question_by.cases"),
                    "a question_by case value is not empty",
                );
                continue;
            }
            if let Some(choices) = choices
                && !choices.iter().any(|choice| choice == value)
            {
                faults.add(
                    format!("{here}.question_by.cases.{value}"),
                    "question_by case value is not one of the argument's enum choices",
                );
            }
            check_question(question, &format!("{here}.question_by.cases.{value}"), faults);
        }
    }
    match &descriptor.authority {
        Authority::Software { part, .. } | Authority::Project { part, .. } if !is_dotted(part) => {
            faults.add(
                format!("{here}.authority"),
                "a part is one or more segments joined by '.'",
            );
        }
        _ => {}
    }
    let takes_layers = descriptor
        .arguments
        .properties
        .values()
        .any(Property::names_layers);
    if descriptor.effect == crate::Effect::Read
        && descriptor.arguments.properties.values().any(|p| p.edits)
    {
        faults.add(
            format!("{here}.effect"),
            "a command that edits a layer changes this device's store: its effect is not read",
        );
    }
    // Named read sets referenced by this command: valid names, declared at the plugin level, each
    // named once.
    let mut read_sets_seen = BTreeSet::new();
    for (nth, name) in descriptor.read_sets.iter().enumerate() {
        let there = format!("{here}.read_sets[{nth}]");
        if !is_read_set_name(name) {
            faults.add(
                &there,
                format!(
                    "a read set name is [a-z][a-z0-9_.-]* (at most {} characters, no trailing or consecutive dots)",
                    crate::READ_SET_NAME_LIMIT
                ),
            );
        } else if !manifest.read_sets.contains_key(name) {
            faults.add(
                &there,
                format!("the read set {name} is not declared in read_sets"),
            );
        } else if !read_sets_seen.insert(name.as_str()) {
            faults.add(&there, format!("the read set {name} is listed twice"));
        }
    }
    let effective_reads = descriptor.effective_reads(manifest);
    // Documents handed by their digest: to a command that keeps what it
    // worked out, and of streams it reads.
    if !descriptor.by_digest.is_empty() && !descriptor.memo {
        faults.add(
            format!("{here}.by_digest"),
            "documents are handed by their digest only to a command that declares memo: it keeps what it worked out under those digests",
        );
    }
    for stream in &descriptor.by_digest {
        let read = effective_reads.iter().any(|read| read.stream() == stream)
            || descriptor
                .arguments
                .properties
                .values()
                .any(|p| p.stream.as_deref() == Some(stream.as_str()));
        if !read {
            faults.add(
                format!("{here}.by_digest"),
                format!("the stream {stream} is handed by digest, so the command reads it or takes a document of it"),
            );
        }
    }
    if !descriptor.memo
        && descriptor
            .arguments
            .properties
            .values()
            .any(|p| p.by_digest)
    {
        faults.add(
            format!("{here}.memo"),
            "a layer is handed by its digest only to a command that declares memo: it keeps what it worked out under that digest",
        );
    }
    let takes_documents = descriptor
        .arguments
        .properties
        .values()
        .any(|p| p.kind == Kind::Document);
    let streams = streams_of(manifest, descriptor);
    let held_for_deployment = streams.iter().filter(|s| deployments.contains(*s)).count();
    let project = descriptor.arguments.properties.get("project");
    let takes_mine = descriptor
        .arguments
        .properties
        .get("mine")
        .map(|p| p.kind)
        == Some(Kind::Boolean);
    let takes_project = project.map(|p| p.kind) == Some(Kind::String)
        && (descriptor
            .arguments
            .required
            .iter()
            .any(|name| name == "project")
            || takes_mine);
    // What is held on the device outside any project is never shared, so a
    // project's command may use it beside the project: a working copy drawn
    // on a project's map. A stream the deployment shares stands beside a
    // project only to be read: what a project's command writes, or takes a
    // document of, of the deployment's own is held on the device.
    let used_whole = descriptor.writes.iter().map(String::as_str).chain(
        descriptor
            .arguments
            .properties
            .values()
            .filter(|p| p.kind == Kind::Document)
            .filter_map(|p| p.stream.as_deref()),
    );
    let beside_a_project = takes_project
        && used_whole
            .filter(|s| deployments.contains(*s))
            .all(|s| outside.contains(s));
    if held_for_deployment > 0 && !beside_a_project {
        if held_for_deployment < streams.len() {
            faults.add(
                format!("{here}.writes"),
                "a command uses the deployment's own streams or a project's, never both",
            );
        }
        let in_a_project = matches!(descriptor.authority, Authority::Project { .. })
            || takes_layers
            || descriptor.gives_layers
            || descriptor.arguments.properties.contains_key("project");
        if in_a_project {
            faults.add(
                format!("{here}.arguments"),
                "a command of the deployment's own streams is outside any project: it takes no project, has \
                 no project authority, and takes or gives no layers",
            );
        }
    }
    let project_fits = held_for_deployment > 0 || takes_project;
    if !project_fits {
        let why = match &descriptor.authority {
            Authority::Project { .. } => Some("a project authority"),
            _ if takes_layers => Some("a layer argument"),
            _ if descriptor.gives_layers => Some("layers to give back"),
            _ if !effective_reads.is_empty() || !descriptor.writes.is_empty() => {
                Some("streams to read or write")
            }
            _ if takes_documents => Some("a document argument"),
            _ => None,
        };
        if let Some(why) = why {
            faults.add(
                format!("{here}.arguments"),
                format!("a command with {why} takes a required string argument named project"),
            );
        }
    }

    let mut codes_seen = BTreeSet::new();
    for (at, refusal) in descriptor.refusals.iter().enumerate() {
        let there = format!("{here}.refusals[{at}]");
        if !is_snake(&refusal.code) {
            faults.add(
                format!("{there}.code"),
                "a refusal code is snake_case: [a-z][a-z0-9_]*",
            );
        }
        if codes::CORE.iter().any(|(code, _)| *code == refusal.code) {
            faults.add(
                format!("{there}.code"),
                format!(
                    "{} is a core refusal; no command may declare it",
                    refusal.code
                ),
            );
        }
        if !codes_seen.insert(refusal.code.as_str()) {
            faults.add(
                format!("{there}.code"),
                format!("{} is declared twice", refusal.code),
            );
        }
        check_text(&refusal.when, None, &format!("{there}.when"), faults);
        check_text(&refusal.remedy, None, &format!("{there}.remedy"), faults);
        if let Some(settles) = &refusal.next {
            if !is_command_id(&settles.command) {
                faults.add(
                    format!("{there}.next.command"),
                    "next names the command that settles the refusal, such as model.save",
                );
            }
            if let Some(label) = &settles.label {
                check_text(label, None, &format!("{there}.next.label"), faults);
            }
        }
    }

    let own_key = format!("command:{id}");
    for (at, key) in descriptor.requires.iter().enumerate() {
        let there = format!("{here}.requires[{at}]");
        if !is_registry_key(key) {
            faults.add(&there, "a requirement is a registry key: <registry>:<id>");
        } else if *key == own_key {
            faults.add(&there, "a command cannot require itself");
        }
    }

    check_arguments(&descriptor.arguments, &format!("{here}.arguments"), faults);
}

fn check_arguments(arguments: &Arguments, here: &str, faults: &mut Faults) {
    for (name, property) in &arguments.properties {
        let there = format!("{here}.properties.{name}");
        if !is_snake(name) {
            faults.add(&there, "a property name is [a-z][a-z0-9_]*");
        }
        if SHELL_PROPERTIES.contains(&name.as_str()) {
            faults.add(
                &there,
                format!("the property name {name} is reserved for shells"),
            );
        }
        check_property(property, &there, faults);
        if let Some(beside) = &property.beside {
            let at = format!("{there}.beside");
            match arguments.properties.get(beside) {
                _ if property.choices.is_none() => faults.add(&at, "only an argument with an enum is drawn beside another"),
                None => faults.add(&at, format!("{beside} is not an argument of the command")),
                Some(other) if beside == name || other.kind != Kind::String || other.choices.is_some() => {
                    faults.add(&at, format!("{beside} is not a string argument without an enum"))
                }
                Some(_) => {}
            }
        }
    }
    if let Some(order) = &arguments.order {
        let mut listed = BTreeSet::new();
        for (at, name) in order.iter().enumerate() {
            let there = format!("{here}.order[{at}]");
            if !arguments.properties.contains_key(name) {
                faults.add(&there, format!("{name} is in the order but not a property"));
            }
            if !listed.insert(name.as_str()) {
                faults.add(&there, format!("{name} is listed twice"));
            }
        }
        for name in arguments.properties.keys() {
            if !listed.contains(name.as_str()) {
                faults.add(
                    format!("{here}.order"),
                    format!("the order lists every property, and {name} is missing"),
                );
            }
        }
    }
    let mut seen = BTreeSet::new();
    for (at, name) in arguments.required.iter().enumerate() {
        let there = format!("{here}.required[{at}]");
        if !arguments.properties.contains_key(name) {
            faults.add(&there, format!("{name} is required but not a property"));
        }
        if !seen.insert(name.as_str()) {
            faults.add(&there, format!("{name} is listed twice"));
        }
    }
}

/// The names a backend keeps a model under (core/docs/backend-contract.md): `<plugin>.<name>`.
fn model_kind_kept(kind: &str) -> bool {
    kind.len() <= 64
        && kind.split('.').enumerate().all(|(nth, part)| {
            part.starts_with(|c: char| c.is_ascii_lowercase())
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || (nth > 0 && c == '_'))
        })
}

fn kind_named(kind: &str) -> bool {
    let segment = |id: &str| {
        !id.is_empty()
            && id.len() <= 40
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    };
    kind.split_once('.')
        .is_some_and(|(namespace, name)| segment(namespace) && segment(name))
}

fn check_property(property: &Property, here: &str, faults: &mut Faults) {
    check_text(
        &property.description,
        None,
        &format!("{here}.description"),
        faults,
    );
    if let Some(label) = &property.label {
        check_text(label, Some(LABEL_LIMIT), &format!("{here}.label"), faults);
    }
    if property.governed && property.kind != Kind::String {
        faults.add(
            format!("{here}.governed"),
            "only a string argument can name a governed project",
        );
    }
    if property.format.is_some() && (property.kind != Kind::String || property.choices.is_some()) {
        faults.add(
            format!("{here}.format"),
            "only a string argument without an enum says its format",
        );
    }
    if let Some(choices) = &property.choices {
        if property.kind != Kind::String {
            faults.add(format!("{here}.enum"), "only a string argument has an enum");
        }
        check_choices(choices, &format!("{here}.enum"), faults);
    }
    // A label names a value of the enum, the argument's own or its items'.
    let offered: Option<&Vec<String>> = property.choices.as_ref().or(property
        .items
        .as_ref()
        .and_then(|item| item.choices.as_ref()));
    for (value, label) in &property.choice_labels {
        if !offered.is_some_and(|offered| offered.contains(value)) {
            faults.add(
                format!("{here}.choice_labels"),
                format!("{value} is not a value of the argument's enum"),
            );
        }
        check_text(
            label,
            Some(LABEL_LIMIT),
            &format!("{here}.choice_labels.{value}"),
            faults,
        );
    }
    match (&property.items, property.kind) {
        (None, Kind::Array) => faults.add(
            format!("{here}.items"),
            "an array argument says the type of its items",
        ),
        (Some(_), kind) if kind != Kind::Array => {
            faults.add(format!("{here}.items"), "only an array argument has items")
        }
        (Some(item), _) => {
            if let Some(choices) = &item.choices {
                if item.kind != crate::ItemKind::String {
                    faults.add(
                        format!("{here}.items.enum"),
                        "only string items have an enum",
                    );
                }
                check_choices(choices, &format!("{here}.items.enum"), faults);
            }
        }
        (None, _) => {}
    }
    if property.secret && property.kind != Kind::String {
        faults.add(
            format!("{here}.secret"),
            "only a string argument can be secret",
        );
    }
    if property.bytes && !property.names_files() && !property.names_documents() {
        faults.add(
            format!("{here}.bytes"),
            "only files or documents can ask for their bytes",
        );
    }
    // A document, or a list of them, of a stream given by key is fetched
    // itself; one that asks for its bytes has its files fetched too. A file
    // given by its place is fetched when this device lacks it.
    if property.fetch && !property.names_documents() && !property.names_files() {
        faults.add(
            format!("{here}.fetch"),
            "only a document argument, a file argument or a list of either can ask for what it names to be fetched",
        );
    }
    // A take records the head it was handed: only a fetched argument of the model heads takes.
    if property.takes
        && !(property.fetch
            && property.names_documents()
            && property.stream.as_deref() == Some(ds_core_door::MODEL_HEADS))
    {
        faults.add(
            format!("{here}.takes"),
            "only a document argument of model.heads, or a list of them, that asks for it to be fetched can take a model",
        );
    }
    if let Some(model_kind) = &property.model_kind {
        if !(property.names_documents()
            && property.stream.as_deref() == Some(ds_core_door::MODEL_HEADS))
        {
            faults.add(
                format!("{here}.kind"),
                "only a document argument of model.heads, or a list of them, names a model kind",
            );
        } else if !kind_named(model_kind) {
            faults.add(
                format!("{here}.kind"),
                "a model kind is <namespace>.<name>",
            );
        }
    }
    if let Some(form) = &property.key
        && (!property.names_documents() || form.matches("{}").count() != 1 || form.len() > 200)
    {
        faults.add(
            format!("{here}.key"),
            "a formed key belongs to a document argument, or a list of them, and holds {} once",
        );
    }
    if !property.members.is_empty()
        && (!property.names_documents() || !property.bytes || property.members.len() > 16)
    {
        faults.add(
            format!("{here}.members"),
            "members name, for a document argument that asks for its bytes, at most 16 of its files' members",
        );
    }
    if let Some(head) = property.head
        && (property.kind != Kind::File || property.bytes || !(1..=HEAD_LIMIT).contains(&head))
    {
        faults.add(
            format!("{here}.head"),
            format!(
                "only a file argument that does not ask for its bytes can ask for its head, of 1 to {HEAD_LIMIT} bytes"
            ),
        );
    }
    if property.accept.is_some() {
        if !(property.kind == Kind::File || property.names_files()) {
            faults.add(
                format!("{here}.accept"),
                "only a file argument, or a list of them, can say what kinds of file it takes",
            );
        } else if property.accepted().is_none() {
            faults.add(
                format!("{here}.accept"),
                "1 to 32 of .ext and media types (image/png, image/*), comma-separated",
            );
        }
    }
    if property.tiles && !property.names_layers() {
        faults.add(
            format!("{here}.tiles"),
            "only a layer argument, or a list of them, can name a held tiles layer",
        );
    }
    if property.keep && property.head.is_none() {
        faults.add(
            format!("{here}.keep"),
            "only a file argument that asks for its head can ask to be kept too",
        );
    }
    if property.edits && property.kind != Kind::Layer {
        faults.add(
            format!("{here}.edits"),
            "only a layer argument can be edited",
        );
    }
    if property.by_digest && !property.names_layers() {
        faults.add(
            format!("{here}.by_digest"),
            "only a layer argument, or an array of layers, can be handed by its digest",
        );
    }
    if property.secret && property.default.is_some() {
        faults.add(
            format!("{here}.default"),
            "a secret argument has no default",
        );
    }
    if property.names_layers() && property.default.is_some() {
        faults.add(
            format!("{here}.default"),
            "a layer argument has no default: a layer belongs to one project",
        );
    }
    if let Some(default) = &property.default
        && let Err(fault) = check_value(property, default)
    {
        faults.add(
            format!("{here}.default"),
            format!("the default does not fit: {fault}"),
        );
    }
}

fn check_choices(choices: &[String], here: &str, faults: &mut Faults) {
    if choices.is_empty() {
        faults.add(here, "an enum lists at least one value");
    }
    let mut seen = BTreeSet::new();
    for choice in choices {
        if !seen.insert(choice.as_str()) {
            faults.add(here, format!("{choice:?} is listed twice"));
        }
    }
}

/// A view is `<namespace>.<name>` in one of the plugin's namespaces, in one
/// of the frame's regions, with a label a person reads and requirements
/// that are registry keys.
fn check_views(manifest: &Manifest, namespaces: &BTreeSet<&str>, faults: &mut Faults) {
    // One place of a plugin stands at the top of the tree (frame-port K3); a second across plugins is
    // the release's frame-order check's to refuse, at the plugin's own release.
    let tops = manifest
        .views
        .iter()
        .filter(|view| view.place.as_ref().and_then(|place| place.section.as_deref()) == Some("top"))
        .count();
    if tops > 1 {
        faults.add("views", "one place of a plugin stands at the top of the tree");
    }
    let mut seen = BTreeSet::new();
    for (at, view) in manifest.views.iter().enumerate() {
        let here = format!("views[{at}]");
        if !(is_command_id(&view.id)
            && view.id.split('.').count() == 2
            && namespaces.contains(namespace(&view.id)))
        {
            faults.add(
                format!("{here}.id"),
                "a view id is <namespace>.<name> in one of the plugin's namespaces",
            );
        }
        if !seen.insert(view.id.as_str()) {
            faults.add(
                format!("{here}.id"),
                format!("the view {} is listed twice", view.id),
            );
        }
        if !crate::REGIONS.contains(&view.region.as_str()) {
            faults.add(
                format!("{here}.region"),
                format!("a region is one of {}", crate::REGIONS.join(", ")),
            );
        }
        check_text(
            &view.label,
            Some(LABEL_LIMIT),
            &format!("{here}.label"),
            faults,
        );
        for (index, key) in view.requires.iter().enumerate() {
            if !is_registry_key(key) {
                faults.add(
                    format!("{here}.requires[{index}]"),
                    "a requirement is a registry key: <registry>:<id>",
                );
            }
        }
        if view
            .glyph
            .as_deref()
            .is_some_and(|glyph| !is_segment(glyph))
        {
            faults.add(
                format!("{here}.glyph"),
                "a glyph is a token name: [a-z0-9][a-z0-9_-]*",
            );
        }
        if let Some(place) = view.docked.as_ref().and_then(|d| d.place.as_ref())
            && !crate::DOCK_PLACES.contains(&place.as_str())
        {
            faults.add(
                format!("{here}.docked.place"),
                format!("a place on the map is one of {}", crate::DOCK_PLACES.join(", ")),
            );
        }
        if view.docked.is_some() && view.glyph.is_none() {
            faults.add(
                format!("{here}.glyph"),
                "a view with a place in the dock has a glyph",
            );
        }
        if let Some(hue) = &view.hue
            && !crate::HUES.contains(&hue.as_str())
        {
            faults.add(
                format!("{here}.hue"),
                format!("a hue is one of {}", crate::HUES.join(", ")),
            );
        }
        if let Some(size) = &view.size
            && !(view.region == "sheet" && crate::SHEET_SIZES.contains(&size.as_str()))
        {
            faults.add(
                format!("{here}.size"),
                format!(
                    "only a sheet has a size, one of {}",
                    crate::SHEET_SIZES.join(", ")
                ),
            );
        }
        if view.modal.is_some() && view.region != "sheet" {
            faults.add(
                format!("{here}.modal"),
                "only a sheet says whether it is modal",
            );
        }
        if let Some(beside) = &view.beside
            && !(view.region == "cover" && crate::BESIDE_MODES.contains(&beside.as_str()))
        {
            faults.add(
                format!("{here}.beside"),
                format!(
                    "only a whole page (region cover) has a beside mode, one of {}",
                    crate::BESIDE_MODES.join(", ")
                ),
            );
        }
        if let Some(place) = &view.place {
            let group = |id: &str| {
                !id.is_empty()
                    && id.len() <= 40
                    && id
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
            };
            if view.region != "cover"
                || place
                    .section
                    .as_deref()
                    .is_some_and(|section| !crate::PLACE_SECTIONS.contains(&section))
                || place.under.len() > 3
                || place.under.iter().any(|under| !group(&under.id))
            {
                faults.add(
                    format!("{here}.place"),
                    "only a whole page (region cover) is a place of the Explorer, in a section project, library, \
                     mine, system, computer, top, governance or settings, under at most three groups, each id one \
                     segment",
                );
            }
            let section = place.section.as_deref().unwrap_or("project");
            // The top of the tree holds a place alone, under no group (frame-port K3).
            if section == "top" && !place.under.is_empty() {
                faults.add(format!("{here}.place.under"), "a place at the top of the tree stands under no group");
            }
            // A plugin's settings sit inside a chapter the core declares, never directly in Settings.
            if section == "settings"
                && place.under.first().is_none_or(|first| !crate::SETTINGS_CHAPTERS.contains(&first.id.as_str()))
            {
                faults.add(
                    format!("{here}.place.under"),
                    format!(
                        "a place in Settings sits inside one of the core's chapters: {}",
                        crate::SETTINGS_CHAPTERS.join(", ")
                    ),
                );
            }
            // The badge is one of the plugin's own reads, and only at the top of the tree.
            if let Some(count) = &place.count
                && (section != "top"
                    || !manifest
                        .commands
                        .iter()
                        .any(|command| command.id == count.command && command.effect == crate::Effect::Read))
            {
                faults.add(
                    format!("{here}.place.count"),
                    "a place's count is one of the plugin's own reads, at the top of the tree only",
                );
            }
            for (nth, under) in place.under.iter().enumerate() {
                check_text(
                    &under.label,
                    Some(LABEL_LIMIT),
                    &format!("{here}.place.under[{nth}].label"),
                    faults,
                );
            }
            if let Some(with) = &place.with {
                if with.is_empty() {
                    faults.add(
                        format!("{here}.place.with"),
                        "a place's with names at least one member",
                    );
                }
                let weight = serde_json::to_vec(with).map_or(usize::MAX, |bytes| bytes.len());
                if weight > crate::WITH_LIMIT {
                    faults.add(
                        format!("{here}.place.with"),
                        format!(
                            "a place's with is at most {} bytes written as JSON",
                            crate::WITH_LIMIT
                        ),
                    );
                }
            }
        }
        if view.size.as_deref() == Some("bare") && view.modal == Some(true) {
            faults.add(format!("{here}.modal"), "a bare sheet is never modal");
        }
        let mut actions = BTreeSet::new();
        for (index, action) in view.dock.iter().enumerate() {
            let at = format!("{here}.dock[{index}]");
            if !is_segment(&action.id) || !actions.insert(action.id.as_str()) {
                faults.add(
                    format!("{at}.id"),
                    "an action id is one segment, once in the view's dock",
                );
            }
            check_text(
                &action.label,
                Some(LABEL_LIMIT),
                &format!("{at}.label"),
                faults,
            );
            if !is_segment(&action.glyph) {
                faults.add(
                    format!("{at}.glyph"),
                    "a glyph is a token name: [a-z0-9][a-z0-9_-]*",
                );
            }
            let opens = action
                .opens
                .as_deref()
                .map(|view| is_command_id(view) && view.split('.').count() == 2);
            let invokes = action
                .invocation
                .as_ref()
                .map(|invocation| is_command_id(&invocation.command));
            match (invokes, opens, action.part) {
                (Some(true), None, false) | (None, Some(true), false) | (None, None, true) => {}
                _ => faults.add(
                    at.clone(),
                    "an action has exactly one of an invocation of a command, a view it opens \
                     (<namespace>.<name>) and part, the part's own",
                ),
            }
            check_with(action.with.as_ref(), action.opens.is_some(), &at, faults);
        }
    }
}

/// A share names a stream by its id, once, and the plugin's own commands
/// that pull it, publish it, settle a publishing run of it and send its files
/// (`blob_put`, which follows a publish and takes the project as a pull does). The stream is
/// some plugin's, here or not: the entry waits for it. It pulls or publishes,
/// or both. The pull and settle commands take the project and ask for
/// nothing else, since that is all the core calls them with; a share with no
/// pull is of a stream held for the deployment, outside any project, whose
/// settle the core calls with nothing, so it requires nothing. A settle
/// follows a publish, so it needs one.
fn check_shares(manifest: &Manifest, faults: &mut Faults) {
    let mut seen = BTreeSet::new();
    // The streams another share's pull answers (`also`): each by one pull,
    // and with no pull of its own.
    let mut answered = BTreeSet::new();
    for (at, share) in manifest.shares.iter().enumerate() {
        let here = format!("shares[{at}].also");
        if !share.also.is_empty() && share.pull.is_none() {
            faults.add(
                &here,
                "a share answers other streams with its own pull, so also needs pull",
            );
        }
        for stream in &share.also {
            if !(is_command_id(stream) && stream.split('.').count() == 2) {
                faults.add(&here, "a stream id is <namespace>.<name>");
            }
            if *stream == share.stream {
                faults.add(&here, "a share's pull answers its own stream already");
                continue;
            }
            if !answered.insert(stream.as_str()) {
                faults.add(
                    &here,
                    format!("the stream {stream} is answered by two pulls"),
                );
            }
            if manifest
                .shares
                .iter()
                .any(|other| other.stream == *stream && other.pull.is_some())
            {
                faults.add(&here, format!("the stream {stream} has a pull of its own"));
            }
        }
    }
    for (at, share) in manifest.shares.iter().enumerate() {
        let here = format!("shares[{at}]");
        // Pulled by its own command, or with another share's; a stream
        // given by key is a project's as a pulled one is.
        let pulled =
            share.pull.is_some() || share.get.is_some() || answered.contains(share.stream.as_str());
        if !(is_command_id(&share.stream) && share.stream.split('.').count() == 2) {
            faults.add(
                format!("{here}.stream"),
                "a stream id is <namespace>.<name>",
            );
        }
        if !seen.insert(share.stream.as_str()) {
            faults.add(
                format!("{here}.stream"),
                format!("the stream {} is shared twice", share.stream),
            );
        }
        let own = |command: &str| manifest.commands.iter().find(|c| c.id == command);
        // A stream another share's pull answers may have a share of its own only to fetch its files.
        let fetched = answered.contains(share.stream.as_str()) && share.blob_get.is_some();
        if share.pull.is_none() && share.publish.is_none() && share.get.is_none() && !fetched {
            faults.add(
                &here,
                "a share pulls its stream, publishes it, or both, gives it by key, or fetches the files of a stream another share's pull answers",
            );
        }
        if share.get.is_some()
            && (share.pull.is_some()
                || share.publish.is_some()
                || share.settle.is_some()
                || share.blob_put.is_some()
                || answered.contains(share.stream.as_str()))
        {
            faults.add(
                format!("{here}.get"),
                "a stream given by key is never pulled whole and is changed elsewhere: get stands alone",
            );
        }
        for (member, command) in [
            ("pull", share.pull.as_ref()),
            ("publish", share.publish.as_ref()),
            ("settle", share.settle.as_ref()),
            ("blob_put", share.blob_put.as_ref()),
            ("receipt", share.receipt.as_ref()),
            ("blob_get", share.blob_get.as_ref()),
            ("get", share.get.as_ref()),
            ("lock", share.lock.as_ref()),
        ] {
            // A share's command may be the one of the part that speaks to a backend by the
            // contract, each for what it does: the plugin then has none of its own for it.
            let cores = command.is_some_and(|command| {
                matches!(
                    (member, command.as_str()),
                    ("pull", crate::GATEWAY_PULL)
                        | ("publish", crate::GATEWAY_PUBLISH)
                        | ("blob_put", crate::GATEWAY_PUT)
                        | ("blob_get", crate::GATEWAY_GET)
                        | ("get", crate::GATEWAY_DOCUMENT)
                        | ("lock", crate::GATEWAY_LOCK)
                )
            });
            if let Some(command) = command
                && own(command).is_none()
                && !cores
            {
                faults.add(
                    format!("{here}.{member}"),
                    format!("{command} is not a command this plugin declares"),
                );
            }
        }
        if share.pull.is_some() && share.publish == share.pull {
            faults.add(
                format!("{here}.publish"),
                "one command does not both pull and publish a stream",
            );
        }
        if let Some(settle) = &share.settle {
            if share.publish.is_none() {
                faults.add(
                    format!("{here}.settle"),
                    "a share settles only what it publishes, so settle needs publish",
                );
            }
            if [share.pull.as_ref(), share.publish.as_ref()].contains(&Some(settle)) {
                faults.add(
                    format!("{here}.settle"),
                    "one command does not both settle a stream and pull or publish it",
                );
            }
        }
        if let Some(blob_put) = &share.blob_put {
            if share.publish.is_none() {
                faults.add(
                    format!("{here}.blob_put"),
                    "a file goes up after the record that names it, so blob_put needs publish",
                );
            }
            if [
                share.pull.as_ref(),
                share.publish.as_ref(),
                share.settle.as_ref(),
            ]
            .contains(&Some(blob_put))
            {
                faults.add(
                    format!("{here}.blob_put"),
                    "one command does not both send a stream's files and pull, publish or settle it",
                );
            }
        }
        if let Some(receipt) = &share.receipt {
            if share.blob_put.is_none() {
                faults.add(
                    format!("{here}.receipt"),
                    "a receipt keeps what an upload answered, so receipt needs blob_put",
                );
            }
            if [
                share.pull.as_ref(),
                share.publish.as_ref(),
                share.settle.as_ref(),
                share.blob_put.as_ref(),
            ]
            .contains(&Some(receipt))
            {
                faults.add(
                    format!("{here}.receipt"),
                    "one command does not both keep an upload's receipt and pull, publish, settle or send a stream's files",
                );
            }
        }
        if let Some(blob_get) = &share.blob_get {
            if !pulled {
                faults.add(
                    format!("{here}.blob_get"),
                    "a file is fetched for a document that was pulled, so blob_get needs pull",
                );
            }
            if [
                share.pull.as_ref(),
                share.publish.as_ref(),
                share.settle.as_ref(),
                share.blob_put.as_ref(),
            ]
            .contains(&Some(blob_get))
            {
                faults.add(
                    format!("{here}.blob_get"),
                    "one command does not both fetch a stream's files and pull, publish, settle or send them",
                );
            }
        }
        // A pull command that takes no project pulls a stream held outside
        // any project (the deployment's own scope): the core calls it, and
        // the share's other commands, with nothing.
        let pulls_outside = share
            .pull
            .as_deref()
            .and_then(&own)
            .is_some_and(|found| !found.arguments.properties.contains_key("project"));
        for (member, command) in [
            ("pull", share.pull.as_ref()),
            ("settle", share.settle.as_ref()),
            ("blob_put", share.blob_put.as_ref()),
            ("receipt", share.receipt.as_ref()),
            ("blob_get", share.blob_get.as_ref()),
            ("get", share.get.as_ref()),
            ("lock", share.lock.as_ref()),
        ] {
            let Some(found) = command.and_then(|command| own(command)) else {
                continue;
            };
            let arguments = &found.arguments;
            if pulls_outside {
                if !arguments.required.is_empty() {
                    faults.add(
                        format!("{here}.{member}"),
                        format!(
                            "a {member} command of a share whose pull takes no project requires nothing: its stream is held outside any project"
                        ),
                    );
                }
                continue;
            }
            if !pulled {
                if !arguments.required.is_empty() {
                    faults.add(
                        format!("{here}.{member}"),
                        format!(
                            "a {member} command of a share with no pull requires nothing: its stream is held outside any project"
                        ),
                    );
                }
                continue;
            }
            let takes_project = arguments
                .properties
                .get("project")
                .is_some_and(|property| property.kind == Kind::String);
            if !takes_project || arguments.required.iter().any(|name| name != "project") {
                faults.add(
                    format!("{here}.{member}"),
                    format!("a {member} command takes a string project and requires nothing else"),
                );
            }
        }
    }
}

/// What a command reads, writes or takes a document of is one of its own
/// A plugin may read these core-owned streams in bounded pages; only the core writes them.
fn is_core_read_stream(stream: &str) -> bool {
    matches!(
        stream,
        ds_core_door::MODEL_HEADS | ds_core_door::MODEL_HELD | ds_core_door::ARTIFACT_RECORDS
    )
}

fn effective_reads_with_paths<'a>(
    manifest: &'a Manifest,
    at: usize,
    descriptor: &'a CommandDescriptor,
) -> Vec<(String, &'a Read)> {
    let mut out = Vec::with_capacity(descriptor.reads.len());
    for (set_at, name) in descriptor.read_sets.iter().enumerate() {
        if let Some(reads) = manifest.read_sets.get(name) {
            for (item_at, read) in reads.iter().enumerate() {
                out.push((
                    format!("commands[{at}].read_sets[{set_at}]({name})[{item_at}]"),
                    read,
                ));
            }
        }
    }
    for (read_at, read) in descriptor.reads.iter().enumerate() {
        out.push((format!("commands[{at}].reads[{read_at}]"), read));
    }
    out
}

/// Stream-membership, duplicate, count-naming, and core-stream checks shared by both
/// plugin-level `read_sets` and command effective reads.
fn check_read_list_streams(
    declared: &BTreeSet<&str>,
    reads: &[(String, &Read)],
    faults: &mut Faults,
) {
    let readable = |stream: &str| declared.contains(stream) || is_core_read_stream(stream);
    // A stream counted several ways is counted under names, each its own.
    let mut handed = BTreeSet::new();
    for (here, read) in reads {
        let Read::Count(counting) = read else {
            continue;
        };
        if !readable(counting.stream.as_str()) {
            faults.add(
                here,
                format!("{} is not a stream this plugin declares", counting.stream),
            );
        }
        let name = counting.handed_as();
        if !handed.insert(name) {
            faults.add(
                here,
                format!("{name} is counted twice: give each count of a stream its own name"),
            );
        }
    }
    // The core's model heads grow with the project: read by key, count or page, never whole
    // (CHOICES: "No command refuses because a project holds many documents or large files").
    for (here, read) in reads {
        if let Read::Stream(stream) = read
            && is_core_read_stream(stream)
        {
            faults.add(
                here,
                format!("{stream} grows with the project: read it by a selection, a count or a document argument, never whole"),
            );
        }
    }
    let mut seen = BTreeSet::new();
    for (here, read) in reads {
        if matches!(read, Read::Count(_)) {
            continue;
        }
        let stream = read.stream();
        if !readable(stream) {
            faults.add(
                here,
                format!("{stream} is not a stream this plugin declares"),
            );
        }
        if !seen.insert(stream) {
            faults.add(here, format!("{stream} is listed twice"));
        }
    }
}

/// Validates plugin-level `read_sets`: bounded count/size, valid identifier, non-empty,
/// and valid stream/selection/count declarations even when no command references a set.
fn check_read_sets(manifest: &Manifest, declared: &BTreeSet<&str>, faults: &mut Faults) {
    if manifest.read_sets.len() > crate::READ_SETS_LIMIT {
        faults.add(
            "read_sets",
            format!("a manifest declares at most {} read sets", crate::READ_SETS_LIMIT),
        );
    }
    for (name, reads) in &manifest.read_sets {
        let set_here = format!("read_sets.{name}");
        if !is_read_set_name(name) {
            faults.add(
                &set_here,
                format!(
                    "a read set name is [a-z][a-z0-9_.-]* (at most {} characters, no trailing or consecutive dots)",
                    crate::READ_SET_NAME_LIMIT
                ),
            );
        }
        if reads.is_empty() {
            faults.add(&set_here, "a read set lists at least one read");
            continue;
        }
        if reads.len() > crate::READ_SET_ITEMS_LIMIT {
            faults.add(
                &set_here,
                format!(
                    "a read set holds at most {} reads",
                    crate::READ_SET_ITEMS_LIMIT
                ),
            );
        }
        let items: Vec<(String, &Read)> = reads
            .iter()
            .enumerate()
            .map(|(i, read)| (format!("{set_here}[{i}]"), read))
            .collect();
        check_read_list_streams(declared, &items, faults);
        check_read_entries(manifest, None, &items, faults);
    }
}

/// plugin's streams, each named once (a count beside it aside), and what it
/// selects or counts can hold.
fn check_stream_use(manifest: &Manifest, faults: &mut Faults) {
    let declared: BTreeSet<&str> = manifest.streams.iter().map(|s| s.id.as_str()).collect();
    check_read_sets(manifest, &declared, faults);
    for (at, descriptor) in manifest.commands.iter().enumerate() {
        let effective = effective_reads_with_paths(manifest, at, descriptor);
        check_reads(manifest, at, descriptor, &effective, faults);
        check_read_list_streams(&declared, &effective, faults);
        let mut seen_writes = BTreeSet::new();
        for (index, stream) in descriptor.writes.iter().enumerate() {
            let here = format!("commands[{at}].writes[{index}]");
            if !declared.contains(stream.as_str()) {
                faults.add(
                    &here,
                    format!("{stream} is not a stream this plugin declares"),
                );
            }
            if !seen_writes.insert(stream.as_str()) {
                faults.add(&here, format!("{stream} is listed twice"));
            }
        }
        for (name, property) in &descriptor.arguments.properties {
            let here = format!("commands[{at}].arguments.properties.{name}");
            let keys = property.names_documents();
            match (&property.stream, keys) {
                (None, true) => faults.add(
                    format!("{here}.stream"),
                    "a document argument names the stream it is a key of",
                ),
                // Another plugin's stream may be named, to be handed one of
                // its documents read-only; one of the plugin's own
                // namespaces must be declared.
                (Some(stream), true)
                    if !declared.contains(stream.as_str())
                        && (!is_command_id(stream)
                            || manifest.namespaces.iter().any(|ns| ns == namespace(stream))) =>
                {
                    faults.add(
                        format!("{here}.stream"),
                        format!("{stream} is not a stream this plugin declares"),
                    )
                }
                (Some(_), false) => faults.add(
                    format!("{here}.stream"),
                    "only a document argument, or an array of them, names a stream",
                ),
                _ => {}
            }
            if property.layer_panel
                && (property.kind != Kind::Object
                    || descriptor.arguments.required.contains(name)
                    || property.default.is_some()
                    || property.filled_from.is_some())
            {
                faults.add(
                    format!("{here}.layer_panel"),
                    "only an object argument that is not required, has no default and is not filled_from may be filled with the core's layer panel",
                );
            }
            if let Some(from) = &property.filled_from {
                let pointer = from.at.starts_with('/') && !from.at.contains(char::is_control);
                let key = !from.key.is_empty()
                    && from.key.chars().count() <= 200
                    && !from.key.contains(char::is_control);
                let kind = matches!(
                    property.kind,
                    Kind::String | Kind::Number | Kind::Integer | Kind::Boolean | Kind::Document
                );
                if !declared.contains(from.stream.as_str())
                    || !pointer
                    || !key
                    || !kind
                    || descriptor.arguments.required.contains(name)
                    || property.default.is_some()
                {
                    faults.add(
                        format!("{here}.filled_from"),
                        "an argument that is not required and has no default may be filled from {stream, key, at}: \
                         a stream of its own plugin, a key, a JSON pointer; a string, number, boolean or document argument",
                    );
                }
            }
            if keys && property.default.is_some() {
                faults.add(
                    format!("{here}.default"),
                    "a document argument has no default",
                );
            }
            if let Some(project) = &property.project {
                let names_one = descriptor
                    .arguments
                    .properties
                    .get(project)
                    .is_some_and(|named| named.kind == Kind::String && named.project.is_none());
                if !keys || property.fetch || project == "project" || project == name || !names_one
                {
                    faults.add(
                        format!("{here}.project"),
                        "a document argument read in another project names a string argument of the same command, \
                         not `project`, that holds that project, and fetches no files",
                    );
                }
            }
        }
    }
}

/// A selection or a count names members its stream indexes, each condition
/// is bound by one test to an argument whose type fits the member, a page
/// holds 1 to 1,000 documents, and a command that selects declares a text
/// argument `after` (which pages its first selection). A read it can do
/// without is one it reads whole and does not write.
fn check_reads(
    manifest: &Manifest,
    at: usize,
    descriptor: &CommandDescriptor,
    effective: &[(String, &Read)],
    faults: &mut Faults,
) {
    for (field, reads) in [
        ("optional_reads", &descriptor.optional_reads),
        ("held_reads", &descriptor.held_reads),
    ] {
        for (index, stream) in reads.iter().enumerate() {
            let whole = effective
                .iter()
                .any(|(_, read)| matches!(read, Read::Stream(read) if read == stream));
            if !whole || descriptor.writes.contains(stream) {
                faults.add(
                    format!("commands[{at}].{field}[{index}]"),
                    format!("{stream} is not a stream this command reads whole and does not write"),
                );
            }
        }
    }
    for (index, stream) in descriptor.held_reads.iter().enumerate() {
        if descriptor.level.contains(stream) {
            faults.add(
                format!("commands[{at}].held_reads[{index}]"),
                format!("{stream} must be brought level before this command runs"),
            );
        }
    }
    let selections = check_read_entries(manifest, Some(descriptor), effective, faults);
    let takes_after = descriptor
        .arguments
        .properties
        .get("after")
        .is_some_and(|property| property.kind == Kind::String);
    if selections > 0 && !takes_after {
        faults.add(
            format!("commands[{at}].arguments.properties.after"),
            "a command that selects takes a text argument after, which continues its pages",
        );
    }
}

/// Checks each selection or count entry. When `descriptor` is `Some`, also enforces
/// command-argument bindings (`limit_by`, `unless`, condition arguments, and `after` count).
fn check_read_entries(
    manifest: &Manifest,
    descriptor: Option<&CommandDescriptor>,
    reads: &[(String, &Read)],
    faults: &mut Faults,
) -> usize {
    let (heads, artifacts) = (crate::model_heads_index(), crate::artifact_records_index());
    let index_of = |stream: &str| {
        if stream == ds_core_door::MODEL_HEADS {
            return heads.as_slice();
        }
        if stream == ds_core_door::ARTIFACT_RECORDS {
            return artifacts.as_slice();
        }
        manifest
            .streams
            .iter()
            .find(|declared| declared.id == stream)
            .map(|declared| declared.index.as_slice())
            .unwrap_or_default()
    };
    let blobs_of = |stream: &str| {
        manifest
            .streams
            .iter()
            .find(|declared| declared.id == stream)
            .is_some_and(|declared| declared.blobs)
    };
    let mut selections = 0;
    for (here, read) in reads {
        let (conditions, named) = match read {
            Read::Stream(_) => continue,
            Read::Select(selection) => {
                selections += 1;
                if selection.held_files && !blobs_of(&selection.stream) {
                    faults.add(
                        format!("{here}.held_files"),
                        format!("{} is not declared blobs: true", selection.stream),
                    );
                }
                if !(1..=SELECTION_LIMIT).contains(&selection.limit) {
                    faults.add(format!("{here}.limit"), "a page holds 1 to 1,000 documents");
                }
                if let (Some(descriptor), Some(name)) = (descriptor, &selection.limit_by)
                    && descriptor
                        .arguments
                        .properties
                        .get(name)
                        .is_none_or(|property| property.kind != Kind::Integer)
                {
                    faults.add(
                        format!("{here}.limit_by"),
                        format!("{name} is not an integer argument of the command"),
                    );
                }
                let order = selection
                    .order
                    .as_ref()
                    .map(|order| ("order.by", order.by.as_str()));
                (&selection.conditions, order)
            }
            Read::Count(counting) => {
                if counting.held_files && !blobs_of(&counting.stream) {
                    faults.add(
                        format!("{here}.held_files"),
                        format!("{} is not declared blobs: true", counting.stream),
                    );
                }
                if let Some(name) = &counting.name
                    && !is_snake(name)
                {
                    faults.add(format!("{here}.name"), "a count's name is [a-z][a-z0-9_]*");
                }
                if let Some(per) = &counting.per {
                    if !crate::COUNT_PER.contains(&per.as_str()) {
                        faults.add(
                            format!("{here}.per"),
                            format!("a count is grouped per one of {}", crate::COUNT_PER.join(", ")),
                        );
                    } else if index_of(read.stream())
                        .iter()
                        .find(|m| m.name == counting.count)
                        .is_some_and(|m| m.kind != "text")
                    {
                        faults.add(
                            format!("{here}.per"),
                            "a count per day counts a text member (a timestamp)",
                        );
                    }
                }
                (
                    &counting.conditions,
                    Some(("count", counting.count.as_str())),
                )
            }
        };
        let index = index_of(read.stream());
        let kind_of = |member: &str| {
            index
                .iter()
                .find(|m| m.name == member)
                .map(|m| m.kind.as_str())
        };
        if let Some((place, member)) = named
            && kind_of(member).is_none()
        {
            faults.add(
                format!("{here}.{place}"),
                format!("{member} is not a member {} indexes", read.stream()),
            );
        }
        for (condition_at, condition) in conditions.iter().enumerate() {
            let there = format!("{here}.where[{condition_at}]");
            let tests = [
                &condition.is,
                &condition.from,
                &condition.to,
                &condition.has,
                &condition.within,
                &condition.contains,
            ]
            .into_iter()
            .flatten()
            .count() + usize::from(condition.is_not.is_some());
            if tests != 1 {
                faults.add(
                    &there,
                    "a condition has exactly one of is, is_not, from, to, has, in and contains",
                );
                continue;
            }
            let Some(kind) = kind_of(&condition.member) else {
                faults.add(
                    format!("{there}.member"),
                    format!(
                        "{} is not a member {} indexes",
                        condition.member,
                        read.stream()
                    ),
                );
                continue;
            };
            if let Some(descriptor) = descriptor
                && condition
                    .unless
                    .as_ref()
                    .is_some_and(|name| !descriptor.arguments.properties.contains_key(name))
            {
                faults.add(&there, "unless names an argument of the command");
            }
            if condition.is_not.is_some() {
                if kind != "boolean" || condition.empty_matches_missing {
                    faults.add(&there, "is_not takes a literal boolean for a boolean member");
                }
                continue;
            }
            if condition.empty_matches_missing && (condition.is.is_none() || kind != "text") {
                faults.add(&there, "empty_matches_missing belongs to text equality");
            }
            let Some(descriptor) = descriptor else {
                continue;
            };
            let argument = condition.argument().unwrap_or_default();
            let Some(property) = descriptor.arguments.properties.get(argument) else {
                faults.add(
                    &there,
                    format!("{argument} is not an argument of the command"),
                );
                continue;
            };
            if condition.empty_matches_missing && property.kind != Kind::String {
                faults.add(&there, "empty_matches_missing belongs to text equality");
            }
            // A list binds by the kind of its items.
            let item_kind = property.items.as_ref().map(|item| match item.kind {
                crate::ItemKind::String | crate::ItemKind::Document => Kind::String,
                crate::ItemKind::Integer => Kind::Integer,
                crate::ItemKind::Number => Kind::Number,
                crate::ItemKind::Boolean => Kind::Boolean,
                _ => Kind::Object,
            });
            let fits = match (condition.has.is_some(), kind, property.kind) {
                _ if condition.contains.is_some() => kind == "text" && property.kind == Kind::String,
                (true, _, Kind::Boolean) => true,
                (true, _, _) => false,
                _ if condition.within.is_some() => {
                    property.kind == Kind::Array
                        && matches!(
                            (kind, item_kind),
                            ("text", Some(Kind::String))
                                | ("number", Some(Kind::Integer | Kind::Number))
                                | ("boolean", Some(Kind::Boolean))
                        )
                }
                // A document argument binds as its key, a text; a layer argument as the layer's
                // id, a text (a stream keyed by layer reads the one document a layer has).
                (false, "text", Kind::String | Kind::Document | Kind::Layer) => true,
                (false, "number", Kind::Integer | Kind::Number) => true,
                (false, "boolean", Kind::Boolean) => true,
                _ => false,
            };
            if !fits {
                faults.add(
                    &there,
                    format!(
                        "the argument {argument} does not fit the {kind} member {}",
                        condition.member
                    ),
                );
            }
        }
    }
    selections
}

/// A stream's index names at most 16 members, each once, by a name of
/// `[a-z][a-z0-9_]*`, at a JSON Pointer the core can follow, of one kind.
fn check_index(stream: &crate::Stream, here: &str, faults: &mut Faults) {
    if stream.index.len() > INDEX_LIMIT {
        faults.add(
            format!("{here}.index"),
            "a stream indexes at most 16 members",
        );
    }
    let mut names = BTreeSet::new();
    for (at, member) in stream.index.iter().enumerate() {
        let there = format!("{here}.index[{at}]");
        let named = member
            .name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase())
            && member
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !named {
            faults.add(
                format!("{there}.name"),
                "a member's name is [a-z][a-z0-9_]*",
            );
        }
        if !names.insert(member.name.as_str()) {
            faults.add(
                format!("{there}.name"),
                format!("{} is indexed twice", member.name),
            );
        }
        let pointer = member.at.is_empty()
            || (member.at.starts_with('/')
                && !member.at.contains('"')
                && !member.at.chars().any(char::is_control));
        if !pointer {
            faults.add(
                format!("{there}.at"),
                "a member is at a JSON Pointer, with no double quote or control character",
            );
        }
        if !MEMBER_KINDS.contains(&member.kind.as_str()) {
            faults.add(
                format!("{there}.kind"),
                "a member's kind is text, number or boolean",
            );
        }
    }
}

/// A stream is `<namespace>.<name>` in one of the plugin's namespaces, its
/// part is that namespace or `<namespace>.<name>`, and its label is one line
/// a person reads.
fn check_streams(manifest: &Manifest, namespaces: &BTreeSet<&str>, faults: &mut Faults) {
    let mut seen = BTreeSet::new();
    for (at, stream) in manifest.streams.iter().enumerate() {
        let here = format!("streams[{at}]");
        check_index(stream, &here, faults);
        let mine = |id: &str| {
            is_command_id(id) && id.split('.').count() == 2 && namespaces.contains(namespace(id))
        };
        if !mine(&stream.id) {
            faults.add(
                format!("{here}.id"),
                "a stream id is <namespace>.<name> in one of the plugin's namespaces",
            );
        }
        if !seen.insert(stream.id.as_str()) {
            faults.add(
                format!("{here}.id"),
                format!("the stream {} is listed twice", stream.id),
            );
        }
        let part_fits = (is_segment(&stream.part) && namespaces.contains(stream.part.as_str()))
            || mine(&stream.part);
        if !part_fits {
            faults.add(
                format!("{here}.part"),
                "a part is one of the plugin's namespaces, or <namespace>.<name> in one",
            );
        }
        check_text(
            &stream.label,
            Some(LABEL_LIMIT),
            &format!("{here}.label"),
            faults,
        );
        if stream.screen && (!stream.device || stream.deployments() || stream.blobs) {
            faults.add(
                format!("{here}.screen"),
                "a screen's stream is one held on the device (device), in each project, with no files (blobs)",
            );
        }
        if stream.fenced && (stream.device || !stream.index.is_empty()) {
            faults.add(
                format!("{here}.fenced"),
                "only a stream shared with the deployment, with no index, is written by fenced moves",
            );
        }
        if stream.files_first && !stream.blobs {
            faults.add(
                format!("{here}.files_first"),
                "only a stream whose documents name files (blobs) sends them first",
            );
        }
        if stream.model_payloads
            && (!stream.blobs
                || stream.device
                || stream.deployments()
                || stream.priority == Some(crate::SyncPriority::Low))
        {
            faults.add(
                format!("{here}.model_payloads"),
                "model_payloads is only for shared project streams with blobs: true and non-low priority",
            );
        }
        if let Some(place) = &stream.place
            && (!stream.blobs || !place.starts_with('/') || place.len() > 200)
        {
            faults.add(
                format!("{here}.place"),
                "a place is a JSON pointer into the document (/folder), in a stream of blobs",
            );
        }
        if let Some(revise) = &stream.revise
            && (!stream.blobs || !manifest.commands.iter().any(|command| &command.id == revise))
        {
            faults.add(
                format!("{here}.revise"),
                "revise names one of the plugin's own commands, in a stream of blobs",
            );
        }
        let takes_scope = |command: &CommandDescriptor| {
            command
                .arguments
                .properties
                .get("project")
                .is_some_and(|p| p.kind == Kind::String)
                || command
                    .arguments
                    .properties
                    .get("mine")
                    .is_some_and(|p| p.kind == Kind::Boolean)
        };
        let takes_entry = |command: &CommandDescriptor| {
            command.arguments.properties.get("entry").is_some_and(|p| {
                p.kind == Kind::String
                    || (p.kind == Kind::Document
                        && p.stream.as_deref() == Some(stream.id.as_str()))
            })
        };
        if let Some(rename) = &stream.rename {
            let fits = manifest
                .commands
                .iter()
                .find(|command| &command.id == rename)
                .is_some_and(|command| {
                    let props = &command.arguments.properties;
                    takes_scope(command)
                        && takes_entry(command)
                        && props.get("name").is_some_and(|p| p.kind == Kind::String)
                        && command
                            .arguments
                            .required
                            .iter()
                            .all(|r| matches!(r.as_str(), "entry" | "name" | "project" | "mine"))
                });
            if !fits {
                faults.add(
                    format!("{here}.rename"),
                    "rename names one of the plugin's own commands taking entry, name, and project or mine",
                );
            }
        }
        if let Some(move_to) = &stream.move_to {
            let fits = manifest
                .commands
                .iter()
                .find(|command| &command.id == move_to)
                .is_some_and(|command| {
                    let props = &command.arguments.properties;
                    let takes_folder = props.get("folder").is_some_and(|p| {
                        p.kind == Kind::String
                            || (p.kind == Kind::Document
                                && p.stream.as_deref() == Some(stream.id.as_str()))
                    });
                    takes_scope(command)
                        && takes_entry(command)
                        && takes_folder
                        && !command.arguments.required.iter().any(|r| r == "folder")
                        && command
                            .arguments
                            .required
                            .iter()
                            .all(|r| matches!(r.as_str(), "entry" | "project" | "mine"))
                });
            if !fits {
                faults.add(
                    format!("{here}.move"),
                    "move names one of the plugin's own commands taking entry, optional folder, and project or mine",
                );
            }
        }
        if let Some(prepare) = &stream.prepare {
            let fits = manifest
                .commands
                .iter()
                .find(|command| &command.id == prepare)
                .is_some_and(|command| {
                    command.effect == crate::Effect::WriteLocal
                        && command.writes.iter().any(|written| written == &stream.id)
                        && !command.arguments.properties.contains_key("project")
                });
            if !stream.deployments() || !fits {
                faults.add(
                    format!("{here}.prepare"),
                    "prepare names one of the plugin's own commands, write_local, taking no project and \
                     writing this stream, in a stream held for the deployment",
                );
            }
        }
        if let Some(every) = stream.every {
            let allowed_authority = matches!(
                manifest.authority,
                Some(Authority::Software {
                    verb: crate::Verb::Write,
                    ..
                })
            );
            if !stream.deployments()
                || stream.device
                || stream.prepare.is_none()
                || !(crate::STREAM_EVERY_MIN..=crate::STREAM_EVERY_MAX).contains(&every)
                || !allowed_authority
            {
                faults.add(
                    format!("{here}.every"),
                    format!(
                        "every is between {} and {} seconds, only on a shared deployment stream with \
                         prepare in a plugin with software:<part>:write authority",
                        crate::STREAM_EVERY_MIN,
                        crate::STREAM_EVERY_MAX,
                    ),
                );
            }
        }
        if let Some(pulled) = &stream.pulled {
            let fits = manifest
                .commands
                .iter()
                .find(|command| &command.id == pulled)
                .is_some_and(|command| command.arguments.properties.contains_key("project"));
            if stream.deployments() || stream.device || !fits {
                faults.add(
                    format!("{here}.pulled"),
                    "pulled names one of the plugin's own commands, taking project, in a shared stream \
                     held in each project",
                );
            }
        }
        if let Some(selection) = &stream.selection {
            let kept_here = manifest
                .streams
                .iter()
                .any(|own| own.id == selection.stream && own.device && !own.deployments());
            if stream.deployments() || stream.device || !kept_here || selection.key.is_empty() {
                faults.add(
                    format!("{here}.selection"),
                    "selection names a document of one of the plugin's own streams held on the device, in \
                     a shared stream held in each project",
                );
            }
        }
        if let Some(conflict) = &stream.conflict {
            let takes_project = |id: &str| {
                manifest
                    .commands
                    .iter()
                    .find(|command| command.id == id)
                    .is_some_and(|command| command.arguments.properties.contains_key("project"))
            };
            if stream.deployments() || stream.device || !takes_project(&conflict.compare) {
                faults.add(
                    format!("{here}.conflict.compare"),
                    "conflict.compare names one of the plugin's own commands, taking project, in a shared stream \
                     held in each project",
                );
            }
            if let Some(resolve) = &conflict.resolve
                && (stream.deployments() || stream.device || !takes_project(resolve))
            {
                faults.add(
                    format!("{here}.conflict.resolve"),
                    "conflict.resolve names one of the plugin's own commands, taking project, in a shared stream \
                     held in each project",
                );
            }
        }
        if let Some(scope) = &stream.scope
            && !SCOPES.contains(&scope.as_str())
        {
            faults.add(
                format!("{here}.scope"),
                format!(
                    "{scope} is not a scope; a stream is held in a project or for the deployment"
                ),
            );
        }
    }
}

/// The longest ribbon label, in characters.
pub const LABEL_LIMIT: usize = 40;

fn check_ribbon(manifest: &Manifest, namespaces: &BTreeSet<&str>, faults: &mut Faults) {
    let ribbon = &manifest.ribbon;
    let mut ids = BTreeSet::new();
    let mut check_entry = |id: &str, label: &Text, here: &str, faults: &mut Faults| {
        if !is_command_id(id) {
            faults.add(
                format!("{here}.id"),
                "a ribbon id is two or more segments joined by '.'",
            );
        } else if !namespaces.contains(namespace(id)) {
            faults.add(
                format!("{here}.id"),
                format!("{id} is outside the plugin's own namespaces"),
            );
        }
        if !ids.insert(id.to_owned()) {
            faults.add(
                format!("{here}.id"),
                format!("the ribbon id {id} is listed twice"),
            );
        }
        check_text(label, Some(LABEL_LIMIT), &format!("{here}.label"), faults);
    };
    for (at, tab) in ribbon.tabs.iter().enumerate() {
        let here = format!("ribbon.tabs[{at}]");
        check_entry(&tab.id, &tab.label, &here, faults);
        if let Some(context) = &tab.context {
            let two = |id: &str| is_command_id(id) && id.split('.').count() == 2;
            match context.on {
                crate::ContextOn::Opened | crate::ContextOn::Always => {
                    if !context.view.as_deref().is_some_and(two) {
                        faults.add(
                            format!("{here}.context.view"),
                            "a contextual tab names its view by its id, <namespace>.<name>",
                        );
                    }
                    if context.of.is_some() || context.facts.is_some() {
                        faults.add(
                            format!("{here}.context.of"),
                            "a tab kept by its place takes no of or facts",
                        );
                    }
                }
                crate::ContextOn::Selected => {
                    // `*`: kept by a selected thing of any kind.
                    if !context.of.as_deref().is_some_and(|of| of == "*" || two(of))
                        || context.view.is_some()
                    {
                        faults.add(
                            format!("{here}.context.of"),
                            "a tab kept by the selection names the kind it is kept by, \
                             <namespace>.<kind> or * for any, and no view",
                        );
                    }
                    let facts = context.facts.as_ref();
                    if facts.is_some_and(|facts| {
                        facts.len() > ds_core_door::FACTS_LIMIT
                            || facts.values().any(|value| {
                                !(value.is_string() || value.is_number() || value.is_boolean())
                            })
                    }) {
                        faults.add(
                            format!("{here}.context.facts"),
                            format!(
                                "facts are at most {} members, each a string, a number or a boolean",
                                ds_core_door::FACTS_LIMIT
                            ),
                        );
                    }
                }
                crate::ContextOn::Document => {
                    let held = context
                        .of
                        .as_deref()
                        .is_some_and(|of| manifest.streams.iter().any(|s| s.id == of && s.device));
                    if !held || context.view.is_some() || context.facts.is_some() {
                        faults.add(
                            format!("{here}.context.of"),
                            "a tab kept by a document names, as its of, a stream of its own plugin \
                             held on the device, and no view or facts",
                        );
                    }
                }
            }
            if let Some(close) = &context.close
                && (context.on != crate::ContextOn::Document
                    || !manifest.commands.iter().any(|c| c.id == close.command))
            {
                faults.add(
                    format!("{here}.context.close"),
                    "only a tab kept by a document says what closes it: a command of its own plugin",
                );
            }
            if context.named.as_deref().is_some_and(|named| {
                context.on != crate::ContextOn::Document || !named.starts_with('/')
            }) {
                faults.add(
                    format!("{here}.context.named"),
                    "named is a JSON pointer, beginning with '/', and only a tab kept by a document takes it",
                );
            }
            if !crate::HUES.contains(&context.hue.as_str()) {
                faults.add(
                    format!("{here}.context.hue"),
                    format!("a hue is one of {}", crate::HUES.join(", ")),
                );
            }
            if let Some(needs) = &context.needs
                && !crate::ITEM_NEEDS.contains(&needs.as_str())
            {
                faults.add(
                    format!("{here}.context.needs"),
                    format!(
                        "a tab's needs names the frame's region it works in, one of: {}",
                        crate::ITEM_NEEDS.join(", ")
                    ),
                );
            }
        }
    }
    for (at, group) in ribbon.groups.iter().enumerate() {
        let here = format!("ribbon.groups[{at}]");
        check_entry(&group.id, &group.label, &here, faults);
        if !is_command_id(&group.tab) {
            faults.add(
                format!("{here}.tab"),
                "a tab id is two or more segments joined by '.'",
            );
        }
        // A group of any tab may be an area's: it is shown while that area is chosen, in
        // Design and in a tab that lends a place to the plugins that design.
        if let Some(area) = &group.area
            && !is_command_id(area)
        {
            faults.add(
                format!("{here}.area"),
                "an area is an item's id, two or more segments joined by '.'",
            );
        }
        if group.glyph.as_deref().is_some_and(|glyph| !is_segment(glyph)) {
            faults.add(
                format!("{here}.glyph"),
                "a group's picture is a token name: [a-z0-9][a-z0-9_-]*",
            );
        }
        if group.small_glyph.as_deref().is_some_and(|glyph| !is_segment(glyph)) {
            faults.add(
                format!("{here}.small_glyph"),
                "a group's narrow picture is a token name: [a-z0-9][a-z0-9_-]*",
            );
        }
        if group.priority.is_some_and(|priority| priority > crate::PRIORITY_MOST) {
            faults.add(
                format!("{here}.priority"),
                "a group's priority is 0 to 100: the lowest folds first in a row drawn short",
            );
        }
        if let Some(view) = &group.slot
            && !is_command_id(view)
        {
            faults.add(
                format!("{here}.slot"),
                "a slot names the view lent to the group, by its id",
            );
        }
        // A group's subject: what the place it sits in is open on, or the document that keeps its
        // tab. At least one member, and small.
        if let Some(with) = &group.with {
            if with.is_empty() {
                faults.add(format!("{here}.with"), "a group's with names at least one member");
            }
            if serde_json::to_vec(with).map_or(usize::MAX, |bytes| bytes.len()) > crate::WITH_LIMIT {
                faults.add(
                    format!("{here}.with"),
                    format!("a group's with is at most {} bytes written as JSON", crate::WITH_LIMIT),
                );
            }
        }
        if group.tab == crate::LENT_ONLY_TAB && group.of.is_none() {
            faults.add(
                format!("{here}.of"),
                format!(
                    "a group only lent ({}) names the kind of thing whose selection brings it",
                    crate::LENT_ONLY_TAB
                ),
            );
        }
        if let Some(of) = &group.of
            && !(of == "*" || is_command_id(of) && of.split('.').count() == 2)
        {
            faults.add(
                format!("{here}.of"),
                "a group's of names the kind of thing its items act on, <namespace>.<kind>, or * for any",
            );
        }
    }
    for (at, item) in ribbon.items.iter().enumerate() {
        let here = format!("ribbon.items[{at}]");
        check_entry(&item.id, &item.label, &here, faults);
        if let Some(detail) = &item.detail {
            check_text(detail, Some(SUMMARY_LIMIT), &format!("{here}.detail"), faults);
        }
        if let Some(section) = &item.section {
            check_text(section, Some(LABEL_LIMIT), &format!("{here}.section"), faults);
        }
        if !is_command_id(&item.group) {
            faults.add(
                format!("{here}.group"),
                "a group id is two or more segments joined by '.'",
            );
        }
        if !is_segment(&item.icon) {
            faults.add(
                format!("{here}.icon"),
                "an icon is a token name: [a-z0-9][a-z0-9_-]*",
            );
        }
        match (&item.invocation, &item.opens, &item.pane) {
            (Some(invocation), None, None) => {
                if !is_command_id(&invocation.command) {
                    faults.add(
                        format!("{here}.invocation.command"),
                        "a command id is two or more segments joined by '.'",
                    );
                }
                if invocation.confirm {
                    faults.add(
                        format!("{here}.invocation.confirm"),
                        "a click never confirms by itself; the command asks for confirmation",
                    );
                }
            }
            (None, Some(view), None) => {
                if !(is_command_id(view) && view.split('.').count() == 2) {
                    faults.add(
                        format!("{here}.opens"),
                        "an item opens a view by its id, <namespace>.<name>",
                    );
                }
                if item.ask {
                    faults.add(
                        format!("{here}.ask"),
                        "only an item that invokes a command asks for its arguments",
                    );
                }
            }
            (None, None, Some(pane)) if item.menu.is_none() => {
                if item.ask {
                    faults.add(
                        format!("{here}.ask"),
                        "only an item that invokes a command asks for its arguments",
                    );
                }
                let valid_part = crate::THING_PANE_PARTS.contains(&pane.part.as_str());
                if !valid_part {
                    faults.add(
                        format!("{here}.pane.part"),
                        format!(
                            "a pane part is one of {}",
                            crate::THING_PANE_PARTS.join(", ")
                        ),
                    );
                }
                if let Some(of) = &pane.of {
                    if !(is_command_id(of) && of.split('.').count() == 2) {
                        faults.add(
                            format!("{here}.pane.of"),
                            "a pane target kind is <namespace>.<kind>",
                        );
                    } else if namespaces.contains(crate::ids::namespace(of)) {
                        match manifest.things.iter().find(|thing| thing.kind == *of) {
                            None => faults.add(
                                format!("{here}.pane.of"),
                                format!("{} is not a kind declared in this manifest", of),
                            ),
                            Some(thing)
                                if valid_part
                                    && pane.part != "preview"
                                    && !thing.pane.contains_key(&pane.part) =>
                            {
                                faults.add(
                                    format!("{here}.pane.part"),
                                    format!(
                                        "kind {} does not declare pane part {}",
                                        thing.kind, pane.part
                                    ),
                                );
                            }
                            Some(_) => {}
                        }
                    }
                }
                if let Some(id) = &pane.id
                    && id.trim().is_empty()
                {
                    faults.add(
                        format!("{here}.pane.id"),
                        "a pane target id cannot be empty",
                    );
                }
                if let Some(name) = &pane.name
                    && (name.trim().is_empty() || name.chars().count() > LABEL_LIMIT)
                {
                    faults.add(
                        format!("{here}.pane.name"),
                        format!(
                            "a pane target name is non-empty and at most {LABEL_LIMIT} characters"
                        ),
                    );
                }
            }
            // An item that drops a menu needs neither.
            (None, None, None) if item.menu.is_some() => {
                if item.ask {
                    faults.add(
                        format!("{here}.ask"),
                        "only an item that invokes a command asks for its arguments",
                    );
                }
            }
            _ if item.pane.is_some() => faults.add(
                here.clone(),
                "an item has an invocation of a command, opens a view, or opens a thing's pane, \
                 exactly one of them, or neither when it drops a menu",
            ),
            _ => faults.add(
                here.clone(),
                "an item has an invocation of a command or opens a view, exactly one of the two, \
                 or neither when it drops a menu",
            ),
        }
        if let Some(menu) = &item.menu {
            let fits = manifest.commands.iter().any(|command| {
                command.id == menu.command
                    && command.effect == crate::Effect::Read
                    && menu
                        .args
                        .keys()
                        .all(|name| command.arguments.properties.contains_key(name))
            });
            if !fits || menu.confirm {
                faults.add(
                    format!("{here}.menu"),
                    "an item's menu is an invocation of a read command of this plugin, with \
                     arguments that command takes and no confirmation",
                );
            }
        }
        // An answer that names a view is an invocation's: an item that opens a view or drops a
        // menu has none to act on.
        if item.open && item.invocation.is_none() {
            faults.add(
                format!("{here}.open"),
                "only an item that invokes a command opens the view its answer names",
            );
        }
        check_with(item.with.as_ref(), item.opens.is_some(), &here, faults);
        if let Some(hue) = &item.hue
            && !crate::HUES.contains(&hue.as_str())
        {
            faults.add(
                format!("{here}.hue"),
                format!("a hue is one of {}", crate::HUES.join(", ")),
            );
        }
        if let Some(place) = item.dock.as_ref().and_then(|d| d.place.as_ref())
            && !crate::DOCK_PLACES.contains(&place.as_str())
        {
            faults.add(
                format!("{here}.dock.place"),
                format!("a place on the map is one of {}", crate::DOCK_PLACES.join(", ")),
            );
        }
        if let Some(size) = &item.size
            && !crate::ITEM_SIZES.contains(&size.as_str())
        {
            faults.add(
                format!("{here}.size"),
                format!("an item's size is one of {}", crate::ITEM_SIZES.join(", ")),
            );
        }
        if let Some(beside) = &item.beside
            && !(item.opens.is_some() && crate::BESIDE_MODES.contains(&beside.as_str()))
        {
            faults.add(
                format!("{here}.beside"),
                format!(
                    "beside is only set beside opens, one of {}",
                    crate::BESIDE_MODES.join(", ")
                ),
            );
        }
        if let Some(key) = &item.shortcut
            && !is_shortcut(key)
        {
            faults.add(
                format!("{here}.shortcut"),
                "a shortcut is Ctrl+, Alt+ and Shift+, in that order and each at most once, \
                 then one key (A to Z, 0 to 9, F1 to F12, a named key: Esc, Enter, Del, Tab, \
                 Space, Backspace, Insert, Home, End, PageUp, PageDown, Up, Down, Left, Right, \
                 or one printable sign such as ` or ?), or two small letters separated by one space \
                 (such as a i)",
            );
        }
        if let Some(state) = &item.state {
            let fits = manifest.commands.iter().any(|command| {
                &command.id == state
                    && command.effect == crate::Effect::Read
                    // Besides the project, the selection and the thing a lent copy acts on
                    // (`subject`), only what the core fills from the plugin's own documents
                    // (`filled_from`), never asked: a state is asked with nothing a person gives.
                    && command.arguments.properties.iter().all(|(name, property)| {
                        name == "project"
                            || name == "selection"
                            || name == "subject"
                            || (property.filled_from.is_some()
                                && !command.arguments.required.contains(name))
                    })
                    && !command
                        .arguments
                        .required
                        .iter()
                        .any(|name| name == "selection" || name == "subject")
            });
            if !fits {
                faults.add(
                    format!("{here}.state"),
                    "an item's state is a read command of this plugin whose only arguments are project, an optional selection, an optional subject and what filled_from fills",
                );
            }
        }
        if let Some(filled) = &item.filled {
            let fits = item.ask
                && manifest.commands.iter().any(|command| {
                    command.id == filled.command
                        && command.effect == crate::Effect::Read
                        && filled
                            .args
                            .keys()
                            .all(|name| command.arguments.properties.contains_key(name))
                });
            if !fits || filled.confirm {
                faults.add(
                    format!("{here}.filled"),
                    "an item's filled is, for an item that asks, an invocation of a read command of this \
                     plugin, with arguments that command takes and no confirmation",
                );
            }
        }
        if let Some(selected) = &item.selected {
            if item.invocation.is_none()
                && item.opens.is_none()
                && item.menu.is_none()
                && item.pane.is_none()
            {
                faults.add(
                    format!("{here}.selected"),
                    "only an item that invokes a command, opens a view, opens a pane or drops a \
                     menu takes from what is selected",
                );
            }
            for (name, pointer) in selected {
                // A member of an object argument is named through it: `of.id`.
                let parts: Vec<&str> = name.split('.').collect();
                if parts.len() > 2
                    || !parts.iter().all(|part| is_snake(part))
                    || !pointer.starts_with('/')
                {
                    faults.add(
                        format!("{here}.selected.{name}"),
                        "each argument taken from what is selected is a property name [a-z][a-z0-9_]*, \
                         or a member of one (of.id), and a JSON pointer into the selected item, starting \
                         with /",
                    );
                }
            }
        }
        if let Some(of) = &item.of
            && (item.selected.is_none()
                || !(of == "*" || is_command_id(of) && of.split('.').count() == 2))
        {
            faults.add(
                format!("{here}.of"),
                "an item's of names the kind of selected thing its selected arguments come from, \
                 <namespace>.<kind> or * for any, beside selected",
            );
        }
        if let Some(needs) = &item.needs
            && !crate::ITEM_NEEDS.contains(&needs.as_str())
        {
            faults.add(
                format!("{here}.needs"),
                format!(
                    "an item's needs names the frame's region it works in, one of: {}",
                    crate::ITEM_NEEDS.join(", ")
                ),
            );
        }
        if let Some(menu_group) = &item.menu_group
            && !crate::MENU_GROUPS.contains(&menu_group.as_str())
        {
            faults.add(
                format!("{here}.menu_group"),
                format!(
                    "an item's menu_group is one of: {}",
                    crate::MENU_GROUPS.join(", ")
                ),
            );
        }
        if let Some(for_selected) = &item.for_selected
            && !crate::FOR_SELECTED.contains(&for_selected.as_str())
        {
            faults.add(
                format!("{here}.for_selected"),
                format!(
                    "an item's for_selected is one of: {}",
                    crate::FOR_SELECTED.join(", ")
                ),
            );
        }
        if let Some(menu_when) = &item.menu_when
            && !crate::MENU_WHEN.contains(&menu_when.as_str())
        {
            faults.add(
                format!("{here}.menu_when"),
                format!(
                    "an item's menu_when is one of: {}",
                    crate::MENU_WHEN.join(", ")
                ),
            );
        }
        if item.search.is_some()
            && (item.menu_group.is_some()
                || item.for_selected.is_some()
                || item.menu_when.is_some())
        {
            faults.add(
                format!("{here}.search"),
                "a ribbon item carries no search field",
            );
        }
        // Where it is shown: as a group's with, at least one member, and small.
        if let Some(shown) = &item.shown {
            if shown.is_empty() {
                faults.add(format!("{here}.shown"), "an item's shown names at least one member");
            }
            if serde_json::to_vec(shown).map_or(usize::MAX, |bytes| bytes.len()) > crate::WITH_LIMIT {
                faults.add(
                    format!("{here}.shown"),
                    format!("an item's shown is at most {} bytes written as JSON", crate::WITH_LIMIT),
                );
            }
        }
    }
}

/// The names a shortcut's last key may have, beside a letter, a digit, a
/// function key and a printable sign.
const NAMED_KEYS: &[&str] = &[
    "Esc",
    "Enter",
    "Del",
    "Tab",
    "Space",
    "Backspace",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
];

/// Whether `key` is two small ASCII letters separated by one space (`a i`, `c l`).
fn is_letter_pair(key: &str) -> bool {
    matches!(
        key.as_bytes(),
        [first, b' ', second] if first.is_ascii_lowercase() && second.is_ascii_lowercase()
    )
}

/// A key as the design writes it: either two small letters separated by one
/// space (`a i`, `c l`), or `Ctrl+`, `Alt+` and `Shift+` in that order, each
/// at most once, then one key, so one key is written one way.
fn is_shortcut(key: &str) -> bool {
    if is_letter_pair(key) {
        return true;
    }
    let mut rest = key;
    for modifier in ["Ctrl+", "Alt+", "Shift+"] {
        if let Some(after) = rest.strip_prefix(modifier) {
            rest = after;
        }
    }
    let function = rest
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n) && !rest[1..].starts_with('0'));
    let mut chars = rest.chars();
    let one = match (chars.next(), chars.next()) {
        (Some(c), None) => c.is_ascii_uppercase() || c.is_ascii_digit() || c.is_ascii_punctuation(),
        _ => false,
    };
    one || function || NAMED_KEYS.contains(&rest)
}

/// What a plugin offers on a person's row: at most [`crate::PERSON_OFFERS_LIMIT`], each id one
/// segment once, its words, exactly one of an invocation of one of its own commands that takes
/// the person's address under `email` (and their name under `name`) and one of its own views to
/// open, and a state that is one of its own reads.
fn check_persons(manifest: &Manifest, faults: &mut Faults) {
    if manifest.persons.len() > crate::PERSON_OFFERS_LIMIT {
        faults.add(
            "persons",
            format!(
                "a plugin offers at most {} things on a person's row",
                crate::PERSON_OFFERS_LIMIT
            ),
        );
    }
    let own = |id: &str| manifest.commands.iter().find(|command| command.id == id);
    for (nth, offer) in manifest.persons.iter().enumerate() {
        let at = format!("persons[{nth}]");
        let unique = manifest
            .persons
            .iter()
            .filter(|other| other.id == offer.id)
            .count()
            == 1;
        if !is_segment(&offer.id) || !unique {
            faults.add(
                format!("{at}.id"),
                "an offer's id is one segment, once in the plugin",
            );
        }
        check_text(
            &offer.label,
            Some(LABEL_LIMIT),
            &format!("{at}.label"),
            faults,
        );
        if offer.icon.as_deref().is_some_and(|icon| !is_segment(icon)) {
            faults.add(
                format!("{at}.icon"),
                "an icon is a token name: [a-z0-9][a-z0-9_-]*",
            );
        }
        if !is_segment(&offer.email) || offer.name.as_deref().is_some_and(|name| !is_segment(name))
        {
            faults.add(
                format!("{at}.email"),
                "the person is handed under an argument's name, one segment, for the address and for the name",
            );
        }
        match (&offer.invocation, &offer.opens) {
            (Some(invocation), None) => {
                let takes = own(&invocation.command).is_some_and(|command| {
                    let properties = &command.arguments.properties;
                    properties.contains_key(&offer.email)
                        && offer.name.as_ref().is_none_or(|name| properties.contains_key(name))
                });
                if !takes || invocation.confirm {
                    faults.add(
                        format!("{at}.invocation"),
                        "an offer on a person's row invokes one of the plugin's own commands, which takes the person's address (and name) under the arguments named, never confirming by itself",
                    );
                }
            }
            (None, Some(view)) => {
                if !manifest.views.iter().any(|own| &own.id == view) {
                    faults.add(format!("{at}.opens"), "an offer on a person's row opens one of the plugin's own views");
                }
            }
            _ => faults.add(
                at.clone(),
                "an offer on a person's row has an invocation of a command or opens a view, exactly one of the two",
            ),
        }
        check_with(offer.with.as_ref(), offer.opens.is_some(), &at, faults);
        let state_fits = offer.state.as_ref().is_none_or(|state| {
            own(state).is_some_and(|command| command.effect == crate::Effect::Read)
        });
        if !state_fits {
            faults.add(
                format!("{at}.state"),
                "what greys an offer is one of the plugin's own read commands",
            );
        }
    }
}

/// The conversations a plugin holds: at most [`crate::CONVERSATIONS_LIMIT`], each id one segment
/// once, its words, an icon, and an ask that is one of its own read commands taking `text`.
fn check_conversations(manifest: &Manifest, faults: &mut Faults) {
    if manifest.conversations.len() > crate::CONVERSATIONS_LIMIT {
        faults.add(
            "conversations",
            format!(
                "a plugin holds at most {} conversations",
                crate::CONVERSATIONS_LIMIT
            ),
        );
    }
    for (nth, conversation) in manifest.conversations.iter().enumerate() {
        let at = format!("conversations[{nth}]");
        let unique = manifest
            .conversations
            .iter()
            .filter(|other| other.id == conversation.id)
            .count()
            == 1;
        if !is_segment(&conversation.id) || !unique {
            faults.add(
                format!("{at}.id"),
                "a conversation's id is one segment, once in the plugin",
            );
        }
        check_text(
            &conversation.label,
            Some(LABEL_LIMIT),
            &format!("{at}.label"),
            faults,
        );
        if !is_segment(&conversation.icon) {
            faults.add(
                format!("{at}.icon"),
                "an icon is a token name: [a-z0-9][a-z0-9_-]*",
            );
        }
        if let Some(place) = &conversation.opens {
            if !manifest.views.iter().any(|view| view.id == place.view) {
                faults.add(
                    format!("{at}.opens.view"),
                    "a conversation's place is one of the plugin's own views",
                );
            }
            check_text(&place.label, Some(LABEL_LIMIT), &format!("{at}.opens.label"), faults);
        }
        let asks = manifest.commands.iter().any(|command| {
            command.id == conversation.ask
                && command.effect == crate::Effect::Read
                && command.arguments.properties.contains_key("text")
        });
        if !asks {
            faults.add(
                format!("{at}.ask"),
                "a conversation asks one of the plugin's own read commands, which takes what the person types as text",
            );
        }
    }
}

/// A subject handed to the view an action opens: only beside `opens`, and
/// small.
fn check_with(with: Option<&ds_core_door::Args>, opens: bool, here: &str, faults: &mut Faults) {
    let Some(with) = with else {
        return;
    };
    if !opens {
        faults.add(
            format!("{here}.with"),
            "a subject is given only beside opens, to the view it opens",
        );
    }
    let weight = serde_json::to_vec(with).map_or(usize::MAX, |bytes| bytes.len());
    if weight > crate::WITH_LIMIT {
        faults.add(
            format!("{here}.with"),
            format!(
                "a subject is at most {} bytes written as JSON",
                crate::WITH_LIMIT
            ),
        );
    }
}

/// Whether a manifest's `reads_from` entry names a public place a file can
/// be read under: `https://host[:port]/path/`, nothing that could make a
/// prefix match reach elsewhere.
pub(crate) fn is_public_place(place: &str) -> bool {
    let Some(rest) = place.strip_prefix("https://") else {
        return false;
    };
    let Some((host, _path)) = rest.split_once('/') else {
        return false;
    };
    !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
        && place.ends_with('/')
        && place.len() <= 512
        && !place.contains(['?', '#', '@', '\\', ' '])
        && !rest
            .split('/')
            .any(|segment| segment == ".." || segment == ".")
}

/// The host of an address's authority (`host`, `host:port`, `[::1]:port`),
/// without its port and brackets.
fn host_of(authority: &str) -> &str {
    match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    }
}

/// Whether an address is on this machine's loopback: its host is
/// `127.0.0.1`, `[::1]` or `localhost`, whatever its scheme.
pub fn is_loopback_address(address: &str) -> bool {
    let rest = address
        .strip_prefix("https://")
        .or_else(|| address.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        matches!(host_of(authority), "localhost" | "127.0.0.1" | "::1")
    })
}

/// Whether a manifest's `speaks_to` entry names an address requests can be
/// sent under: `https://host[:port]/path/`, or `http://` on this machine's
/// loopback with an optional port, ending in `/`, nothing that could make a
/// prefix match reach elsewhere.
pub(crate) fn is_spoken_address(address: &str) -> bool {
    if address.starts_with("https://") && is_public_place(address) {
        return true;
    }
    let Some(rest) = address.strip_prefix("http://") else {
        return false;
    };
    let Some((authority, _path)) = rest.split_once('/') else {
        return false;
    };
    let (host, port) = match authority.strip_prefix('[') {
        Some(bracketed) => match bracketed.split_once(']') {
            Some(("::1", after)) => ("::1", after),
            _ => return false,
        },
        None => match authority.split_once(':') {
            Some((host, _)) => (host, &authority[host.len()..]),
            None => (authority, ""),
        },
    };
    let port_fits = port.is_empty()
        || port.strip_prefix(':').is_some_and(|digits| {
            !digits.is_empty() && digits.len() <= 5 && digits.chars().all(|c| c.is_ascii_digit())
        });
    matches!(host, "localhost" | "127.0.0.1" | "::1")
        && port_fits
        && address.ends_with('/')
        && address.len() <= 512
        && !address.contains(['?', '#', '@', '\\', ' '])
        && !rest
            .split('/')
            .any(|segment| segment == ".." || segment == ".")
}

/// The address declared that a request's address lies under, if any: the
/// same scheme and host, with no dot segment that could step out and no
/// credentials. A query after the address is the request's own.
pub fn spoken_under<'a>(url: &str, addresses: &'a [String]) -> Option<&'a str> {
    let fits = url.len() <= 2048
        && !url.contains(['#', '@', '\\', ' '])
        && url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .is_some_and(|rest| {
                !rest
                    .split(['/', '?'])
                    .any(|segment| segment == ".." || segment == ".")
            });
    if !fits {
        return None;
    }
    addresses
        .iter()
        .find(|address| is_spoken_address(address) && url.starts_with(address.as_str()))
        .map(String::as_str)
}

/// Whether a file's address lies under one of the places declared: an
/// https address under it, with no dot segment that could step out.
pub fn is_under_public_place(url: &str, places: &[String]) -> bool {
    url.len() <= 2048
        && !url.contains(['#', '@', '\\', ' '])
        && url.strip_prefix("https://").is_some_and(|rest| {
            !rest
                .split(['/', '?'])
                .any(|segment| segment == ".." || segment == ".")
        })
        && places.iter().any(|place| {
            is_public_place(place) && url.starts_with(place.as_str()) && url.len() > place.len()
        })
}

/// A place's offers, a kind's or a group's: at most eight, each one segment once, worded, a command
/// invoked, greyed by one of the plugin's own reads.
/// Canonical JSON representation (object keys sorted) for comparing command arguments.
fn canonical_json(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = String::from("{");
            for (idx, k) in keys.into_iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).unwrap_or_default());
                out.push(':');
                out.push_str(&canonical_json(&map[k]));
            }
            out.push('}');
            out
        }
        Value::Array(items) => {
            let mut out = String::from("[");
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                out.push_str(&canonical_json(item));
            }
            out.push(']');
            out
        }
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// A kind's menu (core/docs/views.md, "The thing's menu"; core/docs/things.md):
/// - First level: at most 10 always-there items and at most 2 `menu_when: "possible"` items
///   (counted independently for single-selection and multi-selection views).
/// - Branches: at most 12 entries each, nested at most 3 levels deep (level 1 -> 2 -> 3),
///   non-empty, bilingual labels, valid icon/group, no search field.
/// - Groups in order at level 1 (`do` -> `holds` -> `arranges` -> `undoes`).
/// - Every item id namespaced and unique; no two lines with the same command and arguments.
fn check_menu(
    menu: &[crate::MenuEntry],
    here: &str,
    manifest: &crate::Manifest,
    faults: &mut Faults,
) {
    let items_by_id: BTreeMap<&str, &crate::RibbonItem> = manifest
        .ribbon
        .items
        .iter()
        .map(|item| (item.id.as_str(), item))
        .collect();
    let destructive_cmds: BTreeSet<&str> = manifest
        .commands
        .iter()
        .filter(|command| command.destructive)
        .map(|command| command.id.as_str())
        .collect();

    let is_namespaced = |id: &str| {
        id.split_once('.').is_some_and(|(namespace, rest)| {
            !namespace.is_empty()
                && !rest.is_empty()
                && id.chars().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-')
                })
        })
    };
    // Old-form menu (ids alone, no branch, no core.tags/core.attachments, and none of its items
    // uses menu_group/for_selected/menu_when): judged by the old rule alone so released manifests
    // continue to load untouched.
    let is_new_form = menu.iter().any(|entry| match entry {
        crate::MenuEntry::Branch(_) => true,
        crate::MenuEntry::Id(id) => {
            id == crate::CORE_MENU_TAGS
                || id == crate::CORE_MENU_ATTACHMENTS
                || items_by_id.get(id.as_str()).is_some_and(|item| {
                    item.menu_group.is_some()
                        || item.for_selected.is_some()
                        || item.menu_when.is_some()
                })
        }
    });
    if !is_new_form {
        if menu.len() > 16 {
            faults.add(
                here.to_owned(),
                "a kind's menu names at most sixteen items",
            );
        }
        let mut seen_ids = BTreeSet::new();
        for (nth, entry) in menu.iter().enumerate() {
            if let crate::MenuEntry::Id(id) = entry
                && (!is_namespaced(id) || !seen_ids.insert(id.clone()))
            {
                faults.add(
                    format!("{here}[{nth}]"),
                    "a menu names a ribbon item by its id (`<namespace>.<name>`), once",
                );
            }
        }
        return;
    }
    let group_rank = |group: &str| -> Option<u8> {
        match group {
            "do" => Some(0),
            "holds" => Some(1),
            "arranges" => Some(2),
            "undoes" => Some(3),
            _ => None,
        }
    };
    let entry_scope = |entry: &crate::MenuEntry| -> Option<&'static str> {
        match entry {
            crate::MenuEntry::Id(id) => match items_by_id
                .get(id.as_str())
                .and_then(|item| item.for_selected.as_deref())
            {
                Some("one") => Some("one"),
                Some("several") => Some("several"),
                _ => None,
            },
            crate::MenuEntry::Branch(_) => None,
        }
    };
    let is_sometimes = |entry: &crate::MenuEntry| -> bool {
        match entry {
            crate::MenuEntry::Id(id) => {
                items_by_id
                    .get(id.as_str())
                    .and_then(|item| item.menu_when.as_deref())
                    == Some("possible")
            }
            crate::MenuEntry::Branch(_) => false,
        }
    };
    let entry_rank = |entry: &crate::MenuEntry| -> Option<u8> {
        match entry {
            crate::MenuEntry::Branch(branch) => {
                branch.group.as_deref().map_or(Some(0), group_rank)
            }
            crate::MenuEntry::Id(id) => match id.as_str() {
                "frame.selected.open" => Some(0),
                "frame.selected.share"
                | crate::CORE_MENU_TAGS
                | crate::CORE_MENU_ATTACHMENTS => Some(1),
                "frame.selected.pin" => Some(2),
                other => items_by_id.get(other).and_then(|item| {
                    if let Some(declared) = item.menu_group.as_deref() {
                        group_rank(declared)
                    } else if item
                        .invocation
                        .as_ref()
                        .is_some_and(|inv| destructive_cmds.contains(inv.command.as_str()))
                    {
                        Some(3)
                    } else {
                        Some(0)
                    }
                }),
            },
        }
    };
    let action_sig = |item: &crate::RibbonItem| -> Option<String> {
        let sel = item
            .selected
            .as_ref()
            .map(|s| canonical_json(&serde_json::to_value(s).unwrap_or(Value::Null)))
            .unwrap_or_default();
        if let Some(inv) = &item.invocation {
            let args = canonical_json(&Value::Object(inv.args.clone()));
            return Some(format!("cmd:{}:{args}:{sel}", inv.command));
        }
        if let Some(view) = &item.opens {
            let with = item
                .with
                .as_ref()
                .map(|w| canonical_json(&Value::Object(w.clone())))
                .unwrap_or_default();
            return Some(format!("opens:{view}:{with}:{sel}"));
        }
        if let Some(pane) = &item.pane {
            return Some(format!(
                "pane:{}:{:?}:{:?}:{sel}",
                pane.part, pane.of, pane.id
            ));
        }
        if let Some(menu) = &item.menu {
            let args = canonical_json(&Value::Object(menu.args.clone()));
            return Some(format!("menu:{}:{args}:{sel}", menu.command));
        }
        None
    };

    #[allow(clippy::too_many_arguments)]
    fn walk(
        entries: &[crate::MenuEntry],
        at: &str,
        depth: usize,
        items_by_id: &BTreeMap<&str, &crate::RibbonItem>,
        is_namespaced: &impl Fn(&str) -> bool,
        entry_scope: &impl Fn(&crate::MenuEntry) -> Option<&'static str>,
        is_sometimes: &impl Fn(&crate::MenuEntry) -> bool,
        entry_rank: &impl Fn(&crate::MenuEntry) -> Option<u8>,
        action_sig: &impl Fn(&crate::RibbonItem) -> Option<String>,
        seen_ids: &mut BTreeSet<String>,
        seen_sigs_one: &mut BTreeSet<String>,
        seen_sigs_several: &mut BTreeSet<String>,
        faults: &mut Faults,
    ) {
        if depth > crate::THING_MENU_MAX_DEPTH {
            faults.add(
                at.to_owned(),
                format!(
                    "a kind's menu nests at most {} levels",
                    crate::THING_MENU_MAX_DEPTH
                ),
            );
            return;
        }
        let non_sep: Vec<&crate::MenuEntry> = entries
            .iter()
            .filter(|e| !matches!(e, crate::MenuEntry::Id(id) if id == "-"))
            .collect();
        if depth > 1 && non_sep.is_empty() {
            faults.add(
                at.to_owned(),
                "a menu branch must hold at least one entry",
            );
        }
        let mut reported_always = false;
        let mut reported_sometimes = false;
        let mut reported_branch_limit = false;
        let mut bad_order_reported: BTreeSet<usize> = BTreeSet::new();
        for view in ["one", "several"] {
            let other = if view == "one" { "several" } else { "one" };
            let active: Vec<(usize, &crate::MenuEntry)> = entries
                .iter()
                .enumerate()
                .filter(|(_, e)| !matches!(e, crate::MenuEntry::Id(id) if id == "-"))
                .filter(|(_, e)| entry_scope(e) != Some(other))
                .collect();
            if depth == 1 {
                let always_count = active.iter().filter(|(_, e)| !is_sometimes(e)).count();
                let sometimes_count = active.iter().filter(|(_, e)| is_sometimes(e)).count();
                if always_count > crate::THING_MENU_ALWAYS_LIMIT && !reported_always {
                    reported_always = true;
                    faults.add(
                        at.to_owned(),
                        format!(
                            "a kind's menu holds at most {} always-there items at the first level (found {always_count})",
                            crate::THING_MENU_ALWAYS_LIMIT
                        ),
                    );
                }
                if sometimes_count > crate::THING_MENU_SOMETIMES_LIMIT && !reported_sometimes {
                    reported_sometimes = true;
                    faults.add(
                        at.to_owned(),
                        format!(
                            "a kind's menu holds at most {} sometimes items (menu_when: possible) at the first level (found {sometimes_count})",
                            crate::THING_MENU_SOMETIMES_LIMIT
                        ),
                    );
                }
                let mut max_rank = 0u8;
                for (nth, entry) in &active {
                    if let Some(rank) = entry_rank(entry) {
                        if rank < max_rank && bad_order_reported.insert(*nth) {
                            faults.add(
                                format!("{at}[{nth}]"),
                                "menu groups must stand in order: do, holds, arranges, undoes",
                            );
                        } else if rank > max_rank {
                            max_rank = rank;
                        }
                    }
                }
            } else if active.len() > crate::THING_MENU_BRANCH_LIMIT && !reported_branch_limit {
                reported_branch_limit = true;
                faults.add(
                    at.to_owned(),
                    format!(
                        "a menu branch holds at most {} items (found {})",
                        crate::THING_MENU_BRANCH_LIMIT,
                        active.len()
                    ),
                );
            }
        }
        for (nth, entry) in entries.iter().enumerate() {
            let item_at = format!("{at}[{nth}]");
            match entry {
                crate::MenuEntry::Id(id) if id == "-" && depth > 1 => {}
                crate::MenuEntry::Id(id) => {
                    if !is_namespaced(id) || !seen_ids.insert(id.clone()) {
                        faults.add(
                            item_at.clone(),
                            "a menu names a ribbon item by its id (`<namespace>.<name>`), once",
                        );
                    }
                    if let Some(item) = items_by_id.get(id.as_str())
                        && let Some(sig) = action_sig(item)
                    {
                        let scope = item.for_selected.as_deref();
                        let dup_one = scope != Some("several") && !seen_sigs_one.insert(sig.clone());
                        let dup_several = scope != Some("one") && !seen_sigs_several.insert(sig);
                        if dup_one || dup_several {
                            faults.add(
                                item_at,
                                "no two lines in a menu may run the same command and arguments",
                            );
                        }
                    }
                }
                crate::MenuEntry::Branch(branch) => {
                    let valid_id = !branch.id.is_empty()
                        && branch.id.chars().all(|c| {
                            c.is_ascii_lowercase()
                                || c.is_ascii_digit()
                                || matches!(c, '.' | '_' | '-')
                        });
                    if !valid_id || !seen_ids.insert(format!("branch:{}", branch.id)) {
                        faults.add(
                            format!("{item_at}.id"),
                            "a menu branch id is lowercase segments, unique in the menu",
                        );
                    }
                    check_text(
                        &branch.label,
                        Some(LABEL_LIMIT),
                        &format!("{item_at}.label"),
                        faults,
                    );
                    if let Some(icon) = &branch.icon
                        && !is_segment(icon)
                    {
                        faults.add(
                            format!("{item_at}.icon"),
                            "an icon is a token name: [a-z0-9][a-z0-9_-]*",
                        );
                    }
                    if let Some(group) = &branch.group
                        && !crate::MENU_GROUPS.contains(&group.as_str())
                    {
                        faults.add(
                            format!("{item_at}.group"),
                            format!(
                                "a menu branch's group is one of: {}",
                                crate::MENU_GROUPS.join(", ")
                            ),
                        );
                    }
                    if branch.search.is_some() {
                        faults.add(
                            format!("{item_at}.search"),
                            "a menu holds no search field",
                        );
                    }
                    if depth >= crate::THING_MENU_MAX_DEPTH {
                        faults.add(
                            item_at,
                            format!(
                                "a kind's menu nests at most {} levels",
                                crate::THING_MENU_MAX_DEPTH
                            ),
                        );
                    } else {
                        walk(
                            &branch.items,
                            &format!("{item_at}.items"),
                            depth + 1,
                            items_by_id,
                            is_namespaced,
                            entry_scope,
                            is_sometimes,
                            entry_rank,
                            action_sig,
                            seen_ids,
                            seen_sigs_one,
                            seen_sigs_several,
                            faults,
                        );
                    }
                }
            }
        }
    }
    let mut seen_ids = BTreeSet::new();
    let mut seen_sigs_one = BTreeSet::new();
    let mut seen_sigs_several = BTreeSet::new();
    walk(
        menu,
        &format!("{here}.menu"),
        1,
        &items_by_id,
        &is_namespaced,
        &entry_scope,
        &is_sometimes,
        &entry_rank,
        &action_sig,
        &mut seen_ids,
        &mut seen_sigs_one,
        &mut seen_sigs_several,
        faults,
    );
}

/// `inside`: whether these offers are a kind's own, which alone may be offered inside its
/// things (`into`).
fn check_offers(
    offers: &[crate::ThingOffer],
    here: &str,
    manifest: &crate::Manifest,
    faults: &mut Faults,
    inside: bool,
) {
    if offers.len() > crate::THING_OFFERS_LIMIT {
        faults.add(
            format!("{here}.offers"),
            format!("a place offers at most {} things", crate::THING_OFFERS_LIMIT),
        );
    }
    for (nth, offer) in offers.iter().enumerate() {
        let at = format!("{here}.offers[{nth}]");
        let named = !offer.id.is_empty()
            && offer
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        let unique = offers.iter().filter(|other| other.id == offer.id).count() == 1;
        if !named || !unique {
            faults.add(format!("{at}.id"), "an offer's id is one segment, once in the kind");
        }
        check_text(&offer.label, Some(LABEL_LIMIT), &format!("{at}.label"), faults);
        if offer.invocation.command.is_empty() {
            faults.add(format!("{at}.invocation"), "an offer invokes a command");
        }
        let state_fits = offer.state.as_ref().is_none_or(|state| {
            manifest
                .commands
                .iter()
                .any(|command| &command.id == state && command.effect == crate::Effect::Read)
        });
        if !state_fits {
            faults.add(
                format!("{at}.state"),
                "what greys an offer is one of the plugin's own read commands",
            );
        }
        if let Some(into) = &offer.into {
            let fits = inside
                && manifest
                    .commands
                    .iter()
                    .find(|command| command.id == offer.invocation.command)
                    .is_some_and(|command| command.arguments.properties.contains_key(into));
            if !fits {
                faults.add(
                    format!("{at}.into"),
                    "an offer inside a thing is a kind's own, invokes one of the plugin's own commands and names its argument that takes the thing's id",
                );
            }
        }
    }
}
