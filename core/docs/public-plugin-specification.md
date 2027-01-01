# Public Plugin Specification (`plugin-contract/v1`)

This specification defines the public contract between the Data Solutions core host and any plugin that contributes model objects, Explorer entries, previews, or derived artifacts.

## 1. Public vs. private boundary

- **Public surface (this specification):**
  - The door (`core/door`, `ds-core-door`), and for a plugin's tests what a manifest says and its checks (`core/door/manifest`, `ds-core-door-manifest`).
  - [Historical JSON schemas](schemas/plugin-contract/v1/) describe a subset of the interface. Use the release's manifest checker for current declarations.
  - [Echo](../fixtures/echo-part/) is the minimal plugin. [Note](../door/conformance/src/note.rs) demonstrates a kind. [Model plugin](../fixtures/model-plugin/) tests the earlier model format.
  - Conformance tests proving manifest validity, installation-order commutativity, preview preference resolution, lifecycle invariants, artifact fencing, and transfer priority.
- **Private surface (not part of the public contract):**
  - Core runtime implementation internals.
  - Product backends, cloud adapters, governance rules, and proprietary vertical plugins.
  - Any specific cloud database, object storage vendor, or query backend.

Plugins depend **only** on `ds-core-door` (and their own domain logic), and their tests on the crates beside it. They never import runtime internals, shell code, cloud SDKs, or other vertical plugins.

## 2. Storage neutrality

Every contract type in `plugin-contract/v1` is storage-neutral:

- Scopes are identified by an opaque `scope_id` (a project id when project-governed, or an explicit owner/scope identifier when standalone).
- Models are identified by an immutable `model_id` distinct from human-editable `display_name`.
- Revisions are identified by an immutable `revision_id` and SHA-256 content `digest` (64 lowercase hex digits).
- Blobs are referenced by content digest and media type, never by vendor bucket URLs or cloud paths.

## 3. Manifest registration and capabilities

Validate the JSON manifest with `ds_core_door_manifest::check_plugin_manifest` from the same SDK release as the plugin. The historical `manifest.v1.schema.json` omits `kinds` and cannot establish manifest validity.

Key additive declarations:

- `kinds`: every kind the plugin authors (a model) or makes (an artifact), with its content, sync, lock, engine, importers, exporter, sources, references and previews (§5). This is the one declaration of a model's or an artifact's life.
- `things`: Explorer kinds declaring placement (`section`, `under`, `within`, `order`), columns, actions, `pane` parts and `previews`. A thing whose kind is declared in `kinds` gets its rows, its life and its sync from the core.
- `previews` (top-level on `Manifest`): allows any installed plugin to contribute a named preview renderer for a target `kind` without coupling to or modifying the owning plugin.
- `streams`: a plugin's own data that is neither a model nor an artifact (settings, records, registers), local or shared, declaring `blobs`, `index` and `priority` (`high`, `normal`, `low`).

Use `kinds` for new model and artifact declarations. Earlier plugins may still use `artifact_slots`, `streams[].model_payloads`, `conflict` or the capability IDs `model.lifecycle`, `artifact.producer` and `model.live_draft`. Preserve existing declarations until their behavior has been checked.

Keep `things[].models` when a thing's rows identify the models in the layer panel. This flag can coexist with `kinds`. It affects how users choose and edit models.

All registries commute under arbitrary plugin installation, loading, and removal order.

## 4. Typed requests, responses, and refusals

Every plugin action is a declared command (`CommandDescriptor`) invoked through the single typed envelope (`call-envelope.v1.schema.json`):

- **Input:** `ModuleCall` carrying `command`, validated `args`, caller identity (`person`), host time (`now`), language (`language`), read/selected `documents`, `files`, and prior `needs` responses.
- **Output:** `Reply` carrying typed `data`, optional `commit` operations (with optimistic `base` SHA-256 guards), `layers`, `made` files, `needs`, `more` continuation invocation, or `then`.
- **`then`** (door 1.4.167): at most 4 invocations the core runs once the answer's commits and made files are kept, in order, as the same caller with the call's project; each must be listed in the command's `invokes` and change no more than the command declares. Their answers come back in `data.then: [{command, envelope}]`; the first refused becomes the command's answer, with `detail: {then, kept: true}`. One gesture keeps one line in the history: the person's own. So a kind's own save keeps its made content in its own stream and hands it, by its place `{stream, key, file}`, to `model.save`. Nothing in a plugin's own streams means saved: what `model.heads` says is saved; a refused or never-run `then` leaves unsaved work. **One name, two shapes, until the list takes its own.** An answer also names `then` for the invocation it still asks to be followed with, beside `arguments` (a sign-in, [commands](../../commands/index.json)). A reader tells the two apart by shape and never by the name alone: a LIST here, each `{command, envelope}`; ONE invocation with its `arguments` there (the command line's `follow`, the screens' `stillAsks`). The list takes the name `ran` (`data.ran: [{command, envelope}]`, and `detail: {ran, kept: true}` on the refusal) in one release that moves every reader with it; from then `then` means the invocation still asked for, and nothing else.
- **Refusal:** structured `{code, class, message, remedy?, detail?, next?}` declared in the command descriptor. Undeclared refusals fail closed.
- **Statelessness:** plugins hold zero "current project" or cross-call mutable state; every invocation explicitly names its `project` / `scope_id` and target `model_id`.

## 5. Kinds: the one declaration of what a plugin authors and makes

Status: **the shape, settled 28 November 2026 (first shape; members are added, never renamed).** The core reads it from the manifest's `kinds`; the members below that the core does not yet act on are accepted and kept, so a plugin declares once and gains each behaviour as it lands.

A plugin declares every kind of thing it authors (a **model**) and every kind of thing it makes from one (an **artifact**). That is all a new kind needs: no stream of its own for its life, no command of its own for save, version, tag, lock, list or sync, no backend route, table or lifecycle. The core holds the life; the kind's own commands only read, check and write its content.

```json
"kinds": [
  { "id": "workbench.specimen", "role": "model",
    "label": {"en": "Specimen", "fr": "Spécimen"}, "plural": {"en": "Specimens", "fr": "Spécimens"},
    "content": [ {"name": "model", "content_types": ["application/vnd.example.specimen+json"], "required": true},
                 {"name": "pictures", "content_types": ["image/png", "image/jpeg"], "many": true} ],
    "lock": "edit",
    "takes": "workbench.take",
    "engine": { "check": "workbench.check", "compare": "workbench.compare" },
    "importers": [ {"content_types": ["text/csv"], "command": "workbench.import_csv"} ],
    "references": [ {"kind": "workbench.specimen", "removal": "refuse"} ],
    "preview": [ {"id": "summary", "label": {"en": "Summary", "fr": "Synthèse"}, "command": "workbench.preview_summary", "default": true} ] },
  { "id": "workbench.summary", "role": "artifact",
    "label": {"en": "Summary", "fr": "Synthèse"}, "plural": {"en": "Summaries", "fr": "Synthèses"},
    "from": ["workbench.specimen"],
    "content": [ {"name": "summary", "content_types": ["application/pdf"], "required": true} ],
    "exporter": "workbench.make_summary",
    "slots": "one",
    "sync": "listing",
    "preview": [] }
]
```

Each kind needs `id`, `role`, `label`, `plural` and at least one `content` member. An artifact must name its source kinds in `from` and declare its own plugin command as the exporter. The example above is a fragment. Its plugin must own the namespace and declare the commands it names.

| Member | Role | Meaning |
| --- | --- | --- |
| `id` | both | `<namespace>.<name>` of the declaring plugin. A model's takes lower-case letters, digits and, in its name, `_`, each word starting with a letter, 64 characters at most: a backend keeps no model under another. The same id is the Explorer thing kind (`things[].kind`) that places it. |
| `role` | both | `model`: authored, with the shared life. `artifact`: made from exact sources by a named exporter, read and never edited, always overwritten, never the authority. |
| `label`, `plural` | both | Both languages. |
| `content` | both | The named content members, each held as one file (or several with `many`) under its SHA-256. The core lists, moves and keeps them; it never opens one. A model or artifact with several members (a record and N pictures) is one thing. |
| `sync` | artifact | A model's heads are always pulled, complete for the whole project, and answer every list and count with no payload or artifact asked; its content (the latest revision's) is eager within the scope the person's gesture selects (Sync models, Download all, Keep offline: what each selects today) and fetched on open outside it, never its history. So a model kind declares no `sync`. An artifact is `listing` (the default: its record comes with every pull, its bytes on a press or on Sync artifacts, on the low channel) or `offline` (its bytes are fetched once it is listed and kept, because work on the device needs it with no connection: a reference dataset a run reads). An artifact backlog never delays a model. |
| `lock` | model | `none`: a save is fenced on its base alone. `edit`: the edit gesture takes the model's one lock (`{by, at}` on the head) where the project can be reached. A lock is a courtesy between people who are connected, and offline is never stopped: with no connection no lock is taken, the answer says so, the edit starts all the same, and its save is judged when it reaches the project (kept beside the latest if someone else saved meanwhile). Another person opens a locked model read-only; save, discard and sign-out let it go; taking it over needs a reason and the right `model.lock.override`. A model on the device that belongs to no project is never locked. |
| `engine` | both | The kind's own commands the core calls: `check` (refuse content the kind cannot hold, before a save is kept), `compare` (two contents → the differences in the person's words; read only; offered when a save is refused). No `resolve` and no `combine`: nothing is merged. A kind whose working state is not its bytes keeps that state in its own device stream as a cache keyed by the content digest; only content crosses to the core. A kind's own save command (with its own warnings and the facts it writes beside the save) asks `model.save` as an invocation need, handing its made content; the core keeps the revision, the base and the refusal. |
| `takes` | model | The kind's own command that takes the model's last revision into its working state on the device, replacing what it held, handed `{project, model, replace: true}`. The core's edit life runs it on `model.edit.discard`, from any state ([model editing](../../commands/model.json)). A kind with `lock: edit` declares it, or a discard is refused `model_not_taken_back`. |
| `objects` | model | Up to four names used by earlier records for these things. Use lowercase letters, digits and underscores. The first name is used when writing records. |
| `importers` | model | `[{content_types, command}]`: an outside file becomes a working copy of this kind. The Explorer and the Drive offer "Open as …" from it. |
| `exporter` | artifact | The command that makes it, handed the exact sources' contents; one artifact kind per exporter (two reporters produce distinct artifact kinds `from` the same model). |
| `from` | artifact | The kinds its sources may be: models, or other artifacts (a draft made from a result). |
| `slots` | artifact | `one`: one current artifact of this kind per source (`<model id>/<kind>`). `named`: several, each under `<model id>/<kind>/<slot>` (one per report type and language). Each make replaces what its key held: `edition + 1`, no backup copy. |
| `scope` | artifact | `model` (the default): keyed under its one source model. `project`: made from many things of a project (a combined report of N models with the project's rules), keyed `<kind>/<slot>` in the project; the slot names what it covers (a selection, a tag group, `all`), and its sources are its pins. |
| `references` | model | Other models a model of this kind points at (a portfolio's towns), carried on its head as `refs: [{kind, id}]`. `removal: "refuse"` refuses retiring a model still referenced, saying by what. |
| `preview` | both | Each preview needs an id, a label and exactly one of `command`, `view` or `artifact`. The declaring plugin must own the command or view. See §8 for preview order. |

### What every model has (the core's, never the kind's)

The **head**, one document per model: `id` (stable, never the name), `kind`, `name`, `revision` (the latest saved), `version` (the latest deliberate one, 0 before the first), `digest`s of its content members, `saved {by, at}`, `made {by, at}`, `tags`, `lock`, `metadata` (`is_deleted` true, with `deleted_by`, `deleted_at` and `reason`, once the model is deleted), `refs`, `made_from` (optional exact sources, for an authored model written from an artifact: it then says when they moved on). A **revision** is immutable: `{model, revision, parent, content digests, saved}`; a **version** names one revision on purpose, with its reason (for a submission; never the next step of a save or a restore). Revisions and versions grow with the project and are read by model and page, never whole.

The [command catalog](../../commands/index.json) lists commands available in this snapshot. Use `model.open {project, model}` for the latest save and `model.revision {project, revision}` for an exact revision. Use the full revision key returned by `model.versions`. Check the target host's catalog before relying on a command.

The required arguments for storing an artifact are `artifact.keep {project, kind, record, file}`. Use `artifact.list {project}` to list artifacts. The [model](../../commands/model.json) and [artifact](../../commands/artifact.json) catalogs describe optional fields, effects and permissions.

### A working copy and a save

A model on the device (made, imported or taken) is a working copy in the core's own device place, with `origin {project, model, revision}` when it came from a project. The edit session keeps the base, so Discard returns to it. `model.save` publishes the next revision **over the base the copy was taken at**, or over the device's own earlier save not yet sent. When the project's latest is someone else's newer save, the save is **refused with both sides said** (`model_base_moved`, `detail: {mine: {digest, saved}, latest: {revision, digest, saved}}`): the work stays on the device, opens, compares against the latest through the kind's `compare`, and is saved as the next revision by the person's own act over the latest. Nothing is merged.

### Proving a kind: one conformance test, and what a kind adds to it

A kind proves its life with the crate `ds-core-door-conformance` (beside the door, `door/conformance`), taken as a development dependency. Nothing else is needed: no core, no account, no connection.

- **What it is.** `Device` stands in for the core on a device with no account: the streams it keeps, the bytes it holds by their checksum, and the three commands a kernel may hand the core toward a project (`model.save`, `model.list`, `artifact.keep`), each answered as the core answers it, with the same refusals by the same codes. It admits the manifest as the core does when a plugin is installed, checks a call's arguments against what the command declares, hands the call the documents of the streams it reads and of its `document` arguments and the files its arguments name (their bytes only where the argument says `bytes`), and runs the command round after round as the core does.
- **What stops the test, in words.** A request asked for; `model.heads` written by the kernel; a stream written that the command does not declare (`writes`); a command the core is asked to run that the command does not declare (`invokes`), that changes more than the command says (`effect`), or that is not one of the three; another project than the one the command was called for; a command of the flow that needs an account; a refusal the command does not declare (`refusals`).
- **The flow's fixed checks** are functions: `declared` (the kind's role is model, each command needs no account), `in_both_languages`, `has_a_place_in` (a reserved place of the ribbon), `Device::made`, `Device::saved_over` (the next revision over the base named), `Device::kept_from` (an artifact of the kind, from the model's latest revision), `Device::exported`, `Device::only_the_one_path`.
- **What a kind adds** is only its own: its commands' ids and arguments, its edit, what proves the reopening, its run's figure, its export's check. The crate's `note` module is a whole made-up kind to read: its manifest, its kernel and, in the crate's tests, its flow and the controls that stop it.
- **It is a stand-in, held to the core.** The core's own tests run that same kind through the runtime and through the stand-in: each step's answer, the head, the list's row, the record kept and each refusal's code must be told the same, and the three commands' effects must be the core's. A rule of the core that moves without the stand-in fails there.
- **What it does not carry**: a read by selection is handed the whole stream; a layer, a document asked by key and a byte range are not handed (the test says so where it stops); a file is handed by its place `{stream, key, file}`, never by a path. A kind's life through the real core, on a real device, stays its own walk.

## 6. Artifacts: exact sources, stale, replaced

An artifact record holds `{kind, source key, slot?, sources: [...], edition, made {by, at}, content}`. Each **source** is pinned exactly:

- `{model, revision}`: a model's revision;
- `{artifact, edition}`: another artifact (a draft made from a result's facts);
- `{document: {stream, key}, sha256}`: a project document the make read (the rules a priced report applied).

The core pins the sources it handed the exporter (the model revision, the artifacts); the exporter's answer adds the documents it read (`sources: [{document: {stream, key}, sha256}]`), each checked as latest when the artifact is kept. An artifact is **stale** when any source is no longer the latest (a newer revision, a newer edition, another document), and staleness passes along: a draft of a stale result is stale. A make whose sources are not the latest when it is kept is refused `artifact_source_stale` and never overwrites a newer one. Several sources are allowed (a portfolio result reads the portfolio's revision and each member's result). An artifact lives where its source lives: one made from a shared project's model is the project's, never the device's; one made from a model on the device that belongs to no project is the person's own, kept beside it and never sent, and is made anew from the project's revision once the model is published. A make that fails keeps no record and no edition: the earlier artifact stays as it was (current or stale), and the failure is said in Processing and the log. Artifacts are listed per source, so the Explorer's `within` (town ▸ result ▸ files) is the core's answer.

## 7. The one sync loop

Models, revisions, versions and artifacts are held in the core's own project streams, the same for every kind, shared through the deployment's plugin like any stream ([store operations](../../commands/store.json)). On a person's gesture (opening the project, a press, Send now), never on a clock: the core pulls what changed since its cursor in the database's own server-time order and pushes its outbox oldest first. Heads and artifact records are pulled, complete; a model's revisions and versions are read by model when asked; content comes as `sync` says. A deployment keeps these records where it chooses (a layout per kind is its configuration); a plugin never reaches a model's storage by any other path, and the gate refuses one that tries.

Uploaded files (Drive) are files of the core's file catalogue, and may be **attached** to a model (`anchor: {kind, id}`): they are neither models nor artifacts, and they keep their own revisions as files do ([files](../../commands/file.json)).

### What is built

| Piece | State |
| --- | --- |
| `kinds` in the manifest and its check | built (door 1.4.163). The [Note tests](../door/conformance/tests/kind_tests.rs) cover this declaration with a simulated host. |
| The namespaces `model` and `artifact`, the core's alone | built (door 1.4.165) |
| `model.heads`, the core's stream of every kind's heads, keyed by model id, indexed by `kind`, `state`, `sort`, `saved/at`; shared like any stream | built; proven with a made-up deployment's pull of 210 heads |
| `model.list {project, search?, kind?, order? (name, saved), descending?, after?, limit? (1 to 200, 50)}`: the words every kind's list has taken and its answer, `{models, matching, after?}`; `after` is the id of the page's last row, a page asked after a model no longer listed starts again at the first; each row says `here` and each content file's `held`; a search walks the heads a page at a time; asks for no content | built |
| `model.save {project, model, base?, kind?, name?, reason?, file, member?, files?, names?, facts?}`: the next revision over its base (the device's own unsent save included), kept at once and sent through the outbox; `model_base_moved` with both sides, `model_exists`, `model_unknown`, `model_member_unnamed`; several named content files; the kind's `facts` carried as given to the deployment and onto the revision, never read; their `own` (a kind's own small facts for its list rows, an object) is also the head's `own` at once, as the deployment serves it, until a save that carries none. For a plugin save, supply three content facts in `facts` as in the [Note example](../door/conformance/src/note.rs). Use `manifest_model_id` for the model identifier in the package (at most 256 characters without surrounding spaces), `model_schema_version` for its schema and `engine_version` for the producing engine. Omit `manifest_model_revision`. The deployment assigns the save number. The [kind tests](../door/conformance/tests/kind_tests.rs) reject a plugin that supplies its own number. Use the revision returned by the host as the base for a later save. For a local model outside a project these content facts are optional. A kind's own save command (its warnings, the facts it writes beside) keeps its made file in its own stream and the caller saves it with `file: {stream, key, file}` | built; proven against a made-up deployment's pulls and publishes |
| `then` on a part's answer: invoked once the answer is kept, within its command's `invokes` and effect, one history line; proven through the headless host | built (door 1.4.167) |
| `model.open {project, model}`: the head read fresh, the latest revision's content fetched once and held; a list fetches none | built |
| `model.heads` read by any plugin's command (a selection on `kind`, `state`, `sort`, `saved`, `id`, `name`, a count, or a document argument; never whole), written by the core alone | built (door 1.4.167, `id` and `name` 1.4.170) |
| `artifact.records` read by any plugin's command (a selection on `kind`, `source`, `slot`, `made`, a count, or a document argument; never whole), written by the core alone; a document argument's formed `key` (`"{}/<kind>"`: given a source, its artifact of that kind) and `members` (only those files' bytes brought and handed); `fetch` on a file argument given by its place | built (door 1.4.178) |
| `model.lock {project, model, take?, take_over?, reason?, revision?}`: the one lock, through a deployment share's `lock` command (`Share::lock`, the call's `lock`); a kind's command hands it the model and nothing else: to take the lock with no `revision` named, the core names the revision of the head this device holds, the one its person looks at, since a backend may take a lock only on the latest and with it; `model_locked`, `model_lock_left`, `model_lock_taken_over`, `model_lock_not_held` with `{by, since}`; `changed_at_deployment` when the model was saved since this device read it (its heads are read again at the next list, and the lock is taken on the latest); `deployment_refused` with the project's own reason in `detail.said` for any other ask the backend would not take, so that no refusal of a backend ever reads as a plugin's defect; what the backend says of a lock it GAVE is answered as `notice`, said in the person's language whatever the backend's own form of it (`{said, on, since, by?}`: `on: another_device` when the same person is editing it on another device and is let in, `on: taken_over` with `by` when the lock was taken over), so a kind's command hands it on as it is and writes no words of its own; `taken` is true only when this call took the lease (given, held before by no window of this device, and no other device's), so that a caller failing afterwards lets go only a lease it took and never one a window or another device holds; with no connection it ANSWERS, `lock: null` and `notice: {on: no_connection, said}` (the lock was not taken, or not let go there), never a refusal, so that a kind's edit which hands it the lock still starts; a model of a project made on the device is never locked; `model_lock_unavailable` where the deployment keeps none. **One room**: the lock it was answered (`{by, at, expires_at?}`, never the token) is held on the model's head in `model.heads` at once, and `stream:model.heads` said changed, so `model.list` and every reader of the heads see it with no pull; let go, it is gone from the head; a `model_locked` refusal holds who holds it (`{by, at: since}`); a head the device does not hold is left to the next pull. **One name for a lock's end**: `expires_at`, on a pulled head, on the lock `model.lock` answers (a deployment's `ends` is read as it) and on a `model.list` row | built (door 1.4.170) |
| `model.edit.start`, `model.edit.leave {digest}`, `model.edit.unsaved {digest}` (a read: the same judgement, before leaving), `model.edit.discard`: the edit life, one for every kind ([model editing](../../commands/model.json)): the lease with its hold (`editing`, `unsaved`), unsaved judged on the working copy's digest against the last revision's, and a discard that puts the last revision back through the kind's `takes` from any state; `model_not_taken_back` | built; proven with a made-up kind |
| `leaving` in a manifest: a read answering `{unsaved: [{kind?, model?, id?, name, save?, open?, said?}]}`, what is not saved in a project; the core lists it (`model.unsaved`, `model.save_unsaved`), counts it in the bar and asks before anything leaves it ([model editing](../../commands/model.json), "Unsaved work") | built; proven with a made-up kind |
| `model.version`, `model.delete` `{project, model, reason, revision?}`: a change of the head itself over the revision looked at, with its reason, sent through the outbox (a version only on purpose; a delete confirmed, its `metadata.is_deleted` set in place, and the model leaves every list); `model_reason_missing`, `model_base_moved`, `model_deleted` | built |
| `model.versions {project, model}`: a model's versions and saves read fresh from the project on each press (the core's `model.versions`, one document a model, given by a deployment share's `get`), each save as the project lists it (`version`, `revision_id`, `revision_ordinal_within_version`, ...), `more`, each save's file with `held`; brings no file. `model.revision {project, revision: "<model>/<revision>"}`: one exact save (the core's `model.revisions`, given by `get`), its content fetched once and held | built |
| `model.held`, the core's record held on the device alone of the save this device holds of each model (`revision`, `version`, `save`, `digest`, `saved {by, at}`, `taken_at`), written by the core alone: on a save made here, and when a command whose `model.heads` argument says `takes` (a fetched document argument of `model.heads` only, refused at install otherwise) has its answer kept; a part's own write to it is refused. Every `model.list` row says beside the head `held`, `newer` (the head when it is another save: its version, save, revision, who and when) and `said` (the label's words, English and French); a device with no copy says the head's numbers. The door's `model_copy_against_head` gives that one answer, so a plugin's own row and the core's stand-in (`ds-core-door-conformance`) say the same. What a screen asks to draw itself never fetches a document argument that says `fetch`: only a person's act does | written |
| `model.tag_definitions` and `model.tags`, the core's two streams of the tags every model may carry: the project's definitions keyed by `definition_id`, and one assignment a definition and a model keyed by its record's id, each document the record as the deployment keeps it, each stream its own part so each keeps the right the deployment judges it by (defining is not setting); fenced moves over the record's `version`. `model.tags {project, model?}`: the definitions in use (an archived one is kept and never offered), each with its values and the kinds of thing it applies to, and the tags set on the project's models or on one, each with its values and `version` | built |
| `model.tag {project, model, definition, values}`: one definition's values on one model of any kind, kept at once as a fenced move over the version read (`base` the record's `version`, none for a first tag), keyed by the record id the deployment derives (`tag-` and 40 hex digits of sha256 over `design.tag.assignment/1`, the object's kind, its id, its version pin and the definition, joined by NUL); the object's kind is what the project's records call the model's kind, filled by the core from the kind's `objects` (door 1.4.356), else the kind's id, and written out in the history line; no values clear it; `tag_definition_unknown`, `tag_definition_archived`, `tag_not_for_kind`, `tag_one_value`, `tag_value_unknown`, `model_unknown`, `model_deleted`, `tag_project_local` (a project made on this device keeps no tags: no reader would be handed them) | built |
| `model.tag_define {project, name}` | Available in the catalog snapshot. |
| `model.take` (a kind's own Download all reads model.heads by document arguments with `fetch` meanwhile), `model.rename`, `model.copy_local`, `model.import` | to build |
| `artifact.records`, the core's stream of artifacts keyed `<source>/<kind>[/<slot>]`; `artifact.keep {project, kind, record, source?, revision?, slot?, sources?, file, member?, files?, names?, facts?}` (`member` the main file's content member; `facts` what a list line shows without the files, at most 4 KiB, kept on the record and handed with every row and selection) (asked with `then` by a kind's exporter): fenced on the source model's latest revision (`artifact_source_stale`) when a source is named, replacing what its key held (`edition + 1`); `artifact.list {project, source?, kind?, limit?, after?}`: a page of the project's artifacts, of one source or of every one, newest first, `{artifacts, matching, after?}` with `after` the record key of the page's last row; each row with its pins, `stale` from its own source's head (`null` where that head is not held, or for the project's own) and each file's `held` | built |
| Staleness from artifact and document pins, `artifact.get` | to build |

## 8. Explorer placement and preview resolution

- **Explorer owns placement:** plugins declare `section`, `under`, `within`, and `order` in their manifest; optional file-storage plugins are never required for Explorer browsing or model workflows.
- **Deterministic preview resolution:** when multiple preview renderers exist for a kind (declared on `Thing.previews`, `Thing.pane.preview`, or another installed plugin's `Manifest.previews`), `explorer.pane` resolves the active preview in strict precedence order:
  1. Explicit `preview` argument on `explorer.pane`
  2. User preference saved per kind via `explorer.view {kind, preview}`
  3. Kind's declared default (`default: true`, else `pane.preview`)
  4. First declared preview in deterministic sorted order (`owner first -> order -> plugin -> id`)
  5. Core default file preview (when applicable)


## 9. Not offered: a live preview while editing

Showing a second member an unsaved edit as it happens (a lease renewed while editing, a preview frame rebound) is not part of this contract. It is dormant: no command of it is catalogued, and a plugin declares nothing for it.

## 10. Compatibility, evolution, and deprecation

See [SDK maintenance](../../MAINTAINING.md) for the release process.

- Members are added with sensible defaults and `skip_serializing_if`, never renamed or removed in place.
- Unknown members are tolerated when reading manifests and wire records, and refused strictly in command argument schemas.
- New capabilities declare explicit `api_version` values (`"v1"`, `"v2"`). Deprecated members remain supported across at least one minor door cycle before removal in a new major contract version.
- The [compatibility suite](../../tools/frozen/README.md) checks older manifests, calls and answers. The current frozen manifests do not declare `kinds`. Add a released sample for that field before claiming historical coverage.
