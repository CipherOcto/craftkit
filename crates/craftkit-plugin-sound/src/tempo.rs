//! The **tempo curve**: a run of tempo events that moves the tempo
//! from one speed to another across a range of the timeline.
//!
//! The tree's tempo operations have three curves — a **linear** one, a
//! **parabolic** one and an **S-curve** — and each of them writes a
//! tempo event at every step of a resolution between the start and the
//! end of the range. The curve is therefore a **fact of the session**:
//! it is the tempo map itself, and the map says where the tempo changes.
//!
//! # What the port found
//!
//! - **The tree's curve is written over a selection; here the range is
//!   given.** The tree's `event.tempo_linear` reads the edit selection
//!   and the range's ticks from it. Here a command has no selection to
//!   read, so the range is named by its start and its end in ticks.
//! - **The tree clamps the curvature and this tree refuses it.** The
//!   tree pulls a curvature outside minus one to one into the range; a
//!   curvature that is not a curvature is **refused** here, and the map
//!   keeps what it had.
//! - **Too many events is a refusal, not a truncated curve.** The
//!   tree's bound and this one's are the same: a curve that would write
//!   more than ten thousand tempo events is refused, and the answer
//!   says to use a coarser resolution.
//! - **The tempo after the range is kept.** A curve that ends inside
//!   the music must not change how fast the music after it is: when
//!   there is no tempo event at the end of the range, one is written
//!   there with the tempo the map had at that place.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Number, Outcome, Text};
use craftkit_sound_time::NoteValue;

use crate::{TempoPayload, find_event, tempo_map, ticks};

/// The most tempo events one curve may write.
const MAX_TEMPO_EVENTS: i64 = 10_000;

/// The **shapes** a tempo curve may have.
const SHAPES: [&str; 3] = ["linear", "parabolic", "s_curve"];

commands! {
    /// Set a **tempo curve**: a range of the timeline whose tempo moves
    /// from one speed to another.
    ///
    /// The curve runs from `start` (or the beginning of the document) to
    /// `end`, in ticks, and writes a tempo event at every step of
    /// `resolution` between them. The tempo starts at `start_bpm` — or at
    /// the tempo the map has where the curve starts — and ends at
    /// `end_bpm`. The tempo changes already inside the range are **taken
    /// away**, and the tempo after the range is kept: when the map has no
    /// event at the end, one is written there with the tempo the map had.
    ///
    /// A range that is empty, a start or end that is not on the timeline,
    /// a tempo outside five to a thousand beats a minute, a shape the
    /// battery does not know, a curvature outside minus one to one, a
    /// resolution that is not a note value and a curve that would write
    /// more than ten thousand events are all **refused** by name, and
    /// nothing is written before every check.
    sound.tempo.curve.set {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Event", "Tempo"),
        params: {
            /// Where the curve starts, in ticks. Without it, the curve
            /// starts at the beginning of the document.
            start: Option<Number>,
            /// Where the curve ends, in ticks.
            end: Number,
            /// The tempo at the start, in beats a minute. Without it, the
            /// tempo the map has where the curve starts.
            start_bpm: Option<Number>,
            /// The tempo at the end, in beats a minute.
            end_bpm: Number,
            /// The shape of the curve: `linear`, `parabolic` or `s_curve`.
            /// Without it, the curve is linear.
            shape: Option<Text>,
            /// How much a parabolic curve bends, from minus one to one.
            /// Without it, 0.5.
            curvature: Option<Number>,
            /// The note value between two tempo changes: `bar`, `1/2`,
            /// `1/4`, `1/8`, `1/16`, `1/32` or `1/64`. Without it, `1/8`.
            resolution: Option<Text>,
        },
        run: {
            let id = "sound.tempo.curve.set".to_string();
            let start = match self.start {
                Some(start) => ticks(start.0)?,
                None => 0,
            };
            let end = ticks(self.end.0)?;
            if end <= start {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the range from {start} to {end} is empty"),
                });
            }
            let map = tempo_map(session.document());
            let start_bpm = match self.start_bpm {
                Some(bpm) => bpm.0,
                None => map.tempo_at_tick(start),
            };
            if !start_bpm.is_finite() || !(5.0..=1000.0).contains(&start_bpm) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("{start_bpm} is not a tempo between 5 and 1000 beats a minute"),
                });
            }
            let end_bpm = self.end_bpm.0;
            if !end_bpm.is_finite() || !(5.0..=1000.0).contains(&end_bpm) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("{end_bpm} is not a tempo between 5 and 1000 beats a minute"),
                });
            }
            let shape = self
                .shape
                .as_ref()
                .map(|shape| shape.0.trim().to_string())
                .unwrap_or_else(|| "linear".to_string());
            if !SHAPES.contains(&shape.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the shape `{shape}` is not one: the shapes are {}",
                        SHAPES.join(", ")
                    ),
                });
            }
            let curvature = self.curvature.map(|curvature| curvature.0).unwrap_or(0.5);
            if !curvature.is_finite() || !(-1.0..=1.0).contains(&curvature) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("a curvature is from minus one to one, and {curvature} is not one"),
                });
            }
            let resolution = self
                .resolution
                .as_ref()
                .map(|resolution| resolution.0.trim().to_string())
                .unwrap_or_else(|| "1/8".to_string());
            let Some(value) = NoteValue::parse(&resolution) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "there is no note value called `{resolution}`: a resolution is bar, 1/2, 1/4, 1/8, 1/16, 1/32 or 1/64"
                    ),
                });
            };
            let step = value.ticks();
            if step <= 0 {
                return Err(EngineError::Failed {
                    id,
                    message: "a resolution is a positive number of ticks".to_string(),
                });
            }
            if (end - start) / step > MAX_TEMPO_EVENTS {
                return Err(EngineError::Failed {
                    id,
                    message: "too many tempo events: use a coarser resolution".to_string(),
                });
            }
            // The **events** of the curve are worked out before anything
            // is written: a refused curve leaves the map as it was.
            let after = map.tempo_at_tick(end);
            let had_end = find_event(session, "sound.tempo", end).is_some();
            let mut events: Vec<(i64, f64)> = Vec::new();
            let mut tick = start;
            while tick < end {
                let f = (tick - start) as f64 / (end - start) as f64;
                let g = match shape.as_str() {
                    "parabolic" => f.powf(2f64.powf(curvature * 2.0)),
                    "s_curve" => 0.5 - 0.5 * (f * std::f64::consts::PI).cos(),
                    _ => f,
                };
                let bpm = start_bpm + (end_bpm - start_bpm) * g;
                if !bpm.is_finite() || !(5.0..=1000.0).contains(&bpm) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the curve reaches {bpm} beats a minute, which is not a tempo"),
                    });
                }
                events.push((tick, bpm));
                let next = tick.saturating_add(step);
                if next <= tick {
                    break;
                }
                tick = next;
            }
            // The tempo changes **inside** the range are taken away.
            let inside: Vec<u64> = session
                .document()
                .walk()
                .filter(|node| node.kind == "sound.tempo")
                .filter(|node| {
                    TempoPayload::from_json(&node.data)
                        .map(|payload| payload.tick > start && payload.tick < end)
                        .unwrap_or(false)
                })
                .map(|node| node.id)
                .collect();
            for node in inside {
                session.document_mut()?.remove_node(node);
            }
            let count = events.len();
            for (tick, bpm) in &events {
                match find_event(session, "sound.tempo", *tick) {
                    Some(node) => {
                        if let Some(node) = session.document_mut()?.node_mut(node) {
                            node.data = TempoPayload { tick: *tick, bpm: *bpm }.to_json();
                            node.name = format!("tempo {bpm}");
                        }
                    }
                    None => {
                        session.document_mut()?.add_node_with(
                            format!("tempo {bpm}"),
                            "sound.tempo",
                            None,
                            TempoPayload { tick: *tick, bpm: *bpm }.to_json(),
                        );
                    }
                }
            }
            // The tempo after the range is **kept**: with no event at the
            // end, the tempo the map had there is written down again.
            if !had_end {
                session.document_mut()?.add_node_with(
                    format!("tempo {after}"),
                    "sound.tempo",
                    None,
                    TempoPayload { tick: end, bpm: after }.to_json(),
                );
            }
            Ok(Outcome::changed(format!(
                "the tempo curve runs from {start_bpm} to {end_bpm} beats a minute in {count} events"
            ))
            .with_data(json!({
                "events": count,
                "start_tick": start,
                "end_tick": end,
                "start_bpm": start_bpm,
                "end_bpm": end_bpm,
                "shape": shape,
            })))

        }
    }
}
