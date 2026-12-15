//! The **settings** of a project: one record, edited.
//!
//! A project carries the settings of its composition in its payload: the
//! frame rate, the time base, the canvas size, the background and the
//! guides. This module is the command that edits the record, and the
//! record it gives back is the whole of what the project says.
//!
//! # What the port found
//!
//! - **The settings are one record on the project.** The upstream's
//!   project carries a settings object beside its metadata and its
//!   scenes; here the project is a node, and the record is its payload.
//! - **The frame rate and the time base the battery already carried are
//!   in the record**, beside the canvas, the background and the guides
//!   the other commands of this wave set.
//! - **A setting that is not given is not changed.** Each setting is
//!   optional in the command, and an absent one is left as it was: a
//!   setting is never zeroed by not being mentioned.
//!
//! # What it does not do
//!
//! - **The canvas size has its own command**, and so do the background
//!   and the guides: this command edits the two settings of the time
//!   base — the frame rate and the ticks in a second — and reads the
//!   record whole.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::{self, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session};

/// **Edit** the settings of a project.
#[derive(Command)]
#[command(
    id = "art.project.settings",
    label = "Project settings",
    area = "art",
    layer = "art",
    icon = "sliders",
    mutates,
    undoable
)]
pub struct ProjectSettings {
    /// The project.
    pub project: NodeRef,
    /// The frame rate, in frames a second.
    pub fps: Option<Number>,
    /// How many ticks are in a second.
    pub ticks_per_second: Option<Number>,
}

impl ProjectSettings {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.project.settings";
        let project = self.project.0;
        let node = session.document().node(project).ok_or_else(|| EngineError::Failed {
            id: ID.to_string(),
            message: format!("there is no project `{project}`"),
        })?;
        if node.kind != "art.project" {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("`{project}` is not a project"),
            });
        }
        let fps = match &self.fps {
            Some(fps) => Some(above_zero(*fps, "a frame rate", ID)?),
            None => None,
        };
        let ticks = match &self.ticks_per_second {
            Some(ticks) => Some(above_zero(*ticks, "a tick rate", ID)?),
            None => None,
        };
        let Some(node) = session.document_mut()?.node_mut(project) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no project `{project}`"),
            });
        };
        if let Some(fps) = fps {
            node.data["fps"] = json!(fps);
        }
        if let Some(ticks) = ticks {
            node.data["ticks_per_second"] = json!(ticks);
        }
        // The **record**: the whole of what the project says about its
        // settings, read back from the payload.
        let settings = json!({
            "fps": node.data.get("fps").cloned().unwrap_or(serde_json::Value::Null),
            "ticks_per_second": node.data.get("ticks_per_second").cloned().unwrap_or(serde_json::Value::Null),
            "canvas": node.data.get("canvas").cloned().unwrap_or(serde_json::Value::Null),
            "background": node.data.get("background").cloned().unwrap_or(serde_json::Value::Null),
            "guides": node.data.get("guides").cloned().unwrap_or(serde_json::Value::Null),
        });
        Ok(Outcome::changed(format!("edited the settings of the project `{project}`"))
            .with_data(json!({ "project": project, "settings": settings })))
    }
}

/// A setting that is a whole number above zero.
fn above_zero(value: Number, what: &str, id: &str) -> Result<u64, EngineError> {
    if !value.0.is_finite() || value.0 <= 0.0 || value.0.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a whole number above zero"),
        });
    }
    Ok(value.0 as u64)
}
