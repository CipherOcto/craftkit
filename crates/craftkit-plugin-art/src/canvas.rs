//! The **canvas size** of a project.
//!
//! The composition has a size — its width and its height, in pixels — and
//! that size is a setting of the project, not a place for any node: the
//! nodes of the art battery are at a time on the timeline, and the canvas
//! is what the composition is drawn into.
//!
//! # What the port found
//!
//! - **A canvas size is two whole numbers above zero.** The upstream
//!   carries a default of 1920 by 1080 and four presets; here the size
//!   is whatever the project says, and a size that is not a whole number
//!   above zero is refused rather than clamped.
//! - **The size is a setting of the project**, in the project's payload,
//!   and the project's own evaluation says what it is.
//! - **A preset is a size, not a kind.** The upstream names four presets
//!   and lets the caller pick one; here the caller names the width and
//!   the height, and a preset is a width and a height a front end may
//!   offer.
//!
//! # What it does not do
//!
//! - **There is no preset table in the crate.** The upstream's four
//!   presets are the front end's buttons; the rule is the two numbers.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::{self, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session};

/// **Set** the canvas size of a project.
#[derive(Command)]
#[command(
    id = "art.canvas.size",
    label = "Canvas size",
    area = "art",
    layer = "art",
    icon = "frame",
    mutates,
    undoable
)]
pub struct CanvasSize {
    /// The project.
    pub project: NodeRef,
    /// How wide the composition is, in pixels.
    pub width: Number,
    /// How tall the composition is, in pixels.
    pub height: Number,
}

impl CanvasSize {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.canvas.size";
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
        let width = side(self.width, "a width", ID)?;
        let height = side(self.height, "a height", ID)?;
        let Some(node) = session.document_mut()?.node_mut(project) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no project `{project}`"),
            });
        };
        node.data["canvas"] = json!({ "width": width, "height": height });
        Ok(Outcome::changed(format!("the canvas is {width} by {height}"))
            .with_data(serde_json::json!({ "project": project, "width": width, "height": height })))
    }
}

/// One side of the canvas: a whole number above zero.
fn side(value: Number, what: &str, id: &str) -> Result<u64, EngineError> {
    if !value.0.is_finite() || value.0 <= 0.0 || value.0.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a whole number of pixels above zero"),
        });
    }
    Ok(value.0 as u64)
}
