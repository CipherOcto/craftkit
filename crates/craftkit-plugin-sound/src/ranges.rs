//! The **range** of a track: a place and a length, and the material
//! that is in it.
//!
//! A range is a fact about a track, and the same range is used by
//! every command that works on one: the **repeat** lays the material
//! of a range again, the **copy** puts it in the clipboard and the
//! **cut** takes it away. They share this module so that a range means
//! one thing and not three.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Session};

use crate::ClipPayload;

/// The **clips** of a track, with their payloads.
pub(crate) fn clips_of_track(session: &Session, track: u64) -> Vec<(u64, ClipPayload)> {
    let document = session.document();
    let mut clips = Vec::new();
    for clip in document.walk().filter(|node| node.kind == "sound.clip") {
        if crate::timeline::track_of(document, clip).map(|owner| owner.id) != Some(track) {
            continue;
        }
        let Ok(payload) = ClipPayload::from_json(&clip.data) else { continue };
        clips.push((clip.id, payload));
    }
    clips
}

/// The **range** of a track: where it starts and where it ends.
///
/// Without a place, the range is the whole of the track's material:
/// from the beginning of its first clip to the end of its last. A
/// range with **no length** is refused: there is nothing in it.
pub(crate) fn range_of(
    session: &Session,
    track: u64,
    id: &str,
    start: Option<Number>,
    end: Option<Number>,
) -> Result<(i64, i64), EngineError> {
    let clips = clips_of_track(session, track);
    let mut last = 0_i64;
    for (_, payload) in &clips {
        last = last.max(payload.start.max(0) + payload.length.max(0));
    }
    let start = match start {
        Some(start) => crate::samples(start.0, "where the range starts")?,
        None => 0,
    };
    let end = match end {
        Some(end) => crate::samples(end.0, "where the range ends")?,
        None => last,
    };
    if end <= start {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the range ends at {end} and starts at {start}"),
        });
    }
    Ok((start, end))
}

/// The **copies** of the material of a range: each clip of the track
/// that overlaps the range, trimmed to it and moved to the range's own
/// head.
///
/// A copy that is trimmed at its head loses its **fade in** — the fade
/// was of the material before it — and a copy that is trimmed at its
/// tail loses its **fade out**. The **beat** follows the audio: a
/// beat is a place in the clip, and the clip's head has moved.
pub(crate) fn copies_of_range(
    session: &Session,
    track: u64,
    start: i64,
    end: i64,
) -> Vec<(String, ClipPayload)> {
    let mut copies = Vec::new();
    for (clip_id, payload) in clips_of_track(session, track) {
        let clip_start = payload.start.max(0);
        let clip_end = clip_start + payload.length.max(0);
        if clip_end <= start || clip_start >= end {
            continue;
        }
        let mut copy = payload.clone();
        if clip_start < start {
            let cut = start - clip_start;
            copy.length = (copy.length - cut).max(0);
            copy.offset += cut;
            copy.fade_in = crate::FadePayload::none();
            copy.sync = copy.sync.map(|beat| beat - cut);
        }
        if clip_end > end {
            let cut = clip_end - end;
            copy.length = (copy.length - cut).max(0);
            copy.fade_out = crate::FadePayload::none();
        }
        copy.start = clip_start.max(start) - start;
        let name = session
            .document()
            .node(clip_id)
            .map(|node| node.name.clone())
            .unwrap_or_else(|| format!("clip {clip_id}"));
        copies.push((name, copy));
    }
    copies
}

/// The **automation** of a range: the breakpoints of the track's lanes
/// that fall inside it, moved to the range's own head.
///
/// A lane automates one thing and the tree's copy of a range carries
/// the lanes with it, so that a paste brings the curve as well as the
/// clips. A breakpoint outside the range is not carried: it belongs to
/// the material around it.
pub(crate) fn automation_of_range(
    session: &Session,
    track: u64,
    start: i64,
    end: i64,
) -> Vec<(String, Vec<(i64, f64)>)> {
    let document = session.document();
    let mut lanes = Vec::new();
    for lane in document.walk().filter(|node| node.kind == "sound.lane") {
        if crate::timeline::parent_of(document, lane.id).map(|parent| parent.id) != Some(track) {
            continue;
        }
        let Ok(payload) = crate::mixer::LanePayload::from_json(&lane.data) else { continue };
        let points: Vec<(i64, f64)> = payload
            .points
            .iter()
            .filter(|(at, _)| *at >= start && *at < end)
            .map(|(at, value)| (at - start, *value))
            .collect();
        if points.is_empty() {
            continue;
        }
        lanes.push((payload.param, points));
    }
    lanes
}

/// Take the material of a range **away**: the clips inside it are
/// thrown away, and the clips that cross its edge keep the part
/// outside it.
///
/// The number of clips that were thrown away is given back.
pub(crate) fn clear_range_of(session: &mut Session, track: u64, start: i64, end: i64) -> usize {
    let clips = clips_of_track(session, track);
    let mut removed = 0_usize;
    for (clip_id, payload) in clips {
        let clip_start = payload.start.max(0);
        let clip_end = clip_start + payload.length.max(0);
        if clip_end <= start || clip_start >= end {
            continue;
        }
        if clip_start >= start && clip_end <= end {
            if let Ok(document) = session.document_mut() {
                document.remove_node(clip_id);
            }
            removed += 1;
            continue;
        }
        // The part **outside** the range is kept.
        let mut payload = payload;
        if clip_start < start {
            payload.length = (start - clip_start).max(0);
        } else {
            let cut = end - clip_start;
            payload.offset += cut;
            payload.start = end;
            payload.length = (clip_end - end).max(0);
        }
        if let Ok(Some(node)) = session.document_mut().map(|document| document.node_mut(clip_id)) {
            node.data = payload.to_json();
        }
    }
    removed
}

commands! {
    /// **Clear** the material of a range.
    ///
    /// The clips inside the range are thrown away, and the clips that
    /// cross its edge keep the part outside it. A range that is not
    /// there — a track that is not there, or a range that ends where
    /// it starts — is **refused**.
    sound.range.clear {
        area: "sound",
        layer: "sound",
        icon: "minus",
        mutates,
        undoable,
        menu: ("Edit", "Clear"),
        params: {
            /// The track the range is on.
            track: NodeRef,
            /// Where the range starts, in samples.
            start: Option<Number>,
            /// Where the range ends, in samples.
            end: Option<Number>,
        },
        run: {
            let id = "sound.range.clear".to_string();
            let track = self.track.0;
            track_node(session, track, &id)?;
            let (start, end) = crate::range_of(session, track, &id, self.start, self.end)?;
            let removed = crate::clear_range_of(session, track, start, end);
            Ok(Outcome::changed(format!("cleared the range from {start} to {end}"))
                .with_data(json!({ "track": track, "start": start, "end": end, "removed": removed })))

        }
    }

    /// **Shift** the material of a range later or earlier.
    ///
    /// The clips that overlap the range move by whole clips, and the
    /// clips outside the range stay where they were. A locked clip does
    /// not move, and a shift that would put a clip before the beginning
    /// of the timeline is **refused** as a whole.
    sound.range.shift {
        area: "sound",
        layer: "sound",
        icon: "move",
        mutates,
        undoable,
        menu: ("Edit", "Shift"),
        params: {
            /// The track the range is on.
            track: NodeRef,
            /// Where the range starts, in samples.
            start: Option<Number>,
            /// Where the range ends, in samples.
            end: Option<Number>,
            /// How far the range's material is shifted, in samples.
            by: Number,
            /// Whether the material moves later. Without it, it moves later.
            later: Option<Bool>,
        },
        run: {
            let id = "sound.range.shift".to_string();
            let track = self.track.0;
            track_node(session, track, &id)?;
            let (start, end) = crate::range_of(session, track, &id, self.start, self.end)?;
            let by = crate::samples(self.by.0, "how far the range is shifted")?;
            if by < 0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a shift is a distance, and {by} is not one"),
                });
            }
            let later = self.later.map(|later| later.0).unwrap_or(true);
            let delta = if later { by } else { -by };
            let moved = move_range(session, track, start, end, delta, &id)?;
            Ok(Outcome::changed(format!("shifted the range from {start} to {end} by {delta} samples"))
                .with_data(json!({ "track": track, "start": start, "end": end, "by": delta, "moved": moved })))

        }
    }

    /// **Nudge** the material of a range by one step of the session's
    /// grid.
    ///
    /// The step is the grid's own step where the range starts: the grid
    /// is the session's current unit, and a nudge by one step moves the
    /// range's material by that many samples. A direction other than one
    /// or minus one is **refused**.
    sound.range.nudge {
        area: "sound",
        layer: "sound",
        icon: "move",
        mutates,
        undoable,
        menu: ("Edit", "Nudge"),
        params: {
            /// The track the range is on.
            track: NodeRef,
            /// Where the range starts, in samples.
            start: Option<Number>,
            /// Where the range ends, in samples.
            end: Option<Number>,
            /// Which way: one is later and minus one is earlier. Without it,
            /// later.
            direction: Option<Number>,
        },
        run: {
            let id = "sound.range.nudge".to_string();
            let track = self.track.0;
            track_node(session, track, &id)?;
            let (start, end) = crate::range_of(session, track, &id, self.start, self.end)?;
            let direction = match self.direction {
                Some(direction) => direction.0,
                None => 1.0,
            };
            if !direction.is_finite() || !(direction == 1.0 || direction == -1.0) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a direction is one or minus one, and {direction} is not"),
                });
            }
            let settings = crate::session_of(session.document());
            let map = crate::tempo_map(session.document());
            let step = settings.grid.step_samples(start, &map, settings.sample_rate);
            let delta = step * direction as i64;
            let moved = move_range(session, track, start, end, delta, &id)?;
            Ok(Outcome::changed(format!("nudged the range from {start} to {end} by {delta} samples"))
                .with_data(json!({ "track": track, "start": start, "end": end, "by": delta, "step": step, "moved": moved })))

        }
    }
}

/// The **track** a range command works on, or the reason it cannot.
fn track_node(session: &Session, track: u64, id: &str) -> Result<(), EngineError> {
    let node = session.document().node(track).ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!("there is no track `{track}`"),
    })?;
    if node.kind != "sound.track" {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{track}` is a `{}` and not a track", node.kind),
        });
    }
    Ok(())
}

/// Move the **clips** that overlap a range by a whole number of samples.
///
/// A locked clip does not move, and a shift that would put a clip
/// before the beginning is refused before anything is written.
fn move_range(
    session: &mut Session,
    track: u64,
    start: i64,
    end: i64,
    delta: i64,
    id: &str,
) -> Result<usize, EngineError> {
    let clips = clips_of_track(session, track);
    let mut moving: Vec<(u64, ClipPayload)> = Vec::new();
    for (clip_id, payload) in clips {
        let clip_start = payload.start.max(0);
        let clip_end = clip_start + payload.length.max(0);
        if clip_end <= start || clip_start >= end {
            continue;
        }
        if crate::locks::time_is_locked(&payload) {
            continue;
        }
        if payload.start + delta < 0 {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the clip `{clip_id}` would move before the beginning of the timeline"),
            });
        }
        moving.push((clip_id, payload));
    }
    let mut moved = 0;
    for (clip_id, mut payload) in moving {
        payload.start += delta;
        if let Some(node) = session.document_mut()?.node_mut(clip_id) {
            node.data = payload.to_json();
        }
        moved += 1;
    }
    Ok(moved)
}
