//! What a plugin declares, as the core reads it: its manifest, the checks that the manifest and a call's
//! arguments pass by themselves ([`check_plugin_manifest`], [`check_args`]), and a part as the core
//! calls it ([`Part`]).
//!
//! No plugin is compiled with this crate: its tests take it, so that they refuse what the core would
//! refuse. Dispatch, rights and everything that depends on what else is installed belong to the core
//! runtime.
//!
//! Readers tolerate unknown members everywhere except in an argument schema, where an unknown member is
//! always refused. Members are added, never renamed or removed.

#![forbid(unsafe_code)]

mod args;
mod brings;
mod check;
mod entries;
mod held;
pub mod ids;
mod shared;

pub use args::{ArgFault, check_args, check_value, held_file};
pub use brings::{
    ARCHIVES_LIMIT, Archive, BUILDS_LIMIT, BroughtFile, FILES_LIMIT, PROGRAMS_LIMIT, Program,
    ProgramBuild, UNPACK, build_for,
};
pub use check::{
    CORE_OWNER, HEAD_LIMIT, LABEL_LIMIT, ManifestFault, ManifestRefused, PURPOSE_LIMIT,
    SHELL_PROPERTIES, SUMMARY_LIMIT, check_manifest, check_plugin_manifest, is_loopback_address,
    is_under_public_place, spoken_under,
};
pub use entries::{SetAside, Taken, take_manifest};
pub use held::{model_copy_against_head, model_held_of, model_numbers_said};
pub use shared::expand;

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::str::FromStr;

use ds_core_door::{
    Answer, Args, BlobGetIn, BlobPutIn, BroughtIn, Class, CountedIn, DocumentsIn, Envelope, FileIn,
    FilePartIn, FolderIn, GetIn, HttpAnswered, Invocation, LayerIn, LayerRangeIn, LockIn, Person,
    PublicRangeIn, PublishIn, PullIn, ReceiptIn, Rights, SelectedIn, SessionIn, SettleIn,
    StreamHeld, Text, TilesIn,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

fn is_false(value: &bool) -> bool {
    !*value
}

/// The core's Design tab, listed while a project is open and its Areas
/// group holds an area: a plugin registers its area as an item of
/// [`AREAS_GROUP`], and groups of the tab shown while it is chosen. A group
/// of another tab may be an area's too: that tab then shows Areas as well.
pub const DESIGN_TAB: &str = "frame.design";
/// The home of a group that is only lent (views.md, "What is selected brings its tools"): it
/// sits in no tab of its own and is drawn only inside the tabs a selection of its `of` brings,
/// the Explorer's included. It waits for no tab, and must say `of`.
pub const LENT_ONLY_TAB: &str = "frame.selected";

/// Namespaces the core keeps for its own commands.
pub const RESERVED_NAMESPACES: &[&str] = &[
    "catalog",
    "account",
    "project",
    "store",
    "plugin",
    "view",
    "layer",
    "document",
    "member",
    "role",
    "share",
    "language",
    "frame",
    "work",
    "settings",
    "help",
    "theme",
    "log",
    "file",
    "object",
    "skill",
    "explorer",
    "feedback",
    "push",
    "computer",
    "application",
    "model",
    "artifact",
    "gateway",
    "person",
];

/// The most bytes one skill's text may hold.
pub const SKILL_TEXT_LIMIT: usize = 64 * 1024;

/// The most skills one manifest may offer.
pub const SKILLS_LIMIT: usize = 16;

/// The most commands one manifest may ask for when a project opens.
pub const ON_OPEN_LIMIT: usize = 8;

/// The most bytes one tutorial's text may hold in each language.
pub const TUTORIAL_TEXT_LIMIT: usize = 64 * 1024;

/// The most tutorials one manifest may offer.
pub const TUTORIALS_LIMIT: usize = 32;

/// The most characters a tutorial's title or summary may hold in each
/// language.
pub const TUTORIAL_LINE_LIMIT: usize = 300;

/// A plugin's data: what it provides and what it requires.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// The plugin id, one segment.
    pub plugin: String,
    /// Who may see, install and use this plugin (`none`, `signed_in`, or
    /// `software:<part>:<verb>`): never `project:*`, because a plugin is offered,
    /// installed and shown outside any project. When present, the core hides the
    /// plugin, refuses to offer or install it, and refuses every command of it to
    /// anyone without that authority. A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authority: Option<Authority>,
    #[serde(default)]
    pub namespaces: Vec<String>,
    #[serde(default)]
    pub commands: Vec<CommandDescriptor>,
    /// What it adds to the ribbon.
    #[serde(default, skip_serializing_if = "Ribbon::is_empty")]
    pub ribbon: Ribbon,
    /// The streams of documents it keeps in a project.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub streams: Vec<Stream>,
    /// The views it gives the frame: places on a screen its own part draws.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<View>,
    /// From a deployment's plugin: the streams it shares in a governed
    /// project, each with its own commands that pull and publish it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shares: Vec<Share>,
    /// What an assistant that connects is told first about this plugin, in
    /// at most 600 characters: which of its commands to read before
    /// anything else, and which to end with. The core gives it ahead of
    /// its own words wherever the command list is the first thing read. A
    /// core that does not know it says nothing of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guidance: Option<Text>,
    /// The words its own code and screens need that are neither a label in
    /// this manifest nor a refusal: each a text, by a key of its own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<String, Text>,
    /// The skills it offers an assistant: how to do a job with its commands,
    /// each read whole by `skill.read`. A core that does not know it offers
    /// none of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<Skill>,
    /// A read of its own that says what is not saved: given `{project}`, it
    /// answers `{unsaved: [{kind?, model?, id?, name, save?, open?, said?}]}`,
    /// one row a model or other piece of work the person changed and has not
    /// saved: `kind` and its `model` (or the `id` the kind gives it), what a
    /// person calls it, `save` and `open` the invocations that save it and
    /// open it asking nothing more, and, where it cannot be saved now, `said`:
    /// why, and what to do, in the person's language. The core lists the rows
    /// (`model.unsaved`) and asks the one question before anything leaves
    /// them (core/docs/edit-life.md, "Unsaved work"). `{lose: true, said}`, an
    /// earlier plugin's answer, is one row with no save. A core that does not
    /// know it asks nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaving: Option<String>,
    /// Its own commands the core asks once a project has opened on a
    /// screen, behind the answer of the opening, which never waits for
    /// them. Each is given the arguments named here, and `project` when it
    /// declares that argument. One that is a line of work shows in
    /// Processing as any other. A plugin the open project does not call
    /// for is not asked. A core that does not know it asks nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_open: Vec<OnOpen>,
    /// What it does with the device's pushes (a data-only hint the backend
    /// sends to a device's installation): `register`, a command of its own
    /// the core hands the installation to while a person is signed in, and
    /// `revoke`, the one it asks before that person signs out (a backend's
    /// own plugin declares both); `topics`, the hints it reacts to, each by
    /// a command of its own given the hint's data. A core that does not know
    /// it hands nothing on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<Push>,
    /// The tutorials it offers a person, listed and read under Help: what a
    /// thing means and how a job is done, with a worked example and
    /// numbered steps. A core that does not know it offers none of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tutorials: Vec<Tutorial>,
    /// The kinds of thing it keeps, as it gives them to whatever lists a
    /// project's things: where each sits, the command that
    /// lists them, what a row shows, how one is opened and read. The lister
    /// holds no knowledge of the plugin: it draws what is declared here. A
    /// core that does not know it lists none of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub things: Vec<Thing>,
    /// What the plugin lends to a section of the Explorer's tree, selected as a chapter (On this
    /// computer: Connect a folder, Open a file): one entry a section, its `offers` shaped and
    /// checked as a kind's, drawn in that chapter's New after its kinds' own. A section a plugin
    /// lends to is in the tree and selectable even when no kind sits in it. A core that does not
    /// know it lends nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<SectionLend>,
    /// The public places on the web it reads files from by range
    /// (`needs.public_ranges`): each an `https` address ending in `/`, a
    /// file under one of them readable, nothing else. Shown with the
    /// plugin, certified with it like any declared need. At most
    /// [`READS_FROM_LIMIT`]. A core that does not know it reads none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads_from: Vec<String>,
    /// The addresses its part may send web requests to (`needs.http`): each
    /// an `https` address of a host, or an `http` one on this machine's
    /// loopback (`127.0.0.1`, `[::1]`, `localhost`), ending in `/`; a
    /// request is made only to an address under one of them. Shown with the
    /// plugin, certified with it like any declared need. Such a plugin is
    /// handed no session and may not send or keep a file (`body_blob`,
    /// `save_blob`): those stay the deployment's plugin's. At most
    /// [`SPEAKS_TO_LIMIT`]. A core that does not know it makes no request
    /// for the plugin: its asks fail closed there (`part_failed`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speaks_to: Vec<String>,
    /// Its own views it lends to a place of the frame's own, at most one a place
    /// ([`LEND_PANES`]): `properties`, so that the Properties of any kind are drawn by
    /// that view in a thing's pane. A core that does not know it lends nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lends: Vec<Lend>,
    /// What it offers on a person's row wherever the core lists people (the members of a
    /// project, `member.page`), at most [`PERSON_OFFERS_LIMIT`]: each drawn on every person's
    /// row with the person filled in, the core naming no plugin. A core that does not know it
    /// draws none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub persons: Vec<PersonOffer>,
    /// What it offers on the row of a layer it gives, wherever the layer is listed (the layer
    /// panel's row, the Selection tab while that layer is selected), at most
    /// [`LAYER_OPTIONS_LIMIT`]: for its layer under a key, the options a person picks how that
    /// layer reads or draws, the core naming no plugin. A core that does not know it offers none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer_options: Vec<LayerOptions>,
    /// The conversations it holds, at most [`CONVERSATIONS_LIMIT`]: it can be talked to, and
    /// whatever draws conversations lists it beside the person's own (`plugin.conversations`)
    /// and hands it what the person types (`plugin.converse`), the core naming no plugin. A core
    /// that does not know it lists none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conversations: Vec<Conversation>,
    /// What its kernel needs of a native host (core kernel-bindings.md, "What a kernel may use, by
    /// binding"). Declaring `processors` is how a plugin asks for a native build: a deployment
    /// builds one for each system it serves, and a host that can hold it inside a grant runs it
    /// instead of the module. The core grants under rights; the host enforces from outside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<HostNeeds>,
    /// The screens (`shell`, `phone`) on which the plugin draws, itself, the card of a feature
    /// the map shows from a layer one of its commands gave: there the map draws no card of its
    /// own for that feature, so a press opens one card, the owner's. A layer row the core
    /// answers carries them as `cards`. A core that does not know it carries none, and the map
    /// draws its card for every feature, as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<String>,
    /// The file viewers it registers, at most [`VIEWERS_LIMIT`]: the files each reads (by
    /// extension or media type) and the view of its own that reads one on the Explorer's canvas.
    /// A file row the core answers names the viewer for its file (`reader`); a viewer a plugin
    /// registers for a type wins over the core's own. A core that does not know it reads none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viewers: Vec<FileViewer>,
    /// The containers it opens, at most [`CONTAINERS_LIMIT`]: files (a package, an archive) and
    /// folders of a shape it knows, whose members it lists and reads where they lie. A container
    /// opened or connected on this computer shows as a temporary folder of its members under On
    /// this computer, nothing extracted. A core that does not know it opens none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub containers: Vec<FileContainer>,
    /// The files it brings onto a device beside its file, at most [`FILES_LIMIT`]: each fetched
    /// from its `https` address as work a person sees, held only when its bytes are the SHA-256
    /// written here, and shown with the plugin's other files under its `name` in one folder of
    /// the plugin's own. Written in the manifest, so certified with the file. A core that does
    /// not know it fetches none of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<BroughtFile>,
    /// The programs it runs beside the application, at most [`PROGRAMS_LIMIT`], each in a build
    /// for each system and interface it serves; only the build for the device is fetched and
    /// unpacked, as `files` are. A core that does not know it fetches none of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub programs: Vec<Program>,
    /// Versioned capabilities this plugin registers under the core public plugin contract, at
    /// most [`CAPABILITIES_LIMIT`]: e.g. model lifecycles, derived artifact producers, or
    /// preview providers. A core released before it ignores them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<PluginCapability>,
    /// Preview renderers this plugin contributes for any Explorer thing kind (its own or another
    /// plugin's), at most [`PREVIEWS_LIMIT`]: Explorer resolves the active preview by explicit
    /// choice -> user preference -> kind default -> first declared, regardless of installation
    /// order. A core released before it ignores them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub previews: Vec<PreviewDeclaration>,
    /// Every kind this plugin authors (a model) or makes from one (an artifact), at most
    /// [`KINDS_LIMIT`]: the one declaration of a model's and an artifact's life
    /// (public-plugin-specification.md, "Kinds"). A core released before it ignores them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<KindDeclaration>,
    /// Named sets of reads declared once at the plugin level and referenced by commands via
    /// [`CommandDescriptor::read_sets`], at most [`READ_SETS_LIMIT`] sets, each with at most
    /// [`READ_SET_ITEMS_LIMIT`] reads. A core released before it ignores this member.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub read_sets: BTreeMap<String, Vec<Read>>,
}

/// The most named read sets one manifest may declare ([`Manifest::read_sets`]).
pub const READ_SETS_LIMIT: usize = 64;

/// The most reads one named read set may hold.
pub const READ_SET_ITEMS_LIMIT: usize = 64;

/// The most bytes a named read set identifier may hold.
pub const READ_SET_NAME_LIMIT: usize = 64;

/// The most processors a plugin may ask for.
pub const NEEDS_PROCESSORS_LIMIT: u32 = 1024;

/// What a kernel needs of a native host ([`Manifest::needs`]). A member a core does not know is
/// left aside, so a newer plugin still installs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostNeeds {
    /// Plugins this file requires for installation and its contributions require to run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<String>,
    /// How many processors it may use at once: `0` as many as the host grants, else at most this
    /// many. Declaring it asks for a native build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processors: Option<u32>,
    /// The most memory it may hold, in MiB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<u64>,
    /// A scratch folder of its own, for a call's life.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scratch: bool,
    /// The oldest platform (door) version this file runs on, `X.Y.Z` (`1.3.68`): a core older
    /// than that never installs or renews to this file, keeps the plugin's file before it and
    /// says so ([`core_fits`]). A core released before it installs it as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<String>,
}

/// This core's own version, `X.Y.Z`: what its build says (`DS_CORE_VERSION`: the release's, else the
/// product's PLATFORM.lock, else the platform's tag), and never older than its own door's contract.
pub fn core_version() -> Option<&'static str> {
    Some(ds_core_door::built_for_with(Some(env!("DS_CORE_VERSION"))))
}

/// Whether a file that needs platform `needs` runs on a core of version `core`: each of the
/// three numbers compared in order. A version that is not three numbers is no need (it fits).
pub fn core_fits(needs: &str, core: &str) -> bool {
    let numbers = |version: &str| -> Option<[u64; 3]> {
        let mut parts = version.trim().trim_start_matches('v').split('.');
        let mut out = [0u64; 3];
        for slot in &mut out {
            *slot = parts.next()?.parse().ok()?;
        }
        parts.next().is_none().then_some(out)
    };
    match (numbers(needs), numbers(core)) {
        (Some(needs), Some(core)) => core >= needs,
        _ => true,
    }
}

impl Manifest {
    /// Expands every command's named [`CommandDescriptor::read_sets`] onto
    /// [`CommandDescriptor::reads`] (in set order, before any inline reads) and clears
    /// `read_sets` on both commands and manifest.
    pub fn resolve_read_sets(&mut self) {
        if self.read_sets.is_empty() && self.commands.iter().all(|c| c.read_sets.is_empty()) {
            return;
        }
        for command in &mut self.commands {
            if command.read_sets.is_empty() {
                continue;
            }
            let mut resolved = Vec::new();
            for name in command.read_sets.drain(..) {
                if let Some(reads) = self.read_sets.get(&name) {
                    resolved.extend(reads.iter().cloned());
                }
            }
            resolved.extend(std::mem::take(&mut command.reads));
            command.reads = resolved;
        }
        self.read_sets.clear();
    }
}

/// The most public places one plugin may declare it reads from.
pub const READS_FROM_LIMIT: usize = 8;

/// The most addresses one plugin may declare it speaks to.
pub const SPEAKS_TO_LIMIT: usize = 8;

/// The most kinds of thing one plugin declares.
pub const THINGS_LIMIT: usize = 32;

/// The most columns one kind declares.
pub const THING_COLUMNS_LIMIT: usize = 16;

/// Where a kind of thing is listed: with the open project's things (the
/// default), in the library shared by every project, with what is the
/// person's own, or with the system: this device and the service it is
/// served by (its activity, its health), which is no one's own thing.
pub const THING_SECTIONS: &[&str] = &["project", "library", "mine", "system", "computer"];

/// Where a whole page may stand in the Explorer's tree ([`ViewPlace::section`]): a kind's sections,
/// then the top of the tree (between Today and Pinned, one plugin's place), Governance and Settings
/// (frame-port K3). A core released before a value sets the place's section aside (`project`).
pub const PLACE_SECTIONS: &[&str] = &[
    "project",
    "library",
    "mine",
    "system",
    "computer",
    "top",
    "governance",
    "settings",
];

/// The chapters of Settings the core declares; a plugin's place in Settings sits inside one of them,
/// never directly in the section (frame.md §1.9: "never a top-level chapter per plugin in Settings").
pub const SETTINGS_CHAPTERS: &[&str] = &[
    "device",
    "plugins",
    "templates",
    "organization",
    "operations",
];

/// Where a kind may stand: one of [`THING_SECTIONS`], or Settings, under one of the core's
/// [`SETTINGS_CHAPTERS`] (a place of the deployment a plugin keeps, as Servers, whose page is the
/// one place page). A core released before it sets such a kind aside.
pub const THING_PLACES: &[&str] = &[
    "project", "library", "mine", "system", "computer", "settings",
];

/// How a place opens: names in lines, a table of the kind's columns, or
/// pictures.
pub const THING_VIEWS: &[&str] = &["list", "table", "thumbnails"];

/// When a kind's things are listed: `on_ask`, only when a person opens them, never walked with
/// the tree.
pub const THING_LISTED: &[&str] = &["on_ask"];

/// What a column holds, which decides how it is written, sorted and
/// filtered.
pub const THING_COLUMN_KINDS: &[&str] =
    &["text", "number", "date", "size", "tags", "state", "person"];

/// The parts of a thing's pane a kind may answer, each by a command of its
/// plugin or drawn by one of its views; `preview` is the thing as it is seen
/// (a form as filled, a drawing as drawn), first in the pane.
pub const THING_PANE_PARTS: &[&str] = &[
    "preview",
    "properties",
    "glance",
    "facts",
    "versions",
    "made",
    "attached",
    "talk",
    "history",
];

/// The places of the frame's own a plugin may lend one of its views to ([`Manifest::lends`]):
/// `properties`, the Properties part of a thing's pane, drawn for any kind that answers it; and
/// `table`, the place of any kind whose rows are a table ([`Thing::table`]), drawn in place of
/// the lister's own rows.
pub const LEND_PANES: &[&str] = &["properties", "table"];

/// One of a plugin's own views lent to a place of the frame's own ([`LEND_PANES`]), drawn
/// there for things of any plugin: the frame mounts `part` with what that place hands it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lend {
    pub pane: String,
    pub part: String,
}

/// Where a kind ends in the Explorer tree. Its views can still list its contents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeDepth {
    /// The kind's declared relationships determine what branches.
    #[default]
    Branch,
    /// Its rows are the last nodes.
    Leaf,
    /// Its contents belong to a view. Only its own top-level place can be a node.
    View,
}

impl TreeDepth {
    fn is_branch(&self) -> bool {
        *self == Self::Branch
    }
}

/// A kind of thing a plugin keeps ([`Manifest::things`]).
///
/// Its commands are the plugin's own. `list` takes `project` when the
/// kind sits with a project's things, `of: {kind, id}` when it is listed
/// inside another thing, and `after`, `limit` and `find` where it
/// declares them; it answers `{things: [{id, name, facts?, state?,
/// picture?}], more?}`: each row's `facts` by the columns' names,
/// `more` what to give as `after` for the next rows. What acts on a
/// selected thing is not declared here: it is the plugin's contextual tab
/// for the kind (`context: {on: "selected", of: <kind>}`), which the
/// selection brings wherever the thing was selected; `menu` only says
/// which of those items its menu holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    /// `<namespace>.<name>`, in the plugin's own namespace: what a
    /// selection names as `of`.
    pub kind: String,
    /// What a person calls one of them.
    pub label: Text,
    /// What a person calls several.
    pub plural: Text,
    /// One of [`THING_SECTIONS`]; `project` when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// The groups it sits under in its section, the outermost first, at
    /// most three: kinds that name the same group id sit together.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub under: Vec<ThingGroup>,
    /// The kinds of thing it is listed inside of instead (a print inside
    /// the transformer it was made from), any plugin's, or `*` for any
    /// thing at all (a task, a note): then it sits in no section of its own,
    /// it is a folder inside each such thing, and its `list` is given `of`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub within: Vec<String>,
    /// One kind listed within this one whose rows a thing of this kind
    /// holds in place, with no folder of their own: going into the thing
    /// lists them (a library's pins), as a folder lists its files. Other
    /// kinds within it stay folders. A core released before it draws them
    /// as a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_place: Option<String>,
    /// The plugin's boundary for the tree, independent of what its views can open.
    #[serde(default, skip_serializing_if = "TreeDepth::is_branch")]
    pub tree_depth: TreeDepth,
    /// Whether it stands in the tree as its rows, each a place, with no node of its own (a plugin's
    /// forms, each opening its table of entries): only on a `leaf` kind that holds a kind
    /// `in_place`. While a screen names the kind's group (or section) among the chapters it has
    /// unfolded (`explorer.tree {unfolded}`), the tree answers the kind's first page of rows there,
    /// where its node would stand, read from this device as its own list reads them, in the list's
    /// order; each row goes to the place of that thing, which lists what it holds in place. Asked
    /// on the unfold only, never on a plain read of the tree. A core released before it leaves it
    /// aside, and the kind stands as its own node, as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rows_as_places: bool,
    /// Whether its rows ARE the models whose layers its plugin gives the map under keys naming
    /// the row's id, `<part> <row id>` or `<row id>#<part>` (a design's transformers, a line's models): a layer panel then lists
    /// those models by this kind's rows, grouped and filtered as the kind's own place is, and its
    /// `open` makes one the one worked on. A core released before it reads none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub models: bool,
    /// What makes one of a `models` kind the one worked on in place of the one that was (a
    /// layer panel's Activate, which swaps them and gives nothing else again), when that is not
    /// what `open` does. A core released before it reads none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choose: Option<ThingAct>,
    /// What edits the active model of a `models` kind (a layer panel's Edit on the
    /// active row): one of the plugin's own commands, the argument taking the model's
    /// id, and optionally one of the plugin's own views (`opens`) opened with
    /// `{command, args}` to run it. A core released before it reads none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit: Option<ThingEdit>,
    /// The command that lists them.
    pub list: String,
    /// What a row shows beside its name, in order, at most
    /// [`THING_COLUMNS_LIMIT`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<ThingColumn>,
    /// One of [`THING_VIEWS`]: how its place opens until a person chooses
    /// otherwise; `list` when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// What opening one runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<ThingAct>,
    /// The parts of its pane it answers, each of [`THING_PANE_PARTS`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pane: BTreeMap<String, ThingAct>,
    /// The name of its symbol, from the symbol set of whoever draws it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Its place among the kinds of its group; those without one follow,
    /// by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// One of the plugin's own reads that answers its place as a page (what a press on it shows,
    /// in the pane's shapes, `markdown`, `said`, a `picture` or a `pdf`), not a list of rows:
    /// a place that is a page (a dashboard, an activity log). A core that does not know it lists
    /// the kind's rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// For a kind listed inside another (`within`): the read that answers its rows as a table
    /// (a form's entries, each a record of the same fields), and the argument of it that takes
    /// the id of the thing they are listed in. Where a plugin on the device lends a view to
    /// tables ([`LEND_PANES`]), the place of these rows is that view, handed the thing and this
    /// read, and the lister reads no rows of its own; where none does, and on a core that does
    /// not know it, the rows are listed as any kind's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<ThingTable>,
    /// When its things are listed, one of [`THING_LISTED`]: `on_ask` for a kind of many things
    /// (a form's entries) that is never walked with the tree (no node, no probe, no count, no
    /// find, no select all), listed only when a person opens it (`explorer.list`). Left out, it is
    /// listed with the tree. A core that does not know it walks it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed: Option<String>,
    /// What a file dropped on its place, or inside one of its things, is
    /// handed to: one of the plugin's own commands, run once a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<ThingTakes>,
    /// The plugin's own commands that an editing session of one of its things, held by whoever
    /// edits it (the map), may have run for it: what takes the session's changes, puts its copy
    /// back, says whether it is unsaved, saves it, works after a gesture and is told of its end;
    /// at most [`THING_EDITS_LIMIT`]. A command that says `edits_things` may ask the door to invoke
    /// them, in its own asks and in its `then`, without naming them in `invokes`, so that what
    /// holds the session never names its owner's commands. A core released before it lets none run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<String>,
    /// What its own place offers with nothing selected (Import, Refresh),
    /// at most [`THING_OFFERS_LIMIT`], drawn on the place's line beside the
    /// filter, in order. A core released before it draws none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<ThingOffer>,
    /// Its plugin's own views of the same rows (a chart, a board), at most
    /// [`THING_OWN_VIEWS_LIMIT`], offered after the lister's own (list,
    /// details, table, thumbnails): each a whole-page part of the plugin
    /// drawn in the kind's place when chosen. A core released before it
    /// offers none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<ThingView>,
    /// What its menu (a right click, a long press, or "…" on one) holds as its
    /// whole first level, in order: ribbon item ids, core branches
    /// (`core.tags`, `core.attachments`), and declared branches (`{id, label,
    /// icon?, group?, items}`), up to [`THING_MENU_MAX_DEPTH`] levels deep.
    /// The core adds none of its own when `menu` is declared; left out, the
    /// menu holds the kind's Open and the first own group of its tab, no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu: Option<Vec<MenuEntry>>,
    /// Named previews declared by this kind, at most [`PREVIEWS_LIMIT`]: Explorer lets a person
    /// pick a preferred preview for the kind (or fall back to the one marked `default`) beside
    /// any previews other installed plugins declare for it. A core released before it uses
    /// `pane.preview` alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub previews: Vec<ThingPreview>,
    /// Predictable derived artifact slots bound to exact source revisions of this kind, at most
    /// [`ARTIFACT_SLOTS_LIMIT`]: transferred on demand or on the low-priority channel without
    /// delaying eager model object sync. A core released before it ignores them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifact_slots: Vec<ArtifactSlotDeclaration>,
    /// Where its own place (a kind at home in the section `project`) is also a tab of the project's
    /// page ([`View::tab`]): the tab draws the kind's place, the same part and list as the tree's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<PageTab>,
    /// Optional declarative filter specifications for this kind's Explorer list view, merged with
    /// any dynamic `filter_specs` returned by `list` and automatic column/tag inference.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<ThingFilterSpec>,
    /// How this kind's Explorer place opens over the map, one of [`BESIDE_MODES`]:
    /// `dialog` (a wide dialog centered over the workspace, the default) or `dock`
    /// (docked in the right side panel beside Properties, for compact side-panel lists).
    /// A core released before it ignores this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
}

/// The most capabilities one plugin may declare.
pub const CAPABILITIES_LIMIT: usize = 32;

/// The most previews one kind or manifest may declare.
pub const PREVIEWS_LIMIT: usize = 8;

/// The most derived artifact slots one kind may declare.
pub const ARTIFACT_SLOTS_LIMIT: usize = 16;

/// The members of `model.heads` a command may filter, order and count by.
pub fn model_heads_index() -> Vec<IndexMember> {
    [
        ("kind", "/kind"),
        ("deleted_at", "/metadata/deleted_at"),
        ("sort", "/sort"),
        ("saved", "/saved/at"),
        ("id", "/id"),
        ("name", "/name"),
    ]
    .into_iter()
    .map(|(name, at)| IndexMember {
        name: name.to_owned(),
        at: at.to_owned(),
        kind: "text".to_owned(),
    })
    .collect()
}

/// The core's held view of everything a governed project holds (the data map's
/// `project.explorer`, case 3.18): one row a thing (a model, its revisions, an output, an entry of
/// a form, a folder), each with `id`, `class`, `kind`, `form`, `model_kind`, `name`, `parent`,
/// `by`, `at`, `stamp`, `size`, `file`, `preview` and `metadata`. The backend answers it in bulk
/// pages; the device holds it for the project, and every list a plugin draws from it (the
/// Explorer's tree, a place's files, a kind's page) reads the held rows by a selection, never a
/// read of its own. It names no plugin, and only the backend writes it.
pub const PROJECT_EXPLORER: &str = "project.explorer";

/// The streams a backend answers as a declared view of its mirror: a read of one names its
/// parameters (`params`, none for these), as the data map's read placement says.
pub const HELD_VIEWS: [&str; 1] = [PROJECT_EXPLORER];

/// The members of `project.explorer` a command may filter, order and count by.
pub fn project_explorer_index() -> Vec<IndexMember> {
    [
        ("class", "/class"),
        ("kind", "/kind"),
        ("form", "/form"),
        ("model_kind", "/model_kind"),
        ("parent", "/parent"),
        ("name", "/name"),
        ("stamp", "/stamp"),
    ]
    .into_iter()
    .map(|(name, at)| IndexMember {
        name: name.to_owned(),
        at: at.to_owned(),
        kind: "text".to_owned(),
    })
    .collect()
}

/// The members of `artifact.records` a command may filter, order and count by.
pub fn artifact_records_index() -> Vec<IndexMember> {
    [
        ("kind", "/kind"),
        ("source", "/source"),
        ("slot", "/slot"),
        ("made", "/made/at"),
    ]
    .into_iter()
    .map(|(name, at)| IndexMember {
        name: name.to_owned(),
        at: at.to_owned(),
        kind: "text".to_owned(),
    })
    .collect()
}

/// The most kinds one plugin may declare.
pub const KINDS_LIMIT: usize = 32;

/// The most content members one kind may declare.
pub const CONTENT_LIMIT: usize = 16;

/// What a declared kind is: authored, with the shared life, or made from exact sources.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindRole {
    /// Authored: a head, revisions, deliberate versions, tags, a lock.
    #[default]
    Model,
    /// Made from exact sources by a named exporter: read, never edited, always overwritten.
    Artifact,
}

/// How an artifact's bytes travel. A model is always eager and declares none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindSync {
    /// The record comes with every pull; the bytes on a press or on Sync artifacts.
    #[default]
    Listing,
    /// The bytes are fetched once listed and kept: work on the device needs them offline.
    Offline,
}

/// A model kind's lock rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindLock {
    /// A save is fenced on its base alone.
    #[default]
    None,
    /// The edit gesture takes the model's one lock, which needs the connection.
    Edit,
}

/// How many current artifacts of a kind one source key holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindSlots {
    /// One, under `<model id>/<kind>`.
    #[default]
    One,
    /// Several, each under `<model id>/<kind>/<slot>`.
    Named,
}

/// What an artifact kind is keyed under.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindScope {
    /// Under its one source model.
    #[default]
    Model,
    /// In the project, made from many things of it.
    Project,
}

/// One named content member of a kind, held as a file (or several) under its SHA-256.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindContent {
    /// One segment, unique within the kind.
    pub name: String,
    /// The media types its bytes may have, at least one.
    pub content_types: Vec<String>,
    /// Whether every revision holds it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub required: bool,
    /// Whether it holds several files.
    #[serde(default, skip_serializing_if = "is_false")]
    pub many: bool,
}

/// The kind's own commands the core calls. No resolve and no combine: nothing is merged.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindEngine {
    /// Refuses content the kind cannot hold, before a save is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// Two contents to the differences in the person's words; read only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare: Option<String>,
}

/// An outside file a command makes into a working copy of the kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindImporter {
    pub content_types: Vec<String>,
    pub command: String,
}

/// Another kind a model of this kind points at, carried on its head as `refs`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindReference {
    pub kind: String,
    /// `refuse`: retiring a model still referenced is refused, saying by what.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removal: Option<KindRemoval>,
}

/// What retiring a referenced model does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindRemoval {
    Refuse,
}

/// One preview of a kind: a command or view of the plugin, or an artifact kind drawn in its place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindPreview {
    pub id: String,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// An artifact kind whose newest artifact of the latest revision is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub default: bool,
}

/// The most names a kind's [`KindDeclaration::objects`] gives.
pub const KIND_OBJECTS_LIMIT: usize = 4;

/// One kind in [`Manifest::kinds`] (public-plugin-specification.md, "Kinds").
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindDeclaration {
    /// `<namespace>.<name>` of the declaring plugin; the Explorer thing kind that places it.
    pub id: String,
    pub role: KindRole,
    pub label: Text,
    pub plural: Text,
    /// At least one content member.
    pub content: Vec<KindContent>,
    /// An artifact's: listing (the default) or offline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync: Option<KindSync>,
    /// A model's lock rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock: Option<KindLock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<KindEngine>,
    /// A model's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub importers: Vec<KindImporter>,
    /// A model's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<KindReference>,
    /// A model's: the names the deployment's earlier records give its things, such as the object
    /// kind a tag is set on, the first the one written; with none, its things are named by `id`.
    /// At most [`KIND_OBJECTS_LIMIT`], each lowercase letters, digits and underscores.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<String>,
    /// A model's: the plugin's own command that takes the content of the model's last revision
    /// into its working state on the device, replacing what it held (`{project, model, replace:
    /// true}`). The edit life runs it on a Discard, from any state (core/docs/edit-life.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<String>,
    /// An artifact's: the kinds its sources may be.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
    /// An artifact's: the command that makes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exporter: Option<String>,
    /// An artifact's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<KindSlots>,
    /// An artifact's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<KindScope>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview: Vec<KindPreview>,
}

/// One versioned capability declared in [`Manifest::capabilities`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginCapability {
    /// Stable capability id, e.g. `model.lifecycle`, `model.preview`, `artifact.producer`.
    pub id: String,
    /// Schema/API version implemented for this capability (e.g. `"v1"`).
    pub api_version: String,
    /// Optional Explorer or domain kind this capability applies to (`<namespace>.<name>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Optional human summary of what this capability provides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Text>,
}

/// A named preview declared directly on a [`Thing`] (`Thing::previews`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingPreview {
    /// One segment of lowercase letters, digits, dashes and underscores, unique within the kind.
    pub id: String,
    /// What a person calls this preview option.
    pub label: Text,
    /// Read command of the declaring plugin answering the preview payload; optional when `view`
    /// renders directly.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    /// Argument name of `command` receiving the thing's stable id.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub argument: String,
    /// Optional view of the declaring plugin rendering this preview.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// Whether this preview is the kind's declared default when the user has not chosen another.
    #[serde(default, skip_serializing_if = "is_false")]
    pub default: bool,
    /// Optional tie-break order among declared previews.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
}

/// A preview renderer declared at manifest level ([`Manifest::previews`]) for any Explorer kind
/// (its own or another plugin's).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewDeclaration {
    /// Stable preview id (`<namespace>.<name>` or one segment, unique per plugin+kind).
    pub id: String,
    /// Target Explorer thing kind (`<namespace>.<name>`) this preview renders.
    pub kind: String,
    /// What a person calls this preview option.
    pub label: Text,
    /// Read command of this plugin answering the preview payload; optional when `view` renders
    /// directly.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    /// Argument name of `command` receiving the thing's stable id.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub argument: String,
    /// Optional view of this plugin rendering this preview.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// Whether this renderer proposes itself as default when the owning kind declares none.
    #[serde(default, skip_serializing_if = "is_false")]
    pub default: bool,
    /// Optional tie-break order among declared previews.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
}

/// One revision-bound derived artifact slot declared on a [`Thing`] (`Thing::artifact_slots`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactSlotDeclaration {
    /// Predictable slot segment under `<model_id>/<slot>`, e.g. `summary`, `report`, `package`.
    pub slot: String,
    /// Human-readable label for this artifact slot.
    pub label: Text,
    /// Optional shared stream holding slot metadata and blobs (typically `SyncPriority::Low`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<String>,
    /// Media types produced in this slot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media_types: Vec<String>,
    /// Whether the artifact can be regenerated deterministically from its exact source revision.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reproducible: bool,
    /// Whether payloads transfer on demand / low-priority channel rather than eagerly with models.
    #[serde(default, skip_serializing_if = "is_false")]
    pub on_demand: bool,
}

/// The most items always shown at a kind's menu's first level.
pub const THING_MENU_ALWAYS_LIMIT: usize = 10;

/// Additional items that appear at a kind's menu's first level only when possible (`menu_when: "possible"`).
pub const THING_MENU_SOMETIMES_LIMIT: usize = 2;

/// The most items inside a declared branch of a kind's menu.
pub const THING_MENU_BRANCH_LIMIT: usize = 12;

/// The deepest level of a kind's menu: first level (1), branch beside it (2), and one level more (3).
pub const THING_MENU_MAX_DEPTH: usize = 3;

/// The most items a kind's menu names (always + sometimes).
pub const THING_MENU_LIMIT: usize = THING_MENU_ALWAYS_LIMIT + THING_MENU_SOMETIMES_LIMIT;

/// Core-owned dynamic branches a kind's menu may name by id.
pub const CORE_MENU_TAGS: &str = "core.tags";
pub const CORE_MENU_ATTACHMENTS: &str = "core.attachments";

/// Valid `menu_group` values, in display order everywhere (`do` -> `holds` -> `arranges` -> `undoes`).
pub const MENU_GROUPS: &[&str] = &["do", "holds", "arranges", "undoes"];

/// Valid `for_selected` values on a ribbon item.
pub const FOR_SELECTED: &[&str] = &["one", "several"];

/// Valid `menu_when` values on a ribbon item.
pub const MENU_WHEN: &[&str] = &["possible"];

/// One entry in a kind's declared menu (`Thing::menu` or a branch's `items`):
/// a ribbon item id, a core branch (`core.tags`, `core.attachments`), `"-"` (a thin separator line
/// inside a branch), or a declared branch opening a side menu beside its line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MenuEntry {
    Id(String),
    Branch(MenuBranch),
}

/// A declared branch inside a kind's menu (`Thing::menu`), opening a side menu beside its line
/// (up to [`THING_MENU_MAX_DEPTH`] levels deep).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MenuBranch {
    pub id: String,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<Value>,
    pub items: Vec<MenuEntry>,
}

/// The most commands one kind lets an editing session of its things run ([`Thing::edits`]).
pub const THING_EDITS_LIMIT: usize = 16;

/// The most views of its own a kind offers.
pub const THING_OWN_VIEWS_LIMIT: usize = 4;

/// One view of a kind's rows its plugin draws itself: its id (one segment,
/// none of the lister's own), its words, its symbol, and `part`, one of the
/// plugin's own views of the region `cover`, mounted in the place with `with`
/// beside the kind and the open project, so the part asks its own commands
/// for what it draws.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThingView {
    pub id: String,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub part: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Args>,
}

/// The most offers a kind's place holds.
pub const THING_OFFERS_LIMIT: usize = 8;

/// One thing a kind's place offers with nothing selected: its words, its
/// symbol, the invocation a press makes (any command, given the open
/// project where it takes one), `file` the argument a file the person picks
/// is handed under (the chooser opens first), and `state`, one of the
/// plugin's own `read` commands answering `{items: {<offer id>: {greyed}}}`
/// as a ribbon item's state does, so an offer that cannot run now is drawn
/// greyed with why; `ask`, that its other arguments are asked first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThingOffer {
    /// One segment of lowercase letters, digits, dashes and underscores.
    pub id: String,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub invocation: Invocation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Whether a press asks the command's other arguments first, in the
    /// frame's form, as an asking ribbon item does.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ask: bool,
    /// Whether it acts on what this device holds of the place (keeping a
    /// project's files here): drawn in the Explorer tab's This device, beside
    /// Keep all here and Free all, rather than in New.
    #[serde(default, skip_serializing_if = "is_false")]
    pub device: bool,
    /// The argument of its command that takes the id of the thing it is
    /// offered inside of (a folder: New folder, Upload there), as a kind's
    /// `takes` names it for a dropped file. With it, the offer is drawn
    /// inside each thing of its kind, that argument filled with the thing's
    /// id, and not on the kind's own place; without it, on the kind's own
    /// place alone. A core released before it draws it on the kind's own
    /// place, its argument asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
}

/// The command a dropped file is handed to: `argument` is its `file`
/// argument, and `into` the argument that takes the id of the thing it
/// was dropped inside of (a folder), none on the kind's own place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingTakes {
    pub command: String,
    pub argument: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
}

/// A group of the tree a kind sits under.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileViewer {
    /// One segment of lowercase letters, digits, dashes and underscores; the viewer is named
    /// `<plugin>.<id>`.
    pub id: String,
    /// What a person calls it ("Word document").
    pub label: Text,
    /// The extensions it reads, lowercase, without the dot (`docx`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    /// The media types it reads (`application/pdf`), a family ending in `/` (`image/`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<String>,
    /// One of the plugin's own views, of the region `cover`: mounted on the Explorer's canvas,
    /// handed the file as `file`; never shown as a region of its own.
    pub view: String,
}

/// The most file viewers one plugin registers.
pub const VIEWERS_LIMIT: usize = 16;

/// A container a plugin opens: a file of its extensions or media types, or a folder with a file
/// directly in it of one of its `folder_marks` extensions. Of two plugins that open one file or
/// folder, the first by plugin id opens it, whatever order they were installed in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileContainer {
    /// One segment of lowercase letters, digits, dashes and underscores.
    pub id: String,
    /// What a person calls it ("Line design backup"), in English and French.
    pub label: Text,
    /// The file extensions it opens, lowercase, without the dot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    /// The media types it opens.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<String>,
    /// Extensions, lowercase without the dot, of which one file directly in a folder makes the
    /// folder this container.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folder_marks: Vec<String>,
    /// One of the plugin's own reads: given `container` (a `file` argument for a file, a `folder`
    /// argument for a folder), `at?` (a member's path, one level under it), `after?` and
    /// `limit?`, it answers `{members: [{path, name, folder?, size?, media_type?, thing?: {kind,
    /// id}}], more?}`, one level, `name` in the person's words.
    pub list: String,
    /// One of the plugin's own reads: given `container` and `member` (its path), it answers the
    /// member as `{name, media_type, base64}`, at most [`CONTAINER_MEMBER_MOST`] bytes. A plugin
    /// reads only that member's bytes out of the container, with `needs.file_parts`, never the
    /// whole archive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
}

/// The most containers one plugin opens.
pub const CONTAINERS_LIMIT: usize = 8;

/// The most bytes one member of a container is read with: what a call may hand.
pub const CONTAINER_MEMBER_MOST: usize = 16 * 1024 * 1024;

/// What a plugin lends to one section of the Explorer's tree ([`Manifest::sections`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SectionLend {
    /// One of [`THING_SECTIONS`].
    pub section: String,
    /// As a kind's `offers`, at most [`THING_OFFERS_LIMIT`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<ThingOffer>,
    /// Groups the plugin places in the section with no kind of its own inside them, each a path
    /// of at most three groups read as a kind's `under` (each made the first time, merged with the
    /// groups other plugins name by the same id); the last of a path is a shortcut
    /// ([`ThingGroup::shortcut`]). At most eight. A core released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Vec<ThingGroup>>,
}

/// The most conversations one plugin holds.
pub const CONVERSATIONS_LIMIT: usize = 2;

/// A conversation a plugin holds ([`Manifest::conversations`]): its words and its icon, drawn
/// where a person's initials would be, and `ask`, one of its own read commands, given what the
/// person types as `text` (and the project the conversation is in as `project`, when it declares
/// that argument). Its answer is the reply: `answer`, the words said back, and as it gives them
/// `sources: [{label, invocation?}]`, what it read, and `actions: [{label, invocation}]`, what the
/// person may do next, each pressed as a ribbon item's invocation is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    /// One segment of lowercase letters, digits, dashes and underscores, once in the plugin; the
    /// conversation is named `<plugin>.<id>`.
    pub id: String,
    pub label: Text,
    /// A token name; the screen maps it to a drawing.
    pub icon: String,
    pub ask: String,
    /// Its own place, beside the conversation: one of the plugin's own views (`view`) and the
    /// words of the button that opens it (`label`), such as an assistant's model chooser. What
    /// draws the conversation opens it with `{conversation}`, naming no plugin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<ConversationPlace>,
}

/// A conversation's own place ([`Conversation::opens`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ConversationPlace {
    pub view: String,
    pub label: Text,
}

/// The most offers one plugin makes on a person's row.
pub const PERSON_OFFERS_LIMIT: usize = 4;

/// The most layers one plugin offers options on.
pub const LAYER_OPTIONS_LIMIT: usize = 8;

/// The options of one layer a plugin gives ([`Manifest::layer_options`]): how a person picks what
/// that layer reads or draws, on the layer itself. `key` is the key the
/// plugin gives that layer under (a command's answer, `layers[].key`). `state`, one of the plugin's
/// own `read` commands taking `project`, answers the options as a person picks them, each word in
/// the person's language: `{options: [{id, label, kind, value, choices?}]}`, `kind` `one_of` with
/// `choices: [{id, label}]` (an empty id for "all", where the plugin offers it), `date`
/// (`YYYY-MM-DD`) or `datetime` (`YYYY-MM-DDTHH:MM`, UTC). `choose`, one of the plugin's own commands taking `project`, takes a choice as
/// `{<option id>: value}` and answers as the layer's own command does, its layers redrawn. The core
/// puts both on the layer's row (`options: {state, choose}`, invocations with the project); whatever
/// draws the row asks `state` when it shows the options and presses `choose` on a choice, which is
/// that command, kept in the history like any.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerOptions {
    /// 1 to 200 characters, none a control character, once in the plugin.
    pub key: String,
    pub state: String,
    pub choose: String,
}

/// One thing a plugin offers on a person's row ([`Manifest::persons`]): its words, its symbol,
/// and what a press does, exactly one of an invocation of one of its own commands and one of its
/// own views to open (with `with`, as a ribbon item's). The core fills the person in: `email`
/// names the argument of the command (or, beside `opens`, the member of `with`) given the
/// person's address, and `name`, where it is written, the one given their name when the
/// deployment gives one. `state`, one of the plugin's own reads, answers `{items: {<offer id>:
/// {greyed}}}` as a ribbon item's state does, so an offer that cannot run now is drawn greyed
/// with why; an offer whose plugin is still being got ready is drawn greyed as being got ready.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PersonOffer {
    /// One segment of lowercase letters, digits, dashes and underscores, once in the plugin.
    pub id: String,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invocation: Option<Invocation>,
    /// The id of one of the plugin's own views for the frame to open, in place of an invocation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    /// Beside `opens` only: the subject the view is opened with, the person filled in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Args>,
    /// The argument (or the member of `with`) given the person's address.
    pub email: String,
    /// The argument (or the member of `with`) given the person's name, where the deployment
    /// gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// Where a group that is a shortcut leads: its one home, a chapter of the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupShortcut {
    /// The chapter, as the tree names it: its section and its groups' ids, `project/archive/letters`;
    /// or a kind's own place, its section, its groups' ids and the kind last, `project/pm.context`
    /// (frame-port V3: Work ▸ Notes leads to Context's one list).
    pub home: String,
}

/// A group a kind sits under: a chapter of its section.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThingGroup {
    /// One segment of lowercase letters, digits and dashes.
    pub id: String,
    pub label: Text,
    /// Its place among the chapters of its level (a project's chapters in the order of its work);
    /// those without one follow, as they first appear. Where two
    /// kinds name the group with different orders, the smaller holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// What the group, selected as a chapter, offers beside its kinds' own (the plugin lends
    /// them; the core names none): as a kind's `offers`, at most eight. A core released before
    /// it refuses the manifest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<ThingOffer>,
    /// A shortcut to a group at home elsewhere in the tree (what is in one section is referenced
    /// from another, only as a shortcut): drawn with the link mark, holding nothing,
    /// a press going to its home. Only the last group of a section lend's path (`groups`) may be
    /// one; a kind never sits under it. A core released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<GroupShortcut>,
    /// A place the frame draws whose read is owed (frame-port V3): the plugin's words saying why
    /// nothing is listed here yet and where what it will list is reached today. Drawn greyed,
    /// holding nothing; a press says them. Only the last group of a section lend's path may wait,
    /// never beside a shortcut, and a kind never sits under it. A core released before it refuses
    /// the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<Text>,
}

/// One column of a kind's rows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingColumn {
    /// The member of a row's `facts` it shows.
    pub fact: String,
    pub label: Text,
    /// One of [`THING_COLUMN_KINDS`]; `text` when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// `false` for a column a person may add and that is not shown until
    /// they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<bool>,
    /// `false` to opt an internal or high-cardinality column out of Explorer filter suggestions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filterable: Option<bool>,
}

/// One known option of a declarative [`ThingFilterSpec`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingFilterOption {
    pub value: String,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<String>,
}

/// One declarative filter field for an Explorer list view (`Thing::filters` or dynamic
/// `filter_specs` returned by a kind's `list` command).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingFilterSpec {
    /// Target path: column `fact`, `"tag:<key>"`, or `"name"`.
    pub key: String,
    /// Human-visible localized label.
    pub label: Text,
    /// `"enum" | "state" | "tag" | "text" | "number" | "size" | "date" | "person" | "boolean"`.
    pub kind: String,
    /// Optional allowed operators (defaults by kind if empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub operators: Vec<String>,
    /// Optional known choices (merged with live row counts).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ThingFilterOption>,
    /// Optional group heading (`"Tags"`, `"Fields"`, or custom localized label).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Text>,
}

/// What a kind's table read may take beside its window ([`ThingTable::takes`]): `within`, the
/// extent in sight as `[west, south, east, north]`, to answer only the rows that stand in it; and
/// `photos`, `true` to answer only the rows that hold a photo.
pub const TABLE_TAKES: &[&str] = &["within", "photos"];

/// The read that answers a kind's rows as a table ([`Thing::table`]): one of the plugin's own
/// reads, and the argument of it that takes the id of the thing the rows are listed in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingTable {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub argument: String,
    /// What else the read takes, each one of [`TABLE_TAKES`] and an argument of the read: the
    /// view that draws the table is handed it with the read and gives the read only these, so a
    /// read is never refused for an argument it does not know. A core released before it ignores
    /// the member and hands the view the read alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<String>,
}

/// One of the plugin's own commands run for a thing, and the argument of
/// it that takes the thing's id. A part of a pane may instead (or as well) be
/// drawn by one of the plugin's own views (`view`): it is handed the thing
/// (`{of: {kind, id, project?, within?}}`) and, where a command is named, that
/// read; a part drawn by a view alone names no command.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingAct {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub argument: String,
    /// For a thing's Open, what its command is given beside the thing's id, always the same
    /// (`{"open_map": true}`): what a person's opening asks that the command alone does not.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub args: Args,
    /// One of the plugin's own views that draws this part of a pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// For a thing's Open, show the successful command reply in Explorer.
    #[serde(default, skip_serializing_if = "is_false")]
    pub shows: bool,
}

impl ThingAct {
    /// The act run for one thing: what it declares, and the thing's id under its argument.
    pub fn on(&self, id: impl Into<String>) -> Invocation {
        let mut args = self.args.clone();
        args.insert(self.argument.clone(), Value::String(id.into()));
        Invocation::new(&self.command, args)
    }
}

/// What edits an active model of a `models` kind (a layer panel's Edit on the
/// active row): one of the plugin's own commands, the argument of it that takes
/// the model's id, and optionally one of the plugin's own views (`opens`) opened
/// with `{command, args}` to run it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingEdit {
    pub command: String,
    pub argument: String,
    /// One of the plugin's own views opened with `{command, args}` to run the
    /// edit when editing goes through a view instead of invoking `command` directly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
}

/// A tutorial a plugin offers a person: it teaches what a thing means and
/// how a job is done, where Help says what a control does. Written as one
/// Markdown file a language (`docs/tutorials/<id>/TUTORIAL.en.md` and
/// `TUTORIAL.fr.md` beside the plugin's folder) and carried whole in the
/// manifest. Every member is in English and French.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tutorial {
    /// One segment of lowercase letters, digits and dashes, unique within
    /// its plugin.
    pub id: String,
    /// Its title, one line of at most [`TUTORIAL_LINE_LIMIT`] characters.
    pub title: Text,
    /// What it teaches, one line of at most [`TUTORIAL_LINE_LIMIT`]
    /// characters.
    pub summary: Text,
    /// Its Markdown, whole, at most [`TUTORIAL_TEXT_LIMIT`] bytes each
    /// language.
    pub text: Text,
    /// Its place among the plugin's tutorials; those without one follow,
    /// by title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
}

/// One command a plugin asks for when a project opens
/// ([`Manifest::on_open`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OnOpen {
    /// One of the plugin's own commands.
    pub command: String,
    /// The arguments it is given, beside `project`.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub args: Args,
    /// Whether it is also run for a command line or an assistant, which opens no screen: before
    /// the first of the plugin's commands such a line invokes on a project, once while the
    /// program lives, to its end (a line of work included), so that what the plugin answers
    /// there is what it answers after a screen's opening. A step a person's screen alone needs
    /// (drawing, a window's picks) leaves it out. Since door 1.4.288.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lines: bool,
}

/// What a plugin does with the device's pushes ([`Manifest::push`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Push {
    /// One of its own commands, given `{installation_id, platform}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub register: Option<String>,
    /// One of its own commands, asked with no argument before a sign-out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoke: Option<String>,
    /// The hints it reacts to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topics: Vec<PushTopic>,
}

/// A hint's topic and the plugin's own command that reacts to it, given the
/// hint's data as its arguments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PushTopic {
    pub topic: String,
    pub on: String,
}

/// The most topics one plugin reacts to.
pub const PUSH_TOPICS_LIMIT: usize = 8;

/// A skill a plugin offers: one job done with its commands, written for an
/// assistant as a Markdown file of its own (`docs/skills/<id>/SKILL.md`
/// beside the plugin's folder) and carried whole in the manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    /// `ds-` and one segment, such as `ds-layer-management`: unique among
    /// the plugins installed, as a command id is. The core's own is `ds`.
    pub id: String,
    /// When an assistant should use it, in at most 600 characters, one line.
    pub description: Text,
    /// The skill's Markdown, whole, at most [`SKILL_TEXT_LIMIT`] bytes.
    pub text: String,
}

/// Sync order of a shared stream (§0b.5): setup parameters that reproduce
/// outputs sync first (`high`), authored editable models default to `normal`,
/// and export artifacts sync automatically in the background (`low`) without
/// starving higher tiers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncPriority {
    /// Setup parameters: templates, settings, styles, configuration, choices, report inputs.
    High,
    /// Authored editable models and shared records (the default).
    #[default]
    Normal,
    /// Export artifacts: PDFs, documents, exported models — still shared automatically.
    Low,
}

/// Plugin commands that compare and resolve a conflict on a shared stream
/// without losing data: both versions are kept, compared from real saves,
/// and resolved as a new save on top of both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictHook {
    /// The plugin's read command that compares a set-aside or preserved
    /// conflict against the project's current document.
    pub compare: String,
    /// Optional write command that records a resolution as a new save on top
    /// of both versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolve: Option<String>,
}

/// How a deployment's plugin shares one stream, an entry of the `share`
/// registry. The stream is some plugin's; the commands are this plugin's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    /// The stream's id, `<namespace>.<name>`, as the plugin that keeps it
    /// declares it.
    pub stream: String,
    /// The command that answers a pull of it. A share with none is of a
    /// stream of the deployment's own scope that is only published; one
    /// whose pull command takes no project pulls such a stream, held outside
    /// any project. A core released before either cannot read such an entry
    /// and sets it aside by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<String>,
    /// The command that publishes a change to it. Without one the stream is
    /// read here and changed elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publish: Option<String>,
    /// A command that the core calls once when a publishing run that sent at
    /// least one commit of this stream ends, with the project and `settle`
    /// in the call: what the deployment does after records arrive. Its
    /// failure is never the run's, and it is tried again only at the end of
    /// the next run that sends something. A core that does not know it never
    /// calls it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settle: Option<String>,
    /// A command that sends one file of a document of this stream to the
    /// deployment, once the commit that named the file first is published,
    /// with the project and `blob_put` in the call. A stream declared
    /// `blobs: true` without it keeps its files on the device. A core that
    /// does not know it never sends a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob_put: Option<String>,
    /// A command of this plugin that keeps what an upload's answer says the
    /// deployment holds as this stream's pull would keep it: handed the
    /// project and `receipt` (the stream, the document and the answer's
    /// operations as they came), it answers `uploaded` with the operations
    /// for this stream and, in `also`, those for its other streams. So a
    /// file sent from this device reads at once where a pull would put it.
    /// Without it the answer's operations are kept as they came. A core
    /// that does not know it keeps them so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<String>,
    /// A command that fetches one file a document of this stream names and
    /// this device does not hold, when a person asks for it, with the
    /// project and `blob_get` in the call. A stream declared `blobs: true`
    /// without it cannot fetch its files. A core that does not know it
    /// never fetches one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob_get: Option<String>,
    /// A command that fetches ONE document of this stream by its key, when
    /// a person asks for it (a command whose `document` argument of the
    /// stream says `fetch`), with the project and `get: {stream, key}` in
    /// the call: it answers `pulled` as a pull's page, with the put of that
    /// key or its delete when the deployment has none (its cursor is not
    /// read). A share with `get` declares neither `pull` nor `publish`: the
    /// stream is never pulled whole, and is changed elsewhere. A core
    /// released before it never fetches such a document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub get: Option<String>,
    /// A command that takes or lets go the lock of ONE document of this stream at the deployment,
    /// on a person's gesture (`model.lock`), with the project and `lock: {stream, key, take,
    /// take_over?, reason?, expected_revision?}` in the call: the deployment judges the one lock
    /// every model has in one transaction, and the command answers `data: {lock, notice?}` or the
    /// lock's refusal (`model_locked`, `model_lock_left`, `model_lock_taken_over`,
    /// `model_lock_not_held`) with `detail: {by, since}`. Nothing is kept by it: the next pull
    /// brings the document with its lock. A core that does not know it takes no lock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock: Option<String>,
    /// Other streams this share's pull answers in the same call, by id:
    /// each has no pull of its own, keeps its own cursor and its own
    /// documents, and is brought up to date with this one, in one line of
    /// work. The call carries them in `pull.also` and the answer gives
    /// them in `pulled.also`. One whose plugin is not on the device is left
    /// out of the call. A core that does not know it does not share those
    /// streams at all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// Optional sync priority tier for this share (`high`, `normal`, `low`).
    /// Overrides the stream's own priority when given. A core released before
    /// it ignores it and syncs in default order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<SyncPriority>,
}

/// A view an addon brings, an entry of the `view` registry: where in the
/// frame it goes and what it waits for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// `<namespace>.<name>`, in the plugin's own namespace.
    pub id: String,
    /// One of the frame's places ([`REGIONS`]).
    pub region: String,
    /// What a person calls it.
    pub label: Text,
    pub order: i64,
    /// Registry keys it waits for, as a command's `requires`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    /// An icon token for it, as an item's `icon`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glyph: Option<String>,
    /// One of the design's hues ([`HUES`]), which tints its context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<String>,
    /// Its place among the map's actions in the dock, where it is an action
    /// that opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docked: Option<Docked>,
    /// The actions its own context puts in the dock, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dock: Vec<DockAction>,
    /// How much of the canvas a sheet covers, one of [`SHEET_SIZES`]; only
    /// on a sheet, which is `half` without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// Whether a sheet holds the canvas under it still; only on a sheet,
    /// which is modal without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modal: Option<bool>,
    /// Where a whole page (a view of the region `cover`) sits in the
    /// Explorer's tree, so it is shown there with the tree beside it and an
    /// item that opens it opens the Explorer on it; its words are the
    /// view's `label`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ViewPlace>,
    /// Where a whole page (a view of the region `cover`) is also a tab of the project's page
    /// (`frame.project`), beside its place in the tree or alone: one view, two presences, as a view
    /// is also in the dock with `docked` (frame-port.md K4). Its words are the view's `label`. A core
    /// released before it reads the view without it, as any later member, and draws no such tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<PageTab>,
    /// How a whole page (a view of the region `cover`) opens over the map, one of [`BESIDE_MODES`]:
    /// `dialog` (a wide dialog centered over the workspace, the default) or `dock`
    /// (docked in the right side panel beside Properties, for compact side-panel views).
    /// Only valid on a `cover` view. A core released before it ignores this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
}

/// A tab of the project's page ([`View::tab`], [`Thing::tab`]): after the core's Overview (the page
/// itself) and Members, in `order`, then by label. Opened on `{project}`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageTab {
    /// Its place among the page's tabs; the core's Members is at [`PAGE_TAB_MEMBERS`].
    pub order: u32,
    /// One of its own plugin's reads, taking `{project}` and answering `{count}`: the number the
    /// tab carries beside its words. Left out, the tab carries none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<String>,
}

/// The order of the core's Members among the project page's tabs.
pub const PAGE_TAB_MEMBERS: u32 = 10;

/// Where a whole page sits in the Explorer's tree ([`View::place`]), as a
/// kind of thing sits there ([`Thing`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewPlace {
    /// One of [`PLACE_SECTIONS`]; `project` when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// The groups it sits under in its section, the outermost first, at
    /// most three, shared with the kinds that name the same group id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub under: Vec<ThingGroup>,
    /// Its place among what sits in its group; those without one follow,
    /// by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// At the top of the tree only: one of the plugin's own reads answering `{count}`, the
    /// number the tree draws as the place's badge (its unread messages). It is read with the tree,
    /// on the same asks, never on a clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<Invocation>,
    /// The default subject this page opens on when opened from its line in the Explorer's tree
    /// (for example `{"stage": "design", "town": true}`), handed to its part and to `view.ribbon`
    /// so the bar lights the matching item and shows its subject-scoped groups. Left out, the
    /// page opens on an empty subject.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Args>,
}

/// The frame's places, in the order `view.screen` gives them: the large
/// area, the panel beside it, a sheet over part of the canvas, a cover over
/// all of it, a dialog over the whole screen, a ribbon group a view is
/// lent to (a group's `slot`), and the dock at the map's right.
pub const REGIONS: &[&str] = &[
    "main", "side", "sheet", "cover", "dialog", "ribbon", "right",
];

/// How much of the canvas a sheet covers, as the design draws its contexts:
/// half of it, most of it, or nothing of its own (`bare`: the part's pieces
/// sit on the live canvas, never modal).
pub const SHEET_SIZES: &[&str] = &["half", "tall", "bare"];

/// How large a ribbon item's button is drawn, as the design draws them.
pub const ITEM_SIZES: &[&str] = &["large", "small"];

/// How a whole page (`cover` view) or Explorer place opens over the map:
/// `dialog` (wide centered dialog, default) or `dock` (right side panel beside Properties).
pub const BESIDE_MODES: &[&str] = &["dialog", "dock"];

/// The most a subject given beside `opens` may weigh, written as JSON.
pub const WITH_LIMIT: usize = 4 * 1024;

/// The design's hues, one of which may tint a view's context. Orange is the editing tools' (the
/// approved design's layer selector and Draw).
pub const HUES: &[&str] = &[
    "green", "blue", "indigo", "teal", "slate", "amber", "rose", "sky", "violet", "orange",
];

/// A place among the map's actions in the dock, the ribbon at the size of a
/// thumb.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Docked {
    pub order: i64,
    /// The one action under the thumb.
    #[serde(default, skip_serializing_if = "is_false")]
    pub primary: bool,
    /// Where on the map it stands, one of [`DOCK_PLACES`]: under the thumb (`thumb`, the default)
    /// or on the map's top row beside the project (`top`), as a small action every screen keeps
    /// in reach. A later place is a new value, never a new member.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

/// The places an action takes on the map ([`Docked::place`]).
pub const DOCK_PLACES: &[&str] = &["thumb", "top"];

/// One action a view's context puts in the dock: it invokes a command, or
/// opens a view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockAction {
    /// One segment, unique in the view's list.
    pub id: String,
    pub label: Text,
    /// An icon token.
    pub glyph: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invocation: Option<Invocation>,
    /// The id of a view for the frame to open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    /// Beside `opens` only: the subject the view is opened with, a small
    /// JSON object the frame hands to the view's part and nobody else reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Args>,
    /// The part's own action, in place of an invocation or a view to open:
    /// the frame hands it to the open view's part (`act`), which does it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub part: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub primary: bool,
    /// Where on the map it stands, as its [`Docked::place`]; under the thumb when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

/// The shortest cadence, in seconds, at which a deployment stream's `prepare` may be scheduled
/// (`Stream::every`).
pub const STREAM_EVERY_MIN: u64 = 30;

/// The longest cadence, in seconds, at which a deployment stream's `prepare` may be scheduled
/// (`Stream::every`).
pub const STREAM_EVERY_MAX: u64 = 3600;

/// Where a plugin keeps the selection a stream is read under ([`Stream::selection`]): one
/// document, `key`, of its own stream held on the device, `stream`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamSelection {
    pub stream: String,
    pub key: String,
}

/// A stream of documents a plugin keeps in a project, an entry of the
/// `stream` registry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stream {
    /// `<namespace>.<name>`, in the plugin's own namespace.
    pub id: String,
    /// The part of a project it belongs to, for rights: the plugin's
    /// namespace, or `<namespace>.<name>`.
    pub part: String,
    /// What a person calls what it holds.
    pub label: Text,
    /// Where it is held, one of [`SCOPES`]: in each project (the default),
    /// or `deployment`, outside any project, for what is the software's own,
    /// such as a person's feedback or a device's record of what failed. The
    /// commands of such a stream take no project, and the deployment's
    /// plugin publishes it and never pulls it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// Whether it is the device's and the person's own: a draft, a choice
    /// made on this device. It is never shared, pulled or published, so it
    /// is kept in a governed project too, in the person's place. A core
    /// released before it treats the stream as shared, so in a governed
    /// project it is unshared there: that fails closed.
    #[serde(default, skip_serializing_if = "is_false")]
    pub device: bool,
    /// Whether its documents are what one screen looks at (named-screens.md):
    /// the picks made in one window. The core keeps them apart for each
    /// screen, under the stream's own id and keys, so a part reads and writes
    /// them as any other stream and learns no screen's name; a call made for
    /// no screen is handed none, and what it writes there is kept for nobody
    /// and said. Only for a stream held on the device, in each project. A
    /// core released before it keeps the stream as the device's, one for
    /// every window.
    #[serde(default, skip_serializing_if = "is_false")]
    pub screen: bool,
    /// Whether its documents hold files, each listed in the top-level member
    /// `blobs` of a document's value: the core keeps a file such a document
    /// names until the deployment has it, and reads `blobs` in no other
    /// stream. A core released before it keeps no file, and a command that
    /// takes one hands the part the text the person gave.
    #[serde(default, skip_serializing_if = "is_false")]
    pub blobs: bool,
    /// The members of its documents a command may filter, order and count
    /// by, at most 8.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub index: Vec<IndexMember>,
    /// In a stream of `blobs`: where its documents' files sit on the disk under the project's
    /// folder (files.md, "A held file's one place on the disk"), a JSON pointer into the
    /// document to a relative folder path (the Drive's `/folder`); without it, the stream's
    /// label. A core released before it gives no file a place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// In a stream of `blobs`: the plugin's own command that keeps a document's next version
    /// when its file was changed at its place, handed `{project, stream, key, was, file}`. A
    /// stream without it keeps its files read-only on the disk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revise: Option<String>,
    /// In a stream whose entries appear in the drive: the plugin's own command that renames an
    /// entry in place, handed `{project | mine, entry, name}`. Without it, renaming through the
    /// drive stays refused as not permitted. A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename: Option<String>,
    /// In a stream whose entries appear in the drive: the plugin's own command that moves an entry
    /// to another folder of the same project, handed `{project | mine, entry, folder?}` (`folder`
    /// left out for the first level). Without it, moving through the drive stays refused as not
    /// permitted. A core released before it ignores it.
    #[serde(default, rename = "move", skip_serializing_if = "Option::is_none")]
    pub move_to: Option<String>,
    /// In a stream held for the deployment: the plugin's own command (`write_local`, taking no
    /// project, writing this stream) that the core runs once when a share is asked for (a sync,
    /// a refresh, a project opened), before what waits is sent, so what the plugin keeps of its
    /// own (a summary of what it saw) goes with the next send. Never on a clock, never offline,
    /// and never when the deployment's plugin publishes nothing of this stream. A core released
    /// before it never runs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepare: Option<String>,
    /// In a shared stream held for the deployment that declares `prepare`, in a plugin with a
    /// `software:*:write` authority: how often, in seconds (between [`STREAM_EVERY_MIN`] and
    /// [`STREAM_EVERY_MAX`]), the core runs `prepare` and sends what it wrote while online and
    /// signed in with that right. Refused at install outside those bounds, on a device or project
    /// stream, without `prepare`, or without a `software:*:write` plugin authority. A core
    /// released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<u64>,
    /// In a stream held in each project and shared: the plugin's own command, taking `project`,
    /// that the core asks behind the run once a pull of this stream brought changes and stands
    /// at the stream's end, so what the plugin keeps of the stream on the device (a layer made
    /// of its documents, say) follows the pull itself, never a clock. Asked once for such a
    /// pull; a pull cut short before the stream's end is remembered and asks it when a later
    /// run reaches the end. Its failure is never the pull's. A core released before it never
    /// asks it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulled: Option<String>,
    /// In a stream held in each project and shared, that can grow without limit: where the
    /// plugin keeps the person's selection of it, one document of one of its own streams held on
    /// the device (`{stream, key}`). A pull asks this stream only under that selection, the
    /// document's value travelling as the stream's `where` ([`PullAlso::where_`]); while the
    /// document is absent, or one of its members is an empty list (a choice of nothing), nothing
    /// of the stream is asked, so no opening reads it whole, and its reads answer what is held,
    /// never `reading`. A core released before it reads the stream whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<StreamSelection>,
    /// Optional sync priority tier (`high`, `normal`, `low`). Default is
    /// `normal`. A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<SyncPriority>,
    /// Whether this shared `blobs: true` stream carries authored model object payloads
    /// that transfer eagerly under `Sync models` and default `All` / `Download all`
    /// without a separate `Keep offline` click. Must only be set on non-device,
    /// project-scoped, non-`low` streams with `blobs: true`. Non-model attachment
    /// streams (e.g., field photos, work attachments) and `low`-priority derived
    /// artifacts omit this (`false`) and keep their on-demand / low-priority workflows.
    #[serde(default, skip_serializing_if = "is_false")]
    pub model_payloads: bool,
    /// Its changes wait for their files: a change that names a file for the first time is sent
    /// to the deployment only once that file is whole there, so no record of this stream ever
    /// names bytes the deployment lacks, and a save is one change the deployment judges with its
    /// content already in hand. Only with `blobs: true`. Without it a record goes first and its
    /// file after. A core released before it sends the record first.
    #[serde(default, skip_serializing_if = "is_false")]
    pub files_first: bool,
    /// Whether its writes are the backend contract's fenced moves: a document put is
    /// `{move, base, fields}`, where a save (`move` "save") puts each top-level member of
    /// `fields` in place of the row's own, and a delete or a restore marks the row's
    /// `metadata.is_deleted`, each only from the revision `base` names (the deployment judges
    /// that). The core hands every reader of such a stream the row its waiting moves make, laid in
    /// order over what was published, offline as online; the moves themselves travel as they were
    /// put. Only for a stream shared with the deployment, with no `index` (no member of a move says
    /// the row's). A core released before it hands readers each waiting move as it was put.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fenced: bool,
    /// Optional conflict compare/resolve commands for this stream, offered in
    /// the Sync centre whenever a change is set aside or a conflict is
    /// preserved so no data is ever lost. A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<ConflictHook>,
}

impl Stream {
    /// Whether it is held outside any project, for the deployment.
    pub fn deployments(&self) -> bool {
        self.scope.as_deref() == Some(DEPLOYMENT_SCOPE)
    }
}

/// Where a stream may be held: in each project, or for the deployment.
pub const SCOPES: &[&str] = &["project", DEPLOYMENT_SCOPE];

/// The scope of what is the software's own, outside any project.
pub const DEPLOYMENT_SCOPE: &str = "deployment";

/// The project identifier naming the deployment's own scope across the core and backend:
/// national data, feedback, and deployment-wide streams, never a person's governed project.
pub const DEPLOYMENT_PROJECT: &str = "_deployment";

/// One indexed member of a stream's documents: its name, where it is in a
/// document's value (a JSON Pointer; a token of digits names an array
/// item), and its kind, one of [`MEMBER_KINDS`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexMember {
    pub name: String,
    pub at: String,
    pub kind: String,
}

/// The kinds an indexed member may be.
pub const MEMBER_KINDS: &[&str] = &["text", "number", "boolean"];

/// The most members a stream may index.
pub const INDEX_LIMIT: usize = 16;

/// The most documents one page of a selection may hold.
pub const SELECTION_LIMIT: u64 = 1000;

/// What a command reads: a stream whole, by its id; a page of the documents
/// that meet some conditions; or how many there are of each value of one
/// member. A form an older core cannot read sets the command aside.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Read {
    Stream(String),
    Count(Counting),
    Select(Selection),
}

impl Read {
    /// The stream it reads.
    pub fn stream(&self) -> &str {
        match self {
            Read::Stream(stream) => stream,
            Read::Count(counting) => &counting.stream,
            Read::Select(selection) => &selection.stream,
        }
    }
}

impl From<&str> for Read {
    fn from(stream: &str) -> Self {
        Read::Stream(stream.to_owned())
    }
}

/// A page of a stream's documents: those that meet every condition, in
/// order, at most `limit`, continued through the command's `after`.
/// `limit_by` names an integer argument of the command that makes a page
/// smaller when it is given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub stream: String,
    #[serde(default, rename = "where", skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Order>,
    pub limit: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_by: Option<String>,
    /// Keep only documents for which this device holds at least one file (`blobs: true` stream).
    #[serde(default, skip_serializing_if = "is_false")]
    pub held_files: bool,
}

impl Selection {
    /// How many documents one page holds for these arguments: `limit`, or
    /// the argument `limit_by` names when it is given and smaller, and never
    /// fewer than one.
    pub fn page(&self, args: &Args) -> u64 {
        self.limit_by
            .as_ref()
            .and_then(|name| args.get(name))
            .and_then(Value::as_i64)
            .map_or(self.limit, |asked| {
                u64::try_from(asked.max(1)).unwrap_or(1).min(self.limit)
            })
    }
}

/// How many documents that meet every condition have each value of one
/// indexed member. A command may count one stream several ways, each under
/// its own `name`; what it counted is handed under that name, else under the
/// stream's id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counting {
    pub stream: String,
    #[serde(default, rename = "where", skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    pub count: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Grouped by a part of the member's value instead of the whole of it, one of
    /// [`COUNT_PER`]: `day`, a text timestamp's date (its first ten characters, `YYYY-MM-DD`),
    /// newest first and at most [`COUNT_DAYS`] days; a value that names no date is counted as
    /// without. A core released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per: Option<String>,
    /// Count only documents for which this device holds at least one file (`blobs: true` stream).
    #[serde(default, skip_serializing_if = "is_false")]
    pub held_files: bool,
}

/// What a count may be grouped by ([`Counting::per`]).
pub const COUNT_PER: &[&str] = &["day"];
/// The most days a count grouped by day answers: the newest ones.
pub const COUNT_DAYS: usize = 31;

impl Counting {
    /// What it counted is handed under: its name, else its stream's id.
    pub fn handed_as(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.stream)
    }
}

/// One condition on an indexed member, bound to an argument of the command
/// by exactly one of: `is` (equal to it), `from` (not below it), `to` (not
/// above it), `has` (a boolean: the member is there, or is not), or
/// `contains` (literal substring, ignoring ASCII case). A condition whose
/// argument was not given is dropped, as is one whose `unless` argument was given.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub member: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<String>,
    /// Reject this boolean value. An absent flag still matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_not: Option<bool>,
    /// A text equality against an empty string also matches a missing member.
    #[serde(default, skip_serializing_if = "is_false")]
    pub empty_matches_missing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has: Option<String>,
    /// Bound to a LIST argument: the member equal to any of its items. A
    /// condition whose list is empty holds for no document. A core released
    /// before it refuses the manifest.
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contains: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unless: Option<String>,
}

impl Condition {
    /// The argument it is bound to.
    pub fn argument(&self) -> Option<&str> {
        [
            &self.is,
            &self.from,
            &self.to,
            &self.has,
            &self.within,
            &self.contains,
        ]
        .into_iter()
        .flatten()
        .next()
        .map(String::as_str)
    }
}

/// The order of a selection: by one indexed member, then by key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub by: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub descending: bool,
}

/// The ribbon entries a plugin registers: tabs, groups inside tabs, and items
/// inside groups. Every item is a command. Entries sort by `order`, then id.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ribbon {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<RibbonTab>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<RibbonGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<RibbonItem>,
}

impl Ribbon {
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty() && self.groups.is_empty() && self.items.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RibbonTab {
    pub id: String,
    pub label: Text,
    pub order: i64,
    /// Listed only while this holds; without it, always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
    /// A contextual tab: listed after the durable tabs, and only while what
    /// keeps it is so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<TabContext>,
}

/// What makes a tab contextual: its hue, what keeps it on the ribbon, and
/// the view or the selected things it belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabContext {
    /// For a tab kept while a place is open: the view whose place it is,
    /// `<namespace>.<name>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// One of the design's hues ([`HUES`]).
    pub hue: String,
    pub on: ContextOn,
    /// For a tab kept by the selection: the kind of selected thing that
    /// keeps it, `<namespace>.<kind>`, as the plugin that selects it names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// With `of`: what such a thing must say of itself to keep the tab, each
    /// member equal to what the selected item's `facts` say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<Map<String, Value>>,
    /// For a tab kept by a document: a JSON pointer into the document to
    /// the text the tab's label is followed by, after " · ".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<String>,
    /// For a tab kept by a document: the invocation of a command of its own
    /// plugin that ends what keeps it (an editing session left). `view.ribbon`
    /// answers it as the tab's `close`, given the open project; what must be
    /// asked first, that command asks. A core released before it answers no
    /// `close` for the tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close: Option<Invocation>,
    /// The frame's region the tab works in, as an item's `needs` (one of
    /// [`ITEM_NEEDS`]): `main`, the map, for a tab of a tool that draws, edits
    /// or moves on it, such as an editing session's. `view.ribbon` answers it
    /// in the tab's `context`, and the frame shows that region under the tab
    /// in front, never the place the tab came over. A core released before it
    /// answers no `needs`, and the tab keeps the place it came over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
}

/// What keeps a contextual tab on the ribbon. A closed list: an older core
/// sets aside a tab kept by something it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextOn {
    /// The frame has its view open: a place, such as Projects.
    Opened,
    /// Something of its `of` is selected (core/docs/views.md, "What is selected brings its tools").
    Selected,
    /// The open project holds, on this device, a document of the stream its
    /// `of` names, such as a tool's session (core/docs/views.md, "A tab kept
    /// by a document").
    Document,
    /// Always there, as a durable tab is (as its `when` allows), and its
    /// place's tab all the same: pressing it opens its `view`, and while the
    /// place is open it is that place's tab (core/docs/views.md, "A durable
    /// tab that is its place's").
    Always,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RibbonGroup {
    pub id: String,
    /// The tab it sits in, which may belong to another plugin.
    pub tab: String,
    pub label: Text,
    pub order: i64,
    /// The area (an item of Design's Areas group) while whose choice alone
    /// the group is shown: in the Design tab, or in any other tab, which
    /// then shows Areas too with the areas its groups say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// A view lent to the group: the frame mounts that view's part on the
    /// group, its items drawn under it (a view of region `ribbon`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    /// In a place's tab: shown only while the place is open on a subject
    /// (its `with`) holding each of these members, equal, as a place opened
    /// on one of its views shows that view's groups. A core released before
    /// it shows the group always. In a tab a document keeps (`on:
    /// "document"`): shown only while that document holds each member, so a
    /// kind's own items sit in a shared tool's tab for its own session alone
    /// and the tab's plugin names nobody. A member written as a JSON pointer
    /// (beginning with '/', as `/owner/of`) is read at that place in the
    /// subject; any other is the subject's own member. At least one member,
    /// at most [`WITH_LIMIT`] bytes written as JSON. A core released before
    /// the document's reading never shows such a group in a document's tab:
    /// a plugin that places one there names that core in `needs.core`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Map<String, Value>>,
    /// The kind of thing its items act on, `<namespace>.<kind>` as the
    /// plugin that selects it names it, or `*` for any: in its own tab they
    /// act on the one its plugin holds current, and wherever such a thing
    /// is selected the group is answered again inside the tabs that
    /// selection keeps, its items acting on the selected one as a selection
    /// tab's items do. A core released before it shows the group in its
    /// own tab alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Its items are one list of choices (Show, a catalogue, scenarios): a
    /// row drawn short draws the group as one drop-down showing the lit
    /// item. A core released before it answers the group as any other.
    #[serde(default, skip_serializing_if = "is_false")]
    pub choices: bool,
    /// How long it stays in a row drawn short, 0 to 100 (50 when left out):
    /// the lowest folds first, into a drop-down holding its first item, or
    /// its lit one. A core released before it answers the group without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    /// Its own picture, a token name: the floating bar draws its menu as
    /// that picture alone, its label the tooltip and the name a screen
    /// reader says (a Settings menu as a gear). A core released before it
    /// draws the group's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glyph: Option<String>,
    /// Picture shown on a narrow floating bar (`< 900 px`) when the menu
    /// switches from words to its picture alone, and before it folds into `•••`.
    /// A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub small_glyph: Option<String>,
    /// Explicit opt-in for appearing in the shell's single floating bar.
    /// Groups without this field are never pulled into the floating bar from
    /// another contextual tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floating: Option<FloatingGroup>,
}

/// Where an opted-in ribbon group sits in the shell's single floating bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FloatingGroup {
    /// Quick-access controls placed at the left of the floating bar (e.g.
    /// settings or processing), strictly scoped to the active owner/view.
    Left,
    /// Contextual controls from an open view tab placed in the single floating
    /// bar while its owner matches the active edit session.
    Context,
    /// View-only controls from an open view tab placed in the single floating
    /// bar both while editing and while idle/read-only (no edit lease needed).
    View,
}

/// The most a group's `priority` says.
pub const PRIORITY_MOST: u8 = 100;

/// One ribbon item: a label, an icon token and what a click does, which is
/// an invocation of a command, a view for the frame to open, a thing's
/// details pane part to open, or a menu dropped under the item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RibbonItem {
    pub id: String,
    /// The group it sits in, which may belong to another plugin.
    pub group: String,
    pub label: Text,
    /// A token name; the screen maps it to a drawing.
    pub icon: String,
    pub order: i64,
    /// What it holds, one line in each of its languages: said under its label
    /// where the item is drawn as a row with room for it (an area in the
    /// drop-down of areas, "Transformers and LV & MV networks"), in its tip
    /// elsewhere. Its `state` may name beside the label what is open in it
    /// now (`active_label`). At most [`SUMMARY_LIMIT`] characters. A core
    /// released before it ignores it: the item is drawn with its label alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Text>,
    /// Optional section heading in each language when this group renders as a
    /// vertical menu (e.g. `Location` and `Settings` inside a gear menu). A
    /// core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invocation: Option<Invocation>,
    /// The id of a view for the frame to open, in place of an invocation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    /// Beside `opens` only: the subject the view is opened with, as a dock
    /// action's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Args>,
    /// A thing's details pane part to open directly in the Explorer, in place
    /// of an invocation or `opens`. `part` names one of [`THING_PANE_PARTS`];
    /// `of`, `id` and `name` may be declared statically or filled dynamically by
    /// the item's `state` command or `selected`. A core released before it
    /// ignores it and sets the item aside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<RibbonPane>,
    /// One of the design's hues ([`HUES`]), which tints its button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<String>,
    /// How large its button is drawn, one of [`ITEM_SIZES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// Listed only while this holds; without it, always a candidate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
    /// Asks the person for the command's arguments the invocation does not fix
    /// before invoking: view.ribbon then answers the item with `arguments`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ask: bool,
    /// Its place among the map's actions in the dock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock: Option<Docked>,
    /// The key that invokes it, as the design writes it (`Ctrl+S`, `Esc`,
    /// `?`, or two small letters with one space such as `a i`): `Ctrl+`,
    /// `Alt+` and `Shift+` in that order then one key, or two small ASCII
    /// letters separated by one space. The core answers which entry a press
    /// invokes now (`keys` in view.ribbon).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// A `read` command of the same plugin whose arguments are an optional
    /// `project` and, when it declares one, an optional `selection` (handed
    /// the open project's selected things, `[{layer, feature}` or `{of, id,
    /// facts?}]`, as `view.selection` answers them): `view.ribbon` runs it and draws the item as it
    /// answers, its `label`, `lit` and `greyed` (the reason), each in the
    /// call's language; or, for several items, `items: {<item id>: {…}}`.
    /// What it does not answer, a refusal included, leaves the item as
    /// declared. A core released before it draws the item as declared.
    /// When it also declares an optional `subject`, it is asked again for
    /// the copy of the item lent to a selection's tab (a group's `of`),
    /// handed the selected thing that copy acts on, and that answer is the
    /// copy's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Beside `invocation`, in a tab what is selected keeps: arguments taken
    /// from the first selected item that keeps the tab, each named with a
    /// JSON pointer into that item (`{"layer": "/facts/key"}`). `view.ribbon`
    /// answers the invocation with them filled and does not ask for them.
    /// Beside `opens`, the members of its `with` filled the same way
    /// (`{"args.transformer": "/facts/transformer"}`).
    /// Beside `menu`, the menu's invocation takes those its command declares
    /// the same way; while nothing selected gives it one it requires, the item
    /// is greyed with why, since a menu asks for nothing.
    /// A core released before it ignores it, and the item asks for them; one
    /// released before menus took it refuses it beside a menu alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<BTreeMap<String, String>>,
    /// With `selected`: the kind of selected thing its arguments come from,
    /// `<namespace>.<kind>` as the plugin that selects it names it. The
    /// item then takes them in any tab, from the first selected item of
    /// that kind, and asks for them while none is selected. A core
    /// released before it ignores it: the item takes them only in a tab
    /// the selection keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Drawn as its symbol alone: its label is not written beside it, and
    /// is said when the pointer rests on it and by a long press. A core
    /// released before it ignores it: the item is drawn with its label.
    #[serde(default, skip_serializing_if = "is_false")]
    pub icon_only: bool,
    /// Drawn in its group's panel under the group's ▾, not in the row: a
    /// further tool of the group. A core released before it draws the item
    /// in the row.
    #[serde(default, skip_serializing_if = "is_false")]
    pub more: bool,
    /// `true` beside `invocation`: what its command answers may name a view of a plugin and its
    /// subject, `{view, with}`, and the frame opens that view on it, as a kind's own Open does
    /// ([things](../../docs/things.md), `open`): an item whose act is another plugin's, asked
    /// within the call (the map's Edit tab offering the edited thing's own Process, whose owner
    /// opens its dialog). An answer that names no view is followed as any other. A core released
    /// before it ignores it, and the answer is followed as any other.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
    /// A short menu dropped under the item: the invocation of a `read`
    /// command of the same plugin, which answers `{entries: [{id, label,
    /// icon, on?, enabled?, reason?, invocation?, open?}]}` in the call's language:
    /// what the menu holds now, the chosen entries `on`, a greyed one with
    /// why, and what a press of each invokes (`open`, as an item's: its answer may name a view the
    /// frame opens). `view.ribbon` answers the
    /// item with it; a press of the item asks it and drops its entries
    /// under the item, and invokes nothing else. An item that says it may
    /// have no `invocation` and open no view; when it has one of the two,
    /// that is what a press does on a frame that drops no menu. A core
    /// released before it sets aside an item that has neither, and draws
    /// one that has as declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu: Option<Invocation>,
    /// For an item that asks first (`ask`): the invocation of a `read`
    /// command of the same plugin, given the item's fixed arguments (and the
    /// open project, as the item's own, and those of its `selected` that the
    /// read declares, as the selection fills them), answering `{values:
    /// {<argument>: value}}`: what the form holds before the person types
    /// (the present name or tags of the selected thing it edits), and may
    /// answer `choices: {<argument>: [string]}` beside it: the values a
    /// string argument is picked among in that form (a project's country
    /// among the deployment's), the present value among them; an argument
    /// it names none for is typed as before.
    /// `view.ribbon` answers the item with it; a frame asks it when the form
    /// opens. A core released before it opens the form empty, and one
    /// released before the selection's arguments hands the read none of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled: Option<Invocation>,
    /// Where it sits in a tab a document keeps (`on: "document"`), or in a place's tab: shown only
    /// while that document (or the place's subject) holds each of these members, equal, read as a
    /// group's `with` is, so a kind lends an item of its own into a shared tool's group (a map's
    /// editing session) for its own session alone, and the group's plugin names nobody. A member
    /// written as a JSON pointer (beginning with '/', as `/owner/of`) is read at that place; any
    /// other is the subject's own member. At least one member, at most [`WITH_LIMIT`] bytes written
    /// as JSON. A core released before it ignores it and shows the item as declared, its `state`
    /// greying it where it does not act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<Map<String, Value>>,
    /// The frame's region it works in, one of [`ITEM_NEEDS`]: `main`, the
    /// large area where the map is drawn, for a tool that draws, edits or
    /// moves on it. `view.ribbon` answers it as given, greyed with why
    /// while no view of that region is installed; pressed while a place
    /// covers that region, the frame shows the region first, then runs it.
    /// A core released before it answers the item as declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    /// Beside `opens` only: overrides how the opened page presents over the map,
    /// one of [`BESIDE_MODES`] (`dialog` or `dock`). A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
    /// Which section of a thing's menu this item belongs to, one of [`MENU_GROUPS`]
    /// (`do`, `holds`, `arranges`, `undoes`). Left out: `undoes` when its command is destructive,
    /// else `do`. A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_group: Option<String>,
    /// Whether this item applies only when one thing (`one`) or several things (`several`) are
    /// selected ([`FOR_SELECTED`]); omitted when it applies to both. In the other case the item
    /// is left out of both the selection tab and its menu. `{count}` in its label is replaced
    /// with the number selected. A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_selected: Option<String>,
    /// When this item appears in a thing's menu, one of [`MENU_WHEN`]: `possible` leaves it out
    /// of the menu while it is disabled/refused (while keeping it greyed in its ribbon tab).
    /// A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_when: Option<String>,
    /// Disallowed in manifests: menus carry no search field. Caught by `check_plugin_manifest`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<Value>,
}

/// The regions an item may say it works in (`needs`).
pub const ITEM_NEEDS: &[&str] = &["main"];

/// A thing's Explorer details pane target opened directly by a ribbon item
/// ([`RibbonItem::pane`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RibbonPane {
    /// One of [`THING_PANE_PARTS`] (such as `preview`, `properties`, `versions`).
    pub part: String,
    /// The declared thing kind (`<namespace>.<kind>`), declared statically or
    /// supplied dynamically by the item's `state` or `selected`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// The thing id, declared statically or supplied dynamically by `state` or
    /// `selected`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Optional display name for the pane header before the list resolves it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// This device knows the person: someone signed in here and has not signed out.
    SignedIn,
    /// This device knows nobody.
    SignedOut,
    /// This device knows the person, and their session has ended and cannot
    /// be renewed without them.
    SessionExpired,
    /// A project is open on this screen.
    ProjectOpen,
}

/// Everything a caller needs to find, call and understand one command.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommandDescriptor {
    pub id: String,
    /// One line, at most 120 characters in each language.
    pub summary: Text,
    /// What it is for and when to use it, at most 600 characters in each
    /// language.
    pub purpose: Text,
    pub arguments: Arguments,
    /// One line saying what `data` holds.
    pub output: String,
    pub effect: Effect,
    /// Removes or overwrites something that cannot be brought back. Declared,
    /// never derived.
    #[serde(default)]
    pub destructive: bool,
    pub confirmation: Confirmation,
    /// What a person is asked before a command that needs confirmation
    /// runs, in their language: its refusal `confirmation_required` carries
    /// it as `detail.question`. Only with `confirmation: required`. A core
    /// released before it ignores it and asks in its own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<Question>,
    /// Optional per-value confirmation questions picked by one string argument's
    /// value, falling back to `question` when the argument is absent or holds
    /// another value. Only with `confirmation: required`. A core released before
    /// it ignores it and asks `question` (or its own words).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_by: Option<QuestionBy>,
    pub authority: Authority,
    /// Every refusal the command itself can give.
    #[serde(default)]
    pub refusals: Vec<DeclaredRefusal>,
    /// Registry keys that must be active for the command to be ready.
    #[serde(default)]
    pub requires: Vec<String>,
    /// The command gives layers back, which the core keeps in its project.
    #[serde(default, skip_serializing_if = "is_false")]
    pub gives_layers: bool,
    /// Optional rule-version stamp (e.g. an ISO-8601 timestamp or token) for derived layers
    /// this command gives back. The core stamps it on each stored layer; when a newer plugin
    /// declares a different `rules` value on the same command, `layer.list` and `view.layers`
    /// flag previously made layers with `earlier_rules: true` and a localized `rules_notice`
    /// (C1 / H2). Older cores ignore this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<String>,
    /// What it reads of its own plugin's streams: a stream whole, a page of
    /// one, or a count.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<Read>,
    /// Names of plugin-level [`Manifest::read_sets`] whose reads this command includes before
    /// any inline [`Self::reads`]. Resolved by [`Self::effective_reads`] (and materialized onto
    /// `reads` when the runtime registers the manifest). A core released before it ignores this
    /// member.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_sets: Vec<String>,
    /// Of the streams it reads whole, those it can do without: where the
    /// deployment's plugin does not share one, the command is called with
    /// none of it instead of being refused `stream_unshared` (a deployment
    /// that says nothing of a plugin's defaults leaves the plugin its own).
    /// A core released before it refuses as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optional_reads: Vec<String>,
    /// Whole, read-only inputs a local calculation uses as last synced when
    /// complete and valid. Older cores still refresh them on the gesture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_reads: Vec<String>,
    /// The shared streams, of any plugin, that what it makes for a project
    /// (a print, a report, an export) must be level with: in a governed
    /// project, before its part is called, the core pulls what changed in
    /// each since this device last pulled it, as a sync of that stream does
    /// (one small ask when nothing changed). It runs on what is held
    /// whatever came of that, offline first; where a stream could not be
    /// brought level, or this device holds changes of it not yet sent, its
    /// answer says so in the person's words, naming the stream and since
    /// when it is held (`data.level`, and in `data.said`). Never a gamble
    /// said as fresh (rule 19). A stream the project does not share is
    /// left alone. A core released before it ignores the member and runs on
    /// what is held, as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub level: Vec<String>,
    /// The streams of its own plugin its answer may commit to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writes: Vec<String>,
    /// The command takes time: it answers at once that its work started,
    /// and the work runs behind the answers in pieces, seen in Processing.
    /// A piece that answers `more` (an invocation of the same command) is
    /// followed by that piece; the last piece's answer is the work's
    /// result. A core that does not know this member runs the command in
    /// one call, as before.
    #[serde(default, skip_serializing_if = "is_false")]
    pub work: bool,
    /// For a command that declares `work`: the argument whose value says
    /// what its item of work is about, shown beside what the command says
    /// (a city, a file, a model), so that several runs of one command read
    /// as different lines. A text, number, document, folder, or a list of
    /// texts or documents; without it, or where the call leaves that argument
    /// out, the item is about the plugin. A core that does not know this
    /// member says the plugin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// For a command that declares `work`: `true` when an item of it that
    /// ends well leaves no notification, as for work that follows a
    /// person's every change (a calculation behind an edit) and is no news
    /// to them. It is listed in Processing while it runs, and how it failed
    /// is still said. A core that does not know this member notifies each
    /// time.
    #[serde(default, skip_serializing_if = "is_false")]
    pub quiet: bool,
    /// `true` when the command's kernel may answer from what it worked
    /// out earlier from the documents and files it was handed, keyed by
    /// their digests, and answers byte for byte the same when it worked out
    /// nothing yet. A host may then keep the plugin's instance between such
    /// calls and drop it at any moment; nothing a person has not sent is
    /// ever kept there, it is handed in with each call. A core that does not
    /// know this member runs each call on a fresh instance, as before.
    #[serde(default, skip_serializing_if = "is_false")]
    pub memo: bool,
    /// The streams of a `memo` command whose documents are handed with
    /// their digest and without their value (`value` null, `by_digest`
    /// true), whichever way it reads them: whole, by a selection, or by a
    /// `document` argument. A part that kept nothing it worked out under a
    /// document's digest answers `needs: {documents: [{stream, key}]}` and
    /// is called again with those whole; one that kept it answers at once,
    /// and nothing of it was read or parsed. What is handed so does not
    /// count toward the size one call may be handed. A core released
    /// before it hands every document whole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_digest: Vec<String>,
    /// The commands, of any plugin, that its module may ask the door to
    /// invoke for it before it answers (`needs.invocations`), at most
    /// [`INVOKES_LIMIT`]: what a screen would otherwise have to run and
    /// hand back, so that one ask answers the same on every surface. None
    /// may change more than this command says it does (`effect`). A core
    /// released before it fails a call that asks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invokes: Vec<String>,
    /// `true` for the command of a plugin that lists the things other
    /// plugins keep: its module may ask the door to invoke the
    /// `list` and pane commands any installed plugin declares for its
    /// kinds ([`Manifest::things`]) without naming them in `invokes`, so
    /// that it never holds another plugin's names. A core released before
    /// it fails a call that asks.
    #[serde(default, skip_serializing_if = "is_false")]
    pub lists_things: bool,
    /// `true` for the command that holds the editing sessions of other plugins' things (the
    /// map's): its module may ask the door to invoke, in its asks and in its `then`, the commands
    /// any installed plugin declares for its kinds in [`Thing::edits`] without naming them in
    /// `invokes`, so that it never holds another plugin's names. Each is invoked as the same
    /// caller, with every check of the door; none may change more than its own command says it
    /// does. A core released before it fails a call that asks.
    #[serde(default, skip_serializing_if = "is_false")]
    pub edits_things: bool,
    /// `true` on a command whose own `effect` is `read`: its module may ask
    /// the door to invoke any active command whose effect is `read`, of any
    /// plugin, without naming it in `invokes` (an assistant that reads the
    /// catalogue and the commands a person may use). Each is invoked as
    /// the same caller, with every check the door makes for any caller;
    /// one whose effect is not `read` is a defect of the plugin
    /// (`part_failed`). What it invokes is kept in the command history
    /// under the surface `assistant`, but for the catalogue's own reads. A
    /// core released before it fails a call that asks for a command it does
    /// not name in `invokes`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub invokes_reads: bool,
}

impl CommandDescriptor {
    /// The effective reads of this command in order: the reads of each named set in
    /// [`Self::read_sets`] declared in `manifest.read_sets`, followed by inline [`Self::reads`].
    pub fn effective_reads<'a>(&'a self, manifest: &'a Manifest) -> Vec<&'a Read> {
        let mut out = Vec::with_capacity(self.reads.len());
        for name in &self.read_sets {
            if let Some(reads) = manifest.read_sets.get(name) {
                out.extend(reads.iter());
            }
        }
        out.extend(self.reads.iter());
        out
    }

    /// The descriptor as an answer shows it: every text in the words of one
    /// language, plain.
    pub fn told(&self, language: &str) -> Self {
        Self {
            summary: self.summary.told(language),
            purpose: self.purpose.told(language),
            arguments: self.arguments.told(language),
            refusals: self
                .refusals
                .iter()
                .map(|refusal| DeclaredRefusal {
                    when: refusal.when.told(language),
                    remedy: refusal.remedy.told(language),
                    ..refusal.clone()
                })
                .collect(),
            question: self
                .question
                .as_ref()
                .map(|question| question.told(language)),
            question_by: self.question_by.as_ref().map(|by| by.told(language)),
            ..self.clone()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Changes nothing.
    #[default]
    Read,
    /// Changes this device's store.
    WriteLocal,
    /// Changes the backend directly.
    WriteRemote,
}

/// The question a command that needs confirmation asks, each part one line:
/// its title ("Delete entry?"), what follows from it, and the words of the
/// two answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub title: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Text>,
    pub yes: Text,
    pub no: Text,
}

impl Question {
    /// The question in the words of one language.
    pub fn told(&self, language: &str) -> Self {
        Self {
            title: self.title.told(language),
            detail: self.detail.as_ref().map(|detail| detail.told(language)),
            yes: self.yes.told(language),
            no: self.no.told(language),
        }
    }
}

/// Per-value confirmation questions picked by one string argument's value,
/// falling back to [`CommandDescriptor::question`] when the argument is absent
/// or holds another value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionBy {
    pub argument: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cases: BTreeMap<String, Question>,
}

impl QuestionBy {
    /// Each case's question in the words of one language.
    pub fn told(&self, language: &str) -> Self {
        Self {
            argument: self.argument.clone(),
            cases: self
                .cases
                .iter()
                .map(|(value, question)| (value.clone(), question.told(language)))
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confirmation {
    #[default]
    None,
    Required,
}

/// A verb of the backend contract. There are no others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    Read,
    Write,
    Upload,
    Compute,
}

impl Verb {
    pub fn as_str(self) -> &'static str {
        match self {
            Verb::Read => "read",
            Verb::Write => "write",
            Verb::Upload => "upload",
            Verb::Compute => "compute",
        }
    }
}

impl FromStr for Verb {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "read" => Ok(Verb::Read),
            "write" => Ok(Verb::Write),
            "upload" => Ok(Verb::Upload),
            "compute" => Ok(Verb::Compute),
            other => Err(format!(
                "{other:?} is not a verb; the verbs are read, write, upload and compute"
            )),
        }
    }
}

/// Who may call a command. On the wire it is one string: `none`, `signed_in`,
/// `software:<part>:<verb>` or `project:<part>:<verb>`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Authority {
    #[default]
    None,
    SignedIn,
    Software {
        part: String,
        verb: Verb,
    },
    Project {
        part: String,
        verb: Verb,
    },
}

impl fmt::Display for Authority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Authority::None => f.write_str("none"),
            Authority::SignedIn => f.write_str("signed_in"),
            Authority::Software { part, verb } => write!(f, "software:{part}:{}", verb.as_str()),
            Authority::Project { part, verb } => write!(f, "project:{part}:{}", verb.as_str()),
        }
    }
}

impl FromStr for Authority {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut pieces = s.split(':');
        let authority = match (pieces.next(), pieces.next(), pieces.next(), pieces.next()) {
            (Some("none"), None, None, None) => Authority::None,
            (Some("signed_in"), None, None, None) => Authority::SignedIn,
            (Some("software"), Some(part), Some(verb), None) if !part.is_empty() => {
                Authority::Software {
                    part: part.to_owned(),
                    verb: verb.parse()?,
                }
            }
            (Some("project"), Some(part), Some(verb), None) if !part.is_empty() => {
                Authority::Project {
                    part: part.to_owned(),
                    verb: verb.parse()?,
                }
            }
            _ => {
                return Err(format!(
                    "{s:?} is not an authority; use none, signed_in, software:<part>:<verb> or project:<part>:<verb>"
                ));
            }
        };
        Ok(authority)
    }
}

impl TryFrom<String> for Authority {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<Authority> for String {
    fn from(value: Authority) -> Self {
        value.to_string()
    }
}

/// A refusal a command declares it can give.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclaredRefusal {
    /// `snake_case`, never reworded.
    pub code: String,
    pub class: Class,
    /// When the command gives it: the sentence a person reads.
    pub when: Text,
    /// What the caller does about it.
    pub remedy: Text,
    /// The command that settles it, when one does: a screen draws it as a press beside the sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<Settles>,
}

/// The command that settles a refusal, declared beside its remedy. The core hands it in the answer's
/// `next`, with each argument of the refused call that this command also takes, and its `label` in
/// `detail.settles`; a part that names a `next` itself for the refusal keeps its own. The screen
/// draws one press, and sends the refused press again once this command has ended well. Without a
/// `label` it is no press: a command that only reads what to choose from, for `ds` and an assistant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settles {
    pub command: String,
    /// Arguments of its own, over those the refused call gave.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub args: Args,
    /// The press in a person's words, both acts where the first press goes on after it: "Reconcile,
    /// then print". None for a command that settles nothing by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Text>,
}

/// The schema of `args`: a small subset of JSON Schema. Unknown members are
/// always refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arguments {
    #[serde(rename = "type")]
    pub kind: ObjectKind,
    #[serde(default)]
    pub properties: BTreeMap<String, Property>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    /// The names in the order a person should be asked them; without it,
    /// the required ones first, then the rest by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Vec<String>>,
}

impl Default for Arguments {
    fn default() -> Self {
        Self::none()
    }
}

impl Arguments {
    /// The schema as an answer shows it: every description in the words of
    /// one language, plain.
    pub fn told(&self, language: &str) -> Self {
        let mut told = self.clone();
        for property in told.properties.values_mut() {
            property.description = property.description.told(language);
            for label in property.choice_labels.values_mut() {
                *label = label.told(language);
            }
        }
        told
    }

    /// A command that takes no arguments.
    pub fn none() -> Self {
        Self {
            kind: ObjectKind::Object,
            properties: BTreeMap::new(),
            required: Vec::new(),
            order: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    Object,
}

/// One argument.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    #[serde(rename = "type")]
    pub kind: Kind,
    pub description: Text,
    /// This string names a project governed by the backend. A project made
    /// on this device grants no right over it, even if their ids coincide.
    /// A core that does not know this rule sets the command aside.
    #[serde(default, skip_serializing_if = "is_false")]
    pub governed: bool,
    /// For a `string`: the only values allowed.
    #[serde(rename = "enum", default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<String>>,
    /// For an `array`: the type of each item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Item>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    /// For an argument that is not required: when it is left out, the core
    /// fills it, before the documents are read, from a document of one of
    /// its own plugin's streams in the call's project (what a person
    /// picked, kept on the device): the value at `at` of the document
    /// `key` of `stream`. It stays left out when there is no such document
    /// or the value there is not of the argument's kind. A core released
    /// before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_from: Option<FilledFrom>,
    /// For an `object` argument that is not required and has no default: when it is left out,
    /// the core fills it with its own layer panel of the open project (what `view.layers`
    /// answers), so a part that draws a panel of its own from the core's is never handed it
    /// through a screen, every refresh carrying every layer twice. A core released before it
    /// refuses the manifest.
    #[serde(default, skip_serializing_if = "is_false")]
    pub layer_panel: bool,
    /// A host asks for it without showing it, and the core never puts its
    /// value in an answer, a refusal or a `next`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub secret: bool,
    /// For a `document`, or an `array` of them: the stream of the plugin's
    /// own each is a key of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<String>,
    /// For a `document`, or an `array` of them, of `model.heads`: the model
    /// kind (`<namespace>.<name>`) the argument takes. A chooser offers only
    /// live models of that kind, and the core refuses an existing model of
    /// another kind before the part runs. Left out on a plugin that declares
    /// one model kind, a chooser offers only that kind; left out on a plugin
    /// that declares several model kinds, a chooser offers none rather than
    /// mixing kinds; left out where no model kind is declared, all live
    /// models are offered.
    #[serde(rename = "kind", default, skip_serializing_if = "Option::is_none")]
    pub model_kind: Option<String>,
    /// For a `document`, or an `array` of them: the name of a `string`
    /// argument of the same command whose value is the project its keys are
    /// read in, instead of the command's own. The person must be able to
    /// read there; the documents are handed read-only, in `documents` under
    /// `<stream>@<argument>`, and the command's changes stay in its own
    /// project. A core released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// For a `file`: the part is handed the file's bytes too, as `base64`
    /// in its entry of `files`, within the 16 MiB one call may be handed.
    /// For a `document`: the part is handed the bytes of each file the
    /// document's `blobs` names by a digest and this device holds, as
    /// `files.<argument>.<n>` where `n` is that file's place in the handed
    /// document's `blobs`, all of them within 16 MiB; a file not held is
    /// not handed, and its entry there says so. A core released before it
    /// refuses the manifest.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bytes: bool,
    /// For a `document` that says `bytes`: the files it names that this
    /// device lacks are fetched before the part is called, as `file.get`
    /// fetches one, so the part is handed them all; where one cannot be
    /// fetched the command is refused as `file.get` is, and the part is not
    /// called. In a command declared `work` the fetch is part of its first
    /// piece. A core released before it ignores the member, and hands what
    /// the device holds.
    ///
    /// For a `document` of a stream its share gives by key (`get`): that
    /// document is fetched from the deployment, fresh, before the part is
    /// called (one ask for each call), kept, and handed; `held.<stream>`
    /// says `complete: true` and when it was kept. Where it cannot be
    /// fetched now, what the device holds of it is handed with `complete:
    /// false` and when that was kept; with nothing held the command is
    /// refused `document_not_fetched`.
    ///
    /// For a `file`, or an `array` of them, given as a file held by its place (`{stream, key,
    /// file}`): a file this device lacks is fetched first, as `file.get` fetches it, then handed
    /// as the argument asks; where it cannot be fetched the command is refused as `file.get` is.
    /// A core released before it refuses the manifest's command (door contract 1.4.178).
    #[serde(default, skip_serializing_if = "is_false")]
    pub fetch: bool,
    /// For a `document`, or an `array` of them, of `model.heads` that says `fetch`: the command
    /// takes each model it names onto this device, so its answer kept records the head it was
    /// handed (fresh, or held when it could not be fetched) as the save this device now holds of
    /// that model (`model.held`), which `model.list` says beside the project's head. A command
    /// that only reads a model does not say it. A core released before it refuses the manifest's
    /// command.
    #[serde(default, skip_serializing_if = "is_false")]
    pub takes: bool,
    /// For a `document`, or an `array` of them: the key each given value names, `{}` standing for
    /// the value (`"{}/example.sheet"`: given `m1`, the document `m1/example.sheet`). The core forms
    /// it before anything is read, and the part is handed the formed key; what a person typed is
    /// what the command history keeps. A core released before it refuses the manifest's command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// For a `document`, or an `array` of them, that says `bytes`: only the files whose `member`
    /// is one of these are fetched (with `fetch`) and handed, as `files.<argument>.<n>`, `n` the
    /// file's place in the document's `blobs`; none named, every file. A core released before it
    /// refuses the manifest's command.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
    /// For a `file`: the part is handed only the file's first `head` bytes
    /// (1 to 65,536), as `head` in its entry of `files`, read where the file
    /// is; nothing of it is kept on the device, unless `keep`. A core
    /// released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<u32>,
    /// For a `file`, or an `array` of them: what kinds of file it takes, as
    /// a page's file input says it: 1 to 32 of `.ext` (a name's ending) and
    /// media types (`image/png`, `image/*`), comma-separated. A chooser
    /// offers those alone, and the core refuses another before the part is
    /// called (`invalid_arguments`): a file fits by its name's ending, or by
    /// the media type its reading says. A core released before it refuses
    /// the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept: Option<String>,
    /// For a `file` with a `head`: the file is kept on the device as any
    /// `file` argument is (its `digest` given) and its start is handed too,
    /// within the size a kept file may have. A core released before it
    /// refuses the manifest.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep: bool,
    /// For a `layer`, or an array of them: it may also name a tiles layer of
    /// a shared project that this device holds whole (`layer.hold` brought
    /// it), which is then handed in the call's `tiles` under the argument's
    /// name, not in `layers`; the part reads its archive with
    /// `needs.file_parts` on the digest it is given. A core released before
    /// it refuses the manifest.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tiles: bool,
    /// For a `layer`: the part may answer changes to that layer's features
    /// by id (`edits` in its answer), which the core keeps in the layer. A
    /// core released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "is_false")]
    pub edits: bool,
    /// For a `layer`, or an array of them, of a command that declares
    /// `memo`: the layer is handed with its digest and without its data
    /// (`geojson` null). A part that kept nothing it worked out under that
    /// digest answers `needs: {layers: [<argument>]}` and is called again
    /// with the data of those; one that kept it answers at once, and the
    /// core has read nothing. A core released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "is_false")]
    pub by_digest: bool,
    /// A person's name for it, which a form shows (at most 40 characters);
    /// the `description` stays what the command line and an assistant
    /// read. Without it a form shows the description. A core released
    /// before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Text>,
    /// `false` for an argument the core, the selection or the command line
    /// fills (a new record's chosen id, a revision read, a task given by
    /// the picked one): no form asks for it. It may still be given. A core
    /// released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<bool>,
    /// For a `string` that says `enum`, or an `array` whose items do: what
    /// a form shows for each value, in each language; a value with none is
    /// shown as its own word made readable. A form's words only: the value
    /// given and checked stays the `enum`'s. A core released before it
    /// refuses the manifest.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub choice_labels: BTreeMap<String, Text>,
    /// For a `string` that says `enum`: the `string` argument without an enum of the same command
    /// it is drawn beside, at that field's end, as what ends what is typed there (a file name's
    /// ending chosen beside its name). A form's drawing only: each value is given as its own
    /// argument. A core released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
    /// For a `document`, or an array of documents or of strings (people, by
    /// their addresses): one of the plugin's own `read`
    /// commands that answers what a form offers for it, `{choices: [{value,
    /// label, detail?}]}`, each `value` a document's key (or the word given) and `label` and
    /// `detail` words a person reads, in the call's language. The core asks
    /// it, with the open project when it takes one, when a form is drawn, so
    /// the plugin decides which records are offered (the current ones) and
    /// how each is named (a folder by its path); the frame draws them and
    /// decides nothing. A command that refuses or fails offers none, and the
    /// key is typed. Without it, a form offers the stream's documents as
    /// before. A core released before it refuses the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices_from: Option<String>,
    /// For a `string`: what the text is. `date`: a day, `YYYY-MM-DD`, which
    /// a form asks with a date field and the core refuses otherwise
    /// (`invalid_arguments`). A core released before it refuses the
    /// manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<Format>,
}

/// What a `string` argument's text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// A day, `YYYY-MM-DD`.
    Date,
}

impl Format {
    /// Whether `text` is written as this format says.
    pub fn fits(self, text: &str) -> bool {
        match self {
            Format::Date => is_day(text),
        }
    }
}

/// `YYYY-MM-DD`, a day the calendar has.
fn is_day(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10
        || !bytes.iter().enumerate().all(|(at, byte)| {
            matches!(at, 4 | 7) == (*byte == b'-') && (matches!(at, 4 | 7) || byte.is_ascii_digit())
        })
    {
        return false;
    }
    let number = |range: std::ops::Range<usize>| text[range].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (number(0..4), number(5..7), number(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

impl Property {
    /// A form asks for it (it does not say `asked: false`).
    pub fn asked(&self) -> bool {
        self.asked != Some(false)
    }

    /// It names layers of the command's project: a `layer`, or an `array`
    /// of them.
    pub fn names_layers(&self) -> bool {
        self.kind == Kind::Layer
            || (self.kind == Kind::Array
                && self
                    .items
                    .as_ref()
                    .is_some_and(|item| item.kind == ItemKind::Layer))
    }

    /// It names documents of its `stream` by key: a `document`, or an
    /// `array` of them.
    /// The kinds of file `accept` names, each as written and lowercase;
    /// none when it says nothing, or anything that is not one.
    pub fn accepted(&self) -> Option<Vec<String>> {
        let accept = self.accept.as_deref()?;
        let tokens: Vec<String> = accept
            .split(',')
            .map(|token| token.trim().to_ascii_lowercase())
            .collect();
        let fits = |token: &String| {
            let plain = |part: &str, star: bool| {
                !part.is_empty()
                    && part.len() <= 64
                    && (part.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-' | b'_')
                    }) || (star && part == "*"))
            };
            match token.strip_prefix('.') {
                Some(ending) => plain(ending, false) && ending.len() <= 16,
                None => token
                    .split_once('/')
                    .is_some_and(|(kind, sub)| plain(kind, false) && plain(sub, true)),
            }
        };
        (!tokens.is_empty() && tokens.len() <= 32 && tokens.iter().all(fits)).then_some(tokens)
    }

    /// Whether a file, by its name (or path, or address) and the media
    /// type its reading says when one does, is of a kind `accept` names.
    /// Every file is, where `accept` says nothing.
    pub fn takes_file(&self, name: &str, media_type: Option<&str>) -> bool {
        let Some(tokens) = self.accepted() else {
            return true;
        };
        let last = name
            .split(['?', '#'])
            .next()
            .unwrap_or(name)
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(name)
            .to_ascii_lowercase();
        let media = media_type.map(|media| {
            media
                .split(';')
                .next()
                .unwrap_or(media)
                .trim()
                .to_ascii_lowercase()
        });
        tokens.iter().any(|token| match token.strip_prefix('.') {
            Some(_) => last.ends_with(token.as_str()),
            None => media
                .as_deref()
                .is_some_and(|media| match token.strip_suffix("/*") {
                    Some(kind) => media.split('/').next() == Some(kind),
                    None => media == token,
                }),
        })
    }

    pub fn names_documents(&self) -> bool {
        self.kind == Kind::Document
            || (self.kind == Kind::Array
                && self
                    .items
                    .as_ref()
                    .is_some_and(|item| item.kind == ItemKind::Document))
    }

    /// It names files: a `file`, or an `array` of them.
    pub fn names_files(&self) -> bool {
        self.kind == Kind::File
            || (self.kind == Kind::Array
                && self
                    .items
                    .as_ref()
                    .is_some_and(|item| item.kind == ItemKind::File))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    String,
    Integer,
    Number,
    Boolean,
    Array,
    /// A layer's id in the command's project; the part receives its data.
    Layer,
    /// A file the person names, as a string: a path or an https address where
    /// the host has files, a file the person picks on a page. A screen asks
    /// for it with its file picker. For a plugin's command the core reads the
    /// file, keeps its bytes on the device and hands the part its entry in
    /// `files`; the argument itself still carries the text given.
    File,
    /// A folder the person names, as a string: a path on the device where the
    /// host reads folders. For a plugin's command the core lists what is in
    /// it, every file under it with its place, size and last change, and
    /// reads none of their bytes; it hands the part that listing in
    /// `folders`. The part names each file it wants in a `file` argument of a
    /// next call (`<folder>/<path>`), which the core then reads as any file.
    Folder,
    /// A document's key in the stream the property names; the part is
    /// handed that one document, or told there is none.
    Document,
    /// Any JSON object, which the command itself checks: the core checks only
    /// that it is an object.
    Object,
}

/// The type of each item of an `array` argument.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    #[serde(rename = "type")]
    pub kind: ItemKind,
    #[serde(rename = "enum", default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    String,
    Integer,
    Number,
    Boolean,
    /// Any JSON object, which the command itself checks.
    Object,
    /// A document's key in the stream the property names: the part is
    /// handed each of them, or told there is none, as for a `document`.
    Document,
    /// A layer's id in the command's project: the part is handed each
    /// one's data, as for a `layer`, at most 16. A core released before it
    /// refuses the manifest.
    Layer,
    /// A file, as for a `file`: each is kept on the device and handed in
    /// `files` under `<argument>.<n>`, in the order given, at most 16. A
    /// core released before it refuses the manifest.
    File,
}

/// The refusals the core gives before or around any command. No command may
/// declare one of these codes.
pub mod codes {
    use super::Class;

    pub const UNKNOWN_COMMAND: &str = "unknown_command";
    pub const COMMAND_WAITING: &str = "command_waiting";
    pub const COMMAND_CONFLICTED: &str = "command_conflicted";
    pub const INVALID_ARGUMENTS: &str = "invalid_arguments";
    pub const SIGNED_OUT: &str = "signed_out";
    pub const RIGHT_MISSING: &str = "right_missing";
    pub const CONFIRMATION_REQUIRED: &str = "confirmation_required";
    pub const UNDECLARED_REFUSAL: &str = "undeclared_refusal";
    pub const RIGHTS_UNKNOWN: &str = "rights_unknown";
    pub const PART_FAILED: &str = "part_failed";
    pub const STORE_UNAVAILABLE: &str = "store_unavailable";
    pub const DOCUMENTS_TOO_LARGE: &str = "documents_too_large";
    pub const CHANGED_UNDERNEATH: &str = "changed_underneath";
    pub const STREAM_UNSHARED: &str = "stream_unshared";
    pub const STREAM_READ_ONLY: &str = "stream_read_only";
    pub const STREAM_NOT_PULLED: &str = "stream_not_pulled";
    pub const LANGUAGE_UNKNOWN: &str = "language_unknown";
    pub const FILE_UNREACHABLE: &str = "file_unreachable";
    pub const FILE_TOO_LARGE: &str = "file_too_large";
    /// A `file` argument named a reference dataset the call's project is not given.
    pub const REFERENCE_UNKNOWN: &str = "reference_unknown";
    /// A `file` argument named a reference dataset this device does not hold (`object.hold`).
    pub const REFERENCE_NOT_HELD: &str = "reference_not_held";
    /// A document a person asked for, of a stream given by key, that the
    /// device does not hold and could not fetch now.
    pub const DOCUMENT_NOT_FETCHED: &str = "document_not_fetched";
    /// A plugin that invokes any reading command and speaks to an address
    /// off this machine asked to send to it, and the person has not said
    /// yes to that here (`plugin.consent`).
    pub const CONSENT_REQUIRED: &str = "consent_required";
    /// A governed project is held read-only on this device: its installation was blocked, the
    /// person's right to the software withdrawn, or the device not answered past its offline
    /// bound (`account.standing`). Nothing in it is synced, written or computed through the
    /// deployment; everything stays readable and nothing is deleted.
    pub const GOVERNED_READ_ONLY: &str = "governed_read_only";
    /// A plugin on this device is older than this screen and its command or arguments changed;
    /// the fitting version is brought at once so the screen and plugin run from one release.
    pub const PLUGIN_VERSION_MISMATCH: &str = "plugin_version_mismatch";

    /// Each core refusal code and its class.
    pub const CORE: &[(&str, Class)] = &[
        (UNKNOWN_COMMAND, Class::InvalidInput),
        (COMMAND_WAITING, Class::Unavailable),
        (COMMAND_CONFLICTED, Class::Unavailable),
        (INVALID_ARGUMENTS, Class::InvalidInput),
        (SIGNED_OUT, Class::Unauthorized),
        (RIGHT_MISSING, Class::Unauthorized),
        (CONFIRMATION_REQUIRED, Class::InvalidInput),
        (UNDECLARED_REFUSAL, Class::Internal),
        (RIGHTS_UNKNOWN, Class::Unavailable),
        (PART_FAILED, Class::Internal),
        (STORE_UNAVAILABLE, Class::Unavailable),
        (DOCUMENTS_TOO_LARGE, Class::Failed),
        (CHANGED_UNDERNEATH, Class::Conflict),
        (STREAM_UNSHARED, Class::Unavailable),
        (STREAM_READ_ONLY, Class::Conflict),
        (STREAM_NOT_PULLED, Class::Unavailable),
        (LANGUAGE_UNKNOWN, Class::InvalidInput),
        (FILE_UNREACHABLE, Class::Unavailable),
        (REFERENCE_UNKNOWN, Class::InvalidInput),
        (REFERENCE_NOT_HELD, Class::Unavailable),
        (FILE_TOO_LARGE, Class::InvalidInput),
        (DOCUMENT_NOT_FETCHED, Class::Unavailable),
        (CONSENT_REQUIRED, Class::Unauthorized),
        (GOVERNED_READ_ONLY, Class::Unauthorized),
        (PLUGIN_VERSION_MISMATCH, Class::Unavailable),
    ];
}

/// The namespace, and the name, of the one part that speaks to a backend by the published
/// contract (the crate `ds-core-gateway`, which a host gives its core). It is reserved: no
/// plugin's file may take it, so what it is handed (the session, web requests to the backend)
/// goes to nothing else.
pub const GATEWAY: &str = "gateway";
/// Its command that sends one file of any stream through the backend's calls: a share names it
/// as its `blob_put` in place of a command of its plugin's own.
pub const GATEWAY_PUT: &str = "gateway.put";
/// Its command that fetches one file of any stream at an address the backend signs: a share
/// names it as its `blob_get`.
pub const GATEWAY_GET: &str = "gateway.get";

/// Its command that answers a pull of any stream, and of the streams asked with it, in one ask of
/// the backend: a share names it as its `pull`.
pub const GATEWAY_PULL: &str = "gateway.pull";
/// Its command that publishes one commit of any stream as one transaction of the backend: a share
/// names it as its `publish`.
pub const GATEWAY_PUBLISH: &str = "gateway.publish";
/// Its command that reads one document of any stream by its key: a share names it as its `get`.
pub const GATEWAY_DOCUMENT: &str = "gateway.document";
/// Its command that takes or lets go the one lock of one document: a share names it as its `lock`.
pub const GATEWAY_LOCK: &str = "gateway.lock";
/// Its command that asks, in one ask of the backend, which of a project's streams changed since the
/// cursor this device holds of each (the backend's `streams.changes`): the core asks it before a
/// project's streams are read, and reads only those that changed.
pub const GATEWAY_CHANGES: &str = "gateway.changes";
/// Its command that asks the backend to sign, in one ask, the addresses of a page of files of one
/// stream, and reads none of them: the core asks it before it reads several files together.
pub const GATEWAY_SIGN: &str = "gateway.sign";
/// Its command that atomically moves one entry (and its live attachment pointer, without a second
/// upload) between two scopes (`streams.move`): called by `document.move`.
pub const GATEWAY_MOVE: &str = "gateway.move";

/// Whether a command is one of that part's.
pub fn is_gateway_command(command: &str) -> bool {
    command
        .strip_prefix(GATEWAY)
        .is_some_and(|rest| rest.starts_with('.'))
}

/// Where an argument left out is filled from: a JSON pointer `at` into the
/// document `key` of `stream`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilledFrom {
    pub stream: String,
    pub key: String,
    pub at: String,
}

/// A boxed future, so that parts can be held behind `dyn`.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Lets a part invoke another command through the door, with every check the
/// door makes for any caller.
pub trait Invoker {
    fn invoke<'a>(&'a self, invocation: Invocation) -> BoxFuture<'a, Envelope>;
}

/// One call as a part receives it: the command id and validated arguments,
/// with defaults filled in.
pub struct Call<'a> {
    pub command: &'a str,
    pub args: &'a Args,
    pub door: &'a dyn Invoker,
    /// The data of each layer argument, by argument name.
    pub layers: &'a BTreeMap<String, LayerIn>,
    /// Each held tiles layer a `layer` argument that says `tiles` named, by
    /// argument name (`<argument>.<n>` in an array).
    pub tiles: &'a BTreeMap<String, TilesIn>,
    /// Each `file` argument it was given, by argument name, as the core
    /// kept it on the device.
    pub files: &'a BTreeMap<String, FileIn>,
    /// Each `folder` argument it was given, by argument name, as the core
    /// listed it.
    pub folders: &'a BTreeMap<String, FolderIn>,
    /// For the deployment's plugin: the answers to the web requests it
    /// needed, every one so far, in order.
    pub http: &'a [HttpAnswered],
    /// The bytes of files it asked for in its last answer, in order.
    pub file_parts: &'a [FilePartIn],
    /// The ranges of tile archives it asked for in its last answer, in order.
    pub layer_ranges: &'a [LayerRangeIn],
    /// The ranges of public files it asked for in its last answer, in order.
    pub public_ranges: &'a [PublicRangeIn],
    /// What its last answer kept beside asking for them.
    pub kept: Option<&'a Value>,
    /// The files it asked to be brought (`Needs::bring`), each as it came, in the order asked.
    pub brought: &'a [BroughtIn],
    /// For the deployment's plugin: the signed-in person, when there is one.
    pub session: Option<&'a SessionIn>,
    /// For the deployment's plugin alone: this device's installation id, one
    /// random string the core makes the first time it is needed and keeps in
    /// its store. No other plugin is handed it, and the core sends it nowhere.
    pub installation: Option<&'a str>,
    /// For its renewing command: what its sign-in gave to renew with.
    pub renew: Option<&'a str>,
    /// The documents of the streams it reads and of its `document` arguments.
    pub documents: &'a DocumentsIn,
    /// The time as the host gives it, in Unix seconds, and a fresh random
    /// string: a part has neither of its own. Both hold for every round of
    /// one invocation.
    pub now: u64,
    pub nonce: &'a str,
    /// The language this call is answered in. A part that puts a word into
    /// its answer takes it from its own texts in this language.
    pub language: &'a str,
    /// The languages the call's project holds, the first its own (see
    /// [`ModuleCall::project_languages`]).
    pub project_languages: &'a [String],
    /// For the deployment's plugin's pull command, when the core pulls a
    /// stream it shares: which stream, and from which cursor.
    pub pull: Option<&'a PullIn>,
    /// For each selection it reads: how many match, and whether more are
    /// left than the page it is handed.
    pub selected: &'a BTreeMap<String, SelectedIn>,
    /// For each count it reads: what was counted.
    pub counted: &'a BTreeMap<String, CountedIn>,
    /// For each stream of a governed project it reads that its deployment
    /// shares: whether this device holds it whole yet. A stream that is not
    /// there is whole: a project made here, a stream held on the device.
    pub held: &'a BTreeMap<String, StreamHeld>,
    /// For its publish command, when the core publishes a pending commit of
    /// a stream it shares.
    pub publish: Option<&'a PublishIn>,
    /// For a share's settle command, when a publishing run of its stream
    /// ended.
    pub settle: Option<&'a SettleIn>,
    /// For a share's upload command, when the core sends one file of a
    /// stream it shares.
    pub blob_put: Option<&'a BlobPutIn>,
    /// For a share's receipt command, when an upload of one of its stream's
    /// files was answered.
    pub receipt: Option<&'a ReceiptIn>,
    /// For a share's download command, when a person asked for one file of
    /// a stream it shares that this device does not hold.
    pub blob_get: Option<&'a BlobGetIn>,
    /// For a share's get command, when a person asked for one document of
    /// a stream it gives by key.
    pub get: Option<&'a GetIn>,
    /// For a share's lock command, when a person takes or lets go a document's lock.
    pub lock: Option<&'a LockIn>,
    /// Who is asking, when this device knows a person.
    pub person: Option<&'a Person>,
    /// For a command that takes a `project`: what the person holds there on
    /// the plugin's own parts and on `*`, as the held statement says; every
    /// verb on `*` in a project made on this device. The core has already
    /// checked the command's authority; a part whose rules are finer
    /// decides from these.
    pub rights: Option<&'a Rights>,
    /// The call's `project` is a project made on this device: no backend
    /// stands behind it. A core released before it never says so.
    pub local: bool,
}

/// The code that answers a plugin's commands. A part is a thin adapter: it
/// turns `args` into its engine's call and the engine's result into data.
pub trait Part {
    fn call<'a>(&'a self, call: Call<'a>) -> BoxFuture<'a, Answer>;
}
