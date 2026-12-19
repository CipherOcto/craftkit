//! **Restoring a performance**: putting a MIDI clip's first notes back.
//!
//! The tree's sound editor keeps the original performance of a MIDI
//! clip in its edit state: the notes the clip was recorded or flattened
//! from, kept beside the clip so that a later edit can be undone by
//! putting them back. Here the performance is a **fact of the clip** —
//! a field of its payload, written when the clip comes in from a file —
//! so a document that is saved keeps it, and a reader can see what the
//! clip first held.
//!
//! # What the port found
//!
//! - **The performance is the clip's own.** The tree keeps a map of
//!   clip id to sequence in the engine's edit state; here the clip
//!   carries its performance in its payload, beside its notes, and the
//!   two move together: a clip that is trimmed or cut divides its
//!   performance the way it divides its notes.
//! - **The length is the length the notes need.** The clip's length is
//!   derived from its notes at the document's tempo, so a restore puts
//!   back the length the original notes need, as well as the notes.
//! - **A clip with no performance is refused.** A clip that was made
//!   empty or filled note by note has no performance to restore, and it
//!   is refused by name rather than left as it was and called restored.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome};

use crate::{ClipPayload, session_of, tempo_map};

commands! {
    /// **Restore the performance** of a MIDI clip.
    ///
    /// The clip's notes and controllers go back to the performance it
    /// came in with, and its length is the length those notes need at
    /// the document's tempo. The notes the clip held a moment ago are
    /// gone: this is a restore, not an addition.
    ///
    /// A clip that is not there, a node that is not a clip, a clip that
    /// holds no notes and a clip that has no performance to restore are
    /// all **refused** by name, and nothing is written before every
    /// check.
    sound.performance.restore {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Event", "Restore Performance"),
        params: {
            /// The MIDI clip whose performance is put back.
            clip: NodeRef,
        },
        run: {
            let id = "sound.performance.restore".to_string();
            let clip_id = self.clip.0;
            let node = session.document().node(clip_id).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no node `{clip_id}`"),
            })?;
            if node.kind != "sound.clip" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{clip_id}` is a `{}` and not a clip", node.kind),
                });
            }
            let mut payload = ClipPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            if payload.midi.is_none() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the clip `{clip_id}` holds no notes"),
                });
            }
            let performance = payload.performance.clone().ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the clip `{clip_id}` has no performance to restore"),
            })?;
            let mut restored = performance.clone();
            restored.sort();
            // The **length** is derived from the notes at the document's
            // tempo, the way the clip's length was when it came in.
            let settings = session_of(session.document());
            let map = tempo_map(session.document());
            let rate = settings.sample_rate;
            let start_tick = map.samples_to_ticks(payload.start, rate);
            let length = map
                .ticks_to_samples(start_tick.saturating_add(restored.end_tick()), rate)
                .saturating_sub(map.ticks_to_samples(start_tick, rate))
                .max(1);
            let notes = restored.notes.len();
            let ctrls = restored.ctrls.len();
            payload.midi = Some(restored);
            payload.length = length;
            if let Some(node) = session.document_mut()?.node_mut(clip_id) {
                node.data = payload.to_json();
            }
            Ok(Outcome::changed(format!("restored the performance of the clip `{clip_id}`"))
                .with_data(json!({
                    "clip": clip_id,
                    "notes": notes,
                    "ctrls": ctrls,
                    "length": length,
                })))

        }
    }
}
