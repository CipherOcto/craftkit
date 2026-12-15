//! The **autosave**: a document written down without being asked.
//!
//! # What it is
//!
//! A crash loses whatever was not written down. The upstream's modeller
//! writes its design to a recovery folder while a person works, and offers
//! the copies back when the program starts again. This module is the
//! writing half: `doc.autosave.write` puts the session's document into a
//! folder as a **saved copy**, and the copy is a normal craftkit document
//! that reads back as the document that was written.
//!
//! # The rules
//!
//! - **The write is whole or nothing.** The copy is written through
//!   [`craftkit_atomic::replace`]: the bytes go to a stage file beside the
//!   copy, the stage is flushed, and the stage is renamed over the copy.
//!   A write that is interrupted leaves the previous copy whole and never
//!   a half file.
//! - **A copy has a name.** The name is the document's own when the caller
//!   does not give one; a name that is empty or that names a path is
//!   refused by name.
//! - **A path that cannot be written is refused**, not swallowed: a folder
//!   that cannot be made or a copy that cannot be replaced is an error.
//! - **A copy is a document, in the oldest format that loses nothing**,
//!   so a program that knows an older version can read it back — the same
//!   rule the bundle follows.
//!
//! # What it does not do
//!
//! - **It does not decide when to run.** The command writes one copy when
//!   it is called; the clock and the interval are a front end's business.
//! - **It does not list or discard** the copies: that is
//!   [`crate::recovery`]'s work.

use std::path::PathBuf;

use craftkit_derive::Command;

use crate::format::{newest_format, write_document, write_document_oldest};
use crate::{EngineError, Outcome, Session, Text};

/// The suffix every autosaved copy carries.
///
/// The recovery list reads the folder by this suffix, and a file without
/// it is not a saved copy.
pub const AUTOSAVE_SUFFIX: &str = ".autosave.json";

/// The most bytes an autosave copy may hold when it is read back.
///
/// The bound is the reader's, checked before a copy is read: a file that
/// is larger than this is reported as missing rather than read into
/// memory.
pub(crate) const MAX_AUTOSAVE_BYTES: u64 = 64 * 1024 * 1024;

/// The name of a copy, checked.
///
/// A copy's name is one part of a file name: it may not be empty, and it
/// may not name a path.
pub(crate) fn copy_name(name: &str, command: &str) -> Result<String, EngineError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: "an autosave copy has a name".to_string(),
        });
    }
    if name == "." || name == ".." || name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("`{name}` is not a name a copy can have"),
        });
    }
    Ok(name.to_string())
}

/// The folder a copy is kept in, checked.
pub(crate) fn copy_folder(folder: &str, command: &str) -> Result<String, EngineError> {
    let folder = folder.trim();
    if folder.is_empty() {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: "an autosave is written into a folder".to_string(),
        });
    }
    Ok(folder.to_string())
}

/// The path of one copy in a folder.
pub(crate) fn copy_path(folder: &str, name: &str) -> PathBuf {
    PathBuf::from(folder).join(format!("{name}{AUTOSAVE_SUFFIX}"))
}

/// **Write** the document down as a saved copy, whole or nothing.
///
/// The copy goes into the folder under the name given, or under the
/// document's own name when no name is given. A copy of the same name is
/// replaced atomically; a copy of another name is untouched.
#[derive(Command)]
#[command(id = "doc.autosave.write", area = "doc", icon = "save", menu("File"))]
pub struct AutosaveWrite {
    /// The folder the copies are kept in.
    pub folder: Text,
    /// The name of the copy. Without it, the document's own name.
    pub name: Option<Text>,
}

impl AutosaveWrite {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "doc.autosave.write";
        let folder = copy_folder(&self.folder.0, ID)?;
        let requested = match &self.name {
            Some(name) => name.0.clone(),
            None => session.document().name.clone(),
        };
        let name = copy_name(&requested, ID)?;
        let Some(newest) = newest_format(session.formats(), "craftkit") else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: "this session has no format to write the document in".to_string(),
            });
        };
        session.document().check_bounds().map_err(|message| EngineError::Failed {
            id: ID.to_string(),
            message: format!("the document cannot be written: {message}"),
        })?;
        let (written, _) =
            write_document_oldest(session.document(), session.formats(), session.migrations(), "craftkit")
                .unwrap_or_else(|| (write_document(session.document(), newest), newest.version));
        let format = written.get("format").and_then(|tag| tag.as_str()).unwrap_or_default().to_string();
        let bytes = written.to_string().into_bytes();
        let folder_path = PathBuf::from(&folder);
        std::fs::create_dir_all(&folder_path).map_err(|error| EngineError::Failed {
            id: ID.to_string(),
            message: format!("the autosave folder `{folder}` cannot be made: {error}"),
        })?;
        let path = copy_path(&folder, &name);
        craftkit_atomic::replace(&path, &bytes).map_err(|error| EngineError::Failed {
            id: ID.to_string(),
            message: format!("the autosave copy `{}` cannot be written: {error}", path.display()),
        })?;
        let path_text = path.to_string_lossy().to_string();
        Ok(Outcome::new(format!("the document is autosaved to `{path_text}`")).with_data(
            crate::serde_json::json!({
                "folder": folder,
                "name": name,
                "path": path_text,
                "bytes": bytes.len(),
                "format": format,
                "document": session.document().name,
                "nodes": session.document().nodes.len(),
            }),
        ))
    }
}
