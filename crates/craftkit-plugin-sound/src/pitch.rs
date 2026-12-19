//! The **pitch** of a clip: the notes its sound sings.
//!
//! The tree's own command, in the tree's own way: the sound of the
//! clip is read, it is mixed down to **one channel**, and the notes are
//! **heard** in it.
//!
//! # What was built
//!
//! - The **detector** is the tree's own: **YIN**, the cumulative mean
//!   normalised difference of de Cheveigné and Kawahara (2002), and the
//!   segmentation of the frames into **runs** of one note.
//! - The notes are said in **seconds**, because the tree says them in
//!   samples and this tree's timeline is in seconds.
//!
//! # What it does not settle
//!
//! - The detection is **monophonic**: a sound that sings two notes at
//!   once is heard as one of them.
//! - The tree copies the notes to the **clipboard** as a MIDI clip.
//!   Here the notes are **said**, and a MIDI clip is made by the
//!   commands that make MIDI clips.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome};

use crate::ClipPayload;

/// The **lowest** pitch the detector looks for, in hertz.
const MIN_HZ: f64 = 20.0;

/// The **highest** pitch the detector looks for, in hertz.
const MAX_HZ: f64 = 5_000.0;

commands! {
    /// The **pitch** of the notes of a clip.
    ///
    /// The notes are **derived**: they are heard in the sound of the clip
    /// every time they are asked for.
    sound.clip.pitch.read {
        area: "sound",
        layer: "sound",
        icon: "list",
        params: {
            /// The clip to listen to.
            clip: NodeRef,
            /// The lowest note to look for, in hertz.
            min_hz: Option<Number>,
            /// The highest note to look for, in hertz.
            max_hz: Option<Number>,
        },
        run: {
            let id = "sound.clip.pitch.read".to_string();
            let clip_id = self.clip.0;
            let (channels, rate) = crate::planar_of(&id, session, clip_id)?;
            // The **bounds** of the search: the tree's own are fifty hertz
            // to sixteen hundred, and a number outside is refused.
            let min_hz = self.min_hz.map(|value| value.0).unwrap_or(50.0);
            let max_hz = self.max_hz.map(|value| value.0).unwrap_or(1600.0);
            if !(min_hz.is_finite() && max_hz.is_finite()) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the bounds of the search are numbers".to_string(),
                });
            }
            if min_hz < MIN_HZ || max_hz > MAX_HZ || max_hz <= min_hz {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the search runs from {MIN_HZ} hertz to {MAX_HZ} hertz, and {min_hz} to {max_hz} is not a range inside it"
                    ),
                });
            }
            // The sound in **one channel**: the tree renders the range to
            // mono.
            let mono: Vec<f32> = if channels.is_empty() {
                Vec::new()
            } else {
                let count = channels.iter().map(Vec::len).min().unwrap_or(0);
                let mut out: Vec<f32> = Vec::with_capacity(count);
                for frame in 0..count {
                    let mut sum = 0.0f32;
                    for lane in &channels {
                        sum += lane.get(frame).copied().unwrap_or(0.0);
                    }
                    out.push(sum / channels.len() as f32);
                }
                out
            };
            let found = craftkit_audio::audio_to_notes(&mono, rate as f32);
            let rate = rate.max(1) as f64;
            let notes: Vec<craftkit_sdk::serde_json::Value> = found
                .items
                .iter()
                .filter(|note| {
                    let hz = 440.0 * 2.0f64.powf((note.pitch as f64 - 69.0) / 12.0);
                    hz >= min_hz && hz <= max_hz
                })
                .map(|note| {
                    json!({
                        "start": note.start as f64 / rate,
                        "end": note.end as f64 / rate,
                        "pitch": note.pitch,
                        "velocity": note.velocity,
                    })
                })
                .collect();
            Ok(Outcome::new(format!("the clip `{clip_id}` sings {} note(s)", notes.len())).with_data(json!({
                "clip": clip_id,
                "rate": rate,
                "notes": notes,
                // The detector stopped at its bound: the rest of the
                // sound was not read, and the answer says so.
                "truncated": found.truncated,
            })))

        }
    }

    /// **Remove the pitch shift** from a clip.
    ///
    /// The clip's pitch shift is set back to zero and the clip plays its
    /// source's own note again. Every other fact of the clip — its
    /// source, its offset, its length, its stretch, its gain, its fades
    /// and its processes — is left as it was.
    ///
    /// The tree's `clip.remove_pitch_shift` re-renders a stretched clip
    /// with the pitch preserved into a new source; here the shift is a
    /// field of the clip and the sound is derived from it when it is
    /// played, so removing the shift is setting the field back to zero.
    ///
    /// A clip that is not there, a node that is not a clip, a clip that
    /// plays no source, a clip whose content is locked and a clip that is
    /// not shifted are all **refused** by name, and a refused command
    /// leaves the clip exactly as it was.
    sound.clip.pitch.remove {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Clip", "Remove Pitch Shift"),
        params: {
            /// The clip whose pitch shift is removed.
            clip: NodeRef,
        },
        run: {
            let id = "sound.clip.pitch.remove".to_string();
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
                    message: format!("the clip `{clip}` plays no source: there is no pitch shift to remove"),
                });
            }
            if crate::locks::edit_is_locked(&payload) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the clip `{clip}` is locked: its sound is finished"),
                });
            }
            if payload.pitch_semitones.abs() <= f64::EPSILON {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip `{clip}` is not shifted: there is no pitch shift to remove"),
                });
            }
            let before = payload.pitch_semitones;
            payload.pitch_semitones = 0.0;
            if let Some(node) = session.document_mut()?.node_mut(clip) {
                node.data = payload.to_json();
            }
            Ok(Outcome::changed(format!("removed the pitch shift of the clip `{clip}`"))
                .with_data(json!({ "clip": clip, "semitones": 0.0, "was": before })))

        }
    }
}
