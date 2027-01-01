//! The commands a project on a server offers. Its few well-known files are copied into a folder that
//! only the user can enter, where the same detection as for this machine reads them. Nothing of them
//! is ever run here.

use super::scripts::FILES;
use crate::engine::stack_detector::{detect_stack, StackFingerprint, SIGNATURE_FILES};
use crate::engine::start_options::{self, OptionSpec, JUSTFILES, MAKEFILES};
use crate::error::{AppError, AppResult};
use crate::models::Remote;
use crate::services::remote::probe::clean;
use crate::services::remote::{Host, Sections};
use crate::services::runtime::Runtime;
use std::fs::{self, DirBuilder};
use std::hash::{BuildHasher, RandomState};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);

/// Read, if they aren't too long. Of the others only their being there counts.
const TEXTS: [&str; 4] = [
    "package.json",
    "composer.json",
    "Cargo.toml",
    "pyproject.toml",
];
/// What the detection looks for besides [`SIGNATURE_FILES`].
const OTHERS: [&str; 5] = [
    "deno.jsonc",
    "poetry.lock",
    "src/main.rs",
    "src-tauri/Cargo.toml",
    "uv.lock",
];

pub struct Commands {
    pub fingerprint: StackFingerprint,
    pub options: Vec<OptionSpec>,
}

fn texts<'a>() -> impl Iterator<Item = &'a str> {
    TEXTS.iter().chain(MAKEFILES).chain(JUSTFILES).copied()
}

fn others<'a>() -> impl Iterator<Item = &'a str> {
    let others = SIGNATURE_FILES.iter().chain(&OTHERS).copied();
    others.filter(|name| !TEXTS.contains(name))
}

/// Goes with everything in it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> std::io::Result<Self> {
        let name = format!("localdeck-files-{:016x}", RandomState::new().hash_one(()));
        let path = std::env::temp_dir().join(name);
        // Fails if someone else has made it, so nobody can have prepared it.
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Only names from the lists above become paths here, whatever the server answers.
fn copy(sections: &Sections, folder: &Path) -> std::io::Result<()> {
    let write = |name: &str, text: &[u8]| {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        // Where the case of a name doesn't count, the first one is the one that is used.
        if !path.exists() {
            fs::write(path, text)?;
        }
        Ok::<(), std::io::Error>(())
    };
    for name in texts() {
        let section = format!("text:{name}");
        if sections.has(&section) {
            write(name, sections.lines(&section).join("\n").as_bytes())?;
        }
    }
    let listed = |section: &str, name: &str| sections.lines(section).iter().any(|l| l == name);
    for name in texts().chain(others()) {
        if listed("folder", name) {
            fs::create_dir_all(folder.join(name))?;
        } else if listed("file", name) {
            write(name, b"")?;
        }
    }
    Ok(())
}

pub fn no_folder(root: &str) -> AppError {
    AppError::PathNotFound(format!("{root} (on the server)"))
}

impl Runtime {
    pub(super) fn commands_of(&self, remote: &Remote, root: &str) -> AppResult<Commands> {
        let mut input = vec![root];
        input.extend(texts());
        input.push("");
        input.extend(others());
        input.push("");
        let sections = self.ask_host(Host::Remote(remote), FILES, &input, TIMEOUT)?;
        if sections.has("no-folder") {
            return Err(no_folder(root));
        }
        read(&sections).map_err(|err| {
            AppError::Internal(format!("the project's files couldn't be read: {err}"))
        })
    }
}

pub fn read(sections: &Sections) -> std::io::Result<Commands> {
    let folder = Folder::new()?;
    copy(sections, &folder.0)?;
    let fingerprint = detect_stack(&folder.0);
    let mut options = start_options::discover(&folder.0, &fingerprint);
    for spec in &mut options {
        spec.option.detail = spec.option.detail.as_deref().map(clean);
    }
    Ok(Commands {
        fingerprint,
        options,
    })
}
