//! The **edit mode**: how the edits are made — shuffle, slip, spot, grid
//! or relative_grid.
//!
//! The tree's editor makes its edits in one of five modes, and the mode
//! is a fact of the session: the tree's `edit.mode` sets it on the
//! session's edit state. Here the mode is a fact of the session's own
//! settings, in the document's payload, so a file says which mode the
//! edits were made in, and the session reports it beside its other
//! settings. A mode the battery does not know is **refused** by name, and
//! the session keeps what it had.
//!
//! # What the port found
//!
//! - **Five modes, the same five.** The tree's list is shuffle, slip,
//!   spot, grid and relative_grid; here the same five are named, and a
//!   document that names no mode, or one the battery does not know, is
//!   read as `slip`.
//! - **The mode is a name, not a flag.** The tree's `edit.mode` also sets
//!   the session's snap-to-grid flag and its relative-grid flag, and
//!   refuses shuffle while the shuffle lock is on. Here the mode is one
//!   name in the session's settings and nothing else is touched: the
//!   grid is the session's grid, and snapping belongs to it.
//! - **A refusal keeps the old mode.** Nothing is written before the name
//!   is checked, so a refused command leaves the session as it was.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Text};

use crate::{EDIT_MODES, session_of, set_session};

commands! {
    /// **Set the edit mode** of the session.
    ///
    /// The mode is one of `shuffle`, `slip`, `spot`, `grid` or
    /// `relative_grid`, and a mode the battery does not know is **refused**
    /// by name: the session keeps the mode it had.
    sound.edit.mode.set {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Edit", "Edit Mode"),
        params: {
            /// The mode: `shuffle`, `slip`, `spot`, `grid` or
            /// `relative_grid`.
            mode: Text,
        },
        run: {
            let id = "sound.edit.mode.set".to_string();
            let mode = self.mode.0.trim().to_string();
            if !EDIT_MODES.contains(&mode.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the mode `{mode}` is not one: the modes are {}",
                        EDIT_MODES.join(", ")
                    ),
                });
            }
            let mut settings = session_of(session.document());
            settings.edit_mode = mode.clone();
            set_session(session.document_mut()?, &settings);
            Ok(Outcome::changed(format!("the edit mode is `{mode}`"))
                .with_data(json!({ "mode": mode })))

        }
    }
}
