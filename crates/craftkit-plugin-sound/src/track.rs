//! The **track's own facts**: its phase, its input trim, its comment and
//! its colour.
//!
//! A track carries four facts of its own that have nothing to do with
//! its clips, its sends or its routing: the **phase** (a sign and not a
//! level), the **input trim** (the level before the inserts), the
//! **comment** a person leaves on it and the **colour** the timeline
//! draws it with. Each is a command of its own here, so that an agent
//! that wants to invert a phase does not have to rewrite the trim as
//! well.
//!
//! # What the port found
//!
//! - **The phase is a sign.** The tree's mixer keeps a flag and clamps
//!   nothing; here the phase is written as a sign — one is ordinary and
//!   minus one is inverted — and a number that is not a sign is
//!   **refused**. Zero has no sign and two is not a polarity.
//! - **The trim is refused, not clamped.** The tree's own `mix.trim`
//!   pulls a number into its range; here a trim outside the tree's
//!   range is refused and the track keeps the trim it had.
//! - **The colour is the kit's appearance.** The tree keeps a colour
//!   field on the track; the kit already says how every node is drawn —
//!   an appearance is the colour a node is filled with — so the colour
//!   of a track is the appearance of the track node, written by
//!   `sound.track.color` and read back the same way as any other node's.
//!   A colour is written `#rrggbb`, the way a person writes one, and a
//!   colour that is not one is refused.
//! - **A comment is text or nothing.** The tree's comment is a string
//!   that may be empty; here an empty comment takes the comment away,
//!   and a track with no comment has none rather than an empty string.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Appearance, Colour, EngineError, Fill, FormatValue, NodeRef, Number, Outcome, Text};

use crate::TrackPayload;

/// The lowest **trim** a track may have, in decibels.
///
/// The tree's own floor: a trim below it is refused.
const MIN_TRIM_DB: f64 = -144.0;

/// The highest **trim** a track may have, in decibels.
const MAX_TRIM_DB: f64 = 24.0;

commands! {
    /// Set a track's **phase**.
    ///
    /// The phase is a sign and not a level: the sound is the same and
    /// upside down. One leaves the sound as it is and minus one inverts
    /// it, and a phase that is not a sign is **refused**.
    sound.track.phase {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Track", "Phase"),
        params: {
            /// The track to set.
            track: NodeRef,
            /// Its phase: one is ordinary and minus one is inverted.
            phase: Number,
        },
        run: {
            let id = "sound.track.phase".to_string();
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
            let asked = self.phase.0;
            if !asked.is_finite() || !(asked == 1.0 || asked == -1.0) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a phase is a sign: one or minus one, and {asked} is not"),
                });
            }
            let inverted = asked < 0.0;
            let mut payload = TrackPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            payload.phase_invert = inverted;
            let data = payload.to_json();
            let Some(node) = session.document_mut()?.node_mut(track) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no track `{track}`"),
                });
            };
            node.data = data;
            Ok(Outcome::changed(format!("the track `{track}` is inverted: {inverted}"))
                .with_data(json!({ "track": track, "phase": if inverted { -1 } else { 1 }, "inverted": inverted })))

        }
    }

    /// Set a track's **input trim**.
    ///
    /// The trim is the level of the track's **input**, before its
    /// inserts. The tree's trim runs from minus one hundred and
    /// forty-four decibels to twenty-four, and a trim outside that is
    /// **refused** and not pulled to the edge.
    sound.track.trim {
        area: "sound",
        layer: "sound",
        icon: "sliders",
        mutates,
        undoable,
        menu: ("Track", "Input Trim"),
        params: {
            /// The track to set.
            track: NodeRef,
            /// Its trim, in decibels: from minus one hundred and forty-four
            /// to twenty-four.
            db: Number,
        },
        run: {
            let id = "sound.track.trim".to_string();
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
            let decibels = self.db.0;
            if !decibels.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&decibels) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a trim is a number of decibels from minus one hundred and forty-four to twenty-four"
                        .to_string(),
                });
            }
            let mut payload = TrackPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            payload.trim_db = decibels;
            let data = payload.to_json();
            let Some(node) = session.document_mut()?.node_mut(track) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no track `{track}`"),
                });
            };
            node.data = data;
            Ok(Outcome::changed(format!("the track `{track}` is trimmed to {decibels} decibels"))
                .with_data(json!({ "track": track, "trim_db": decibels })))

        }
    }

    /// Set a track's **comment**.
    ///
    /// A comment is what a person says about the track. An empty comment
    /// takes the comment away: a track with no comment has none, and not
    /// an empty string.
    sound.track.comment {
        area: "sound",
        layer: "sound",
        icon: "pencil",
        mutates,
        undoable,
        menu: ("Track", "Comment"),
        params: {
            /// The track to comment.
            track: NodeRef,
            /// What to say about it; empty takes the comment away.
            comment: Text,
        },
        run: {
            let id = "sound.track.comment".to_string();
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
            let comment = if self.comment.0.trim().is_empty() { None } else { Some(self.comment.0.clone()) };
            let mut payload = TrackPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            payload.comment = comment.clone();
            let data = payload.to_json();
            let Some(node) = session.document_mut()?.node_mut(track) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no track `{track}`"),
                });
            };
            node.data = data;
            Ok(Outcome::changed(format!("the track `{track}` is commented"))
                .with_data(json!({ "track": track, "comment": comment })))

        }
    }

    /// Set a track's **colour**.
    ///
    /// The colour is the **appearance** of the track node: the kit
    /// already says how every node is drawn, and a track's colour is the
    /// same fact under the track's own name. The colour is written
    /// `#rrggbb` and a text that is not one is **refused**.
    sound.track.color {
        area: "sound",
        layer: "sound",
        icon: "pencil",
        mutates,
        undoable,
        menu: ("Track", "Color"),
        params: {
            /// The track to colour.
            track: NodeRef,
            /// Its colour, as `#rrggbb`.
            color: Text,
        },
        run: {
            let id = "sound.track.color".to_string();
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
            let colour = Colour::from_hex(&self.color.0)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let mut appearance = node.appearance.clone().unwrap_or_else(|| Appearance::filled(colour));
            appearance.fill = Fill::Solid(colour);
            let shown = appearance.to_json();
            let Some(node) = session.document_mut()?.node_mut(track) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no track `{track}`"),
                });
            };
            node.appearance = Some(appearance);
            Ok(Outcome::changed(format!("the track `{track}` is coloured {}", self.color.0))
                .with_data(json!({ "track": track, "color": self.color.0, "appearance": shown })))

        }
    }
}
