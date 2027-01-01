//! The core's own version, `DS_CORE_VERSION`, for a plugin's `needs.core` to be compared with: the
//! release's own (the variable set where the core is built), else the tag the product pins the
//! platform at (its `PLATFORM.lock`, `datasolutions-platform vX.Y.Z <sha>`), else the platform's own
//! nearest tag.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=DS_CORE_VERSION");
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let version = std::env::var("DS_CORE_VERSION")
        .ok()
        .filter(|version| !version.trim().is_empty())
        .or_else(|| locked(here))
        .or_else(|| tagged(here));
    println!(
        "cargo:rustc-env=DS_CORE_VERSION={}",
        version.unwrap_or_default().trim()
    );
}

/// The tag a product's `PLATFORM.lock` pins, a few folders up.
fn locked(here: &Path) -> Option<String> {
    let lock = here
        .ancestors()
        .take(5)
        .map(|at| at.join("PLATFORM.lock"))
        .find(|lock| lock.is_file())?;
    println!("cargo:rerun-if-changed={}", lock.display());
    std::fs::read_to_string(&lock)
        .ok()?
        .split_whitespace()
        .nth(1)
        .map(str::to_owned)
}

/// The platform's own nearest tag, where it is a git checkout.
fn tagged(here: &Path) -> Option<String> {
    let out = Command::new("git")
        .args(["describe", "--tags", "--abbrev=0", "--match", "v*"])
        .current_dir(here)
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
