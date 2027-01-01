# The frozen manifests

These tests load saved manifests, calls and answers against the current [plugin interface](../../core/docs/public-plugin-specification.md). The public set uses synthetic examples. It checks only the fields represented in those examples.

Within a major version, older manifests must retain their meaning. This folder holds that to account: each manifest in `manifests/<date>/` is a plugin's manifest exactly as it was on that date, and the tests of what a manifest says (`core/door/manifest/tests/frozen_tests.rs`) load every one of them at every change of it.

## The rule

- **The folder only gains files.** A frozen manifest is never edited, renamed or removed. `frozen.txt` lists every file with the SHA-256 of its bytes, and the test refuses a file that is not listed, a listed file that is gone, and a file whose bytes changed.
- **The test is never changed to make it pass.** When it fails, the door changed in a way that breaks a plugin somebody already wrote: the door is what gets fixed.
- **One withdrawal, once.** On 28 November 2026 the sets `2026-11-27`, `2026-11-28` and `2026-11-28b` were withdrawn, with the members they said: they had been frozen on a line no release had carried. It is the one withdrawal; a set is now frozen only once a release that carries the door's growth has been published ([release policy](../../MAINTAINING.md)).
- **A new set is frozen once a release that carries the door's growth has been published, not on the day the member is written:** add a dated folder (the release's date) with a manifest using what the door newly allows, and its lines in `frozen.txt`. The older folders stay as they are.

## Calls and answers

`calls/<release>/` and `answers/<release>/` hold what crosses between the core and a part, as that release writes it, listed in `calls.txt`: `every-member.json`; `least.json`, every type together, each as short as its readers take it; `barest.json`, each type alone, a list it may be read without left out; for a call also `from-a-newer-core.json`, the same with a member nobody knows in each object, which `part-file kept` hands a built plugin file; for answers also the two envelopes a caller reads. The door's own test (`core/door/tests/frozen_tests.rs`) reads each as the door is now, finds every word kept and, of what the release wrote with every member, none added (a member added since is written only when it is set), and finds it read the same with members nobody knows. A new set is made from the last one, with what the release's door newly says.

In these files a name with a space in it (`a name`) stands for one that someone gives, such as a layer's argument: an object of such names has no members of the door's, and none is added to it.

## What "loads" means

For every frozen manifest:

- the door reads it as a manifest;
- the door's own check passes it (`check_plugin_manifest`), so every id, label, argument and refusal it declared is still allowed;
- written back, it holds every member it was written with, with the same value. The door leaves alone a member it does not know, so that a plugin is never refused for being newer than its host; a member the door forgets is therefore no longer refused at reading, it is silently dropped, and this comparison is what catches that.

## What is frozen

| Folder | What |
| --- | --- |
| `manifests/2026-11-10/` | The public set includes the Echo fixture and `every-member.json`, a synthetic plugin covering the interface at that date. |
| `manifests/2026-11-10b/` | The door grown the same day for places and contexts: `every-member.json` again, now also with a sheet's `size` and `modal`, a view in the region `dialog`, a ribbon item that `opens` a view in place of an invocation, `with`, the subject a view is opened on, on a ribbon item and on a dock action, and a contextual tab (`context` with its view, hue and `on`). |
| `manifests/2026-11-10c/` | The door grown again that day: `every-member.json` with a ribbon item's `hue` and `size`, how its button is drawn, a `bare` sheet, and a dock action that is the part's own (`part`). |
| `manifests/2026-11-10d/` | The door grown for sharing's writing half: `every-member.json` with a share's `settle`, the command the core calls once when a publishing run of its stream ends. |
| `manifests/2026-11-10e/` | The door grown for part of a stream: `every-member.json` with a stream's `index` and a command whose `reads` hold a selection (conditions `is`, `from` and `has`, an order, a limit) and a count, with its `after`. |
| `manifests/2026-11-10f/` | The door grown for the deployment's own scope: `every-member.json` with a stream's `scope` (`project` said, and `deployment`), commands of that stream that take no project, and a share with no `pull` that publishes and settles it. |
| `manifests/2026-11-10g/` | The door grown for streams held on the device: `every-member.json` with a stream declared `device`, in each project, and one also of the deployment's own scope. |
| `manifests/2026-11-11/` | The door grown for what is selected and for Design's areas: `every-member.json` with a tab the selection keeps (`context` with `on: "selected"`, `of` and `facts`, no view) and its group and an item that opens a view, an area registered as an item of `frame.areas`, and a group of `frame.design` shown with that `area`. |
| `manifests/2026-11-11b/` | The door grown for a command that takes time: `every-member.json` with a command that declares `work`, so it answers at once and runs as work shown in Processing. |
| `manifests/2026-11-11c/` | The door grown for a parent and its children: `every-member.json` with a count whose condition on a text member binds to a `document` argument, as that document's key. |
| `manifests/2026-11-11d/` | The door grown for keyboard shortcuts: `every-member.json` with a ribbon item's `shortcut`. |
| `manifests/2026-11-11e/` | The door grown for several counts and several documents in one command: `every-member.json` with a second count of one stream under its own `name`, and an `array` argument whose items are `document` keys of one stream. |
| `manifests/2026-11-11f/` | The door grown for a page sized by its caller: `every-member.json` with a selection whose `limit_by` names an integer argument of its command. |
| `manifests/2026-11-11g/` | The door grown for one plugin's record pointing at another's: `every-member.json` with a `document` argument naming a stream another plugin declares. |
| `manifests/2026-11-11h/` | The door grown for a part lent to a ribbon group: `every-member.json` with a group's `slot` naming a view of the region `ribbon`. |
| `manifests/2026-11-11i/` | The door grown for the right dock: `every-member.json` with a view of the region `right`. |
| `manifests/2026-11-11j/` | The door grown for a command that changes a layer's features: `every-member.json` with a layer argument that `edits`. |
| `manifests/2026-11-11k/` | The door grown for files that go up: `every-member.json` with a share whose `blob_put` command sends one file of a record of its stream to the deployment. |
| `manifests/2026-11-11l/` | The door grown for a command handed several layers: `every-member.json` with an array argument whose items are layers. |
| `manifests/2026-11-11m/` | The door grown for a ribbon item drawn as its plugin answers: `every-member.json` with an item's `state`. |
| `manifests/2026-11-11n/` | The door grown for a tab kept by a document, such as a tool's session: `every-member.json` with a tab `on: document`, its `of` and `named`. |
| `manifests/2026-11-11o/` | The door grown for a command handed a file's start: `every-member.json` with a file argument's `head`. |
| `manifests/2026-11-11p/` | The door grown for a file kept with its start and for several files in one argument: `every-member.json` with a file argument's `keep` beside its `head`, and an array whose items are `file`. |
| `manifests/2026-11-11q/` | The door grown for an item that takes arguments from what is selected: `every-member.json` with a ribbon item's `selected`. |
| `manifests/2026-11-11r/` | The door grown for a command's own confirmation question: `every-member.json` with a command's `question` beside `confirmation: required`. |
| `manifests/2026-11-11s/` | The door grown for a command whose kernel may answer from what it worked out earlier: `every-member.json` with a command's `memo`. |
| `manifests/2026-11-12/` | The door grown for an item that takes its arguments from what is selected in any tab: `every-member.json` with a ribbon item's `of` beside `selected`. |
| `manifests/2026-11-12b/` | The door grown for reading the files a document names: `every-member.json` with a `document` argument that says `bytes: true`. |
| `manifests/2026-11-12c/` | The door grown for what is held on the device outside any project, used beside a project: `every-member.json` with a command that takes a project, a `document` of a stream that is both `scope: "deployment"` and `device: true`, writes that stream and one of the project's, and gives layers. |
| `manifests/2026-11-12d/` | The door grown for an item drawn as its symbol alone: `every-member.json` with a ribbon item's `icon_only`. |
| `manifests/2026-11-12e/` | The door grown for fetching a file a pulled document names: `every-member.json` with a share's `blob_get` and its command. |
| `manifests/2026-11-12f/` | The door grown for one pull that answers several streams: `every-member.json` with a share's `also`, and a share with no `pull` that publishes a project's stream another share's pull answers. |
| `manifests/2026-11-12g/` | The door grown for a command handed files the device did not hold yet: `every-member.json` with a `document` argument that says `fetch` beside `bytes`. |
| `manifests/2026-11-12h/` | The door grown for what a plugin asks an assistant to read first: `every-member.json` with the manifest's `guidance`. |
| `manifests/2026-11-12i/` | The door grown for a line of work named by what it works on: `every-member.json` with a command's `about` beside `work`. |
| `manifests/2026-11-13/` | The door grown for the frame's asks: `every-member.json` with a plugin's `leaving` (a read asked before a project is left), a ribbon item's `filled` (the read a form opens with) and an item's `state` that takes the `selection`. |
| `manifests/2026-11-13b/` | The door grown for a read across projects: `every-member.json` with a `document` argument whose `project` names a string argument holding the project its keys are read in. |
| `manifests/2026-11-15/` | The door grown for the Explorer: `every-member.json` with things (a kind within itself with its group, columns, view, open, pane, icon, order and `takes`, what a dropped file is handed to; a kind `within: ["*"]`), a tab kept by a selection of any kind (`of: "*"`), and an item of `*` whose selected arguments fill members of an object argument (`of.kind`, `of.id`). |
| `manifests/2026-11-16/` | The door grown for open data read by range: `every-member.json` with `reads_from`, the public places a plugin reads files from (`needs.public_ranges`). |
| `manifests/2026-11-19/` | The door grown for creating at any level: `every-member.json` with an offer that goes `into` a thing, a folder offering inside itself what its command does there, its argument named. |
| `manifests/2026-11-20/` | The door grown for named screens: `every-member.json` with a stream held on the device in each project declared `screen`, its documents kept apart for each screen. |
| `manifests/2026-11-22/` | The door grown for a reader of the whole catalogue and the models it speaks to: `every-member.json` with a reading command's `invokes_reads` (its module may ask for any command that reads), and the manifest's `speaks_to`, the addresses its part may send web requests to, one off this computer and one on its loopback. |
| `manifests/2026-11-23/` | The door grown for what a plugin brings beside its file: `every-member.json` with the manifest's `files` (each an https address, a SHA-256, a size, a licence and the name it is shown under) and `programs` (a program's builds by system, architecture and interface, each made of archives unpacked into one folder, with the file that runs: a gzipped tar, two archives together, a zip and a file laid as it is).

## Running it

```sh
cd core && cargo test -p ds-core-door -p ds-core-door-manifest --test frozen_tests
```
