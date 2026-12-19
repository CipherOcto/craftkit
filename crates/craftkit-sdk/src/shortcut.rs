//! The **keyboard shortcuts**: a key names a command.
//!
//! A shortcut is a mapping from a **key** — `Space`, `Cmd+Shift+Z` — to a
//! **command** the tree has. The command is named by its id, and the
//! registry is the list of the commands the tree has: a shortcut that
//! names a command the tree does not have is **refused by that name**.
//!
//! The bindings are a fact of the **session**: the document's payload
//! keeps the table under the SDK's own key, `craftkit/shortcuts` — the way
//! the view is kept under `craftkit/view` — so a file carries its bindings
//! and two plugins cannot collide by accident.
//!
//! # The rules
//!
//! - a key is trimmed, is not empty, is at most [`MAX_SHORTCUT_CHARS`]
//!   characters long and holds no control characters;
//! - a shortcut names a command, and a command that is not in the
//!   registry is refused by name;
//! - a key **bound twice** is refused, and the refusal names the command
//!   it is bound to already;
//! - nothing is written before every check.
//!
//! # What is not here
//!
//! There is no unbinding and no list: this arc is the binding of a
//! shortcut, and the table is read from the document. The commands the
//! registry declares with a default key keep it; a binding made here is
//! the session's own and is not written into the registry.

use craftkit_derive::Command;

use crate::{EngineError, Outcome, Session, Text};

/// The key the SDK writes the shortcut table under.
///
/// It is namespaced, because the payload is shared: a plugin that writes
/// a table of its own writes under a name of its own.
pub const SHORTCUTS_KEY: &str = "craftkit/shortcuts";

/// The longest a key may be, in characters.
pub const MAX_SHORTCUT_CHARS: usize = 64;

/// **Bind** a key to a command: the shortcut names a command.
///
/// The key is trimmed, and a key that is empty, longer than
/// [`MAX_SHORTCUT_CHARS`] characters or holding a control character is
/// refused. The command must be one the tree has: a command id that the
/// registry does not know is refused by name. A key that is bound
/// already is refused, and the refusal names the command that holds it.
/// Nothing is written before every check.
#[derive(Command)]
#[command(id = "sdk.shortcut.bind", area = "sdk", icon = "pencil", menu("Shortcuts"), mutates, undoable)]
pub struct BindShortcut {
    /// The key, or the combination of keys: `Space`, `Cmd+Shift+Z`.
    pub key: Text,
    /// The command the key runs: an id the tree has.
    pub command: Text,
}

impl BindShortcut {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "sdk.shortcut.bind";
        let key = self.key.0.trim().to_string();
        if key.is_empty() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a shortcut needs a key".to_string(),
            });
        }
        if key.chars().count() > MAX_SHORTCUT_CHARS {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("a key is at most {MAX_SHORTCUT_CHARS} characters long"),
            });
        }
        if key.chars().any(char::is_control) {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a key holds no control characters".to_string(),
            });
        }
        let command = self.command.0.trim().to_string();
        if command.is_empty() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a shortcut names a command".to_string(),
            });
        }
        if session.registry().get(&command).is_none() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("there is no command `{command}`"),
            });
        }
        // The table the document holds: absent is an empty table, and a
        // value that is not a table is not a table of shortcuts.
        let held = session.document().data.get(SHORTCUTS_KEY).cloned();
        let mut table = match held {
            None | Some(crate::serde_json::Value::Null) => crate::serde_json::Map::new(),
            Some(crate::serde_json::Value::Object(table)) => table,
            Some(_) => {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the document's shortcuts are not a table".to_string(),
                });
            }
        };
        if let Some(existing) = table.get(&key).and_then(|command| command.as_str()) {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the key `{key}` is bound to `{existing}` already"),
            });
        }
        table.insert(key.clone(), crate::serde_json::Value::String(command.clone()));
        let document = session.document_mut()?;
        if !document.data.is_object() {
            document.data = crate::serde_json::Value::Object(crate::serde_json::Map::new());
        }
        document.data[SHORTCUTS_KEY] = crate::serde_json::Value::Object(table);
        Ok(Outcome::changed(format!("the key `{key}` runs `{command}`")).with_data(
            crate::serde_json::json!({
                "key": key,
                "command": command,
            }),
        ))
    }
}
