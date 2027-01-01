//! A call as a part is handed it, and the answer it gives: the whole of what crosses between them.
//!
//! **A member added here changes nothing in what is already written.** Every type ends in `dot_dot`, a
//! member nobody gives, so outside the door a value and a pattern end in `..`:
//!
//! ```
//! use ds_core_door::{MadeFile, PutOp, Reply, Value};
//! PutOp { base: Some(Value::Null), ..PutOp::new("key", Value::Null) };
//! MadeFile { base64: "AA==".into(), ..Default::default() };
//! let Reply { commit, .. } = Reply::data(Value::Null);
//! ```
//!
//! and one that names every member does not compile, today or the day a member is added:
//!
//! ```compile_fail
//! use ds_core_door::{PutOp, Value};
//! PutOp { key: "key".into(), value: Value::Null, base: None };
//! ```
//!
//! `#[non_exhaustive]` would refuse the first of these too. What a part writes most has a `new`. On the wire a
//! new member is optional, and what a reader does not know it leaves alone (core/docs/door-promise.md; the
//! frozen calls of `tools/frozen` hold it).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Args, ENGLISH, Text};

/// One call of one command.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invocation {
    pub command: String,
    #[serde(default)]
    pub args: Args,
    #[serde(default, skip_serializing_if = "is_false")]
    pub confirm: bool,
    /// The language this one answer is asked in, when it is not to be the
    /// language in force. It holds for this answer only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

pub(crate) fn is_false(value: &bool) -> bool {
    !*value
}

impl Invocation {
    pub fn new(command: impl Into<String>, args: Args) -> Self {
        Self {
            command: command.into(),
            args,
            ..Self::default()
        }
    }
}

fn english() -> String {
    ENGLISH.to_owned()
}

/// The one answer of every call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Envelope {
    Ok {
        /// The language the words of this answer are in.
        #[serde(default = "english")]
        language: String,
        /// The id as it was asked.
        command: String,
        data: Value,
        /// Present only when the answer continues: the invocation that
        /// fetches the rest.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        more: Option<Invocation>,
        #[serde(skip)]
        #[doc(hidden)]
        dot_dot: (),
    },
    Error {
        /// The language the words of this refusal are in.
        #[serde(default = "english")]
        language: String,
        /// The id as it was asked.
        command: String,
        error: ErrorBody,
        #[serde(skip)]
        #[doc(hidden)]
        dot_dot: (),
    },
}

impl Envelope {
    /// An answer; [`Envelope::said_in`] says the language its words are in.
    pub fn ok(command: impl Into<String>, data: Value) -> Self {
        Envelope::Ok {
            language: String::new(),
            command: command.into(),
            data,
            more: None,
            dot_dot: (),
        }
    }

    /// A refusal; [`Envelope::said_in`] says the language its words are in.
    pub fn error(command: impl Into<String>, error: ErrorBody) -> Self {
        Envelope::Error {
            language: String::new(),
            command: command.into(),
            error,
            dot_dot: (),
        }
    }

    /// The same answer, with the invocation that fetches the rest.
    pub fn going_on(mut self, rest: Option<Invocation>) -> Self {
        if let Envelope::Ok { more, .. } = &mut self {
            *more = rest;
        }
        self
    }

    pub fn command(&self) -> &str {
        match self {
            Envelope::Ok { command, .. } | Envelope::Error { command, .. } => command,
        }
    }

    /// The language the words of this answer are in.
    pub fn language(&self) -> &str {
        match self {
            Envelope::Ok { language, .. } | Envelope::Error { language, .. } => language,
        }
    }

    /// The same answer, said to be in this language.
    pub fn said_in(mut self, said: &str) -> Self {
        match &mut self {
            Envelope::Ok { language, .. } | Envelope::Error { language, .. } => {
                *language = said.to_owned();
            }
        }
        self
    }

    /// The process exit code a CLI gives for this answer.
    pub fn exit_code(&self) -> i32 {
        match self {
            Envelope::Ok { .. } => 0,
            Envelope::Error { error, .. } => error.class.exit_code(),
        }
    }
}

/// What went wrong, why, and what to do.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub class: Class,
    pub code: String,
    /// One sentence, with no secret and no stack trace.
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remedy: Option<String>,
    /// Invocations that would help.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<Invocation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The class of a refusal.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// A defect in the product.
    #[default]
    Internal,
    /// The call itself is wrong.
    InvalidInput,
    /// Something needed is not here now.
    Unavailable,
    /// The caller is not signed in or lacks a right.
    Unauthorized,
    /// The state changed under the call, or does not allow it.
    Conflict,
    /// The work was tried on these inputs and did not succeed.
    Failed,
}

impl Class {
    pub fn exit_code(self) -> i32 {
        match self {
            Class::Internal => 1,
            Class::InvalidInput => 2,
            Class::Unavailable => 3,
            Class::Unauthorized => 4,
            Class::Conflict => 5,
            Class::Failed => 6,
        }
    }
}

/// Whose share of a layer an appended piece is (`Reply::layers_append_by`): a feature
/// property (1 to 64 characters, none a control character) and its value, a text or a number.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AppendBy {
    pub field: String,
    pub value: Value,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl AppendBy {
    pub fn new(field: impl Into<String>, value: Value) -> Self {
        Self {
            field: field.into(),
            value,
            ..Self::default()
        }
    }
}

/// A successful answer from a part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub data: Value,
    /// The invocation that fetches the rest, when the answer continues.
    pub more: Option<Invocation>,
    /// New layers for the core to keep in the call's project.
    pub layers: Vec<LayerOut>,
    /// Key prefixes, each 1 to 200 characters: every layer the command's
    /// namespace gave the project under a key starting with one of them, and
    /// that `layers` does not give again, is taken away with this answer. A
    /// core released before it ignores them and keeps those layers.
    pub layers_replace: Vec<String>,
    /// Keys, each one a layer of `layers` gives: that layer's features are added after those the
    /// layer its namespace gave the project under the key holds, a feature whose id it holds
    /// already taking that one's place, so a thing read in pages is kept as one layer and a page
    /// given again never doubles. With nothing held under the key it is kept as given. A core
    /// released before it ignores them, and each page replaces the one before.
    pub layers_append: Vec<String>,
    /// By the key of a piece of `layers_append`, the field and value whose WHOLE share of the
    /// layer that piece is: every feature the layer holds whose `properties[field]` equals
    /// `value` goes before the piece is added, so a feature that value no longer has leaves with its
    /// next piece and an empty piece empties its share (one model's features in a layer that
    /// holds every model's). A key that is not appended to is `part_failed`. A core released
    /// before it ignores them and only adds the piece.
    pub layers_append_by: BTreeMap<String, AppendBy>,
    /// Optional localized display names by layer `key` (`{key: {"en": "...", "fr": "..."}}`).
    /// When present, `layer.list` and `view.layers` answer each layer's `name` in the caller's
    /// active language without redrawing (D4). Older cores ignore it.
    pub layer_names: BTreeMap<String, BTreeMap<String, String>>,
    /// Changes to the features of the layers it was handed, by the name of
    /// a layer argument that `edits`, kept with everything else of the
    /// answer or not at all.
    pub edits: BTreeMap<String, FeatureEdits>,
    /// Web requests the deployment's plugin needs made before it can answer;
    /// it is called again with their answers. `data` is then ignored.
    pub needs: Option<Needs>,
    /// From the deployment's plugin's sign-in or renewing command: the
    /// session the core keeps.
    pub session: Option<SessionOut>,
    /// Changes to the documents of the streams its command writes, kept by
    /// the core all together or not at all.
    pub commit: Vec<CommitOp>,
    /// From the deployment's plugin's pull command, when the call carried
    /// `pull`: what changed in the stream. `data` is then ignored.
    pub pulled: Option<Pulled>,
    /// From the deployment's plugin's publish command, when the call
    /// carried `publish`: the commit is published. `data` is then ignored.
    pub published: Option<Published>,
    /// From the deployment's plugin's upload command, when the call carried
    /// `blob_put`: the deployment holds the file. `data` is then ignored.
    pub uploaded: Option<Uploaded>,
    /// From the deployment's plugin's upload command, when the call carried
    /// `blob_put` with its `transfer`: the upload goes on from what the
    /// storage holds. `data` is then ignored.
    pub uploading: Option<Uploading>,
    /// Files the part made, at most 16 and 64 MiB together: each is kept
    /// under its SHA-256 while the answer is kept, so a document the answer
    /// commits may name it in its `blobs`; one no document names is not
    /// kept. A core released before it ignores them, and then refuses the
    /// commit that names a file it does not hold.
    pub made: Vec<MadeFile>,
    /// One of `made` kept as the held copy of a tile layer of the call's
    /// project, an area of it: said held with its area, read with no
    /// connection as a held archive is. A core released before it ignores it.
    pub holds: Option<HoldsOut>,
    /// Notifications it raises for the person, kept with the answer: at
    /// most 8. A core released before it raises none.
    pub notify: Vec<NoticeOut>,
    /// Commands the core invokes for it once this answer's commits and made files are kept, at
    /// most [`THEN_LIMIT`](crate::THEN_LIMIT), in order: each one its command lists in `invokes`, changing no more
    /// than its command declares, as the same caller with the call's project. Each answer comes
    /// back in this answer's `data.then`; the first refused becomes this command's answer. So a
    /// kind's own save keeps its made content in its own stream and hands it, by its place, to
    /// `model.save` in the same gesture. A plugin compiled with it needs a core of 1.4.167.
    pub then: Vec<Invocation>,
    /// Why this answer's commits remove what they remove, at most [`REMOVAL_REASON_BYTES`](crate::REMOVAL_REASON_BYTES)
    /// bytes: one reason for all its removals, kept with each waiting commit that removes
    /// something and sent on each of its delete operations (the backend contract's delete
    /// `reason`); never on a put. Blank or absent is none, and the removal goes as before.
    pub removal_reason: Option<String>,
    /// From the deployment's plugin's download command, when the call
    /// carried `blob_get`: this device holds the file. `data` is then
    /// ignored.
    pub downloaded: Option<Downloaded>,
    /// Files it hands the core to send, at most 64 with its `made` files: each named, by a put the
    /// answer then commits, in the `blobs` of its document (a stream its command writes, holding
    /// files), with its class; the core keeps it in the upload list until the project holds it, and
    /// sends it by the one attachment path, going on after any cut. The part keeps no state of the
    /// sending. A core released before it ignores them.
    pub upload: Vec<UploadOut>,
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The classes a file handed to be sent may have, in the order they go: a model's content, a file,
/// then an artifact another device can make again.
pub const UPLOAD_CLASSES: [&str; 3] = ["model", "file", "artifact"];

/// One file a part hands the core to send (`Reply::upload`): the attachment's document (its
/// stream and key) and the file's name there, the file (the bytes it made, standard base64, or one
/// this device holds, by its digest: one of the two), what it is, and its class
/// ([`UPLOAD_CLASSES`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadOut {
    pub stream: String,
    pub key: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    #[serde(default)]
    pub media_type: String,
    pub class: String,
    /// Additional metadata for this name, kept in the document's file entry.
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub metadata: serde_json::Map<String, Value>,
    /// One earlier upload of the same document that must finish before this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// The revision of an already published document, when only the
    /// attachment changes. Its document must not be put in this answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A file a part made, handed with its answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeFile {
    /// The bytes, standard base64 with padding.
    pub base64: String,
    /// What they are, such as `application/pdf`.
    pub media_type: String,
    /// The file's name, where it has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl MadeFile {
    pub fn new(
        base64: impl Into<String>,
        media_type: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            base64: base64.into(),
            media_type: media_type.into(),
            name: name.into(),
            ..Self::default()
        }
    }
}

/// What a pull asks of the deployment's plugin: the stream, and the cursor
/// its last answer gave, or none the first time.
///
/// The cursor is what this device holds of the stream, as the plugin wrote it:
/// a plugin whose route can tell that its head is the one the cursor names asks
/// the route with it, and answers no ops and the same cursor when nothing
/// changed (rule 19: a device asks again only for what changed). A pull that
/// brings a stream level for a command (`level`) is such a pull.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullIn {
    pub stream: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// Ask the backend to copy the source in full.
    #[serde(default, skip_serializing_if = "is_false")]
    pub force_sync: bool,
    /// Ask the backend to return the full page from its mirror.
    #[serde(default, skip_serializing_if = "is_false")]
    pub force_refresh: bool,
    /// The only stream selected by an explicit forced run. It may be a member
    /// of a custom pull led by another stream, and stays selected on later pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force_target: Option<String>,
    /// The current backend copy, while its work continues without a device page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_cursor: Option<String>,
    /// The other streams this call is to answer too, of those its share
    /// names in `also`: each with the cursor its last answer gave, or none
    /// the first time. Only those whose plugin is on the device, that the
    /// deployment has not refused this person for good and that no other
    /// run is working; the answer gives every one of them in `pulled.also`,
    /// and no other.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub also: BTreeMap<String, PullAlso>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One more stream a pull is to answer: where it stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullAlso {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// For a stream read under a selection ([`Stream::selection`]): the selection, as the
    /// plugin keeps it, which the answer is to be bounded by.
    #[serde(rename = "where", default, skip_serializing_if = "Option::is_none")]
    pub where_: Option<Value>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The source's confirmation accompanying a mirror read or a copy-only receipt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullMirror {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub held: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub synced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_cursor: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The answer to a pull: the documents that changed since the cursor, at
/// most 1,000 operations and 16 MiB, and the cursor to ask from next.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pulled {
    #[serde(default)]
    pub ops: Vec<PulledOp>,
    pub cursor: String,
    #[serde(flatten, default)]
    pub mirror: PullMirror,
    /// There is more: the core calls again with the cursor given here.
    #[serde(default, skip_serializing_if = "is_false")]
    pub more: bool,
    /// The cursor the call carried was no longer good and this answer starts
    /// from nothing: what the device held is replaced.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reset: bool,
    /// What changed in each other stream the call named in `pull.also`:
    /// every one of them, and no other. Each is kept with its own cursor,
    /// all of them with this answer or none, but one the deployment refused
    /// (`refused`); `more` is the whole answer's. Each may hold as much as
    /// one answer may.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub also: BTreeMap<String, PulledAlso>,
    /// The page handed as an export in place of `ops` (the data map's bulk answer): the core
    /// fetches its files, checks each by its size and its storage's checksum, and keeps their
    /// operations in bounded batches, the cursor moved with the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export: Option<PulledExport>,
    /// The deployment would not answer the stream this call is for (the
    /// person may not read it there, or it keeps none such): nothing of it
    /// is kept, it is that stream's refusal as a refused pull's would be,
    /// and the streams in `also` are kept all the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<ErrorBody>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What changed in one more stream a pull answered.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PulledAlso {
    #[serde(default)]
    pub ops: Vec<PulledOp>,
    pub cursor: String,
    #[serde(flatten, default)]
    pub mirror: PullMirror,
    /// As `Pulled::reset`, for this stream alone.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reset: bool,
    /// As `Pulled::export`, for this stream alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export: Option<PulledExport>,
    /// The deployment would not answer this stream (the person may not
    /// read it there, or it keeps none such): nothing of it is kept, and
    /// it is that stream's refusal as its own pull's would be. The others
    /// are kept all the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<ErrorBody>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A page a backend hands as files instead of inline operations (the data map's read placement):
/// `media_type` `application/x-ndjson`, and its files in order, read as one UTF-8 sequence of
/// one operation a line, the same operations an inline page holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PulledExport {
    pub media_type: String,
    pub files: Vec<ExportFile>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One file of an export: its signed address, its exact size in bytes, the checksum its storage
/// states for it (the Brain never carries or hashes these bytes), and how long the address holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportFile {
    pub url: String,
    pub size: u64,
    pub checksum: StorageChecksum,
    #[serde(default)]
    pub seconds: u64,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A checksum as a storage states it: its algorithm (`crc32c`) and its value as the storage
/// writes it (standard base64 of the four big-endian bytes, for `crc32c`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageChecksum {
    pub algorithm: String,
    pub value: String,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a publish asks of the deployment's plugin: one pending commit of a
/// stream it shares, and each document the commit touches as the deployment
/// last published it, or `null` where it holds none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PublishIn {
    pub stream: String,
    pub commit: CommitIn,
    #[serde(default)]
    pub published: BTreeMap<String, Option<DocumentIn>>,
    /// The keys the deployment gave, since this commit was made, to
    /// documents this device had made under keys of its own, in any stream
    /// of the project: `{<stream>: {<the device's key>: <the deployment's
    /// key>}}`. The commit's own keys already follow them; what a value in
    /// it says of such a key is the plugin's to translate.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rekeyed: BTreeMap<String, BTreeMap<String, String>>,
    /// The token of the lease this device holds on a document the commit writes, as the backend
    /// gave it when the lock was taken: a save that keeps the lease names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_token: Option<String>,
    /// The backend's discovery lists the word `stands`: the write may ask a refusal to say what
    /// stands there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stands: bool,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A commit as it is published: its id, which makes a publish repeatable,
/// and its operations in order, `{put: {key, value, base?}}` or
/// `{delete: {key, base?}}`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommitIn {
    pub id: String,
    #[serde(default)]
    pub ops: Vec<PulledOp>,
    /// Why the commit removes what it removes ([`Reply::removal_reason`]), for each of its delete
    /// operations; never for a put.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The answer to a publish: the documents the commit touched as the
/// deployment now holds them, which become the published ones. Without
/// `ops`, the commit's own operations do.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Published {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ops: Option<Vec<PulledOp>>,
    /// The keys the deployment gave documents this commit put, where it
    /// keeps a document under a key of its own: `{<the commit's key>: <the
    /// deployment's key>}`. `ops` then name the deployment's keys. The
    /// core holds each document under that key from then on, with its
    /// files and what waits behind it, and still understands the commit's.
    /// A core that does not know it refuses such an answer, since its
    /// `ops` name keys the commit does not touch.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rekeyed: BTreeMap<String, String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a share's receipt command is handed: what an upload's answer said
/// the deployment now holds, for one document of the stream, as it came.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReceiptIn {
    pub stream: String,
    pub key: String,
    #[serde(default)]
    pub ops: Vec<PulledOp>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a settle is told: the stream whose publishing run ended.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettleIn {
    pub stream: String,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What an upload asks of the deployment's plugin: one file of one document
/// of a stream it shares, once the commit that named it first is published.
/// `blob` is the document's own entry for the file in its `blobs` (`digest`,
/// `size`, `media_type`, and `name` and `role` where it gives them);
/// `published` the document as the deployment last published it, or `null`
/// where it holds none. The plugin asks for the web request that carries
/// the bytes with `body_blob`, and answers `uploaded`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlobPutIn {
    pub stream: String,
    pub key: String,
    pub blob: Value,
    #[serde(default)]
    pub published: Option<DocumentIn>,
    /// Where the file's upload stands, for a plugin that sends it in parts
    /// and goes on from where it stopped. A core released before it hands
    /// none, and the plugin then sends the file in one request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<Transfer>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// Where the upload of one file stands, as its plugin is handed it at each
/// call: `kept` is what the plugin last asked to be kept (null at first),
/// `sent` how many bytes the storage said it holds, `confirmed` whether it
/// said so in this run, and `part` the bytes the core offers to send now,
/// absent until the storage has said what it holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Transfer {
    #[serde(default)]
    pub kept: Value,
    #[serde(default)]
    pub sent: u64,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<FilePart>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// Some bytes of a file: from `from`, up to and not including `to`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilePart {
    pub from: u64,
    pub to: u64,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The answer to an upload that goes on: `kept` is whatever the storage's
/// way of resuming needs carried to the next call (a session's address),
/// which the core keeps with the waiting file and never reads; `sent` is how
/// many bytes the storage itself said it holds; `align` the multiple of
/// bytes a part that is not the file's last must be.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Uploading {
    #[serde(default)]
    pub kept: Value,
    #[serde(default)]
    pub sent: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<u64>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a download asks of the deployment's plugin: one file a document of
/// a stream it shares names, which this device does not hold. `blob` is the
/// document's own entry for the file in its `blobs`: its `digest`, or the
/// deployment's `ref` where it has none, with `size`, `media_type` and
/// `name` where it gives them. The plugin asks for the web request that
/// answers the bytes with `save_blob`, and answers `downloaded`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlobGetIn {
    pub stream: String,
    pub key: String,
    pub blob: Value,
    /// The address the core already holds for this file, as an earlier call's
    /// `downloaded.addresses` gave it for this document and file. A plugin
    /// handed one reads the file there at once and asks for no address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed: Option<Value>,
    /// Further files of the same stream the core is about to ask for, at
    /// most 49, each with its document's key and its own entry: a plugin
    /// whose backend gives the addresses of several files in one ask asks
    /// for theirs with this file's, and answers them in
    /// `downloaded.addresses`. A plugin that does not is asked for each in
    /// its turn, as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<BlobAlso>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// Another file the core is about to ask for, beside the one a download is
/// called for ([`BlobGetIn::also`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlobAlso {
    pub key: String,
    pub blob: Value,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// Where another file is read, answered beside a download
/// ([`Downloaded::addresses`]): the document's key, the file as the call
/// named it (its `digest`, or the deployment's `ref`), and the address in
/// the plugin's own form, which the core hands back as it is in that
/// file's own call ([`BlobGetIn::signed`]) and never opens, logs or keeps
/// outside memory. `seconds` is how long it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobAddress {
    pub key: String,
    pub file: String,
    pub signed: Value,
    pub seconds: u64,
    /// The signed length, when the deployment knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a share's `get` command is called with: the one document of the
/// stream a person asked for, by its key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetIn {
    pub stream: String,
    pub key: String,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a share's lock command is asked: take (`take: true`) or let go the lock of one document,
/// with a reason to take over another's, and the revision the person looked at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockIn {
    pub stream: String,
    pub key: String,
    pub take: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take_over: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_revision: Option<String>,
    /// What the document is, where it says (its member `kind`): a backend that keeps things of
    /// several plugins in one stream judges the right by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// What the holder does under the lock, said on a take: `editing` (in a live edit session) or
    /// `unsaved` (left Edit with unsaved work). None keeps what the lock holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// On a web request of a download: its answer's body is the file, which
/// the host keeps on the device instead of handing it to the part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveBlob {
    /// The SHA-256 the bytes must have, where the document names the file
    /// by one; a body that is not those bytes is not kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// The most bytes to keep; a longer body is refused and nothing is kept.
    pub limit: u64,
    /// The address answers byte ranges: where the device keeps files beside
    /// its store, the core asks for the file a part at a time, keeps what
    /// arrived when a fetch stops and goes on after it, and `limit` then
    /// bounds the whole file and not one request. A core released before
    /// this member reads the file in one request.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ranged: bool,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A file kept from a web request's answer: what the part is handed in
/// place of the body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub digest: String,
    pub size: u64,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The answer to a download: this device holds the file, under that
/// SHA-256, which is the one a request of this call saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Downloaded {
    pub digest: String,
    /// Where the other files the call named are read ([`BlobGetIn::also`]),
    /// for those the backend gave an address for in the same ask.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<BlobAddress>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The answer to an upload: the deployment holds the file. `ops`, the
/// documents the upload touched as the deployment now holds them (where it
/// recorded where the file is), become the published ones; without them,
/// nothing else changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Uploaded {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ops: Option<Vec<PulledOp>>,
    /// From a share's receipt command only: the operations for the plugin's
    /// other streams, by stream, as their pull would give them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub also: BTreeMap<String, Vec<PulledOp>>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One document a pull says changed: `{put: {key, value}}` or
/// `{delete: {key}}`. A `base` means nothing here and is not read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PulledOp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub put: Option<PutOp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete: Option<DeleteOp>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl PulledOp {
    /// The document under `key`, as the deployment has it now.
    pub fn put(key: impl Into<String>, value: Value) -> Self {
        Self {
            put: Some(PutOp::new(key, value)),
            ..Self::default()
        }
    }

    /// The document under `key`, gone from the deployment.
    pub fn delete(key: impl Into<String>) -> Self {
        Self {
            delete: Some(DeleteOp::new(key)),
            ..Self::default()
        }
    }
}

/// A document as a part is handed it: its value and the sha256 of the
/// core's bytes of it, which a change copies into `base`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DocumentIn {
    pub value: Value,
    pub sha256: String,
    /// In a stream declared `blobs: true`: each file its value's `blobs`
    /// names by a digest, as this device holds it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blobs: Vec<HeldBlob>,
    /// In a governed project: what this device changed in it and the
    /// deployment has not taken yet, `{state: "waiting"}` (to be sent) or
    /// `{state: "not_sent", reason}` (the deployment refused it, or it rests
    /// on what changed there: it stays as made until it is sent again or
    /// dropped). Absent when the document is as the deployment has it. A
    /// core released before it says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<Value>,
    /// True when the value was withheld (`value` is null): the command
    /// declares `memo` and names this document's stream in `by_digest`.
    /// The part asks for it in `needs.documents` when it kept nothing under
    /// `sha256`. A core released before it writes none and hands the value.
    #[serde(default, skip_serializing_if = "is_false")]
    pub by_digest: bool,
    /// The core's own, never written to a part: the bytes of a value it
    /// withheld, for the round that asks for it.
    #[serde(skip)]
    pub raw: Option<std::sync::Arc<Vec<u8>>>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A document a part asks for whole, after it was handed by its digest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentNeed {
    pub stream: String,
    pub key: String,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl DocumentNeed {
    pub fn new(stream: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            stream: stream.into(),
            key: key.into(),
            ..Self::default()
        }
    }
}

/// A file a command was given, as the core kept it on the device: what a
/// part names in a document's `blobs` to attach it, and with `bytes: true`
/// on its argument the bytes themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileIn {
    /// The SHA-256 of the bytes, lowercase hex, as the store keys them.
    pub digest: String,
    pub size: u64,
    /// What the host or the address said they are, else
    /// `application/octet-stream`.
    pub media_type: String,
    /// The file's own name, the last part of its path or address.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The bytes, standard base64 with padding, only for an argument that
    /// declares `bytes: true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
    /// For an argument that declares `head`: its first bytes, standard
    /// base64 with padding; `size` is then the whole file's, and `digest` is
    /// empty, since the rest was never read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A folder a command was given, as the core listed it on the device: the
/// path given, every file under it (hidden ones left out) by its place in
/// it, and whether the listing was cut at its bound.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderIn {
    /// The folder as it was given.
    pub root: String,
    /// The files under it, by their place in it (`/` between names), in
    /// the order of their places.
    pub entries: Vec<FolderEntry>,
    /// The listing stopped at its bound: more files are under it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One file under a folder a command was given.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderEntry {
    /// Its place under the folder, names joined by `/`.
    pub path: String,
    pub size: u64,
    /// Its last change, in Unix seconds, when the host knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<u64>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// How much of a shared stream of a governed project this device holds, as
/// a call that reads it is told: so that "none" is never said of what is
/// still coming.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamHeld {
    /// Whether a reading of the stream ran to its end on this device: what
    /// is held is then all of it as the deployment last gave it. While
    /// false, what the call is handed may be a part, or nothing yet.
    pub complete: bool,
    /// When an answer of the deployment was last kept, Unix seconds; none
    /// when nothing of it was ever kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulled_at: Option<u64>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One file a handed document names, as this device holds it: whether its
/// bytes are on this device, and where it stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldBlob {
    /// The SHA-256 of the bytes: the one the document names, or for a file
    /// it names by the deployment's `ref` alone the one this device learnt
    /// when it fetched it, and empty until then.
    pub digest: String,
    pub held: bool,
    /// `kept` (on this device only, in what is never sent), `waiting` (made here, not yet
    /// uploaded), `sending`, `failed` (the deployment refused it), `held` (here and at the
    /// deployment), `fetching`, `absent` (at the deployment only). A part reads any other value
    /// as `absent`.
    pub state: String,
    /// The deployment's handle, for a file the document names by it alone.
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The documents handed to a part, by stream and key; a key a `document`
/// argument names that the stream does not hold is `None`.
pub type DocumentsIn = BTreeMap<String, BTreeMap<String, Option<DocumentIn>>>;

/// One change an answer makes: `{stream, put: {key, value, base?}}` or
/// `{stream, delete: {key, base?}}`. A `base` of `null` means there was no
/// document; a string is the sha256 the part was handed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommitOp {
    pub stream: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub put: Option<PutOp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete: Option<DeleteOp>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl CommitOp {
    /// A stream alone: its `put` or its `delete` is given beside it.
    pub fn new(stream: impl Into<String>) -> Self {
        Self {
            stream: stream.into(),
            ..Self::default()
        }
    }

    /// A document kept under `key`. It says nothing of what was there: [`over`](Self::over) does.
    pub fn put(stream: impl Into<String>, key: impl Into<String>, value: Value) -> Self {
        Self {
            put: Some(PutOp::new(key, value)),
            ..Self::new(stream)
        }
    }

    /// The document under `key` taken away. It says nothing of what was there: [`over`](Self::over) does.
    pub fn delete(stream: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            delete: Some(DeleteOp::new(key)),
            ..Self::new(stream)
        }
    }

    /// The same change, made over the document as the part was handed it: its sha256, or `null` for
    /// "there was none". A part that knows of neither gives none.
    pub fn over(mut self, base: impl Into<Option<Value>>) -> Self {
        let base = base.into();
        match (&mut self.put, &mut self.delete) {
            (Some(put), _) => put.base = base,
            (None, Some(delete)) => delete.base = base,
            (None, None) => {}
        }
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PutOp {
    pub key: String,
    pub value: Value,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub base: Option<Value>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl PutOp {
    pub fn new(key: impl Into<String>, value: Value) -> Self {
        Self {
            key: key.into(),
            value,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DeleteOp {
    pub key: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub base: Option<Value>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl DeleteOp {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            ..Self::default()
        }
    }
}

/// A member that is there is read as there, even when it is `null`: a
/// `base` of `null` says "there was none", which is not no base at all.
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// The person this device knows, as any part is handed them: who is asking,
/// never their token.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub subject: String,
    pub email: String,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a person holds in a call's project, as a part is handed it: the
/// verbs by part, for the parts of the plugin's own namespaces and `*`.
pub type Rights = BTreeMap<String, Vec<String>>;

/// The signed-in person, as the deployment's plugin is handed them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionIn {
    pub subject: String,
    pub email: String,
    pub token: String,
    /// The address of the backend the session is for: the one value a device knows of where a
    /// project is kept. A core released before it hands none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub backend: String,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A session the deployment's plugin gives: who signed in, the token the
/// backend accepts and when it ends, and what renews it, which is the
/// plugin's own and handed back to its renewing command.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionOut {
    pub subject: String,
    pub email: String,
    pub token: String,
    /// Unix seconds.
    pub expires: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renew: Option<String>,
    /// What the identity system calls the person, where it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The language the account itself keeps, as a tag such as `fr`, where
    /// the deployment knows one. It is in force on this device until the
    /// person chooses one here. A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The theme the account itself keeps (`light`, `dark` or `system`), where
    /// the deployment knows one. A core released before it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a part asks the core to do before it answers: web requests, for the
/// deployment's plugin; the data of layers it was handed by digest alone; or
/// parts of files it was handed. Never two of them in one answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needs {
    #[serde(default)]
    pub http: Vec<HttpNeed>,
    /// The layer arguments, as the call names them (`<argument>`, or
    /// `<argument>.<n>` in an array), whose data it needs: each was handed
    /// by its digest in this call and is handed whole in the next. A core
    /// released before it reads none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<String>,
    /// The documents, by stream and key, whose value it needs: each was
    /// handed by its digest in this call (`by_digest` true) and is handed
    /// whole from the next round on. A core released before it reads none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<DocumentNeed>,
    /// Bytes of files the call was handed (a `file` argument's, a file a
    /// handed document names in `blobs`), read where the device keeps them:
    /// the next round is handed `file_parts`, this round's only, in the
    /// order asked. A core released before it fails the call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_parts: Vec<FilePartNeed>,
    /// Bytes of tile archives the call's project lists, by the layer's id,
    /// fetched by range from where its deployment keeps them, whether this
    /// device holds them or not (a part that keeps only an area of one): the
    /// next round is handed `layer_ranges`, this round's only, in the order
    /// asked, with `kept`; at most 8 ranges and 16 MiB an answer. The core
    /// knows no tile format. A core released before it fails the call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer_ranges: Vec<LayerRangeNeed>,
    /// Bytes of public files on the web, each under a place its manifest
    /// declares (`reads_from`), fetched by range with nothing sent but the
    /// request: the next round is handed `public_ranges`, this round's
    /// only, in the order asked, with `kept`; the limits of
    /// `layer_ranges`. The core knows no file format. A core released
    /// before it fails the call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub public_ranges: Vec<PublicRangeNeed>,
    /// From a module: commands its command declares (`invokes`), invoked
    /// through the door as the same caller, each with the arguments given
    /// and the call's project where the command takes one and none is
    /// given. The next round is handed `invoked`: every answer so far, in
    /// order, each the envelope any caller receives (a command not on this
    /// device answers `unknown_command`, one that asks first
    /// `confirmation_required`). A core released before it fails the call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invocations: Vec<InvocationNeed>,
    /// Files documents of the call's project name that the part needs on this device before it
    /// can answer, at most [`BRING_LIMIT`](crate::BRING_LIMIT): the core brings them inside the same call (the
    /// addresses of many in one ask of the backend, several read from the storage at once, each
    /// file once, one already here not brought again) and calls the part again, in the same call,
    /// with `brought`: one entry each, in the order asked. One round of them in a call; asked
    /// with anything else in one answer, or a second time, it is `part_failed`. A person's press
    /// waits on them and never behind what comes down by itself. A core released before it fails
    /// the call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bring: Vec<BringNeed>,
    /// Also hand the successfully brought files' bytes, for files named by
    /// the documents already handed to this call. Bounded as file inputs.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bring_bytes: bool,
    /// Beside `file_parts`: the part's own note of where it stands, at most
    /// 64 KiB of JSON, handed back as `kept` in the next round, since a part
    /// keeps nothing between rounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<Value>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One command a module asks the door to invoke for it: the module's own
/// name for the ask, by which the answer is handed back, the command and
/// its arguments.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvocationNeed {
    pub key: String,
    pub command: String,
    #[serde(default)]
    pub args: Args,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl InvocationNeed {
    pub fn new(key: impl Into<String>, command: impl Into<String>, args: Args) -> Self {
        Self {
            key: key.into(),
            command: command.into(),
            args,
            ..Self::default()
        }
    }
}

/// One file a part asks to be brought to the device: the document of the call's project that
/// names it (its stream and key) and the file as that document names it (its `digest`, or the
/// deployment's `ref` for a file named by that alone).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BringNeed {
    pub stream: String,
    pub key: String,
    pub file: String,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl BringNeed {
    pub fn new(stream: impl Into<String>, key: impl Into<String>, file: impl Into<String>) -> Self {
        Self {
            stream: stream.into(),
            key: key.into(),
            file: file.into(),
            ..Self::default()
        }
    }
}

/// What came of one file a part asked to be brought: whether it is on the device now and, where
/// it is not, why (`{code, message}`), for the part to say in its own words.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BroughtIn {
    pub stream: String,
    pub key: String,
    pub file: String,
    pub held: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Value>,
    /// The verified local file, with bytes when the bring asked for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<FileIn>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The answer to one invocation a module asked for: the ask's key and the
/// envelope as any caller receives it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InvokedIn {
    pub key: String,
    pub envelope: Value,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl InvokedIn {
    pub fn new(key: impl Into<String>, envelope: Value) -> Self {
        Self {
            key: key.into(),
            envelope,
            ..Self::default()
        }
    }
}

/// Some bytes of a file, as a part asks for them: `length` bytes from
/// `from`, fewer only at the file's end.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilePartNeed {
    pub digest: String,
    pub from: u64,
    pub length: u64,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl FilePartNeed {
    pub fn new(digest: impl Into<String>, from: u64, length: u64) -> Self {
        Self {
            digest: digest.into(),
            from,
            length,
            ..Self::default()
        }
    }
}

/// Some bytes of a file, as a part is handed them: standard base64 with
/// padding, or why there are none (the file is no longer on this device).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilePartIn {
    pub digest: String,
    pub from: u64,
    #[serde(default)]
    pub base64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One range of a tile archive the call's project lists, by its layer id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerRangeNeed {
    pub layer: String,
    pub from: u64,
    pub length: u64,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One range as it came: its bytes, or why there are none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerRangeIn {
    pub layer: String,
    pub from: u64,
    #[serde(default)]
    pub base64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One range of a public file on the web, under a place the plugin's
/// manifest declares.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicRangeNeed {
    pub url: String,
    pub from: u64,
    pub length: u64,
    /// The part says this file never changes (a published, versioned dataset):
    /// the core holds the range on the device as it came and hands it from
    /// there the next time, asking nobody. False unless said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub immutable: bool,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One public range as it came: its bytes (fewer at the file's end), or
/// why there are none (`no such file`, the place unreachable or refusing).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicRangeIn {
    pub url: String,
    pub from: u64,
    #[serde(default)]
    pub base64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Handed from what this device holds, nobody asked (an `immutable`
    /// range read before): an answer says so, never a read it did not make.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A file the part made, kept as the held copy of a tile layer of the call's
/// project: an area of it (west, south, east, north), as a device keeps
/// only the part of an archive a person asked for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HoldsOut {
    pub layer: String,
    pub area: [f64; 4],
    /// Which of the answer's `made` files it is.
    pub made: usize,
    /// Ranges of the layer that follow the made file, in order: the file kept is the made file
    /// then these bytes, fetched by the core as work a person sees (near ones in one request,
    /// only the ranges kept), so a part plans a large file without holding its bytes. None: the
    /// made file is the whole of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<RangeOut>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A range of a layer's bytes, from its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeOut {
    pub from: u64,
    pub length: u64,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A notification a part raises for the person, application-wide, in its
/// answer's `notify`: once by its `key` (raised again, it replaces the one
/// before and is unread), what it is (`info`, `success`, `warning` or
/// `error`; anything else is `info`), its words in each language, and the
/// place a press on it opens (`opens`, a view, with `with`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NoticeOut {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    pub said: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Args>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A tiles layer this device holds, as a `layer` argument that says `tiles`
/// hands it: its id and name, the held archive's digest, size and media
/// type, and what the backend says of it (bounds as [west, south, east,
/// north], zooms) where it does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TilesIn {
    pub layer: String,
    pub name: String,
    pub digest: String,
    pub size: u64,
    pub media_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minzoom: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maxzoom: Option<u64>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// One web request, as a part writes it. Header names are lowercase; the
/// body is text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpNeed {
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// Only in an upload (a call that carried `blob_put`), in place of
    /// `body`: the digest of the file being sent, whose bytes the core puts
    /// in the request's body. Anywhere else the call fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_blob: Option<String>,
    /// Beside `body_blob`, in an upload that goes in parts: the body is
    /// those bytes of the file alone, read where the file is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_part: Option<FilePart>,
    /// Only in a download (a call that carried `blob_get`): the answer's
    /// body is the file, which the core keeps on the device; the part is
    /// handed `saved` in place of the body. Anywhere else the call fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_blob: Option<SaveBlob>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// The answer to one web request, as a part is handed it. A request the host
/// could not make at all has status 0 and says why in `error`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpAnswered {
    pub status: u16,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// For a request that carried `save_blob` and was answered with the
    /// file: what was kept, in place of `body`, which is then empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<Saved>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl Reply {
    pub fn data(data: Value) -> Self {
        Self {
            data,
            ..Self::default()
        }
    }

    /// An invoked command's answer `data`, to give as this command's own: without the members
    /// the core gave it ([`GIVEN_BY_THE_CORE`]), which the core gives again for this command and
    /// refuses from a part.
    pub fn handed_on(data: &Value) -> Self {
        let mut data = data.clone();
        if let Some(data) = data.as_object_mut() {
            for member in GIVEN_BY_THE_CORE {
                data.remove(member);
            }
        }
        Self::data(data)
    }
}

/// The members of a command's answer `data` that the core gives itself, as it keeps the answer:
/// the layers it drew (`gives_layers`), the documents it changed (`writes`) and the layer edits it
/// kept (an argument that `edits`). A part's own answer that says one is refused.
pub const GIVEN_BY_THE_CORE: [&str; 3] = ["layers", "documents", "edited"];

/// A layer handed to a part: its id, name and data.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerIn {
    pub layer: String,
    pub name: String,
    pub geojson: Value,
    /// The digest of its data as the device keeps it: the same data has the
    /// same digest, so a `memo` command keys what it works out by it. With
    /// an argument that says `by_digest`, `geojson` is null until the part
    /// asks for it. A core released before it writes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Its look as the device keeps it (`color`, `width`, `size`, `fill`,
    /// `fill_opacity`, `opacity`): what the map draws it with when no style
    /// document says otherwise, so a part that edits a look starts from the
    /// one the person sees. A core released before it writes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Value>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A layer a part gives back, for the core to keep; or, given with its
/// `key` and `geojson: null`, the layer it gave under that key taken away
/// (none there, nothing happens). A core released before it refuses such an
/// answer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerOut {
    /// Its name; not needed for one taken away.
    #[serde(default)]
    pub name: String,
    pub geojson: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Value>,
    /// The part's own name for this layer, 1 to 200 characters, none a
    /// control character: a layer given again with the same key by the same
    /// command in the same project replaces the one it gave before, which
    /// keeps its id, group, place and whether it is shown. A core that does
    /// not know it adds a layer each time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Whether the map draws it before the person has chosen: `false` gives
    /// it hidden (ground points under a line, say), absent or `true` shown.
    /// Only a layer given the first time takes it; one given again under its
    /// key keeps whether the person last had it shown. A core that does not
    /// know it gives the layer shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_shown: Option<bool>,
    /// What the layer says while it holds no feature: why it is empty and
    /// what to do. The words come from the plugin that owns the data, in
    /// every language the product's words exist in; the core keeps them with
    /// the layer and answers them on its row only while it holds nothing, and
    /// a layer given again without them says nothing. Words that lack a
    /// language, or are not one line, make the answer `part_failed`. A core
    /// released before it ignores them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty: Option<LayerEmpty>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// Why a layer holds nothing and what to do, as its plugin says it
/// ([`LayerOut::empty`]): `next`, the invocation that would fill it, for a
/// command line or an assistant; `opens`, with `with`, the view a press on
/// the words opens on a screen, as a notification's press does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerEmpty {
    pub said: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<Invocation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Args>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a part changes in the features of one layer it was handed, each
/// feature named by its GeoJSON `id` (a string or a number). `change` and
/// `remove` name features the layer holds, `add` ids it does not hold; an id
/// is named once. Kept features keep their order, added ones come last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureEdits {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub change: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<Value>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A refusal from a part. Its code must be one the descriptor declares; the
/// class comes from that declaration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refusal {
    pub code: String,
    /// One sentence, with no secret and no stack trace.
    pub message: String,
    pub detail: Option<Value>,
    pub next: Vec<Invocation>,
    #[doc(hidden)]
    pub dot_dot: (),
}

impl Refusal {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            ..Self::default()
        }
    }
}

/// What a part's call resolves to.
pub type Answer = Result<Reply, Refusal>;

/// One call as a module part receives it: `{"command": "<id>", "args": {…}}`,
/// with `args` already validated and defaults filled.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModuleCall {
    pub command: String,
    #[serde(default)]
    pub args: Args,
    /// The data of each layer argument, by argument name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layers: BTreeMap<String, LayerIn>,
    /// Each held tiles layer a `layer` argument that says `tiles` named.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tiles: BTreeMap<String, TilesIn>,
    /// Each `file` argument it was given, by argument name, as the core
    /// kept it on the device. A core released before it hands the text the
    /// person gave in `args` alone.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, FileIn>,
    /// Each `folder` argument it was given, by argument name, as the core
    /// listed it on the device. A core released before it hands the text
    /// the person gave in `args` alone.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folders: BTreeMap<String, FolderIn>,
    /// For the deployment's plugin: the answers to the web requests it
    /// needed, every one so far, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub http: Vec<HttpAnswered>,
    /// The bytes of files it asked for in its last answer, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_parts: Vec<FilePartIn>,
    /// The ranges of tile archives it asked for in its last answer, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer_ranges: Vec<LayerRangeIn>,
    /// The ranges of public files it asked for in its last answer, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub public_ranges: Vec<PublicRangeIn>,
    /// The answers to the invocations it asked for, every one so far, in
    /// order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invoked: Vec<InvokedIn>,
    /// The files it asked to be brought (`Needs::bring`), each as it came, in the order asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brought: Vec<BroughtIn>,
    /// What its last answer kept beside asking for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<Value>,
    /// For the deployment's plugin: the signed-in person, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionIn>,
    /// For the deployment's plugin alone: this device's installation id, one
    /// random string the core makes the first time it is needed and keeps in
    /// its store. No other plugin is handed it, and the core sends it nowhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation: Option<String>,
    /// For its renewing command: what its sign-in gave to renew with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renew: Option<String>,
    /// The documents of the streams it reads and of its `document` arguments.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub documents: DocumentsIn,
    /// The time as the host gives it, in Unix seconds.
    #[serde(default)]
    pub now: u64,
    /// A fresh random string.
    #[serde(default)]
    pub nonce: String,
    /// The language this call is answered in; empty from a core that does
    /// not say, which a text reads as English.
    #[serde(default)]
    pub language: String,
    /// The languages the call's project holds, as language tags, the first
    /// the project's own. What the call makes FOR the project (a report, a
    /// workbook, a printed sheet, a note) is worded in the first, whoever
    /// asks, and what it says to the person stays in `language`
    /// ([`output_language`]). Empty when the project holds none, when the
    /// call names no project or one made on this device, and from a core
    /// released before it: such an output follows `language`, as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_languages: Vec<String>,
    /// For the deployment's plugin's pull command, when the core pulls a
    /// stream it shares: which stream, and from which cursor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<PullIn>,
    /// For each selection it reads: how many match, and whether more are
    /// left than the page it is handed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub selected: BTreeMap<String, SelectedIn>,
    /// For each count it reads: what was counted.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub counted: BTreeMap<String, CountedIn>,
    /// For each shared stream of a governed project it reads: whether this
    /// device holds it whole yet. Written only for such streams; a core
    /// released before it never writes it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub held: BTreeMap<String, StreamHeld>,
    /// For its publish command, when the core publishes a pending commit of
    /// a stream it shares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publish: Option<PublishIn>,
    /// For a share's settle command, when a publishing run of its stream
    /// ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settle: Option<SettleIn>,
    /// For a share's upload command, when the core sends one file of a
    /// stream it shares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob_put: Option<BlobPutIn>,
    /// For a share's receipt command, when an upload of one of its stream's
    /// files was answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<ReceiptIn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob_get: Option<BlobGetIn>,
    /// For a share's get command, when a person asked for one document of
    /// a stream it gives by key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub get: Option<GetIn>,
    /// For a share's lock command, when a person takes or lets go a document's lock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock: Option<LockIn>,
    /// Who is asking, when this device knows a person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<Person>,
    /// For a command that takes a `project`: what the person holds there on
    /// the plugin's own parts and on `*`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rights: Option<Rights>,
    /// The call's `project` is a project made on this device: no backend
    /// stands behind it. Written only when true; a core released before it
    /// never writes it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub local: bool,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// A module part's answer on the wire: `{"data": …, "more"?: …}`,
/// `{"needs": {"http": […]}}`, `{"pulled": {ops, cursor, more?, reset?}}` or
/// `{"published": {ops?}}`, `{"uploaded": {ops?}}` or `{"uploading": {kept, sent, align?}}`
/// from the deployment's plugin, or
/// `{"refusal": {code, message, detail?, next?}}`.
// A wire type, decoded once for each call: boxing a variant to even their
// sizes would change its public shape for every plugin, for no gain.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ModuleAnswer {
    Refused {
        refusal: ModuleRefusal,
    },
    Needs {
        needs: Needs,
    },
    Pulled {
        pulled: Pulled,
    },
    Published {
        published: Published,
    },
    Uploaded {
        uploaded: Uploaded,
    },
    Uploading {
        uploading: Uploading,
    },
    Downloaded {
        downloaded: Downloaded,
    },
    Data {
        data: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        more: Option<Invocation>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        layers: Vec<LayerOut>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        layers_replace: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        layers_append: Vec<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        layers_append_by: BTreeMap<String, AppendBy>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        layer_names: BTreeMap<String, BTreeMap<String, String>>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        edits: BTreeMap<String, FeatureEdits>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<SessionOut>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        commit: Vec<CommitOp>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        made: Vec<MadeFile>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holds: Option<HoldsOut>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        notify: Vec<NoticeOut>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        then: Vec<Invocation>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        removal_reason: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        upload: Vec<UploadOut>,
        #[serde(skip)]
        #[doc(hidden)]
        dot_dot: (),
    },
}

/// A refusal as a module part writes it. Its class and remedy come from the
/// command's declaration, as for any part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModuleRefusal {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<Invocation>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

impl From<Answer> for ModuleAnswer {
    fn from(answer: Answer) -> Self {
        match answer {
            Ok(Reply {
                needs: Some(needs), ..
            }) => ModuleAnswer::Needs { needs },
            Ok(Reply {
                pulled: Some(pulled),
                ..
            }) => ModuleAnswer::Pulled { pulled },
            Ok(Reply {
                published: Some(published),
                ..
            }) => ModuleAnswer::Published { published },
            Ok(Reply {
                uploaded: Some(uploaded),
                ..
            }) => ModuleAnswer::Uploaded { uploaded },
            Ok(Reply {
                uploading: Some(uploading),
                ..
            }) => ModuleAnswer::Uploading { uploading },
            Ok(Reply {
                downloaded: Some(downloaded),
                ..
            }) => ModuleAnswer::Downloaded { downloaded },
            Ok(reply) => ModuleAnswer::Data {
                data: reply.data,
                more: reply.more,
                layers: reply.layers,
                layers_replace: reply.layers_replace,
                layers_append: reply.layers_append,
                layers_append_by: reply.layers_append_by,
                layer_names: reply.layer_names,
                edits: reply.edits,
                session: reply.session,
                commit: reply.commit,
                made: reply.made,
                holds: reply.holds,
                notify: reply.notify,
                then: reply.then,
                removal_reason: reply.removal_reason,
                upload: reply.upload,
                dot_dot: (),
            },
            Err(refusal) => ModuleAnswer::Refused {
                refusal: ModuleRefusal {
                    code: refusal.code,
                    message: refusal.message,
                    detail: refusal.detail,
                    next: refusal.next,
                    dot_dot: (),
                },
            },
        }
    }
}

impl From<ModuleAnswer> for Answer {
    fn from(answer: ModuleAnswer) -> Self {
        match answer {
            ModuleAnswer::Data {
                data,
                more,
                layers,
                layers_replace,
                layers_append,
                layers_append_by,
                layer_names,
                edits,
                session,
                commit,
                made,
                holds,
                notify,
                then,
                removal_reason,
                upload,
                dot_dot: (),
            } => Ok(Reply {
                data,
                more,
                layers,
                layers_replace,
                layers_append,
                layers_append_by,
                layer_names,
                edits,
                session,
                commit,
                made,
                holds,
                notify,
                then,
                removal_reason,
                upload,
                ..Reply::default()
            }),
            ModuleAnswer::Needs { needs } => Ok(Reply {
                needs: Some(needs),
                ..Reply::default()
            }),
            ModuleAnswer::Pulled { pulled } => Ok(Reply {
                pulled: Some(pulled),
                ..Reply::default()
            }),
            ModuleAnswer::Published { published } => Ok(Reply {
                published: Some(published),
                ..Reply::default()
            }),
            ModuleAnswer::Uploaded { uploaded } => Ok(Reply {
                uploaded: Some(uploaded),
                ..Reply::default()
            }),
            ModuleAnswer::Uploading { uploading } => Ok(Reply {
                uploading: Some(uploading),
                ..Reply::default()
            }),
            ModuleAnswer::Downloaded { downloaded } => Ok(Reply {
                downloaded: Some(downloaded),
                ..Reply::default()
            }),
            ModuleAnswer::Refused { refusal } => Err(Refusal {
                code: refusal.code,
                message: refusal.message,
                detail: refusal.detail,
                next: refusal.next,
                dot_dot: (),
            }),
        }
    }
}

/// What a selection matched beside the page a call is handed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedIn {
    pub matching: u64,
    #[serde(default)]
    pub more: bool,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}

/// What a count found: how many matching documents have each value of the
/// member (a number or a boolean written as its JSON text), those with the
/// most first; how many have none; whether values were cut.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CountedIn {
    #[serde(default)]
    pub values: serde_json::Map<String, Value>,
    #[serde(default)]
    pub without: u64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub more: bool,
    /// For a member of the `number` kind: the least and the greatest value among the matching
    /// documents, all of them, not only the values listed. A core that does not know it gives
    /// neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub least: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub greatest: Option<f64>,
    #[serde(skip)]
    #[doc(hidden)]
    pub dot_dot: (),
}
