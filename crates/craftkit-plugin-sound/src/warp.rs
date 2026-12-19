//! **Removing a warp** from a clip: the clip plays its source as it is
//! again.
//!
//! The tree's warp is `clip.elastic_properties`: it renders the material
//! with a pitch-preserving stretch into a new source, makes the clip
//! longer, and remembers the original source, offset and length in the
//! edit state. The tree's `clip.remove_warp` sets the stretch to one,
//! puts the remembered original back while its file is still there, and
//! clamps the fades that no longer fit; when the original file is gone it
//! keeps the rendered audio and only clears the stretch.
//!
//! # What the warp is here
//!
//! Here a clip's warp is its **stretch** — how much longer it is played
//! than the source it plays — and the material is derived from the source
//! and the stretch when it is played. There is no rendered file and no
//! edit state to remember the original in: the original was never put
//! aside. Removing the warp is therefore setting the stretch back to one,
//! and every other fact of the clip is left as it was.
//!
//! The **track's** elastic algorithm is the track's business: a track
//! that stretches its clips with the pitch kept still does, and removing
//! a warp from one clip does not change the track.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome};

use crate::ClipPayload;

commands! {
    /// **Remove the warp** from a clip.
    ///
    /// The clip's stretch is set back to one and the clip plays its
    /// source as it is. Its source, its offset, its length, its gain, its
    /// fades, its pitch and its processes are left as they were.
    ///
    /// A clip that is not there, a node that is not a clip, a clip that
    /// plays no source, a clip whose content is locked and a clip that is
    /// not warped are all **refused** by name, and a refused command
    /// leaves the clip exactly as it was.
    sound.clip.warp.remove {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Clip", "Remove Warp"),
        params: {
            /// The clip whose warp is removed.
            clip: NodeRef,
        },
        run: {
            let id = "sound.clip.warp.remove".to_string();
            let clip = self.clip.0;
            let Some(node) = session.document().node(clip) else {
                return Err(EngineError::Failed {
                    id,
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
            if payload.source.is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip `{clip}` plays no source: there is no warp to remove"),
                });
            }
            if crate::locks::edit_is_locked(&payload) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the clip `{clip}` is locked: its sound is finished"),
                });
            }
            if (payload.stretch - 1.0).abs() <= f64::EPSILON {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip `{clip}` is not warped: there is no warp to remove"),
                });
            }
            let before = payload.stretch;
            payload.stretch = 1.0;
            if let Some(node) = session.document_mut()?.node_mut(clip) {
                node.data = payload.to_json();
            }
            Ok(Outcome::changed(format!("removed the warp of the clip `{clip}`"))
                .with_data(json!({ "clip": clip, "stretch": 1.0, "was": before })))

        }
    }
}
