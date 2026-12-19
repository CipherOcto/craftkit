//! The **transport** of a sequence: playing and stopping.
//!
//! The transport is a fact about **where the playhead is**. The tree keeps
//! its transport beside the session — whether it plays and the frame it
//! plays at — and asks the host's engine to start and stop the sound; the
//! headless tree queues a request and nothing plays it.
//!
//! Here the battery has no engine to ask, so the transport is a **fact of
//! the sequence**, kept beside the playhead in the sequence's payload:
//! playing says whether it plays, and the playhead is the frame it plays
//! from. **Play** starts it from the playhead it is at, or from the frame
//! asked for; **stop** stops it and leaves the playhead where it was left.
//!
//! # What the port found
//!
//! - **The tree queues a request for the host; here there is no host.**
//!   The tree's `transport.play` and `transport.stop` push a request for
//!   the engine and change nothing in the document; the host reports the
//!   playhead back as the sound plays. This battery has no sound playing
//!   and no engine to ask, so the transport is a **fact of the sequence**
//!   and the playhead is the frame the transport stands at.
//! - **The playhead is where the transport is.** The tree's `transport.play`
//!   takes a place to play from and the request carries it; here that
//!   place is the sequence's playhead, and playing from a frame moves the
//!   playhead there, in the same way `film.playhead.set` does.
//! - **A failure writes nothing.** A frame that is not a whole number and
//!   a sequence that is not there are refused before the sequence is
//!   written, so a refused play or stop leaves the playhead and the
//!   transport exactly as they were.
//!
//! # What it does not settle
//!
//! - **Nothing plays.** There is no engine, no clock and no sound: the
//!   transport says whether the sequence plays and where its playhead is,
//!   and the playhead does not move by itself.
//! - **There is no record, pause or toggle.** The tree has them; the
//!   plan's arc is the play and the stop of the session.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome};

use crate::playhead::{length_in_frames, max_frame, playhead_of, the_sequence};

commands! {
    /// **Play** a sequence: the transport plays from the playhead.
    ///
    /// Without `from` the sequence plays from the playhead where it is;
    /// with `from` the playhead moves to that frame first. A frame that is
    /// not a whole number, a frame past the longest frame, and a sequence
    /// that is not there are **refused** by name, and nothing is written
    /// before every check.
    film.transport.play {
        area: "film",
        layer: "film",
        icon: "play",
        mutates,
        undoable,
        menu: ("Transport", "Play"),
        params: {
            /// The sequence to play.
            sequence: NodeRef,
            /// The frame to play from. The playhead where it is, if absent.
            from: Option<Number>,
        },
        run: {
            let id = "film.transport.play".to_string();
            let sequence = self.sequence.0;
            let node = the_sequence(session, &id, sequence)?;
            let frames = length_in_frames(node);
            let frame = match &self.from {
                None => playhead_of(node),
                Some(from) => {
                    if !from.0.is_finite() || from.0.fract() != 0.0 {
                        return Err(EngineError::Failed {
                            id,
                            message: "a number of frames is a whole number".to_string(),
                        });
                    }
                    let limit = max_frame();
                    if from.0 > limit as f64 {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("a frame is at most {limit}, and `{}` is not", from.0),
                        });
                    }
                    // The tree's playhead is never before the start of the
                    // sequence, and so a frame below nothing is nothing.
                    if from.0 < 0.0 { 0 } else { from.0 as u64 }
                }
            };
            let Some(node) = session.document_mut()?.node_mut(sequence) else {
                return Err(EngineError::Failed {
                    id: "film.transport.play".to_string(),
                    message: format!("there is no sequence `{sequence}`"),
                });
            };
            node.data["playhead"] = json!(frame);
            node.data["playing"] = json!(true);
            Ok(Outcome::changed(format!("the sequence `{sequence}` plays from frame {frame}"))
                .with_data(json!({
                    "sequence": sequence,
                    "frame": frame,
                    "frames": frames,
                    "playing": true,
                })))

        }
    }

    /// **Stop** a sequence: the transport stops and the playhead stays
    /// where it was left.
    ///
    /// A sequence that is not there and a node that is not a sequence are
    /// **refused** by name, and nothing is written before every check.
    film.transport.stop {
        area: "film",
        layer: "film",
        icon: "stop",
        mutates,
        undoable,
        menu: ("Transport", "Stop"),
        params: {
            /// The sequence to stop.
            sequence: NodeRef,
        },
        run: {
            let id = "film.transport.stop".to_string();
            let sequence = self.sequence.0;
            let node = the_sequence(session, &id, sequence)?;
            let frame = playhead_of(node);
            let frames = length_in_frames(node);
            let Some(node) = session.document_mut()?.node_mut(sequence) else {
                return Err(EngineError::Failed {
                    id: "film.transport.stop".to_string(),
                    message: format!("there is no sequence `{sequence}`"),
                });
            };
            node.data["playing"] = json!(false);
            Ok(Outcome::changed(format!("the sequence `{sequence}` stops at frame {frame}"))
                .with_data(json!({
                    "sequence": sequence,
                    "frame": frame,
                    "frames": frames,
                    "playing": false,
                })))

        }
    }
}
