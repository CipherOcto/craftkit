//! **Room tone**: choosing a stretch of recorded silence and filling gaps with
//! it instead of digital silence.
//!
//! # Where the tone lives
//!
//! The chosen tone is a fact of the **session**, and it lives in the
//! document's payload under a key of its own: the source it plays, how far
//! into the source it starts, how long it is and its gain. It is not a node: a
//! room tone is a window of a source, not a clip — the clip it was taken from
//! stays where it was.
//!
//! # What a fill makes
//!
//! The fill is made of ordinary clips that play the chosen window, overlapped
//! and crossfaded where a gap is longer than the tone, so the filled gaps can
//! be edited like any other clip. They are named `Room Tone` and carry the
//! source relation, like a clip placed by hand.
//!
//! # What the port found
//!
//! - **The tone is set from a whole clip.** The upstream takes the selected
//!   clip, or a selected part of it; a command here has no selection to read,
//!   so `sound.room.tone.set` names the clip and takes its whole window.
//! - **A fill fills the tracks named, or every audio track.** The upstream
//!   defaults to the selected tracks; `tracks` is an explicit list here and
//!   every audio track is filled without it. Tracks that are not audio are
//!   skipped, as upstream skips them.
//! - **A fade out of range is refused**, where the upstream clamps it to ten
//!   seconds: a number from outside is an error and not a quietly pulled edge.
//! - **The window is measured against the clip and the source's frames.** A
//!   clip longer than its source is cut to the source, and a clip that plays
//!   nothing from its source is refused.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::{Document, EngineError, NodeRef, Number, Outcome};

use crate::{ClipPayload, FadePayload, SourcePayload, TrackPayload, active_playlist, samples, session_of};

/// The key the room tone is kept under.
pub(crate) const ROOM_TONE_KEY: &str = "sound.room.tone";

/// The shortest room tone accepted, in seconds: shorter windows tile into a
/// buzz and many clips.
const MIN_TONE_SECONDS: f64 = 0.1;

/// The most clips one fill makes, so a huge range cannot flood the playlist.
const MAX_FILL_CLIPS: usize = 20_000;

/// The name the fill clips get.
const CLIP_NAME: &str = "Room Tone";

/// A chosen window of a source: the session's room tone.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RoomTone {
    /// The source the window plays.
    source: u64,
    /// How far into the source it starts, in samples.
    offset: i64,
    /// How long the window is, in samples.
    length: i64,
    /// Its gain, in decibels.
    gain_db: f64,
}

impl RoomTone {
    fn to_json(self) -> Json {
        serde_json::json!({
            "source": self.source,
            "offset": self.offset,
            "length": self.length,
            "gain_db": self.gain_db,
        })
    }

    /// The window cut to the source's frames, or `None` when nothing is left
    /// of it.
    fn sanitized(self, frames: i64) -> Option<RoomTone> {
        let frames = frames.max(0);
        let offset = self.offset.clamp(0, frames);
        let length = self.length.min(frames - offset);
        if length <= 0 {
            return None;
        }
        Some(RoomTone { offset, length, ..self })
    }
}

/// The session's room tone, if it has one.
fn room_tone_of(document: &Document) -> Option<RoomTone> {
    let value = document.data.get(ROOM_TONE_KEY)?;
    let source = value.get("source")?.as_u64()?;
    let offset = value.get("offset")?.as_i64()?;
    let length = value.get("length")?.as_i64()?;
    let gain_db = value.get("gain_db")?.as_f64()?;
    if offset < 0 || length <= 0 || !gain_db.is_finite() {
        return None;
    }
    Some(RoomTone { source, offset, length, gain_db })
}

/// Put the room tone into the document.
fn set_room_tone(document: &mut Document, tone: RoomTone) {
    let mut data = match document.data.as_object() {
        Some(object) => object.clone(),
        None => serde_json::Map::new(),
    };
    data.insert(ROOM_TONE_KEY.to_string(), tone.to_json());
    document.data = Json::Object(data);
}

/// Take the room tone out of the document.
fn clear_room_tone(document: &mut Document) {
    let mut data = match document.data.as_object() {
        Some(object) => object.clone(),
        None => serde_json::Map::new(),
    };
    data.remove(ROOM_TONE_KEY);
    document.data = Json::Object(data);
}

/// The shortest room tone, in samples of the session's rate.
fn min_tone_samples(rate: u32) -> i64 {
    (f64::from(rate) * MIN_TONE_SECONDS).round() as i64
}

/// The window of the tone in the document, as the answer reads it.
fn describe(document: &Document, tone: RoomTone) -> Json {
    let source_name = document.node(tone.source).map(|node| node.name.clone());
    serde_json::json!({
        "source": tone.source,
        "source_name": source_name,
        "offset": tone.offset,
        "length": tone.length,
        "gain_db": tone.gain_db,
    })
}

/// A number of milliseconds, refused unless it is from zero to ten seconds,
/// as samples at the session's rate.
fn milliseconds(id: &str, value: Number, what: &str, rate: u32) -> Result<i64, EngineError> {
    let ms = value.0;
    if !ms.is_finite() || !(0.0..=10_000.0).contains(&ms) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is from 0 to 10000 milliseconds, and {ms} is not one"),
        });
    }
    Ok((f64::from(rate) * ms / 1000.0).round() as i64)
}

/// The audio tracks a fill works on: the ones named, or every audio track of
/// the document when none is named. A track that is not there or is not a
/// track is refused by name; a track of another kind is left out.
fn tracks_of(document: &Document, id: &str, value: Option<&Json>) -> Result<Vec<u64>, EngineError> {
    let mut tracks = Vec::new();
    match value {
        None => {
            for node in document.walk() {
                if node.kind == "sound.track"
                    && TrackPayload::from_json(&node.data)
                        .map(|payload| payload.track_kind == "audio")
                        .unwrap_or(false)
                {
                    tracks.push(node.id);
                }
            }
        }
        Some(value) => {
            let list = value.as_array().ok_or_else(|| EngineError::Failed {
                id: id.to_string(),
                message: "`tracks` must be a list of track ids".to_string(),
            })?;
            for item in list {
                let track = item.as_u64().ok_or_else(|| EngineError::Failed {
                    id: id.to_string(),
                    message: "`tracks` must be a list of track ids".to_string(),
                })?;
                let node = document.node(track).ok_or_else(|| EngineError::Failed {
                    id: id.to_string(),
                    message: format!("there is no track `{track}`"),
                })?;
                if node.kind != "sound.track" {
                    return Err(EngineError::Failed {
                        id: id.to_string(),
                        message: format!("the node `{track}` is a `{}` and not a track", node.kind),
                    });
                }
                if !tracks.contains(&track) {
                    tracks.push(track);
                }
            }
        }
    }
    Ok(tracks)
}

/// The empty stretches of a range on a track's active playlist, at least
/// `min_gap` samples long.
fn gaps_of(document: &Document, track: u64, start: i64, end: i64, min_gap: i64) -> Vec<(i64, i64)> {
    let Some(node) = document.node(track) else { return Vec::new() };
    let Some(playlist) = active_playlist(document, node).and_then(|id| document.node(id)) else {
        return Vec::new();
    };
    let mut spans: Vec<(i64, i64)> = Vec::new();
    for child in &playlist.children {
        if child.kind != "sound.clip" {
            continue;
        }
        let Ok(payload) = ClipPayload::from_json(&child.data) else { continue };
        let clip_start = payload.start;
        let clip_end = payload.start.saturating_add(payload.length);
        if clip_end > start && clip_start < end {
            spans.push((clip_start, clip_end));
        }
    }
    spans.sort_by_key(|span| span.0);
    let mut gaps = Vec::new();
    let mut at = start;
    for (clip_start, clip_end) in spans {
        if clip_start > at {
            gaps.push((at, clip_start));
        }
        at = at.max(clip_end);
    }
    if at < end {
        gaps.push((at, end));
    }
    gaps.retain(|(from, to)| to.saturating_sub(*from) >= min_gap.max(1));
    gaps
}

/// The clips that fill a gap with the tone: whole tone windows, each
/// overlapping the one before by `fade` samples with a crossfade, the last
/// cut to the gap's end; the first fades in and the last fades out over
/// `edge` (or less, in a short gap). `None` when that takes more than
/// `budget` clips.
fn tiles(tone: RoomTone, gap: (i64, i64), fade: i64, edge: i64, budget: usize) -> Option<Vec<ClipPayload>> {
    let edge = edge.max(0);
    // The overlap must leave each tile moving forward.
    let fade = fade.clamp(0, tone.length / 2);
    let step = tone.length - fade;
    if step <= 0 {
        return Some(Vec::new());
    }
    // Count before allocating: a long gap and a short tone could otherwise
    // make millions.
    let needed = gap.1.saturating_sub(gap.0).saturating_sub(fade).max(1).saturating_add(step - 1) / step;
    if usize::try_from(needed).map_or(true, |count| count > budget) {
        return None;
    }
    let mut out: Vec<ClipPayload> = Vec::new();
    let mut at = gap.0;
    while at < gap.1 && out.len() <= budget {
        let length = tone.length.min(gap.1 - at);
        let mut clip = ClipPayload::new();
        clip.start = at;
        clip.length = length;
        clip.source = Some(tone.source);
        clip.offset = tone.offset;
        clip.gain_db = tone.gain_db;
        let crossfade = FadePayload {
            len: fade.min(length),
            shape: craftkit_audio::FadeShape::EqualPower,
            curvature: 0.0,
        };
        if let Some(previous) = out.last_mut() {
            previous.fade_out = crossfade;
            clip.fade_in = crossfade;
        } else {
            clip.fade_in = FadePayload { len: edge.min(length / 2), ..crossfade };
        }
        if at + length >= gap.1 {
            // The last tile also fades out to the gap's edge, leaving room for
            // its fade in.
            clip.fade_out = FadePayload { len: edge.min(length - clip.fade_in.len).max(0), ..crossfade };
            out.push(clip);
            break;
        }
        out.push(clip);
        at = at.saturating_add(step);
    }
    (out.len() <= budget).then_some(out)
}

commands! {
    /// **Set the room tone** from a clip.
    ///
    /// The clip must be a clip of sound that plays a source, is not
    /// time-stretched, and its window must be at least a tenth of a second
    /// long. The window is cut to the frames of its source; a clip that plays
    /// nothing from its file, a clip of notes, a missing clip or source are
    /// all refused by name.
    sound.room.tone.set {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Edit", "Room Tone Set"),
        params: {
            /// The clip whose sound becomes the session's room tone.
            clip: NodeRef,
        },
        run: {
            let id = "sound.room.tone.set".to_string();
            let clip = self.clip.0;
            let node = session.document().node(clip).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no node `{clip}`"),
            })?;
            if node.kind != "sound.clip" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{clip}` is a `{}` and not a clip", node.kind),
                });
            }
            let payload = ClipPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            if payload.midi.is_some() || payload.content.as_deref() == Some(crate::midi::CONTENT_MIDI) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the clip `{clip}` holds notes and no sound"),
                });
            }
            let Some(source) = payload.source else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the clip `{clip}` is not a clip of sound"),
                });
            };
            if (payload.stretch - 1.0).abs() > f64::EPSILON {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the clip `{clip}` is time-stretched; render it first"),
                });
            }
            if !payload.gain_db.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the gain of the clip `{clip}` is not a number"),
                });
            }
            let source_node = session.document().node(source).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the source `{source}` is not there"),
            })?;
            if source_node.kind != "sound.source" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{source}` is a `{}` and not a source", source_node.kind),
                });
            }
            let source_payload = SourcePayload::from_json(&source_node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            if source_payload.frames <= 0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the source `{source}` has no frames to read"),
                });
            }
            let rate = session_of(session.document()).sample_rate;
            let tone = RoomTone {
                source,
                offset: payload.offset,
                length: payload.length,
                gain_db: payload.gain_db,
            }
            .sanitized(source_payload.frames)
            .ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the clip `{clip}` plays no audio from its file"),
            })?;
            if tone.length < min_tone_samples(rate) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("a room tone is at least {MIN_TONE_SECONDS} s long"),
                });
            }
            let answer = describe(session.document(), tone);
            set_room_tone(session.document_mut()?, tone);
            Ok(Outcome::changed(format!("set the room tone from the clip `{clip}`")).with_data(answer))
        }
    }

    /// **Fill the gaps of a range with the room tone**.
    ///
    /// Every empty stretch of the range on each audio track named (or on
    /// every audio track without `tracks`) becomes clips of the room tone,
    /// tiled with crossfades of `fade_ms` where a gap is longer than the tone
    /// and faded in and out over `edge_fade_ms` at the gap's edges. Gaps
    /// shorter than `min_gap_ms` are left alone. Every track is planned
    /// before anything is written, so a fill that would make more than the
    /// cap's clips changes nothing.
    sound.room.tone.fill {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Edit", "Room Tone Fill"),
        params: {
            /// Which tracks to fill: their ids. Every audio track without it.
            tracks: Option<Json>,
            /// Where the range starts, in samples.
            start: Number,
            /// Where the range ends, in samples. It is after the start.
            end: Number,
            /// How long each crossfade is, in milliseconds. Ten without it.
            fade_ms: Option<Number>,
            /// How long each edge fade is, in milliseconds. Two without it.
            edge_fade_ms: Option<Number>,
            /// The shortest gap that is filled, in milliseconds. None without
            /// it.
            min_gap_ms: Option<Number>,
        },
        run: {
            let id = "sound.room.tone.fill".to_string();
            let Some(tone) = room_tone_of(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "set a room tone first".to_string(),
                });
            };
            let rate = session_of(session.document()).sample_rate;
            let start = samples(self.start.0, "where the range starts")?;
            let end = samples(self.end.0, "where the range ends")?;
            if start < 0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the range starts before the beginning of the timeline".to_string(),
                });
            }
            if end <= start {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "`start` and `end` are a range, and the end is after the start".to_string(),
                });
            }
            // The source still has to hold the tone: a file replaced by a
            // shorter one is not filled with silently.
            let source_node = session.document().node(tone.source).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: "the room tone's source is not there; set the room tone again".to_string(),
            })?;
            if source_node.kind != "sound.source" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the room tone's source is not a source; set the room tone again".to_string(),
                });
            }
            let source_payload = SourcePayload::from_json(&source_node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            let tone = tone
                .sanitized(source_payload.frames)
                .filter(|tone| tone.length >= min_tone_samples(rate))
                .ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: "the room tone's source is shorter than the room tone; set the room tone again"
                        .to_string(),
                })?;
            let fade = match self.fade_ms {
                Some(ms) => milliseconds(&id, ms, "the crossfade", rate)?,
                None => (f64::from(rate) * 10.0 / 1000.0).round() as i64,
            };
            let edge = match self.edge_fade_ms {
                Some(ms) => milliseconds(&id, ms, "the edge fade", rate)?,
                None => (f64::from(rate) * 2.0 / 1000.0).round() as i64,
            };
            let min_gap = match self.min_gap_ms {
                Some(ms) => milliseconds(&id, ms, "the shortest gap", rate)?,
                None => 0,
            };
            let tracks = tracks_of(session.document(), &id, self.tracks.as_ref())?;
            // Plan every track first, so a fill that would be too big changes
            // nothing.
            let mut plan: Vec<(u64, Vec<ClipPayload>)> = Vec::new();
            let mut count = 0_usize;
            let mut gap_count = 0_usize;
            for track in tracks {
                let is_audio = session
                    .document()
                    .node(track)
                    .and_then(|node| TrackPayload::from_json(&node.data).ok())
                    .map(|payload| payload.track_kind == "audio")
                    .unwrap_or(false);
                if !is_audio {
                    continue;
                }
                let mut clips = Vec::new();
                for gap in gaps_of(session.document(), track, start, end, min_gap) {
                    let budget = MAX_FILL_CLIPS.saturating_sub(count.saturating_add(clips.len()));
                    let made = tiles(tone, gap, fade, edge, budget).ok_or_else(|| EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "that would make more than {MAX_FILL_CLIPS} clips; fill a shorter range or use a longer room tone"
                        ),
                    })?;
                    clips.extend(made);
                    gap_count += 1;
                }
                count += clips.len();
                plan.push((track, clips));
            }
            if gap_count == 0 {
                return Err(EngineError::Failed {
                    id,
                    message: "no empty space to fill on the audio tracks in that range".to_string(),
                });
            }
            for (track, clips) in plan {
                if clips.is_empty() {
                    continue;
                }
                let Some(playlist) = session
                    .document()
                    .node(track)
                    .and_then(|node| active_playlist(session.document(), node))
                else {
                    continue;
                };
                for clip in clips {
                    let placed = session.document_mut()?.add_node_with_under(
                        Some(playlist),
                        CLIP_NAME.to_string(),
                        "sound.clip",
                        None,
                        clip.to_json(),
                    );
                    session
                        .document_mut()?
                        .add_relation(craftkit_sdk::Relation::new(placed, tone.source, "source"));
                }
            }
            Ok(Outcome::changed(format!("filled {gap_count} gap(s) with {count} clip(s) of room tone"))
                .with_data(serde_json::json!({ "clips": count, "gaps": gap_count })))
        }
    }

    /// **Clear the room tone**.
    ///
    /// The session forgets its room tone; clips already filled stay where
    /// they are. Without a tone the command changes nothing.
    sound.room.tone.clear {
        area: "sound",
        layer: "sound",
        icon: "delete",
        mutates,
        undoable,
        menu: ("Edit", "Room Tone Clear"),
        run: {
            let had = room_tone_of(session.document()).is_some();
            if had {
                clear_room_tone(session.document_mut()?);
            }
            Ok(Outcome::new(format!("cleared the room tone: {had}"))
                .with_data(serde_json::json!({ "cleared": had }))
                .changed_if(had))
        }
    }

    /// **Read the room tone**.
    ///
    /// The window of the tone — its source, its source's name, how far into
    /// the source it starts, how long it is and its gain — or nothing when no
    /// tone is set.
    sound.room.tone.read {
        area: "sound",
        layer: "sound",
        icon: "list",
        params: {},
        run: {
            let tone = room_tone_of(session.document());
            match tone {
                Some(tone) => {
                    let answer = describe(session.document(), tone);
                    Ok(Outcome::new(format!("the room tone is {} samples long", tone.length))
                        .with_data(serde_json::json!({ "tone": answer })))
                }
                None => Ok(Outcome::new("no room tone is set")
                    .with_data(serde_json::json!({ "tone": null }))),
            }
        }
    }
}
