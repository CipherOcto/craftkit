//! **Step grid** on a MIDI clip: turning one step of one pitch on or off,
//! and reading the grid back.
//!
//! A step grid divides the music into even steps counted from the bar the
//! clip begins in, not from the clip's head, so a clip that starts off the
//! beat still has its steps on the beat. Step 0 is the grid line nearest the
//! clip's start; the steps follow at even distances, also past a bar the
//! grid does not fill. A note belongs to the step whose start is nearest its
//! own, the earlier step when two are equally near, so a pattern whose hits
//! lie one step apart keeps one hit a step wherever its clip starts.
//!
//! Turning a step on adds one note of that pitch at the step's start, one
//! step long (the part before the clip is taken off a step 0 that starts
//! before it), and turning it off removes the notes of that pitch that
//! belong to the step. A step at either end counts when at least half of it
//! lies in the clip.
//!
//! # What the port found
//!
//! - **A step grid is the note-value denominator named here**, `1/1` to
//!   `1/64` and `1/16` without a name, as upstream: it is not the session's
//!   grid, which can be dotted, a triplet or a whole bar.
//! - **A note has a channel here**, and a step adds its note on channel 0 as
//!   upstream does; turning a step off removes every note of that pitch in
//!   the step, across channels, as upstream does.
//! - **A write that changes nothing leaves no undo step**, and the answer
//!   says `changed`; the notes are sorted the battery's way after a change.
//! - **The clip's length is worked out again** after a change, as the
//!   battery's MIDI edits do: a note past the end makes the clip longer.
//! - **The answer carries no note map.** Upstream names every note that moved
//!   for the editor's selection; a note here has no id, and the answer names
//!   the clip, the step, and the counts.

use std::collections::BTreeMap;

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Text};
use craftkit_sound_time::{TICKS_PER_QUARTER, TempoMap};

use crate::midi::{MidiPayload, NotePayload, clip_of, whole_of, write_clip};
use crate::{ClipPayload, session_of, tempo_map};

/// The grids a step grid takes: the denominator of the note value.
const GRID_DENOMINATORS: [i64; 7] = [1, 2, 4, 8, 16, 32, 64];

/// The steps of a clip: counted from the bar line nearest the clip's start.
struct Layout {
    /// The grid's label, `1/16` and so on.
    label: String,
    /// How long a step is, in ticks.
    len: i64,
    /// How many steps fit the clip.
    steps: i64,
    /// Where step 0 starts, counted from the clip's start: negative when it is
    /// before the clip.
    origin: i64,
    /// Steps from the start of its bar to step 0.
    bar_step: i64,
    /// The clip's length, in ticks.
    span: i64,
}

impl Layout {
    /// The step a note that starts at `tick` belongs to: the one whose start
    /// is nearest, the earlier of two equally near. `None` for a note outside
    /// the clip, which does not sound.
    fn step_at(&self, tick: i64) -> Option<i64> {
        if !(0..self.span).contains(&tick) {
            return None;
        }
        let at = tick - self.origin;
        Some((at + (self.len - 1) / 2).div_euclid(self.len).clamp(0, self.steps - 1))
    }

    /// Where the note of a step starts and how long it is: the step itself,
    /// without the part before the clip.
    fn note_at(&self, step: i64) -> (i64, i64) {
        let from = self.origin + step * self.len;
        (from.max(0), self.len + from.min(0))
    }
}

/// The denominator of the grid asked for, refused when it is not one of the
/// seven.
fn grid_denominator(id: &str, grid: Option<&Text>) -> Result<i64, EngineError> {
    let label = grid.map(|grid| grid.0.trim()).filter(|label| !label.is_empty()).unwrap_or("1/16");
    label
        .strip_prefix("1/")
        .and_then(|denominator| denominator.parse::<i64>().ok())
        .filter(|denominator| GRID_DENOMINATORS.contains(denominator))
        .ok_or_else(|| EngineError::Failed {
            id: id.to_string(),
            message: "`grid` must be one of \"1/1\", \"1/2\", \"1/4\", \"1/8\", \"1/16\", \"1/32\", \"1/64\""
                .to_string(),
        })
}

/// The layout of a clip's steps on a grid.
fn layout_of(
    id: &str,
    payload: &ClipPayload,
    grid: Option<&Text>,
    map: &TempoMap,
    rate: u32,
) -> Result<Layout, EngineError> {
    let denominator = grid_denominator(id, grid)?;
    let len = TICKS_PER_QUARTER * 4 / denominator;
    let start = map.samples_to_ticks(payload.start, rate);
    let end = map.samples_to_ticks(payload.start.saturating_add(payload.length), rate);
    let span = end.saturating_sub(start);
    let at = map.bar_beat_at_tick(start);
    let (numerator, meter_denominator) = map.meter_at_tick(start);
    let per_beat = craftkit_sound_time::ticks_per_beat(meter_denominator.max(1));
    let into_bar = (at.beat - 1).saturating_mul(per_beat).saturating_add(at.tick);
    let per_bar = per_beat.saturating_mul(i64::from(numerator.max(1)));
    let full = start.saturating_sub(into_bar).saturating_add(per_bar);
    let next_bar = map
        .meters()
        .iter()
        .map(|meter| meter.tick)
        .find(|tick| *tick > start)
        .map_or(full, |tick| tick.min(full));
    // The nearest grid line, the earlier of two equally near; the next bar
    // starts the grid again.
    let line = (into_bar + (len - 1) / 2) / len;
    let to_next = next_bar.saturating_sub(start);
    let (origin, bar_step) = if to_next <= line * len - into_bar || to_next < into_bar - line * len {
        (to_next, 0)
    } else {
        (line * len - into_bar, line)
    };
    let steps = (span - origin + len / 2) / len;
    let first = span.min(origin + len) - origin.max(0);
    if steps <= 0 || first < len / 2 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the clip is too short for a step of this grid".to_string(),
        });
    }
    Ok(Layout { label: format!("1/{denominator}"), len, steps, origin, bar_step, span })
}

/// The midi of a clip, refused by name when the clip holds no notes.
fn midi_of(id: &str, clip_id: u64, payload: &ClipPayload) -> Result<MidiPayload, EngineError> {
    payload.midi.clone().ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!("the clip `{clip_id}` holds no notes"),
    })
}

commands! {
    /// **Turn one step of a pitch on or off** on a step grid.
    ///
    /// With `on: true` the step holds one note of that pitch, one step long,
    /// at the step's start (default velocity 100, or `velocity` when given);
    /// a step that already holds one changes only its velocity, when
    /// `velocity` is given. With `on: false` the notes of that pitch that
    /// belong to the step are removed. A call that changes nothing changes
    /// nothing and leaves no undo step. A pitch past 127, a step outside the
    /// clip's grid, a velocity outside 1 to 127, a grid this battery does not
    /// know and a clip that holds no notes are refused by name.
    sound.clip.midi.step.set {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Clip", "Set Step"),
        params: {
            /// The MIDI clip whose step is set.
            clip: NodeRef,
            /// The pitch of the step: zero to a hundred and twenty-seven.
            pitch: Number,
            /// The step, counted from zero.
            step: Number,
            /// Whether the step is on.
            on: Bool,
            /// How hard the step is struck: one to a hundred and twenty-seven.
            velocity: Option<Number>,
            /// The grid: `1/1`, `1/2`, `1/4`, `1/8`, `1/16` (the default),
            /// `1/32` or `1/64`.
            grid: Option<Text>,
        },
        run: {
            let id = "sound.clip.midi.step.set".to_string();
            let clip_id = self.clip.0;
            let mut payload = clip_of(session, &id, clip_id)?;
            let map = tempo_map(session.document());
            let rate = session_of(session.document()).sample_rate;
            let layout = layout_of(&id, &payload, self.grid.as_ref(), &map, rate)?;
            let pitch = whole_of(&id, self.pitch, "the pitch", 0.0, 127.0)? as u8;
            let step = whole_of(&id, self.step, "the step", 0.0, (layout.steps - 1) as f64)?;
            let on = self.on.0;
            let velocity = match &self.velocity {
                Some(velocity) => Some(whole_of(&id, *velocity, "the velocity", 1.0, 127.0)? as u8),
                None => None,
            };
            let mut midi = midi_of(&id, clip_id, &payload)?;
            let in_step = |note: &NotePayload| note.pitch == pitch && layout.step_at(note.start) == Some(step);
            let (start, length) = layout.note_at(step);
            let held: Vec<NotePayload> = midi.notes.iter().filter(|note| in_step(note)).cloned().collect();
            // Of notes that start together the last one counts.
            let first = held.iter().rev().min_by_key(|note| note.start).cloned();
            let (added, removed, updated) = match (on, first.as_ref()) {
                (false, _) => (0, held.len(), 0),
                (true, None) => (1, 0, 0),
                (true, Some(found)) => {
                    (0, 0, usize::from(velocity.is_some_and(|value| value != found.velocity)))
                }
            };
            let changes = added + removed + updated > 0;
            if changes {
                match (on, first.as_ref()) {
                    (false, _) => midi.notes.retain(|note| !in_step(note)),
                    (true, None) => midi.notes.push(NotePayload {
                        pitch,
                        velocity: velocity.unwrap_or(100),
                        channel: 0,
                        start,
                        length,
                    }),
                    (true, Some(found)) => {
                        if let Some(note) = midi.notes.iter_mut().rev().find(|note| **note == *found) {
                            note.velocity = velocity.unwrap_or(note.velocity);
                        }
                    }
                }
                midi.sort();
                payload.length = crate::midi_length(payload.length, &midi, payload.start, &map, rate);
                payload.midi = Some(midi);
                write_clip(session, clip_id, &payload)?;
            }
            let notes = payload.midi.as_ref().map_or(0, |midi| midi.notes.len());
            Ok(Outcome::new(format!(
                "the step {step} of pitch {pitch} on the clip `{clip_id}` is {}",
                if on { "on" } else { "off" }
            ))
            .with_data(json!({
                "clip": clip_id,
                "on": on,
                "step": step,
                "pitch": pitch,
                "grid": layout.label,
                "added": added,
                "removed": removed,
                "updated": updated,
                "notes": notes,
                "changed": changes,
            }))
            .changed_if(changes))
        }
    }

    /// **Read the step grid** of a MIDI clip.
    ///
    /// Reports the grid's label, how many steps the clip has, where step 0
    /// starts counted from the clip's start (negative when before it), how
    /// many steps into its bar step 0 is, and one row per pitch that holds a
    /// note: only the steps that hold a note, with the note's velocity. A
    /// grid this battery does not know and a clip that holds no notes are
    /// refused by name.
    sound.clip.midi.step.grid {
        area: "sound",
        layer: "sound",
        icon: "music",
        menu: ("Clip", "Read Steps"),
        params: {
            /// The MIDI clip to read.
            clip: NodeRef,
            /// The grid: `1/1`, `1/2`, `1/4`, `1/8`, `1/16` (the default),
            /// `1/32` or `1/64`.
            grid: Option<Text>,
        },
        run: {
            let id = "sound.clip.midi.step.grid".to_string();
            let clip_id = self.clip.0;
            let payload = clip_of(session, &id, clip_id)?;
            let map = tempo_map(session.document());
            let rate = session_of(session.document()).sample_rate;
            let layout = layout_of(&id, &payload, self.grid.as_ref(), &map, rate)?;
            let midi = midi_of(&id, clip_id, &payload)?;
            let mut rows: BTreeMap<u8, BTreeMap<i64, (i64, u8)>> = BTreeMap::new();
            for note in &midi.notes {
                if let Some(step) = layout.step_at(note.start) {
                    let held = rows.entry(note.pitch).or_default().entry(step).or_insert((note.start, note.velocity));
                    if note.start <= held.0 {
                        *held = (note.start, note.velocity);
                    }
                }
            }
            let rows: Vec<craftkit_sdk::serde_json::Value> = rows
                .into_iter()
                .map(|(pitch, steps)| {
                    let steps: Vec<craftkit_sdk::serde_json::Value> = steps
                        .into_iter()
                        .map(|(step, (_, velocity))| json!({ "step": step, "velocity": velocity }))
                        .collect();
                    json!({ "pitch": pitch, "steps": steps })
                })
                .collect();
            Ok(Outcome::new(format!("the clip `{clip_id}` has {} steps on {}", layout.steps, layout.label))
                .with_data(json!({
                    "clip": clip_id,
                    "grid": layout.label,
                    "steps": layout.steps,
                    "origin_ticks": layout.origin,
                    "bar_step": layout.bar_step,
                    "rows": rows,
                })))
        }
    }
}
