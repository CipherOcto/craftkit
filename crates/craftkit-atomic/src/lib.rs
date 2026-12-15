//! `craftkit-atomic` — a file is **replaced atomically**, or not at all.
//!
//! # What this is
//!
//! A file that is written where it stands is a file that may be **half
//! written**: the machine stops in the middle of the write, and the
//! file is left with the first half of the new contents and the second
//! half of the old ones. A file that is **replaced** is never in that
//! state: the new contents are written to a **stage** file beside it,
//! the stage is flushed to the disk, and the stage is then **renamed**
//! over the file. A rename is one thing that happens or does not
//! happen, and the file is either the old one or the new one.
//!
//! # The rules
//!
//! - The **stage** file is in the **same folder** as the file it
//!   replaces, so that the rename is a rename and not a copy across
//!   two disks.
//! - The stage is **flushed** before the rename, so that the new
//!   contents are on the disk before the file that names them is.
//! - A stage file that is **there already** is not written through:
//!   the writer tries another name.
//! - **A failure leaves the file alone.** Whatever went wrong, the file
//!   that was there is still there, with the bytes it had, and the stage
//!   file is taken away.
//! - The **permissions** of the file that is replaced are kept: the
//!   stage is given them before it is renamed over the file. A file
//!   that is new is **private** — it is the user's own file and nobody
//!   else's.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The most **bytes** of the name of the stage file.
///
/// The name of the stage file is the name of the file with a mark in
/// front of it and a number behind it, and a name that is too long is
/// a name the file system may refuse.
pub const MAX_ATOMIC_TEMP_BYTES: usize = 128;

/// The most **names** the writer tries for a stage file.
pub const MAX_ATOMIC_ATTEMPTS: usize = 8;

/// Why a file could not be replaced.
///
/// The only kind is the one the file system gives: the writer does not
/// make its own kinds of trouble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The file system said no.
    Io(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(message) => write!(f, "the file could not be replaced: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// **Replace** a file with bytes, or leave it alone.
///
/// The bytes are written to a stage file beside the file, the stage is
/// flushed, and the stage is renamed over the file. If anything goes
/// wrong, the file keeps the bytes it had.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    replace_with(path, |file| file.write_all(bytes))
}

/// **Replace** a file with what a writer writes, or leave it alone.
///
/// The writer is given the stage file, and the file is replaced only if
/// the writer finished and the stage was flushed.
pub fn replace_with(
    path: &Path,
    write: impl FnOnce(&mut File) -> Result<(), std::io::Error>,
) -> Result<(), Error> {
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    for attempt in 0..MAX_ATOMIC_ATTEMPTS {
        let name = temp_name(path, attempt);
        let candidate = folder.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(file) => {
                let result = fill(path, &candidate, file, write);
                if let Err(error) = result {
                    let _ = std::fs::remove_file(&candidate);
                    return Err(error);
                }
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(Error::Io(format!(
                    "the stage file `{}` could not be made: {error}",
                    candidate.display()
                )));
            }
        }
    }
    Err(Error::Io(format!("no stage file was free after {MAX_ATOMIC_ATTEMPTS} tries")))
}

/// The **stage** file: the bytes are written and flushed, the
/// permissions of the file that is replaced are given to it, and it is
/// renamed over the file.
fn fill(
    path: &Path,
    stage: &Path,
    mut file: File,
    write: impl FnOnce(&mut File) -> Result<(), std::io::Error>,
) -> Result<(), Error> {
    write(&mut file).map_err(|error| Error::Io(format!("the stage file could not be written: {error}")))?;
    file.flush().map_err(|error| Error::Io(format!("the stage file could not be flushed: {error}")))?;
    file.sync_all()
        .map_err(|error| Error::Io(format!("the stage file could not be flushed to the disk: {error}")))?;
    give_the_permissions(path, &file)?;
    drop(file);
    std::fs::rename(stage, path).map_err(|error| {
        Error::Io(format!("the stage file could not be renamed over `{}`: {error}", path.display()))
    })?;
    sync_the_folder(path);
    Ok(())
}

/// The **permissions** of the file that is replaced are given to the
/// stage; a file that is new is private.
fn give_the_permissions(path: &Path, file: &File) -> Result<(), Error> {
    match std::fs::metadata(path) {
        Ok(metadata) => {
            let permissions = metadata.permissions();
            file.set_permissions(permissions).map_err(|error| {
                Error::Io(format!("the stage file could not be given its permissions: {error}"))
            })?;
        }
        Err(_) => {
            // A file that is new is the user's own and nobody else's.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let permissions = std::fs::Permissions::from_mode(0o600);
                file.set_permissions(permissions).map_err(|error| {
                    Error::Io(format!("the stage file could not be made private: {error}"))
                })?;
            }
            #[cfg(not(unix))]
            {
                let _ = file;
            }
        }
    }
    Ok(())
}

/// The **folder** is flushed too, so that the name of the file is on
/// the disk as well as its bytes.
///
/// A folder that cannot be flushed is not a failure: the file is
/// replaced either way, and a machine that stops here leaves the old
/// name over the old bytes.
fn sync_the_folder(path: &Path) {
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    if let Ok(handle) = File::open(&folder) {
        let _ = handle.sync_all();
    }
}

/// The **name** of the stage file: the name of the file with a mark in
/// front of it and a number behind it.
pub fn temp_name(path: &Path, attempt: usize) -> String {
    let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
    let stem: String = name.chars().take(MAX_ATOMIC_TEMP_BYTES).collect();
    format!(".{stem}.{}-{attempt}.tmp", std::process::id())
}
