//! **Turning the volume automation of a clip into the clip's gain**: the
//! curve becomes one level, and the lanes it replaced are gone.
//!
//! A clip may carry automation of its own — the lanes under the clip — and
//! a volume lane moves the clip's level in decibels. The clip's gain is one
//! level too, and when the volume lane says one level, the lane is a gain
//! written as a curve: turning the automation into the gain adds that level
//! to the clip's gain and takes the lane away. A lane that is a curve from
//! one level to another has no single level to give, and is **refused**:
//! a clip's gain is one number, and a conversion that dropped the shape of
//! the curve would be a conversion that lied about what was heard.
//!
//! # What the port found
//!
//! - **The tree's coalesce folds into a clip gain envelope; here a clip's
//!   gain is one level.** The tree's
//!   `edit.automation_coalesce_volume_to_clip_gain` adds the track's volume
//!   lane to every clip's gain curve and resets the fader. Here the clip
//!   carries a volume lane of its own, and its gain is one level, so the
//!   conversion is the level the lane says: a constant lane becomes the
//!   clip's gain and is taken away, and a lane that changes over the clip
//!   is refused rather than truncated to one level.
//! - **The tree coalesces the track's lane; here it is the clip's.** The
//!   tree folds the track's volume lane into the clips of the track. The
//!   plan's rule names the volume automation of a **clip**, so here the
//!   lanes are the clip's own — the lanes under the clip — and the track's
//!   lane is left where it is.
//! - **A refused conversion changes nothing.** The clip, the lane and the
//!   lane's breakpoints are all checked before anything is written, so a
//!   refused conversion leaves the clip and its lanes exactly as they were.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome};

use crate::ClipPayload;
use crate::gain::{MAX_GAIN_DB, MIN_GAIN_DB};
use crate::mixer::{LanePayload, lanes_of};

commands! {
    /// Turn the **volume automation of a clip** into the clip's gain.
    ///
    /// The clip's own volume lane is read: when it says one level, that
    /// level is added to the clip's gain and the lane is **taken away**.
    /// A clip that is not there, a node that is not a clip, a clip with no
    /// volume automation, a clip with more than one volume lane, a lane
    /// with no breakpoints and a lane that changes over the clip are all
    /// **refused** by name, and a gain that would fall outside the clip's
    /// range is refused too — nothing is written before every check.
    sound.automation.to.clip.gain {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Edit", "Automation"),
        params: {
            /// The clip whose volume automation is turned into its gain.
            clip: NodeRef,
        },
        run: {
            let id = "sound.automation.to.clip.gain".to_string();
            let clip = self.clip.0;
            let Some(node) = session.document().node(clip) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no clip `{clip}`"),
                });
            };
            if node.kind != "sound.clip" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{clip}` is a `{}` and not a clip", node.kind),
                });
            }
            let mut payload = ClipPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            // The clip's own volume lanes: the lanes under the clip.
            let lanes: Vec<(u64, LanePayload)> = lanes_of(session.document(), clip)
                .into_iter()
                .filter(|(_, lane)| lane.param == "volume")
                .collect();
            let Some((lane_id, lane)) = lanes.first().cloned() else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip `{clip}` has no volume automation to turn into its gain"),
                });
            };
            if lanes.len() > 1 {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the clip `{clip}` carries {} volume lanes: a clip's gain is one level",
                        lanes.len()
                    ),
                });
            }
            let Some((_, first)) = lane.points.first() else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the volume lane `{lane_id}` has no breakpoints, and a lane with none says nothing"),
                });
            };
            if lane.points.iter().any(|(_, value)| value != first) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the volume lane `{lane_id}` changes over the clip: a clip's gain is one level, and \
                         a curve cannot be turned into it"
                    ),
                });
            }
            let gain = payload.gain_db + *first;
            if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "a gain is from {MIN_GAIN_DB} to {MAX_GAIN_DB} decibels, and {gain} is not one"
                    ),
                });
            }
            payload.gain_db = gain;
            let data = payload.to_json();
            let Some(node) = session.document_mut()?.node_mut(clip) else {
                return Err(EngineError::Failed {
                    id: "sound.automation.to.clip.gain".to_string(),
                    message: format!("there is no clip `{clip}`"),
                });
            };
            node.data = data;
            session.document_mut()?.remove_node(lane_id);
            Ok(Outcome::changed(format!(
                "the clip `{clip}` carries the volume automation in its gain: {gain} decibels"
            ))
            .with_data(json!({ "clip": clip, "gain_db": gain, "removed": [lane_id] })))

        }
    }
}
