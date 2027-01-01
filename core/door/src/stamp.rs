//! The stamp: a plugin file says the oldest platform it runs on, and the door
//! writes that itself when the file is built.
//!
//! A plugin is proven against one platform: the door it was compiled with.
//! `needs.core` in its manifest says that version, and a core older than it
//! never takes the file (plugin-door.md, "A file says the oldest platform it
//! runs on"). Written by hand in a manifest the value was kept by nobody: on
//! 21 November 2026 the day's catalogue said none for seven plugins and a
//! version fourteen releases old for two more, so an application of the day
//! before was offered that day's plugins, took them, and failed inside a
//! command. So it is no longer written: [`ds_part!`](crate::ds_part) puts it
//! into the manifest it embeds, from the door's own version, as the file is
//! compiled, in the place of whatever a manifest still says there. Nothing
//! rewrites a built file, and a core of any age reads the value where it
//! always read it.
//!
//! Everything here runs at compile time, on bytes: the manifest is JSON text
//! the plugin's crate includes, and a `static` in a link section must be a
//! constant.

/// The door's contract (`X.Y.Z`): the oldest core that runs a plugin file compiled with this door,
/// written into its manifest as `needs.core`.
///
/// **It moves only when such a file may emit or expect what an older core refuses or gets wrong**: a
/// type that crosses, a member of a manifest, a value of a closed list, an install check. What an older
/// core leaves alone and does without moves no number, nor does a helper, nor a release of the runtime,
/// the store, `ds` or a shell: plugins stay as they are across those.
///
/// Last door contract change: `v1.4.540` (`Thing::menu` holds branches, `{id, label, items}`,
/// beside the ids of items: an older core cannot read such a kind and sets it aside; and
/// `RibbonGroup::floating`, the explicit opt-in for the single floating bar:
/// `left | context | view`). Before it, `v1.4.533` (`RibbonItem::shortcut` accepts two small letters
/// separated by one space, such as `a i`: older cores refuse a manifest carrying one).
/// Before it, `v1.4.532` (`Property::governed`: a string argument that names a project the backend
/// governs; a core before it sets the command aside), and `v1.4.498` (`model.tags` added `kind` and
/// `definition` arguments in `v1.4.495`, `artifact.keep` added 5-tuple source evidence in `v1.4.496`,
/// `layer.changes` and pane schema alignment landed in `v1.4.497`, and visibility policy 0 landed in
/// `v1.4.498`; older cores before `v1.4.498` reject plugins invoking `model.tags` with
/// `definition`/`kind`, so plugins compiled against this door stamp at least `1.4.498`, and `ds_part!`
/// also honors an explicit higher `DS_CORE_NEEDS` build-time floor).
/// What moved it before, and what was looked at and did not, is in this file's history.
pub const DOOR_CONTRACT_VERSION: &str = "1.4.540";

/// The oldest platform version a plugin compiled with this door crate runs on,
/// written into `needs.core` by [`ds_part!`](crate::ds_part). Defaults to
/// [`DOOR_CONTRACT_VERSION`] so routine platform patch releases never hold back
/// already-compatible plugins, and may be raised (never lowered) at build time
/// via `DS_CORE_NEEDS`.
pub const BUILT_FOR: &str = at_least(DOOR_CONTRACT_VERSION, option_env!("DS_CORE_NEEDS"));

const fn trim_version(mut s: &str) -> &str {
    while let Some((first, _)) = s.as_bytes().split_first() {
        if is_space(*first) {
            s = s.split_at(1).1;
        } else {
            break;
        }
    }
    while let Some((last, _)) = s.as_bytes().split_last() {
        if is_space(*last) {
            s = s.split_at(s.len() - 1).0;
        } else {
            break;
        }
    }
    if let Some((&b'v', _)) = s.as_bytes().split_first() {
        s = s.split_at(1).1;
    }
    s
}

const fn parse_triple(bytes: &[u8]) -> Option<[u64; 3]> {
    let mut parts = [0u64; 3];
    let mut part = 0usize;
    let mut digits = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() {
            let Some(mul) = parts[part].checked_mul(10) else {
                return None;
            };
            let Some(sum) = mul.checked_add((b - b'0') as u64) else {
                return None;
            };
            parts[part] = sum;
            digits += 1;
        } else if b == b'.' {
            if digits == 0 || part >= 2 {
                return None;
            }
            part += 1;
            digits = 0;
        } else {
            return None;
        }
        i += 1;
    }
    if part == 2 && digits > 0 {
        Some(parts)
    } else {
        None
    }
}

/// Effective `needs.core` version stamped by [`ds_part!`](crate::ds_part): the greater of
/// [`BUILT_FOR`] and an optional plugin/CI build-time floor (`DS_CORE_NEEDS`, e.g. from
/// `PLATFORM.needs`). Never lowers the stamp below [`BUILT_FOR`] and ignores malformed values.
pub const fn built_for_with(needs: Option<&'static str>) -> &'static str {
    at_least(BUILT_FOR, needs)
}

const fn at_least(base: &'static str, needs: Option<&'static str>) -> &'static str {
    let Some(raw) = needs else {
        return base;
    };
    let candidate = trim_version(raw);
    let (Some(least), Some(cand)) = (
        parse_triple(base.as_bytes()),
        parse_triple(candidate.as_bytes()),
    ) else {
        return base;
    };
    let higher = cand[0] > least[0]
        || (cand[0] == least[0] && cand[1] > least[1])
        || (cand[0] == least[0] && cand[1] == least[1] && cand[2] > least[2]);
    if higher { candidate } else { base }
}

/// What goes in, and where: nothing; the member `needs` with `core` in it,
/// after the manifest's opening brace; `core`, after the opening brace of
/// the `needs` the manifest already has; or the version alone, in the place
/// of a value someone typed there (`len` bytes of it, its quotes included).
/// `more` says a member follows, so a comma is written after what goes in.
#[derive(Clone, Copy)]
enum Plan {
    Nothing,
    Needs { at: usize, more: bool },
    Core { at: usize, more: bool },
    Value { at: usize, len: usize },
}

const NEEDS_OPEN: &[u8] = b"\"needs\":{\"core\":\"";
const NEEDS_CLOSE: &[u8] = b"\"}";
const CORE_OPEN: &[u8] = b"\"core\":\"";
const CORE_CLOSE: &[u8] = b"\"";
const QUOTE: &[u8] = b"\"";

const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// The first place at or after `at` that is not white space.
const fn skip_space(text: &[u8], mut at: usize) -> usize {
    while at < text.len() && is_space(text[at]) {
        at += 1;
    }
    at
}

/// The place after the string that opens at `at` (a `"`), or the text's end
/// when it never closes.
const fn after_string(text: &[u8], at: usize) -> usize {
    let mut i = at + 1;
    while i < text.len() {
        match text[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    text.len()
}

/// Whether the string that opens at `at` is exactly `"<word>"`.
const fn string_is(text: &[u8], at: usize, word: &[u8]) -> bool {
    if at + word.len() + 2 > text.len() || text[at] != b'"' || text[at + word.len() + 1] != b'"' {
        return false;
    }
    let mut i = 0;
    while i < word.len() {
        if text[at + 1 + i] != word[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Where the value of the member `key` of the object opened at `open` (a
/// `{`) starts; the text's length when that object has no such member.
/// Strings are stepped over whole and nested values by their depth, so a
/// brace or the key's word inside a text, or in a deeper object, is not
/// taken for the member.
const fn member(text: &[u8], open: usize, key: &[u8]) -> usize {
    let mut depth = 1usize;
    let mut i = open + 1;
    while i < text.len() && depth > 0 {
        match text[i] {
            b'"' => {
                let end = after_string(text, i);
                if depth == 1 && string_is(text, i, key) {
                    let colon = skip_space(text, end);
                    if colon < text.len() && text[colon] == b':' {
                        return skip_space(text, colon + 1);
                    }
                }
                i = end;
            }
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    text.len()
}

/// Whether `version` is numbers and dots, the only text ever written into a
/// manifest: `1.4.81`.
const fn is_version(version: &[u8]) -> bool {
    let mut i = 0;
    let mut digits = 0;
    while i < version.len() {
        match version[i] {
            b'0'..=b'9' => digits += 1,
            b'.' => {}
            _ => return false,
        }
        i += 1;
    }
    digits > 0
}

const fn plan(manifest: &[u8], version: &[u8]) -> Plan {
    if !is_version(version) {
        return Plan::Nothing;
    }
    let open = skip_space(manifest, 0);
    if open >= manifest.len() || manifest[open] != b'{' {
        return Plan::Nothing;
    }
    let needs = member(manifest, open, b"needs");
    if needs >= manifest.len() {
        let next = skip_space(manifest, open + 1);
        return Plan::Needs {
            at: open + 1,
            more: next < manifest.len() && manifest[next] != b'}',
        };
    }
    // A `needs` that is no object is the manifest's fault, for the door's
    // check to say.
    if manifest[needs] != b'{' {
        return Plan::Nothing;
    }
    // A `core` someone typed can only be wrong, and would keep the true one
    // out: where it is a text, the door's own takes its place.
    let core = member(manifest, needs, b"core");
    if core < manifest.len() {
        if manifest[core] != b'"' {
            return Plan::Nothing;
        }
        let end = after_string(manifest, core);
        if end - core < 2 || manifest[end - 1] != b'"' {
            return Plan::Nothing;
        }
        return Plan::Value {
            at: core,
            len: end - core,
        };
    }
    let next = skip_space(manifest, needs + 1);
    Plan::Core {
        at: needs + 1,
        more: next < manifest.len() && manifest[next] != b'}',
    }
}

/// Where a manifest is stamped and with how much, found by one reading of
/// its text: a plugin's manifest may be a megabyte, and this is worked out
/// while its crate is compiled, so the text is read once and then copied in
/// blocks.
#[derive(Clone, Copy)]
pub struct Stamp {
    plan: Plan,
    /// How many bytes go in, and how many of the manifest's give way.
    put: usize,
    gone: usize,
}

impl Stamp {
    /// How long a manifest of `manifest` bytes is once stamped: its own
    /// length where nothing is stamped.
    pub const fn len(self, manifest: usize) -> usize {
        manifest - self.gone + self.put
    }
}

/// Where and how `manifest` is stamped with `version`, `needs.core: "<version>"`: in the place of
/// a value the manifest says there itself. Nowhere for a manifest that is no JSON object, and for
/// a version that is not numbers and dots (a door whose build says none).
pub const fn stamp_of(manifest: &[u8], version: &str) -> Stamp {
    let version = version.as_bytes();
    let plan = plan(manifest, version);
    let (put, gone) = match plan {
        Plan::Nothing => (0, 0),
        Plan::Needs { more, .. } => (
            NEEDS_OPEN.len() + version.len() + NEEDS_CLOSE.len() + more as usize,
            0,
        ),
        Plan::Core { more, .. } => (
            CORE_OPEN.len() + version.len() + CORE_CLOSE.len() + more as usize,
            0,
        ),
        Plan::Value { len, .. } => (version.len() + 2, len),
    };
    Stamp { plan, put, gone }
}

/// `manifest` stamped as `stamp` says, for a `static` of
/// [`Stamp::len`] bytes: what stands before the place, what goes in, what
/// stands after what gave way.
pub const fn stamped_with<const N: usize>(manifest: &[u8], version: &str, stamp: Stamp) -> [u8; N] {
    let version = version.as_bytes();
    let mut out = [0u8; N];
    let (at, open, close) = match stamp.plan {
        Plan::Nothing => {
            out.copy_from_slice(manifest);
            return out;
        }
        Plan::Needs { at, .. } => (at, NEEDS_OPEN, NEEDS_CLOSE),
        Plan::Core { at, .. } => (at, CORE_OPEN, CORE_CLOSE),
        Plan::Value { at, .. } => (at, QUOTE, QUOTE),
    };
    let (before, rest) = out.split_at_mut(at);
    before.copy_from_slice(manifest.split_at(at).0);
    let (put, after) = rest.split_at_mut(stamp.put);
    let (put_open, rest) = put.split_at_mut(open.len());
    put_open.copy_from_slice(open);
    let (put_version, rest) = rest.split_at_mut(version.len());
    put_version.copy_from_slice(version);
    let (put_close, comma) = rest.split_at_mut(close.len());
    put_close.copy_from_slice(close);
    // What is left of the room is the comma written when a member follows.
    if !comma.is_empty() {
        comma[0] = b',';
    }
    after.copy_from_slice(manifest.split_at(at + stamp.gone).1);
    out
}

/// The same as [`stamped_with`], where no constant is needed: what a tool or a
/// test reads a plugin's manifest as after its build.
pub fn stamped_manifest(manifest: &[u8], version: &str) -> Vec<u8> {
    let stamp = stamp_of(manifest, version);
    let (at, open, close) = match stamp.plan {
        Plan::Nothing => return manifest.to_vec(),
        Plan::Needs { at, .. } => (at, NEEDS_OPEN, NEEDS_CLOSE),
        Plan::Core { at, .. } => (at, CORE_OPEN, CORE_CLOSE),
        Plan::Value { at, .. } => (at, QUOTE, QUOTE),
    };
    let mut out = Vec::with_capacity(stamp.len(manifest.len()));
    out.extend_from_slice(&manifest[..at]);
    out.extend_from_slice(open);
    out.extend_from_slice(version.as_bytes());
    out.extend_from_slice(close);
    if out.len() < at + stamp.put {
        out.push(b',');
    }
    out.extend_from_slice(&manifest[at + stamp.gone..]);
    out
}
