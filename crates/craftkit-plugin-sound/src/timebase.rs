//! The **timebase** of a track: what it counts its beats in.
//!
//! The tree's timebase is `samples` or `ticks`: a track whose timebase is
//! `ticks` keeps its clips on the musical grid, and a track whose timebase
//! is `samples` keeps them on the clock. The timebase is a fact of the
//! **track**: it is held in the track's own payload beside its other facts,
//! and the track says what it counts in. A timebase that the battery does
//! not know is **refused** by name, and the track keeps what it had.
//!
//! # What the port found
//!
//! - **The tree keeps a flag; here the track keeps the name.** The tree's
//!   `track.timebase` takes a flag, `ticks`, and the track keeps a boolean;
//!   the plan's rule is that the track says what it counts in, and a name
//!   is what it says, so here the timebase is the string `samples` or
//!   `ticks`.
//! - **The tree's track is created with a timebase; here it is set.** The
//!   tree's `track.new` takes a timebase as one of its fields. Here the
//!   track is made with the default, `samples`, and the timebase is set by
//!   a command of its own.
//! - **A refusal keeps the old timebase.** Nothing is written before the
//!   track and the name are checked.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

use crate::TrackPayload;

/// The **timebases** the tree has: what a track counts its beats in.
pub(crate) const TIME_BASES: [&str; 2] = ["samples", "ticks"];

commands! {
    /// Set the **timebase** of a track: what it counts its beats in.
    ///
    /// A timebase is `samples` or `ticks`, and a timebase the battery does
    /// not know is **refused** by name: the track keeps what it had. A
    /// track that is not there and a node that is not a track are refused
    /// too, and nothing is written before the checks.
    sound.track.timebase.set {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Track", "Timebase"),
        params: {
            /// The track to set.
            track: NodeRef,
            /// Its timebase: `samples` or `ticks`.
            timebase: Text,
        },
        run: {
            let id = "sound.track.timebase.set".to_string();
            let track = self.track.0;
            let Some(node) = session.document().node(track) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no track `{track}`"),
                });
            };
            if node.kind != "sound.track" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{track}` is a `{}` and not a track", node.kind),
                });
            }
            let timebase = self.timebase.0.trim().to_string();
            if !TIME_BASES.contains(&timebase.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the timebase `{timebase}` is not one: a track counts its beats in {}",
                        TIME_BASES.join(" or ")
                    ),
                });
            }
            let mut payload = TrackPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            payload.timebase = timebase.clone();
            let data = payload.to_json();
            let Some(node) = session.document_mut()?.node_mut(track) else {
                return Err(EngineError::Failed {
                    id: "sound.track.timebase.set".to_string(),
                    message: format!("there is no track `{track}`"),
                });
            };
            node.data = data;
            Ok(Outcome::changed(format!("the track `{track}` counts its beats in {timebase}"))
                .with_data(json!({ "track": track, "timebase": timebase })))

        }
    }
}
