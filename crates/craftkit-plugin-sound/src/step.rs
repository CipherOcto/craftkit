//! **Step input**: writing a note on the grid, one step at a time.
//!
//! The tree's step input writes a note at the insertion point, of the
//! given pitch and duration, on a MIDI track, and moves the insertion
//! point on by the note's length. Here the insertion point is the
//! command's own `at` — a command has no selection to read — and the
//! **grid** the note is written on is the **session's** grid: the note
//! starts at a grid line of it, and it is one step of the grid long.
//!
//! # What the port found
//!
//! - **The grid is the session's.** The tree's step input takes a
//!   duration — a note value of the caller's choosing — and writes the
//!   note there. Here the grid is one fact of the session, set by
//!   `sound.grid.set`, and step input reads it: the step is the grid's
//!   step at the bar the note falls in, the same step the range nudge
//!   counts in.
//! - **A tick that is not a grid line is refused.** The tree writes a
//!   note wherever the insertion point is. Here the note is written on
//!   the grid and nowhere else: a tick where there is no grid line is
//!   **refused** by name, and nothing is written.
//! - **The clip is chosen the tree's way.** The note goes into the MIDI
//!   clip of the track that holds the tick, or one that ends there, and a
//!   track with neither gets a new MIDI clip of the step's length — the
//!   tree's own rule for which clip hosts the note.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome};

use crate::midi::{CONTENT_MIDI, MidiPayload, NotePayload};
use crate::{ClipPayload, session_of, tempo_map, ticks};

commands! {
    /// **Write a note** on the grid.
    ///
    /// The note starts at `at` ticks, which must be a **grid line** of the
    /// session's grid, and it is one step of that grid long. The note goes
    /// into the MIDI clip of the track that holds the tick, or into one
    /// that ends there; a track with neither gets a new MIDI clip there.
    ///
    /// A track that is not there, a node that is not a track, a tick that
    /// is not on the timeline, a tick that is not a grid line, and a pitch
    /// or a velocity outside the range a note has are all **refused** by
    /// name, and nothing is written before every check.
    sound.step.input {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Event", "Step Input"),
        params: {
            /// The track the note is written on.
            track: NodeRef,
            /// Where the note starts, in ticks. It must be a grid line of
            /// the session's grid.
            at: Number,
            /// The pitch: zero to a hundred and twenty-seven. Middle C
            /// without it.
            pitch: Option<Number>,
            /// How hard the note is struck: one to a hundred and
            /// twenty-seven. A hundred without it.
            velocity: Option<Number>,
        },
        run: {
            let id = "sound.step.input".to_string();
            let track = self.track.0;
            let node = session.document().node(track).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no track `{track}`"),
            })?;
            if node.kind != "sound.track" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{track}` is a `{}` and not a track", node.kind),
                });
            }
            let at_tick = ticks(self.at.0)?;
            let pitch = match self.pitch {
                Some(pitch) => whole(&id, pitch.0, "the pitch", 0.0, 127.0)? as u8,
                None => 60,
            };
            let velocity = match self.velocity {
                Some(velocity) => whole(&id, velocity.0, "the velocity", 1.0, 127.0)? as u8,
                None => 100,
            };
            let settings = session_of(session.document());
            let map = tempo_map(session.document());
            let rate = settings.sample_rate;
            // The **grid line**: the grid's lines are counted from the bar
            // line, the way the grid's own lines are.
            let grid = settings.grid;
            let bar_tick = map.bar_start_tick_at(at_tick);
            let step = grid.step_ticks(&map, bar_tick).max(1);
            if (at_tick - bar_tick) % step != 0 {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "there is no grid line at tick {at_tick}: the grid steps every {step} ticks from tick {bar_tick}"
                    ),
                });
            }
            // The **clip** that hosts the note: the MIDI clip of the track
            // that holds the tick, or one that ends there, or a new one.
            let document = session.document();
            let mut host: Option<(u64, ClipPayload)> = None;
            let mut ending: Option<(u64, ClipPayload)> = None;
            for clip in document.walk().filter(|node| node.kind == "sound.clip") {
                if crate::timeline::track_of(document, clip).map(|owner| owner.id) != Some(track) {
                    continue;
                }
                let Ok(payload) = ClipPayload::from_json(&clip.data) else { continue };
                if payload.midi.is_none() {
                    continue;
                }
                let start_tick = map.samples_to_ticks(payload.start, rate);
                let end_tick = map.samples_to_ticks(payload.start.saturating_add(payload.length), rate);
                if start_tick <= at_tick && at_tick < end_tick {
                    host = Some((clip.id, payload));
                    break;
                }
                if end_tick == at_tick && ending.is_none() {
                    ending = Some((clip.id, payload));
                }
            }
            let (clip_id, mut payload) = match host.or(ending) {
                Some(found) => found,
                None => {
                    let playlist = crate::playlist_of(session, track, None).map_err(|error| {
                        EngineError::Failed { id: id.clone(), message: format!("{error}") }
                    })?;
                    let start = map.ticks_to_samples(at_tick, rate);
                    let end = map.ticks_to_samples(at_tick.saturating_add(step), rate);
                    let mut clip = ClipPayload::new();
                    clip.start = start;
                    clip.length = (end - start).max(1);
                    clip.content = Some(CONTENT_MIDI.to_string());
                    clip.midi = Some(MidiPayload::default());
                    let clip_id = session.document_mut()?.add_node_with_under(
                        Some(playlist),
                        "MIDI".to_string(),
                        "sound.clip",
                        None,
                        clip.to_json(),
                    );
                    (clip_id, clip)
                }
            };
            let mut midi = payload.midi.clone().unwrap_or_default();
            let clip_start_tick = map.samples_to_ticks(payload.start, rate);
            let note_start = at_tick.saturating_sub(clip_start_tick).max(0);
            midi.notes.push(NotePayload {
                pitch,
                velocity,
                channel: 0,
                start: note_start,
                length: step,
            });
            midi.sort();
            payload.midi = Some(midi);
            let length = crate::midi_length(
                payload.length,
                payload.midi.as_ref().unwrap_or(&MidiPayload::default()),
                payload.start,
                &map,
                rate,
            );
            payload.length = length;
            if let Some(node) = session.document_mut()?.node_mut(clip_id) {
                node.data = payload.to_json();
            }
            Ok(Outcome::changed(format!("wrote a note at tick {at_tick} on the track `{track}`"))
                .with_data(json!({
                    "clip": clip_id,
                    "tick": at_tick,
                    "start": note_start,
                    "length": step,
                    "pitch": pitch,
                    "velocity": velocity,
                })))

        }
    }
}

/// A whole number in a range, from a number a caller sent.
fn whole(id: &str, value: f64, what: &str, from: f64, to: f64) -> Result<i64, EngineError> {
    if !value.is_finite() || value.fract() != 0.0 {
        return Err(EngineError::Failed { id: id.to_string(), message: format!("{what} is a whole number") });
    }
    if !(from..=to).contains(&value) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is from {from} to {to}, and {value} is not one"),
        });
    }
    Ok(value as i64)
}
