//! The **recovery list**: the saved copies that are there, and the discard.
//!
//! # What it is
//!
//! The autosave ([`crate::autosave`]) writes a copy of the document into a
//! folder. When the program starts again, a person needs to know which
//! copies are there and what they hold — and then either keep one or throw
//! it away. This module is the reading half: `doc.recovery.list` names
//! every saved copy in a folder and nothing else, and
//! `doc.recovery.discard` takes one copy away.
//!
//! # The rules
//!
//! - **The list names every saved copy that is there and nothing else.**
//!   A file in the folder is a copy when its name ends with
//!   [`crate::autosave::AUTOSAVE_SUFFIX`]; anything else in the folder is
//!   not a copy and is not listed.
//! - **A copy that is missing is reported as missing, not as an error
//!   that stops the listing.** A copy whose file has gone, cannot be read
//!   or does not read back as a document is one entry with `missing:
//!   true`; the other copies are still listed.
//! - **A copy that is not discarded is kept.** The list changes nothing;
//!   the discard takes one copy away and leaves the others untouched.
//! - **Only a saved copy is discarded.** A file without the autosave
//!   suffix is refused by name, so the command cannot delete something
//!   that is not a copy.
//!
//! # What it does not do
//!
//! - **It does not open a copy into the session.** Reading a saved copy
//!   back into a document is the caller's work with
//!   [`crate::format::read_document`]; the list says what is there.
//! - **It does not decide when the copies are made**; that is the
//!   autosave's command.

use std::path::Path;

use craftkit_derive::Command;

use crate::autosave::{AUTOSAVE_SUFFIX, MAX_AUTOSAVE_BYTES, copy_name};
use crate::format::read_document;
use crate::{EngineError, Outcome, Session, Text};

/// One entry of the recovery list: a copy that is there, or a copy that
/// is missing.
fn entry_of(session: &Session, path: &Path, name: &str) -> crate::serde_json::Value {
    let path_text = path.to_string_lossy().to_string();
    let missing = |message: String| {
        crate::serde_json::json!({
            "path": path_text,
            "name": name,
            "missing": true,
            "error": message,
        })
    };
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => return missing(format!("the copy cannot be read: {error}")),
    };
    if metadata.len() > MAX_AUTOSAVE_BYTES {
        return missing(format!(
            "the copy is {} bytes, and the bound is {MAX_AUTOSAVE_BYTES}",
            metadata.len()
        ));
    }
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => return missing(format!("the copy cannot be read: {error}")),
    };
    let value: crate::serde_json::Value = match crate::serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(error) => return missing(format!("the copy is not a document: {error}")),
    };
    match read_document(&value, session.formats(), session.migrations()) {
        Ok(document) => {
            let format = value.get("format").and_then(|tag| tag.as_str()).unwrap_or_default();
            crate::serde_json::json!({
                "path": path_text,
                "name": name,
                "missing": false,
                "bytes": bytes.len(),
                "document": document.name,
                "nodes": document.nodes.len(),
                "format": format,
            })
        }
        Err(message) => missing(format!("the copy is not a document: {message}")),
    }
}

/// **List** the saved copies in a folder.
///
/// A copy whose file is gone or does not read back is one entry with
/// `missing: true`; the listing does not stop for it.
#[derive(Command)]
#[command(id = "doc.recovery.list", area = "doc", icon = "list", menu("File"))]
pub struct RecoveryList {
    /// The folder the copies are kept in.
    pub folder: Text,
}

impl RecoveryList {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "doc.recovery.list";
        let folder = crate::autosave::copy_folder(&self.folder.0, ID)?;
        let folder_path = Path::new(&folder);
        let mut copies: Vec<(String, std::path::PathBuf)> = Vec::new();
        match std::fs::read_dir(folder_path) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry.map_err(|error| EngineError::Failed {
                        id: ID.to_string(),
                        message: format!("the recovery folder `{folder}` cannot be read: {error}"),
                    })?;
                    let file_name = entry.file_name().to_string_lossy().to_string();
                    let Some(name) = file_name.strip_suffix(AUTOSAVE_SUFFIX) else { continue };
                    copies.push((name.to_string(), entry.path()));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!("the recovery folder `{folder}` cannot be read: {error}"),
                });
            }
        }
        copies.sort_by(|left, right| left.0.cmp(&right.0));
        let entries: Vec<crate::serde_json::Value> =
            copies.iter().map(|(name, path)| entry_of(session, path, name)).collect();
        let count = entries.len();
        let missing =
            entries.iter().filter(|entry| entry["missing"] == crate::serde_json::Value::Bool(true)).count();
        Ok(Outcome::new(format!("the recovery list has {count} copy(ies) in `{folder}`, {missing} missing"))
            .with_data(crate::serde_json::json!({
                "folder": folder,
                "copies": entries,
                "count": count,
                "missing": missing,
            })))
    }
}

/// **Discard** one saved copy.
///
/// Only a file with the autosave suffix is taken away; a copy that is not
/// there, a directory and a file that is not a copy are refused by name.
#[derive(Command)]
#[command(id = "doc.recovery.discard", area = "doc", icon = "trash", menu("File"))]
pub struct RecoveryDiscard {
    /// The copy to discard.
    pub path: Text,
}

impl RecoveryDiscard {
    fn run(&self, _session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "doc.recovery.discard";
        let path_text = self.path.0.trim().to_string();
        if path_text.is_empty() {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: "a discard names a saved copy".to_string(),
            });
        }
        let path = Path::new(&path_text);
        let name = match path.file_name().and_then(|name| name.to_str()) {
            Some(name) => name.to_string(),
            None => {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!("`{path_text}` is not a saved copy"),
                });
            }
        };
        let Some(copy) = name.strip_suffix(AUTOSAVE_SUFFIX) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!(
                    "`{path_text}` is not a saved copy: it does not end with `{AUTOSAVE_SUFFIX}`"
                ),
            });
        };
        let _ = copy_name(copy, ID)?;
        let metadata = std::fs::metadata(path).map_err(|error| EngineError::Failed {
            id: ID.to_string(),
            message: format!("there is no saved copy at `{path_text}`: {error}"),
        })?;
        if !metadata.is_file() {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("`{path_text}` is not a saved copy"),
            });
        }
        std::fs::remove_file(path).map_err(|error| EngineError::Failed {
            id: ID.to_string(),
            message: format!("the saved copy `{path_text}` cannot be discarded: {error}"),
        })?;
        Ok(Outcome::new(format!("the saved copy `{path_text}` is discarded"))
            .with_data(crate::serde_json::json!({ "path": path_text, "name": copy })))
    }
}
