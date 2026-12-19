//! The **pre-roll**: a length of time the session plays before the
//! playhead.
//!
//! The pre-roll is a fact of the **session**: it belongs in the document,
//! so that a file says how long the session plays before the playhead, and
//! the battery owns it. A length that is not a length — a negative number,
//! a number past the end of time — is **refused**, and the session keeps
//! what it had.
//!
//! # What the port found
//!
//! - **The tree's pre-roll is a position in samples; here it is a length
//!   in samples.** The tree's `options.pre_roll` reads a position and
//!   pulls a negative one up to zero; here a negative length is **refused**
//!   — a negative length is not a length — and the session keeps its
//!   pre-roll.
//! - **The tree's pre-roll is not undoable; here it is a setting like the
//!   other settings.** Every mutating command of the battery is undoable,
//!   and the pre-roll changes the session's own payload like the ruler and
//!   the counter do.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Number, Outcome};

use crate::{samples, session_of, set_session};

commands! {
    /// Set the **pre-roll**: how long the session plays before the
    /// playhead.
    ///
    /// The length is in samples, and it is a length of time: a negative
    /// number is **refused**, a number past the end of time is refused,
    /// and the session keeps the pre-roll it had. Nothing is written
    /// before the length is checked.
    sound.preroll.set {
        area: "sound",
        layer: "sound",
        icon: "play",
        mutates,
        undoable,
        menu: ("Options", "Pre-Roll"),
        params: {
            /// How long the pre-roll is, in samples.
            length: Number,
        },
        run: {
            let id = "sound.preroll.set".to_string();
            let length = match samples(self.length.0, "the pre-roll") {
                Ok(length) => length,
                Err(EngineError::Failed { message, .. }) => {
                    return Err(EngineError::Failed { id, message });
                }
                Err(other) => return Err(other),
            };
            if length < 0 {
                return Err(EngineError::Failed {
                    id,
                    message: "a pre-roll is a length of time, and a negative number is not one".to_string(),
                });
            }
            let mut settings = session_of(session.document());
            settings.pre_roll = length;
            set_session(session.document_mut()?, &settings);
            Ok(Outcome::changed(format!("the pre-roll is {length} samples"))
                .with_data(json!({ "pre_roll": length })))

        }
    }
}
