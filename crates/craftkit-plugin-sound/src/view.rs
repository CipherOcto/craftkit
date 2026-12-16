//! **What the ruler and the counter show**: two names for how a number of
//! the timeline is written.
//!
//! The ruler counts by bars or by seconds, and the counter writes a place
//! in a format — bars and beats, minutes and seconds, a timecode, feet and
//! frames, or samples. Both are facts of the **session**: they belong in
//! the document, so that a file says how it was looked at, and the battery
//! owns them. A scale or a format the battery does not know is **refused**
//! by name and the session keeps what it had.
//!
//! # What the port found
//!
//! - **The ruler's scale and the counter's format are the session's.** The
//!   tree keeps them in its edit state as a ruler id and a time format;
//!   here they are two settings in the session's own payload, beside the
//!   sample rate and the grid.
//! - **A name that is not known is refused, not fallen back to.** The
//!   session's reader falls back to the default when a document names
//!   something this battery does not know — a document from outside is
//!   read within limits — but the commands refuse it, because a caller
//!   who names a format the battery does not have asked for something
//!   that does not exist.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Text};

use crate::{session_of, set_session};

/// The **scales** the ruler counts by.
const RULER_SCALES: [&str; 2] = ["bars", "seconds"];

/// The **formats** the counter writes a place in.
const COUNTER_FORMATS: [&str; 5] = ["bars_beats", "min_secs", "timecode", "feet_frames", "samples"];

commands! {
    /// **Set what the ruler shows**: the scale it counts by.
    ///
    /// A ruler counts by `bars` or by `seconds`, and a scale that is not
    /// one of them is **refused** by name: the session keeps its ruler.
    sound.ruler.set {
        area: "sound",
        layer: "sound",
        icon: "list",
        mutates,
        undoable,
        menu: ("View", "Ruler"),
        params: {
            /// The scale the ruler counts by: `bars` or `seconds`.
            scale: Text,
        },
        run: {
            let id = "sound.ruler.set".to_string();
            let scale = self.scale.0.trim().to_string();
            if !RULER_SCALES.contains(&scale.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "a ruler counts by bars or by seconds, and not by `{scale}`"
                    ),
                });
            }
            let mut settings = session_of(session.document());
            settings.ruler = scale.clone();
            set_session(session.document_mut()?, &settings);
            Ok(Outcome::changed(format!("the ruler counts by {scale}"))
                .with_data(json!({ "ruler": scale })))

        }
    }

    /// **Set what the counter shows**: the format a place is written in.
    ///
    /// The counter writes a place as bars and beats, minutes and seconds,
    /// a timecode, feet and frames, or samples, and a format that is not
    /// one of them is **refused** by name: the session keeps its counter.
    sound.counter.set {
        area: "sound",
        layer: "sound",
        icon: "list",
        mutates,
        undoable,
        menu: ("View", "Main Counter"),
        params: {
            /// The format the counter writes with.
            format: Text,
        },
        run: {
            let id = "sound.counter.set".to_string();
            let format = self.format.0.trim().to_string();
            if !COUNTER_FORMATS.contains(&format.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the format `{format}` is not one: the formats are {}",
                        COUNTER_FORMATS.join(", ")
                    ),
                });
            }
            let mut settings = session_of(session.document());
            settings.counter = format.clone();
            set_session(session.document_mut()?, &settings);
            Ok(Outcome::changed(format!("the counter writes its places as {format}"))
                .with_data(json!({ "format": format })))

        }
    }
}
