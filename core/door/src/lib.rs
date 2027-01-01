//! The plugin door: what crosses between the core and a part.
//!
//! This crate is the only one of the core that is compiled into a plugin. It holds the call a part is
//! handed and the answer it gives (`call.rs`), what makes a function a plugin's file ([`ds_part!`]), and
//! the few things both sides must read alike. What a plugin declares, with the checks of it, is
//! `ds-core-door-manifest` beside it (`manifest/`): the core reads that, and a plugin's own tests.
//!
//! Readers tolerate unknown members. Members are added, never renamed or removed.

#![forbid(unsafe_code)]

mod call;
mod kept;
/// A person as the product shows them: their look (an animal in a ring) and the name a person reads.
pub mod person;
mod stamp;
mod text;

pub use call::*;
pub use kept::{Kept, KeptLayers, withheld};
pub use stamp::{
    BUILT_FOR, DOOR_CONTRACT_VERSION, Stamp, built_for_with, stamp_of, stamped_manifest,
    stamped_with,
};
pub use text::{ENGLISH, Text};

pub use serde_json::{Map, Value};

/// The arguments of one invocation: a JSON object.
pub type Args = Map<String, Value>;

/// The group of the Design tab that lists the areas: a plugin registers its area as an item of it.
pub const AREAS_GROUP: &str = "frame.areas";

/// The core's stream of every kind's model heads (public-plugin-specification.md, "Kinds"): any
/// plugin's command may read it, whole, by a selection or by a count, and only the core writes it.
pub const MODEL_HEADS: &str = "model.heads";

/// The core's record, held on this device alone, of the save of each model this device holds and
/// draws (its revision, version, save, digest, who saved it and when, and when it was taken),
/// keyed by the model's id. Only the core writes it: on a save made here, and when a command whose
/// `model.heads` argument says `takes` has its answer kept. `model.list` reads it beside the head
/// and says the copy drawn and any newer save of the project.
pub const MODEL_HELD: &str = "model.held";

/// The most bytes of UTF-8 a removal's reason may be (the backend contract's delete `reason`).
pub const REMOVAL_REASON_BYTES: usize = 512;

/// The core's stream of what is made from the project's models and from the project
/// (public-plugin-specification.md, "Artifacts"), keyed `<source>/<kind>[/<slot>]`: any plugin's
/// command may read it by a selection, a count or a document argument, never whole, and only the
/// core writes it (`artifact.keep`). A core released before it refuses such a read.
pub const ARTIFACT_RECORDS: &str = "artifact.records";

/// The project identifier naming the signed-in person's own personal scope across the core and
/// backend: isolated to the verified caller, never shared with another person or administrator.
pub const PERSONAL_PROJECT: &str = "_mine";

/// How many members a selected thing's `facts`, or a tab's, may hold.
pub const FACTS_LIMIT: usize = 8;

/// The most commands one command may declare it invokes, and the most it
/// may ask for in one answer.
pub const INVOKES_LIMIT: usize = 16;

/// The most files one answer may ask to be brought to the device (`Needs::bring`).
pub const BRING_LIMIT: usize = 1_000;

/// The most commands one answer asks to be invoked once it is kept (`Reply::then`).
pub const THEN_LIMIT: usize = 4;

/// The language an output made for a project is worded in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputLanguage {
    /// The language of the output itself: what a writer of it writes in.
    pub output: String,
    /// The language the product's own words in that output are said in:
    /// `output` where the product speaks it, else the first of the
    /// project's languages it speaks, else the person's.
    pub words: String,
}

/// The language tag's first part, in small letters: `fr` of `fr-TD`.
fn spoken_as(tag: &str) -> String {
    tag.split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The language of an output made for the project of a call: `asked` when
/// the command was asked one, else the project's own (the first it holds),
/// else the person's. `project` is what the call was handed
/// ([`ModuleCall::project_languages`]), `person` its `language`, `speaks`
/// the languages the product's words exist in (`["en", "fr"]`). One the
/// project does not hold is `Err` with the languages it holds, for the
/// command's refusal and its remedy; a project that holds none takes any.
pub fn output_language(
    project: &[String],
    person: &str,
    asked: Option<&str>,
    speaks: &[&str],
) -> Result<OutputLanguage, Vec<String>> {
    let output = match asked.map(str::trim).filter(|asked| !asked.is_empty()) {
        // As the project writes it; else the first it holds of that language.
        Some(asked) => match project
            .iter()
            .find(|held| held.eq_ignore_ascii_case(asked))
            .or_else(|| {
                project
                    .iter()
                    .find(|held| spoken_as(held) == asked.to_ascii_lowercase())
            }) {
            Some(held) => held.clone(),
            None if project.is_empty() => asked.to_owned(),
            None => return Err(project.to_vec()),
        },
        None => project.first().cloned().unwrap_or_else(|| person.to_owned()),
    };
    let speaks_it = |tag: &str| speaks.iter().any(|spoken| *spoken == spoken_as(tag));
    let words = if speaks_it(&output) {
        spoken_as(&output)
    } else {
        project
            .iter()
            .find(|held| speaks_it(held))
            .map(|held| spoken_as(held))
            .unwrap_or_else(|| person.to_owned())
    };
    Ok(OutputLanguage { output, words })
}

/// The refusal code a module part gives when the bytes it was handed are not
/// a call. The core never sends such bytes, so it is a defect either way.
pub const UNREADABLE_CALL: &str = "unreadable_call";

/// The whole of a Rust part's side of the binding, without the raw memory:
/// reads one call, runs `handler` on it, and writes
/// the answer. [`ds_part!`] wraps it in the module's exports.
pub fn answer_call(call: &[u8], handler: impl Fn(&ModuleCall) -> Answer) -> Vec<u8> {
    let answer: ModuleAnswer = match serde_json::from_slice::<ModuleCall>(call) {
        Ok(call) => handler(&call).into(),
        Err(_) => Err::<Reply, _>(Refusal::new(
            UNREADABLE_CALL,
            "The part was handed bytes that are not a call.",
        ))
        .into(),
    };
    // Serializing a JSON value cannot fail; an empty answer would be read as
    // a failed part, which is the truth if it ever did.
    serde_json::to_vec(&answer).unwrap_or_default()
}

/// The most one frame of a native build's call may hold: far more than the
/// core hands any call, so only a broken length is refused.
#[cfg(not(target_arch = "wasm32"))]
const NATIVE_FRAME_LIMIT: u64 = 1 << 32;

/// The whole of a kernel's native build (core kernel-bindings.md, "One source,
/// two bindings"): answers the calls framed on `input` on `output`, one at a
/// time and in order, until `input` ends between two frames. A frame is eight
/// bytes, the length as an unsigned little-endian integer, then that many
/// bytes. A call's bytes are exactly those the core gives a module's
/// `ds_part_call` and an answer's exactly what [`answer_call`] gives, so the
/// two builds of one kernel answer the same bytes. Each answer is flushed
/// before the next call is read.
#[cfg(not(target_arch = "wasm32"))]
pub fn serve_native(
    handler: impl Fn(&ModuleCall) -> Answer,
    input: &mut impl std::io::Read,
    output: &mut impl std::io::Write,
) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    loop {
        // The length, or the end of the calls when none begins.
        let mut length = [0u8; 8];
        let mut read = 0;
        while read < length.len() {
            match input.read(&mut length[read..])? {
                0 if read == 0 => return Ok(()),
                0 => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedEof,
                        "a call's length was cut short",
                    ));
                }
                n => read += n,
            }
        }
        let length = u64::from_le_bytes(length);
        if length > NATIVE_FRAME_LIMIT {
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!("a call of {length} bytes is more than any call"),
            ));
        }
        let mut call =
            vec![0u8; usize::try_from(length).map_err(|_| Error::from(ErrorKind::InvalidData))?];
        input.read_exact(&mut call)?;
        let answer = answer_call(&call, &handler);
        output.write_all(&(answer.len() as u64).to_le_bytes())?;
        output.write_all(&answer)?;
        output.flush()?;
    }
}

/// A kernel's native build as its program runs it: [`serve_native`] on
/// standard input and output. Standard output carries frames only: a kernel's
/// own words go to standard error. Ends with success when the calls end, and
/// with failure, said on standard error, when they cannot be read or answered.
#[cfg(not(target_arch = "wasm32"))]
pub fn serve_native_stdio(handler: impl Fn(&ModuleCall) -> Answer) -> std::process::ExitCode {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut output = std::io::BufWriter::new(stdout.lock());
    match serve_native(handler, &mut stdin.lock(), &mut output) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("The native plugin stopped: {fault}.");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Makes a Rust crate a plugin file: the module's exports around one handler
/// from a call to an answer, and the plugin's manifest in
/// the `ds.manifest` custom section, so one ordinary build for
/// `wasm32-unknown-unknown` gives the complete file.
/// The manifest is embedded stamped: saying `needs.core`, the version of
/// the door it is compiled with ([`BUILT_FOR`]), so a core older than what
/// the file was proven against never takes it.
///
/// ```ignore
/// fn answer(call: &ds_core_door::ModuleCall) -> ds_core_door::Answer { … }
/// ds_core_door::ds_part!(answer, manifest = include_bytes!("../manifest.json"));
/// ```
///
/// The exports read and write the module's own memory, which needs `unsafe`
/// in the plugin's crate; it is confined to these four functions. On any other
/// target the macro gives instead `ds_part_native`, the program of the kernel's
/// native build (core kernel-bindings.md): a plugin that has one names it in a
/// binary built with its `native` feature,
///
/// ```ignore
/// fn main() -> std::process::ExitCode { the_plugin::ds_part_native() }
/// ```
///
/// so the same handler answers the same bytes in both builds.
#[macro_export]
macro_rules! ds_part {
    ($handler:path, manifest = $manifest:expr) => {
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            // On wasm32 a link_section static becomes a custom section and
            // nothing else. #[used] would also keep a copy in memory.
            // The manifest goes in STAMPED: it says `needs.core`, the door
            // this file is compiled with, which nobody writes by hand (the
            // `stamp` module says why).
            // A manifest may be a megabyte and is read once here, while the
            // crate is compiled: longer than the compiler lets a constant
            // take unless it is told this one is meant.
            #[allow(long_running_const_eval)]
            const DS_BUILT_FOR: &str = $crate::built_for_with(option_env!("DS_CORE_NEEDS"));
            #[allow(long_running_const_eval)]
            const DS_STAMP: $crate::Stamp = $crate::stamp_of($manifest, DS_BUILT_FOR);
            #[allow(dead_code)]
            #[unsafe(link_section = "ds.manifest")]
            static DS_MANIFEST: [u8; DS_STAMP.len($manifest.len())] =
                $crate::stamped_with($manifest, DS_BUILT_FOR, DS_STAMP);

            /// Room for `len` bytes, which the caller fills and later frees.
            #[allow(unsafe_code)]
            #[unsafe(no_mangle)]
            pub extern "C" fn ds_part_alloc(len: u32) -> u32 {
        let room = ::std::vec![0u8; len as usize].into_boxed_slice();
                ::std::boxed::Box::into_raw(room) as *mut u8 as u32
            }

            /// Gives back room made by `ds_part_alloc` or an answer.
            #[allow(unsafe_code)]
            #[unsafe(no_mangle)]
            pub extern "C" fn ds_part_free(ptr: u32, len: u32) {
                let slice = ::std::ptr::slice_from_raw_parts_mut(ptr as *mut u8, len as usize);
                // SAFETY: the caller hands back exactly what this module gave
                // out, with its length.
                drop(unsafe { ::std::boxed::Box::from_raw(slice) });
            }

            /// Answers the call at `ptr`; the result packs the answer's
            /// address and length as `address << 32 | length`.
            #[allow(unsafe_code)]
            #[unsafe(no_mangle)]
            pub extern "C" fn ds_part_call(ptr: u32, len: u32) -> u64 {
                // SAFETY: the caller wrote `len` bytes at `ptr`, in room this
                // module gave out.
                let call = unsafe { ::std::slice::from_raw_parts(ptr as *const u8, len as usize) };
                let answer = $crate::answer_call(call, $handler).into_boxed_slice();
                let length = answer.len() as u64;
                let address = ::std::boxed::Box::into_raw(answer) as *mut u8 as u32 as u64;
                (address << 32) | length
            }
        };

        /// The program of this kernel's native build: the door's calls
        /// answered on standard input and output by the same handler as the
        /// module's (core kernel-bindings.md, "One source, two bindings").
        #[cfg(not(target_arch = "wasm32"))]
        pub fn ds_part_native() -> ::std::process::ExitCode {
            $crate::serve_native_stdio($handler)
        }
    };
}
