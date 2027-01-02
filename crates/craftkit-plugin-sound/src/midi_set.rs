//! **Batch edits over the notes of a MIDI clip**: trimming the overlaps
//! between notes of one pitch and channel apart, and setting exact
//! properties on several notes at once.
//!
//! # What an overlap is here
//!
//! Two notes on the same channel with the same pitch overlap when the second
//! starts before the first ends. The earlier note is trimmed so that it stops
//! where the next begins, and two notes struck together are one note — the
//! longer is kept and the other is removed. Notes that only touch, notes of
//! another pitch and notes on another channel are left as they are.
//!
//! # What the port found
//!
//! - **Only the exact properties are set.** The upstream also offers relative
//!   changes — adding to a length or a velocity, a percentage, a velocity ramp
//!   over time — and moving a note's start while keeping its end, none of which
//!   crosses a neighbour of the same pitch. Here `sound.clip.midi.notes.set`
//!   sets exact pitch, start, length, velocity and channel on the notes named;
//!   `sound.clip.midi.notes.move` moves notes and `sound.clip.midi.velocity`
//!   changes the velocity of the clip's notes.
//! - **There is no release velocity on a note here**, so that property is not
//!   set.
//! - **An index that names no note is refused.** The upstream ignores an index
//!   past the end; a missing note is refused here by name.
//! - **A JSON null on `indices` reads as absent**, as every optional parameter
//!   does in this tree, so `indices: null` fixes every note as an omitted
//!   `indices` does; a value that is not a list, or a list holding something
//!   that is not a note number, is refused and does not widen the edit.
//! - **A write that changes nothing leaves no undo step**, and sorting alone is
//!   not a change.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome};

use crate::midi::{MidiPayload, NotePayload, clip_of, sort_marked, whole_of, write_clip};
use crate::{session_of, tempo_map};

/// The midi of a clip, refused by name when the clip holds no notes.
fn midi_of(id: &str, clip_id: u64, payload: &crate::ClipPayload) -> Result<MidiPayload, EngineError> {
    payload.midi.clone().ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!("the clip `{clip_id}` holds no notes"),
    })
}

/// The notes a command names: a list of note numbers, each naming a note the
/// clip has. An empty list is allowed, because two commands of this module
/// treat it as choosing nothing.
fn indices_of(id: &str, value: &Json, clip_id: u64, midi: &MidiPayload) -> Result<Vec<usize>, EngineError> {
    let list = value.as_array().ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: "`indices` must be a list of note numbers".to_string(),
    })?;
    let mut chosen = BTreeSet::new();
    for item in list {
        let number = item.as_u64().and_then(|number| usize::try_from(number).ok()).ok_or_else(|| {
            EngineError::Failed {
                id: id.to_string(),
                message: "`indices` must be a list of note numbers".to_string(),
            }
        })?;
        if number >= midi.notes.len() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the clip `{clip_id}` has no note `{number}`"),
            });
        }
        chosen.insert(number);
    }
    Ok(chosen.into_iter().collect())
}

/// The clip's length worked out again from its notes.
fn settle_length(payload: &mut crate::ClipPayload, map: &craftkit_sound_time::TempoMap, rate: u32) {
    payload.length = crate::midi_length(
        payload.length,
        payload.midi.as_ref().unwrap_or(&MidiPayload::default()),
        payload.start,
        map,
        rate,
    );
}

commands! {
    /// **Fix overlapping notes** of a MIDI clip.
    ///
    /// Two notes on the same channel and pitch that overlap are trimmed
    /// apart: the earlier stops where the next begins, and two notes struck
    /// together become the longer one. With `indices` only the named notes
    /// are compared; without it every note is. A malformed `indices` is
    /// **refused** and does not widen the edit, and a write that changes
    /// nothing leaves no undo step.
    sound.clip.midi.notes.overlaps.fix {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Clip", "Fix Overlapping Notes"),
        params: {
            /// The clip whose notes are trimmed apart.
            clip: NodeRef,
            /// Which notes: their indices in the clip's notes. Every note
            /// without it.
            indices: Option<Json>,
        },
        run: {
            let id = "sound.clip.midi.notes.overlaps.fix".to_string();
            let clip_id = self.clip.0;
            let mut payload = clip_of(session, &id, clip_id)?;
            let midi = midi_of(&id, clip_id, &payload)?;
            // Only a missing `indices` means every note: a malformed one must
            // not widen the edit.
            let wanted: Option<Vec<usize>> = match &self.indices {
                None => None,
                Some(value) => Some(indices_of(&id, value, clip_id, &midi)?),
            };
            let chosen = |index: usize| wanted.as_ref().is_none_or(|list| list.contains(&index));
            // Chosen notes by (channel, pitch), earliest first and, at one
            // start, longest first.
            let mut order: Vec<usize> = (0..midi.notes.len()).filter(|&index| chosen(index)).collect();
            order.sort_by_key(|&index| {
                let note = &midi.notes[index];
                (note.channel, note.pitch, note.start, Reverse(note.length))
            });
            let mut fixed: BTreeMap<usize, NotePayload> =
                order.iter().map(|&index| (index, midi.notes[index].clone())).collect();
            let mut removed = BTreeSet::new();
            let mut trimmed = 0_usize;
            let mut last_kept: Option<usize> = None;
            for &index in &order {
                let note = midi.notes[index].clone();
                if let Some(last_index) = last_kept
                    && let Some(last) = fixed.get_mut(&last_index)
                    && last.channel == note.channel
                    && last.pitch == note.pitch
                {
                    if last.start == note.start {
                        // The longer of two notes struck together already
                        // stands for both.
                        removed.insert(index);
                        continue;
                    }
                    let room = note.start.saturating_sub(last.start);
                    if last.length > room {
                        last.length = room;
                        trimmed += 1;
                    }
                }
                last_kept = Some(index);
            }
            let mut notes = Vec::with_capacity(midi.notes.len().saturating_sub(removed.len()));
            let mut kept = Vec::new();
            for (index, note) in midi.notes.iter().enumerate() {
                if removed.contains(&index) {
                    continue;
                }
                let note = fixed.get(&index).cloned().unwrap_or_else(|| note.clone());
                if chosen(index) {
                    kept.push(notes.len());
                }
                notes.push(note);
            }
            let mut updated = midi.clone();
            updated.notes = notes;
            let changed = updated != midi;
            if changed {
                payload.midi = Some(updated);
                write_clip(session, clip_id, &payload)?;
            }
            Ok(Outcome::new(format!("trimmed {trimmed} and removed {} note(s) of the clip `{clip_id}`", removed.len()))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "trimmed": trimmed,
                    "removed": removed.len(),
                    "indices": kept,
                }))
                .changed_if(changed))
        }
    }

    /// **Set exact properties on several notes** of a MIDI clip.
    ///
    /// The notes are named by their **indices**, and each property given is
    /// written exactly: the **pitch** (zero to a hundred and twenty-seven),
    /// the **start** (zero or more), the **length** (at least one), the
    /// **velocity** (one to a hundred and twenty-seven) and the **channel**
    /// (zero to fifteen). A value outside its range is refused and no note
    /// changes, and a command that names no property is refused.
    sound.clip.midi.notes.set {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Clip", "Set Note Properties"),
        params: {
            /// The clip whose notes are set.
            clip: NodeRef,
            /// Which notes: their indices in the clip's notes.
            indices: Json,
            /// The new pitch: zero to a hundred and twenty-seven.
            pitch: Option<Number>,
            /// The new start, in ticks. Zero or more.
            start: Option<Number>,
            /// The new length, in ticks. At least one.
            length: Option<Number>,
            /// The new velocity: one to a hundred and twenty-seven.
            velocity: Option<Number>,
            /// The new channel: zero to fifteen.
            channel: Option<Number>,
        },
        run: {
            let id = "sound.clip.midi.notes.set".to_string();
            let clip_id = self.clip.0;
            let pitch = match self.pitch {
                Some(pitch) => Some(whole_of(&id, pitch, "the pitch", 0.0, 127.0)? as u8),
                None => None,
            };
            let start = match self.start {
                Some(start) => Some(whole_of(&id, start, "where the note starts", 0.0, i64::MAX as f64)?),
                None => None,
            };
            let length = match self.length {
                Some(length) => Some(whole_of(&id, length, "how long the note is", 1.0, i64::MAX as f64)?),
                None => None,
            };
            let velocity = match self.velocity {
                Some(velocity) => Some(whole_of(&id, velocity, "the velocity", 1.0, 127.0)? as u8),
                None => None,
            };
            let channel = match self.channel {
                Some(channel) => Some(whole_of(&id, channel, "the channel", 0.0, 15.0)? as u8),
                None => None,
            };
            if pitch.is_none() && start.is_none() && length.is_none() && velocity.is_none() && channel.is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: "name at least one property to set".to_string(),
                });
            }
            let mut payload = clip_of(session, &id, clip_id)?;
            let mut midi = midi_of(&id, clip_id, &payload)?;
            let indices = indices_of(&id, &self.indices, clip_id, &midi)?;
            let before = midi.clone();
            let mut changed = 0_usize;
            for (index, note) in midi.notes.iter_mut().enumerate() {
                if indices.binary_search(&index).is_err() {
                    continue;
                }
                let mut new = note.clone();
                if let Some(pitch) = pitch {
                    new.pitch = pitch;
                }
                if let Some(start) = start {
                    new.start = start;
                }
                if let Some(length) = length {
                    new.length = length;
                }
                if let Some(velocity) = velocity {
                    new.velocity = velocity;
                }
                if let Some(channel) = channel {
                    new.channel = channel;
                }
                if new != *note {
                    changed += 1;
                    *note = new;
                }
            }
            let sequence_changed = midi != before;
            let mut result = indices.clone();
            if sequence_changed {
                let marked: Vec<bool> =
                    (0..midi.notes.len()).map(|index| indices.binary_search(&index).is_ok()).collect();
                result = sort_marked(&mut midi, marked);
                let map = tempo_map(session.document());
                let rate = session_of(session.document()).sample_rate;
                payload.midi = Some(midi);
                settle_length(&mut payload, &map, rate);
                write_clip(session, clip_id, &payload)?;
            }
            Ok(Outcome::new(format!("set {changed} note(s) of the clip `{clip_id}`"))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "changed": changed,
                    "indices": result,
                }))
                .changed_if(sequence_changed))
        }
    }
}
