//! The **mode** an automation lane is in: off, read, touch, latch,
//! touch_latch, write or trim.
//!
//! The tree's automation mode is a closed enum on the track's mixer; the
//! plan's rule is that the mode of a **lane** is a fact of the session,
//! and the session says which mode a lane is in, so here the mode lives
//! in the lane's own payload beside its parameter and its breakpoints. A
//! mode the battery does not know is **refused** by name, and the lane
//! keeps what it had.
//!
//! # What the port found
//!
//! - **The tree's mode is the track's; here it is the lane's.** The
//!   tree's `mix.automation_mode` sets one mode on a track's mixer and
//!   every lane of the track follows it. The plan's rule names the mode
//!   of a **lane**, so each lane carries its own mode, and the lane's
//!   evaluation says it.
//! - **Seven modes, the same seven.** The tree's list is off, read,
//!   touch, latch, touch/latch, write and trim; here the same seven are
//!   named, with `touch_latch` spelled without the slash, and `read` is
//!   the default a document that names no mode is read in.
//! - **A refusal keeps the old mode.** Nothing is written before the
//!   name is checked, so a refused command leaves the lane as it was.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

use crate::mixer::{AUTOMATION_MODES, LanePayload};

commands! {
    /// **Set the automation mode** of a lane.
    ///
    /// The mode is one of `off`, `read`, `touch`, `latch`,
    /// `touch_latch`, `write` or `trim`, and a mode the battery does not
    /// know is **refused** by name: the lane keeps what it had. A node
    /// that is not there or is not a lane is refused by name too.
    sound.automation.mode.set {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Edit", "Automation"),
        params: {
            /// The lane whose mode is set.
            lane: NodeRef,
            /// The mode: `off`, `read`, `touch`, `latch`, `touch_latch`,
            /// `write` or `trim`.
            mode: Text,
        },
        run: {
            let id = "sound.automation.mode.set".to_string();
            let lane = self.lane.0;
            let node = session.document().node(lane).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no lane `{lane}`"),
            })?;
            if node.kind != "sound.lane" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{lane}` is a `{}` and not a lane", node.kind),
                });
            }
            let mode = self.mode.0.trim().to_string();
            if !AUTOMATION_MODES.contains(&mode.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the mode `{mode}` is not one: the modes are {}",
                        AUTOMATION_MODES.join(", ")
                    ),
                });
            }
            let mut payload = LanePayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            payload.mode = mode.clone();
            if let Some(node) = session.document_mut()?.node_mut(lane) {
                node.data = payload.to_json();
            }
            Ok(Outcome::changed(format!("the lane `{lane}` is in the mode `{mode}`"))
                .with_data(json!({ "lane": lane, "mode": mode })))

        }
    }
}
