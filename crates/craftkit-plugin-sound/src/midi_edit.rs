//! **Editing the notes of a MIDI clip as a selection and as a tick range**:
//! copying, cutting, pasting, duplicating, and deleting, inserting and cutting
//! a range of ticks.
//!
//! # The note clipboard
//!
//! The notes that were copied wait in the **document's payload**, under a key
//! of its own, and the clipboard is **not** the clip clipboard: copying notes
//! does not lose copied clips, and copying clips does not lose copied notes.
//! It holds the notes relative to the span's own head, the controllers that
//! belong with them, and how many ticks the copy spans.
//!
//! # What a paste does to controllers
//!
//! A pasted pedal press or bend does not carry on into what follows: at the
//! end of the paste each copied controller is given back the value the clip
//! had there, and with nothing to go back to a pedal and the bend wheel go
//! back to rest (zero). An action — All Sound Off and All Notes Off — is not
//! sent again, because sent again it would cut notes it never touched.
//!
//! # What the port found
//!
//! - **A clip's length is derived from its notes.** The battery's rule is
//!   that a note reaching past the end of the clip makes the clip longer and
//!   a note moved earlier never makes it shorter. The eight commands keep
//!   that rule: a paste, a duplicate and a range insert work the clip's length
//!   out again, and `past_end` reports how many of the command's notes landed
//!   at or after the end the clip had **before** the command.
//! - **A copy that would land before the clip's first tick is refused.** The
//!   upstream stops a duplicate at the first tick; here a note is refused when
//!   it would start before the beginning of the clip, as `notes.move` refuses
//!   it.
//! - **There is no real-time delay to weigh.** The upstream's played-before
//!   tick includes a track's MIDI delay; the battery has no such delay, so the
//!   last played tick is the last tick before the clip's own end.
//! - **There are no SysEx events to keep.** A MIDI clip here holds notes and
//!   controllers only, so a cut carries everything a range copy carried.

use std::collections::BTreeSet;

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::{Bool, Document, EngineError, NodeRef, Number, Outcome};

use crate::midi::{CtrlPayload, MAX_NOTES, MidiPayload, NotePayload, clip_of, whole_of, write_clip};
use crate::{ClipPayload, session_of, tempo_map};

/// The key the note clipboard is kept under.
pub(crate) const NOTE_CLIPBOARD_KEY: &str = "sound.midi.clipboard";

/// The most controllers a clip may hold.
const MAX_CTRLS: usize = 65_536;

/// What the note clipboard holds: the notes relative to the span's own head,
/// the controllers of the span, and how many ticks the copy spans.
#[derive(Debug, Clone, PartialEq)]
struct NoteClipboard {
    notes: Vec<NotePayload>,
    ctrls: Vec<CtrlPayload>,
    length: i64,
}

impl NoteClipboard {
    fn is_empty(&self) -> bool {
        self.notes.is_empty() && self.ctrls.is_empty()
    }
}

/// The note clipboard of the document, if it has one.
fn clipboard_of(document: &Document) -> Option<NoteClipboard> {
    let value = document.data.get(NOTE_CLIPBOARD_KEY)?;
    let length = value.get("length").and_then(|length| length.as_i64())?;
    if length < 0 {
        return None;
    }
    let mut notes = Vec::new();
    for note in value.get("notes")?.as_array()? {
        notes.push(NotePayload::from_json(note).ok()?);
    }
    let mut ctrls = Vec::new();
    for ctrl in value.get("ctrls")?.as_array()? {
        ctrls.push(CtrlPayload::from_json(ctrl).ok()?);
    }
    Some(NoteClipboard { notes, ctrls, length })
}

/// Put the note clipboard into the document.
fn set_clipboard(document: &mut Document, clipboard: &NoteClipboard) {
    let notes: Vec<Json> = clipboard.notes.iter().map(NotePayload::to_json).collect();
    let ctrls: Vec<Json> = clipboard.ctrls.iter().map(CtrlPayload::to_json).collect();
    let mut data = match document.data.as_object() {
        Some(object) => object.clone(),
        None => serde_json::Map::new(),
    };
    data.insert(
        NOTE_CLIPBOARD_KEY.to_string(),
        serde_json::json!({ "length": clipboard.length, "notes": notes, "ctrls": ctrls }),
    );
    document.data = Json::Object(data);
}

/// The notes a command names, refused by name when the list is empty, has a
/// value that is not a note's index or names a note the clip does not have.
fn indices_of(id: &str, value: &Json, clip_id: u64, midi: &MidiPayload) -> Result<Vec<usize>, EngineError> {
    let raw = crate::clip_ids_of(value, id)?;
    if raw.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("`indices` names no note of the clip `{clip_id}`"),
        });
    }
    let mut chosen = BTreeSet::new();
    for index in raw {
        let note = usize::try_from(index).map_err(|_| EngineError::Failed {
            id: id.to_string(),
            message: format!("the clip `{clip_id}` has no note `{index}`"),
        })?;
        if note >= midi.notes.len() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the clip `{clip_id}` has no note `{index}`"),
            });
        }
        chosen.insert(note);
    }
    Ok(chosen.into_iter().collect())
}

/// The midi of a clip, refused by name when the clip holds no notes.
fn midi_of(id: &str, clip_id: u64, payload: &ClipPayload) -> Result<MidiPayload, EngineError> {
    payload.midi.clone().ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!("the clip `{clip_id}` holds no notes"),
    })
}

/// From the first start to the last end: `(start, length)`.
fn span(notes: &[NotePayload]) -> (i64, i64) {
    let start = notes.iter().map(|note| note.start).min().unwrap_or(0);
    let end = notes.iter().map(|note| note.start.saturating_add(note.length)).max().unwrap_or(start);
    (start, end.saturating_sub(start))
}

/// A copy too far along the timeline.
fn too_far(id: &str) -> EngineError {
    EngineError::Failed { id: id.to_string(), message: "that is too far along the timeline".to_string() }
}

/// The notes moved `by` ticks, refused when one would overflow or start before
/// the beginning of the clip: a clamp would change their spacing.
fn moved(notes: &[NotePayload], by: i64, id: &str) -> Result<Vec<NotePayload>, EngineError> {
    let mut out = Vec::with_capacity(notes.len());
    for note in notes {
        let start = note.start.checked_add(by).ok_or_else(|| too_far(id))?;
        if start < 0 {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a note would start before the beginning of the clip".to_string(),
            });
        }
        start.checked_add(note.length).ok_or_else(|| too_far(id))?;
        out.push(NotePayload { start, ..note.clone() });
    }
    Ok(out)
}

/// Sort the notes the way the battery sorts them and say where the marked
/// notes ended up. Identity is tracked through the sort: two equal notes would
/// otherwise let the wrong one be named.
fn sort_marked(midi: &mut MidiPayload, marked: Vec<bool>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..midi.notes.len()).collect();
    order.sort_by_key(|&index| {
        let note = &midi.notes[index];
        (note.start, note.pitch, note.channel, note.length, note.velocity)
    });
    let sorted: Vec<NotePayload> = order.iter().map(|&index| midi.notes[index].clone()).collect();
    let mut indices = Vec::new();
    for (position, &old) in order.iter().enumerate() {
        if marked.get(old).copied().unwrap_or(false) {
            indices.push(position);
        }
    }
    midi.notes = sorted;
    indices
}

/// Add notes to the clip and say where they ended up after sorting.
fn add_notes(midi: &mut MidiPayload, notes: &[NotePayload], id: &str) -> Result<Vec<usize>, EngineError> {
    if midi.notes.len().saturating_add(notes.len()) > MAX_NOTES {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the clip cannot hold more than {MAX_NOTES} notes"),
        });
    }
    let mut marked = vec![false; midi.notes.len()];
    marked.resize(midi.notes.len() + notes.len(), true);
    midi.notes.extend_from_slice(notes);
    Ok(sort_marked(midi, marked))
}

/// A controller is a bank select.
fn is_bank(ctrl: &CtrlPayload) -> bool {
    ctrl.kind == "control" && matches!(ctrl.number, Some(0 | 32))
}

/// A controller is a program change.
fn is_program(ctrl: &CtrlPayload) -> bool {
    ctrl.kind == "program"
}

/// A controller is a program change or one of its bank selects.
fn bank_or_program(ctrl: &CtrlPayload) -> bool {
    is_bank(ctrl) || is_program(ctrl)
}

/// A controller is an action rather than a value that stays in force: All
/// Sound Off and All Notes Off. Sent again, they would cut notes they never
/// touched.
fn is_action(ctrl: &CtrlPayload) -> bool {
    ctrl.kind == "control" && matches!(ctrl.number, Some(120 | 123..=127))
}

/// Pedals and pitch bend: left as they are, they go on sounding after the
/// paste.
fn needs_release(ctrl: &CtrlPayload) -> bool {
    (ctrl.kind == "control" && matches!(ctrl.number, Some(64..=69))) || ctrl.kind == "pitch_bend"
}

/// What `events` leave in force, in their own order: the last of each
/// controller, plus the bank selects behind a retained program change, since
/// they only take effect with it.
fn in_force(events: &[CtrlPayload]) -> Vec<CtrlPayload> {
    let mut kept = Vec::new();
    let mut seen: Vec<(u8, String, Option<u8>)> = Vec::new();
    let mut wanted = [[false; 2]; 16];
    for ctrl in events.iter().rev() {
        let channel = usize::from(ctrl.channel & 15);
        let bank = match (ctrl.kind.as_str(), ctrl.number) {
            ("control", Some(0)) => Some(0),
            ("control", Some(32)) => Some(1),
            _ => None,
        };
        let for_program = bank.is_some_and(|which| {
            wanted.get_mut(channel).and_then(|w| w.get_mut(which)).is_some_and(std::mem::take)
        });
        let key = (ctrl.channel, ctrl.kind.clone(), ctrl.number);
        let last = !seen.contains(&key);
        if last {
            seen.push(key);
            if ctrl.kind == "program"
                && let Some(w) = wanted.get_mut(channel)
            {
                *w = [true; 2];
            }
        }
        if last || for_program {
            kept.push(ctrl.clone());
        }
    }
    kept.reverse();
    kept
}

/// The tick a controller of the clip must come before to be played: the
/// clip's own length in ticks, rounded to the last tick the clip plays.
fn played_before(payload: &ClipPayload, map: &craftkit_sound_time::TempoMap, rate: u32) -> i64 {
    let base = map.samples_to_ticks(payload.start, rate);
    let end_sample = payload.start.saturating_add(payload.length);
    let played = |tick: i64| map.ticks_to_samples(base.saturating_add(tick), rate) < end_sample;
    let full = map.samples_to_ticks(end_sample, rate).saturating_sub(base);
    let mut end = full.max(0);
    while end > 0 && !played(end - 1) {
        end -= 1;
    }
    while played(end) && end < i64::MAX {
        end += 1;
    }
    end
}

/// How many of `notes` start at or after the clip's end, which don't sound
/// until the clip is extended.
fn past_end(
    payload: &ClipPayload,
    notes: &[NotePayload],
    map: &craftkit_sound_time::TempoMap,
    rate: u32,
) -> usize {
    let base = map.samples_to_ticks(payload.start, rate);
    let end = payload.start.saturating_add(payload.length);
    notes.iter().filter(|note| map.ticks_to_samples(base.saturating_add(note.start), rate) >= end).count()
}

/// The clip's length worked out again from its notes, and written back.
fn settle_length(payload: &mut ClipPayload, map: &craftkit_sound_time::TempoMap, rate: u32) {
    payload.length = crate::midi_length(
        payload.length,
        payload.midi.as_ref().unwrap_or(&MidiPayload::default()),
        payload.start,
        map,
        rate,
    );
}

/// Add the copied controllers, then at `end` give each one back the value the
/// clip had there, so a pasted pedal press or bend does not carry on into what
/// follows. Playback sends nothing at the clip's end, so there the values go
/// back on the last tick.
fn paste_ctrls(midi: &mut MidiPayload, copied: &[CtrlPayload], at: i64, end: i64, clip: i64) {
    let at_clip_end = end >= clip && at < clip;
    let back = if at_clip_end { clip.saturating_sub(1) } else { end };
    let mut restore: Vec<CtrlPayload> = Vec::new();
    midi.ctrls.sort_by_key(|ctrl| ctrl.tick);
    // The clip's own events at `end` still follow, so only what came before
    // them goes back. At the clip's end, only what was played counts.
    let held = |ctrl: &&CtrlPayload| ctrl.tick < end && (!at_clip_end || ctrl.tick < clip);
    // A program only means something with its banks, so those three go back
    // together.
    let programs: BTreeSet<u8> =
        copied.iter().filter(|ctrl| is_program(ctrl)).map(|ctrl| ctrl.channel).collect();
    for &channel in &programs {
        let events: Vec<CtrlPayload> = midi
            .ctrls
            .iter()
            .filter(held)
            .filter(|ctrl| ctrl.channel == channel && bank_or_program(ctrl))
            .cloned()
            .collect();
        for ctrl in in_force(&events) {
            restore.push(CtrlPayload { tick: back, ..ctrl });
        }
    }
    for ctrl in copied {
        // All Sound Off and All Notes Off are actions, not a value to go back
        // to: sent again, they cut other notes.
        if is_action(ctrl) {
            continue;
        }
        if (bank_or_program(ctrl) && programs.contains(&ctrl.channel))
            || restore.iter().any(|kept| {
                kept.channel == ctrl.channel && kept.kind == ctrl.kind && kept.number == ctrl.number
            })
        {
            continue;
        }
        let before = midi
            .ctrls
            .iter()
            .rev()
            .filter(held)
            .find(|kept| kept.channel == ctrl.channel && kept.kind == ctrl.kind && kept.number == ctrl.number)
            .map(|kept| kept.value);
        // With nothing to go back to, only pedals and the bend wheel have an
        // obvious rest.
        let rest = needs_release(ctrl).then_some(0);
        if let Some(value) = before.or(rest) {
            restore.push(CtrlPayload { tick: back, value, ..ctrl.clone() });
        }
    }
    for ctrl in copied {
        midi.ctrls.push(CtrlPayload { tick: ctrl.tick.saturating_add(at), ..ctrl.clone() });
    }
    if at_clip_end {
        // After the pasted events on that tick, which would otherwise stay in
        // force.
        midi.ctrls.append(&mut restore);
    } else {
        // Ahead of events already at `end`, which still have the last word.
        restore.append(&mut midi.ctrls);
        midi.ctrls = restore;
    }
    midi.ctrls.sort_by_key(|ctrl| ctrl.tick);
}

/// The notes and controllers of a tick range, relative to its head.
fn copied_range(midi: &MidiPayload, start: i64, end: i64) -> NoteClipboard {
    let notes: Vec<NotePayload> = midi
        .notes
        .iter()
        .filter(|note| note.start < end && note.start.saturating_add(note.length) > start)
        .map(|note| {
            let from = note.start.max(start);
            let until = note.start.saturating_add(note.length).min(end);
            NotePayload { start: from - start, length: until - from, ..note.clone() }
        })
        .collect();
    let mut sorted = midi.ctrls.clone();
    sorted.sort_by_key(|ctrl| ctrl.tick);
    let earlier: Vec<CtrlPayload> = sorted.iter().filter(|ctrl| ctrl.tick < start).cloned().collect();
    let held = in_force(&earlier);
    let mut ctrls: Vec<CtrlPayload> = Vec::new();
    for (index, ctrl) in held.iter().enumerate() {
        // All Sound Off and All Notes Off are actions, not state: replayed,
        // they cut the pasted notes.
        if is_action(ctrl) {
            continue;
        }
        let first = |kind: &str, number: Option<u8>| -> Option<usize> {
            sorted
                .iter()
                .filter(|x| x.tick == start && x.channel == ctrl.channel)
                .position(|x| x.kind == kind && x.number == number)
        };
        let again = first(&ctrl.kind, ctrl.number);
        let program = first("program", None);
        let keep = if !is_bank(ctrl) {
            again.is_none()
        } else {
            // A bank select stays with the program change that takes it: a
            // held one, or one on the first tick that comes before the bank
            // is set again.
            let later = |kind: &str, number: Option<u8>| {
                held.iter()
                    .skip(index + 1)
                    .any(|x| x.channel == ctrl.channel && x.kind == kind && x.number == number)
            };
            let for_held = later("program", None) && program.is_none();
            let pending = !later(&ctrl.kind, ctrl.number)
                && again.is_none_or(|again_position| {
                    program.is_some_and(|program_position| program_position < again_position)
                });
            for_held || pending
        };
        if keep {
            ctrls.push(CtrlPayload { tick: 0, ..ctrl.clone() });
        }
    }
    for ctrl in sorted.iter().filter(|ctrl| ctrl.tick >= start && ctrl.tick < end) {
        ctrls.push(CtrlPayload { tick: ctrl.tick - start, ..ctrl.clone() });
    }
    NoteClipboard { notes, ctrls, length: end - start }
}

/// The start and end of a range, refused by name unless they are ticks of zero
/// or more in that order.
fn range_bounds(id: &str, start: Number, end: Number) -> Result<(i64, i64), EngineError> {
    let from = whole_of(id, start, "where the range starts", 0.0, i64::MAX as f64)?;
    let to = whole_of(id, end, "where the range ends", 0.0, i64::MAX as f64)?;
    if to <= from {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "`start` and `end` must be ticks of zero or more, in that order".to_string(),
        });
    }
    Ok((from, to))
}

/// Delete a tick range out of a sequence, cutting the notes that cross its
/// edge, and say how many notes were deleted and how many were cut.
fn delete_range(midi: &mut MidiPayload, start: i64, end: i64, shift: bool, clip: i64) -> (usize, usize) {
    // Where whatever followed the range now begins, and how far it moved.
    let back = if shift { end - start } else { 0 };
    let resume = end - back;
    let mut deleted = 0_usize;
    let mut cut = 0_usize;
    let mut notes = Vec::with_capacity(midi.notes.len());
    for note in &midi.notes {
        let note_end = note.start.saturating_add(note.length);
        if note_end <= start {
            notes.push(note.clone());
        } else if note.start >= end {
            notes.push(NotePayload { start: note.start - back, ..note.clone() });
        } else {
            let before = note.start < start;
            let after = note_end > end;
            if before {
                notes.push(NotePayload { length: start - note.start, ..note.clone() });
            }
            if after {
                notes.push(NotePayload { start: resume, length: note_end - end, ..note.clone() });
            }
            if before || after {
                cut += 1;
            } else {
                deleted += 1;
            }
        }
    }
    // What the range's controllers leave in force still holds after it, so it
    // is kept at the far edge: a pedal released in the range must not stay
    // down. Actions such as All Notes Off are not kept: there they would
    // release the notes that begin at the edge. At the clip's end it would not
    // be played, so it goes on the last tick instead.
    let hold = if resume >= clip && start < clip { clip.saturating_sub(1) } else { resume };
    midi.ctrls.sort_by_key(|ctrl| ctrl.tick);
    let mut ctrls: Vec<CtrlPayload> = midi.ctrls.iter().filter(|ctrl| ctrl.tick < start).cloned().collect();
    // An event of the range past the clip's end never played, so what it sets
    // is not kept.
    let inside: Vec<CtrlPayload> = midi
        .ctrls
        .iter()
        .filter(|ctrl| {
            ctrl.tick >= start && ctrl.tick < end && (hold >= clip || ctrl.tick < clip) && !is_action(ctrl)
        })
        .cloned()
        .collect();
    for ctrl in in_force(&inside) {
        ctrls.push(CtrlPayload { tick: hold, ..ctrl });
    }
    // The later ones move with the notes, also from past the clip's end: a
    // fade stays under its note.
    for ctrl in midi.ctrls.iter().filter(|ctrl| ctrl.tick >= end) {
        ctrls.push(CtrlPayload { tick: ctrl.tick - back, ..ctrl.clone() });
    }
    midi.notes = notes;
    midi.ctrls = ctrls;
    midi.sort();
    (deleted, cut)
}

commands! {
    /// **Copy notes** of a MIDI clip into the note clipboard.
    ///
    /// The notes are named by their **indices**, and the copy keeps their
    /// spacing: the earliest note and the latest end mark the span, and the
    /// notes are kept relative to the span's head. The clipboard is the note
    /// clipboard, apart from the clipboard of clips.
    sound.clip.midi.notes.copy {
        area: "sound",
        layer: "sound",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Clip", "Copy Notes"),
        params: {
            /// The clip the notes are in.
            clip: NodeRef,
            /// Which notes: their indices in the clip's notes.
            indices: serde_json::Value,
        },
        run: {
            let id = "sound.clip.midi.notes.copy".to_string();
            let clip_id = self.clip.0;
            let payload = clip_of(session, &id, clip_id)?;
            let midi = midi_of(&id, clip_id, &payload)?;
            let indices = indices_of(&id, &self.indices, clip_id, &midi)?;
            let chosen: Vec<NotePayload> = indices
                .iter()
                .filter_map(|index| midi.notes.get(*index).cloned())
                .collect();
            let (start, length) = span(&chosen);
            let notes: Vec<NotePayload> = chosen
                .iter()
                .map(|note| NotePayload { start: note.start.saturating_sub(start), ..note.clone() })
                .collect();
            let copied = notes.len();
            set_clipboard(session.document_mut()?, &NoteClipboard { notes, ctrls: Vec::new(), length });
            Ok(Outcome::changed(format!("copied {copied} note(s) of the clip `{clip_id}`"))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "copied": copied,
                    "length_ticks": length,
                })))
        }
    }

    /// **Cut notes** of a MIDI clip: copy them into the note clipboard and take
    /// them out of the clip.
    ///
    /// The notes are named by their **indices**, and a list that names no note
    /// is **refused**: a cut that names nothing is not a cut.
    sound.clip.midi.notes.cut {
        area: "sound",
        layer: "sound",
        icon: "cut",
        mutates,
        undoable,
        menu: ("Clip", "Cut Notes"),
        params: {
            /// The clip the notes are in.
            clip: NodeRef,
            /// Which notes: their indices in the clip's notes.
            indices: serde_json::Value,
        },
        run: {
            let id = "sound.clip.midi.notes.cut".to_string();
            let clip_id = self.clip.0;
            let mut payload = clip_of(session, &id, clip_id)?;
            let mut midi = midi_of(&id, clip_id, &payload)?;
            let indices = indices_of(&id, &self.indices, clip_id, &midi)?;
            let chosen: Vec<NotePayload> = indices
                .iter()
                .filter_map(|index| midi.notes.get(*index).cloned())
                .collect();
            let (start, length) = span(&chosen);
            let notes: Vec<NotePayload> = chosen
                .iter()
                .map(|note| NotePayload { start: note.start.saturating_sub(start), ..note.clone() })
                .collect();
            let copied = notes.len();
            set_clipboard(session.document_mut()?, &NoteClipboard { notes, ctrls: Vec::new(), length });
            let mut kept = Vec::with_capacity(midi.notes.len());
            for (index, note) in midi.notes.iter().enumerate() {
                if !indices.contains(&index) {
                    kept.push(note.clone());
                }
            }
            midi.notes = kept;
            payload.midi = Some(midi);
            write_clip(session, clip_id, &payload)?;
            Ok(Outcome::changed(format!("cut {copied} note(s) from the clip `{clip_id}`"))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "copied": copied,
                    "length_ticks": length,
                })))
        }
    }

    /// **Paste the note clipboard** into a MIDI clip.
    ///
    /// The first copied note lands at `at` ticks. An overflow is **refused**,
    /// never clamped: clamping would change the spacing. The pasted
    /// controllers are released or restored when the paste ends, so a pedal
    /// press does not carry on into what follows.
    sound.clip.midi.notes.paste {
        area: "sound",
        layer: "sound",
        icon: "paste",
        mutates,
        undoable,
        menu: ("Clip", "Paste Notes"),
        params: {
            /// The clip the notes are pasted into.
            clip: NodeRef,
            /// Where the copied span's head lands, in ticks.
            at: Number,
        },
        run: {
            let id = "sound.clip.midi.notes.paste".to_string();
            let clip_id = self.clip.0;
            let at = whole_of(&id, self.at, "where the notes are pasted", 0.0, i64::MAX as f64)?;
            let Some(copied) = clipboard_of(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "no notes have been copied".to_string(),
                });
            };
            if copied.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "no notes have been copied".to_string(),
                });
            }
            let mut payload = clip_of(session, &id, clip_id)?;
            let mut midi = midi_of(&id, clip_id, &payload)?;
            let notes = moved(&copied.notes, at, &id)?;
            let end = at.checked_add(copied.length).ok_or_else(|| too_far(&id))?;
            let map = tempo_map(session.document());
            let rate = session_of(session.document()).sample_rate;
            let clip = played_before(&payload, &map, rate);
            let past = past_end(&payload, &notes, &map, rate);
            paste_ctrls(&mut midi, &copied.ctrls, at, end, clip);
            if midi.ctrls.len() > MAX_CTRLS {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip cannot hold more than {MAX_CTRLS} controller events"),
                });
            }
            let indices = add_notes(&mut midi, &notes, &id)?;
            payload.midi = Some(midi);
            settle_length(&mut payload, &map, rate);
            write_clip(session, clip_id, &payload)?;
            Ok(Outcome::changed(format!("pasted {} note(s) into the clip `{clip_id}`", notes.len()))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "pasted": notes.len(),
                    "indices": indices,
                    "controllers": copied.ctrls.len(),
                    "past_end": past,
                })))
        }
    }

    /// **Duplicate notes** of a MIDI clip.
    ///
    /// The copies are moved by `ticks` — the notes' own span without it — and
    /// a copy that would start before the beginning of the clip is **refused**
    /// and no note is copied.
    sound.clip.midi.notes.duplicate {
        area: "sound",
        layer: "sound",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Clip", "Duplicate Notes"),
        params: {
            /// The clip the notes are in.
            clip: NodeRef,
            /// Which notes: their indices in the clip's notes.
            indices: serde_json::Value,
            /// How far along the copies move, in ticks. The notes' own span
            /// without it.
            ticks: Option<Number>,
        },
        run: {
            let id = "sound.clip.midi.notes.duplicate".to_string();
            let clip_id = self.clip.0;
            let mut payload = clip_of(session, &id, clip_id)?;
            let mut midi = midi_of(&id, clip_id, &payload)?;
            let indices = indices_of(&id, &self.indices, clip_id, &midi)?;
            let source: Vec<NotePayload> = indices
                .iter()
                .filter_map(|index| midi.notes.get(*index).cloned())
                .collect();
            let (_start, length) = span(&source);
            let by = match self.ticks {
                Some(ticks) => {
                    whole_of(&id, ticks, "how far the copies move", i64::MIN as f64, i64::MAX as f64)?
                }
                None => length,
            };
            let notes = moved(&source, by, &id)?;
            let map = tempo_map(session.document());
            let rate = session_of(session.document()).sample_rate;
            let past = past_end(&payload, &notes, &map, rate);
            let indices = add_notes(&mut midi, &notes, &id)?;
            payload.midi = Some(midi);
            settle_length(&mut payload, &map, rate);
            write_clip(session, clip_id, &payload)?;
            Ok(Outcome::changed(format!("duplicated {} note(s) of the clip `{clip_id}`", notes.len()))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "duplicated": notes.len(),
                    "indices": indices,
                    "past_end": past,
                })))
        }
    }

    /// **Copy a tick range** of a MIDI clip into the note clipboard.
    ///
    /// The notes that sound inside the range are cut to it, and the
    /// controllers inside it come along, with those already in force where it
    /// starts. An action — All Sound Off and All Notes Off — is not carried,
    /// because replayed it would cut the pasted notes.
    sound.clip.midi.range.copy {
        area: "sound",
        layer: "sound",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Clip", "Copy Note Range"),
        params: {
            /// The clip the range is in.
            clip: NodeRef,
            /// Where the range starts, in ticks.
            start: Number,
            /// Where the range ends, in ticks. It is after the start.
            end: Number,
        },
        run: {
            let id = "sound.clip.midi.range.copy".to_string();
            let clip_id = self.clip.0;
            let (start, end) = range_bounds(&id, self.start, self.end)?;
            let payload = clip_of(session, &id, clip_id)?;
            let midi = midi_of(&id, clip_id, &payload)?;
            let clipboard = copied_range(&midi, start, end);
            let copied = clipboard.notes.len();
            let controllers = clipboard.ctrls.len();
            let length = clipboard.length;
            set_clipboard(session.document_mut()?, &clipboard);
            Ok(Outcome::changed(format!("copied {copied} note(s) of ticks {start} to {end}"))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "copied": copied,
                    "controllers": controllers,
                    "length_ticks": length,
                })))
        }
    }

    /// **Cut a tick range** out of a MIDI clip: copy it and delete it.
    ///
    /// The notes crossing an edge are cut there, and with `shift` the material
    /// after the range closes the gap.
    sound.clip.midi.range.cut {
        area: "sound",
        layer: "sound",
        icon: "cut",
        mutates,
        undoable,
        menu: ("Clip", "Cut Note Range"),
        params: {
            /// The clip the range is in.
            clip: NodeRef,
            /// Where the range starts, in ticks.
            start: Number,
            /// Where the range ends, in ticks. It is after the start.
            end: Number,
            /// Whether the material after the range closes the gap. It does
            /// not without it.
            shift: Option<Bool>,
        },
        run: {
            let id = "sound.clip.midi.range.cut".to_string();
            let clip_id = self.clip.0;
            let (start, end) = range_bounds(&id, self.start, self.end)?;
            let shift = self.shift.map(|shift| shift.0).unwrap_or(false);
            let mut payload = clip_of(session, &id, clip_id)?;
            let mut midi = midi_of(&id, clip_id, &payload)?;
            let clipboard = copied_range(&midi, start, end);
            let copied = clipboard.notes.len();
            let controllers = clipboard.ctrls.len();
            let length = clipboard.length;
            set_clipboard(session.document_mut()?, &clipboard);
            let map = tempo_map(session.document());
            let rate = session_of(session.document()).sample_rate;
            let clip = played_before(&payload, &map, rate);
            let before = midi.clone();
            let (deleted, cut) = delete_range(&mut midi, start, end, shift, clip);
            let mut sorted_before = before.clone();
            sorted_before.sort();
            let changed = midi != before && midi != sorted_before;
            if changed {
                payload.midi = Some(midi);
                write_clip(session, clip_id, &payload)?;
            }
            Ok(Outcome::changed(format!("cut ticks {start} to {end} out of the clip `{clip_id}`"))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "copied": copied,
                    "controllers": controllers,
                    "length_ticks": length,
                    "deleted": deleted,
                    "cut": cut,
                })))
        }
    }

    /// **Delete a tick range** of a MIDI clip.
    ///
    /// The notes crossing an edge are cut there. With `shift` the material
    /// after the range moves back to close the gap; without it the gap stays.
    /// What the range's controllers leave in force is kept at the far edge,
    /// except actions such as All Notes Off.
    sound.clip.midi.range.delete {
        area: "sound",
        layer: "sound",
        icon: "delete",
        mutates,
        undoable,
        menu: ("Clip", "Delete Note Range"),
        params: {
            /// The clip the range is in.
            clip: NodeRef,
            /// Where the range starts, in ticks.
            start: Number,
            /// Where the range ends, in ticks. It is after the start.
            end: Number,
            /// Whether the material after the range closes the gap. It does
            /// not without it.
            shift: Option<Bool>,
        },
        run: {
            let id = "sound.clip.midi.range.delete".to_string();
            let clip_id = self.clip.0;
            let (start, end) = range_bounds(&id, self.start, self.end)?;
            let shift = self.shift.map(|shift| shift.0).unwrap_or(false);
            let mut payload = clip_of(session, &id, clip_id)?;
            let mut midi = midi_of(&id, clip_id, &payload)?;
            let map = tempo_map(session.document());
            let rate = session_of(session.document()).sample_rate;
            let clip = played_before(&payload, &map, rate);
            let before = midi.clone();
            let (deleted, cut) = delete_range(&mut midi, start, end, shift, clip);
            // Sorting alone is not a change: a loaded clip may hold its notes
            // unsorted, and writing it back sorted would be an undo step for
            // nothing.
            let mut sorted_before = before.clone();
            sorted_before.sort();
            let changed = midi != before && midi != sorted_before;
            if changed {
                payload.midi = Some(midi);
                write_clip(session, clip_id, &payload)?;
            }
            Ok(Outcome::new(format!("deleted ticks {start} to {end} of the clip `{clip_id}`"))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "deleted": deleted,
                    "cut": cut,
                }))
                .changed_if(changed))
        }
    }

    /// **Insert room into a MIDI clip** at a tick.
    ///
    /// A note that crosses `at` is split there and its second part moves
    /// forward with the notes after it; the controllers after it move too. A
    /// length of zero changes nothing.
    sound.clip.midi.range.insert {
        area: "sound",
        layer: "sound",
        icon: "plus",
        mutates,
        undoable,
        menu: ("Clip", "Insert Note Range"),
        params: {
            /// The clip the room is inserted into.
            clip: NodeRef,
            /// Where the room is inserted, in ticks.
            at: Number,
            /// How many ticks of room are inserted.
            length: Number,
        },
        run: {
            let id = "sound.clip.midi.range.insert".to_string();
            let clip_id = self.clip.0;
            let at = whole_of(&id, self.at, "where the room is inserted", 0.0, i64::MAX as f64)?;
            let length = whole_of(&id, self.length, "how much room is inserted", 0.0, i64::MAX as f64)?;
            let mut payload = clip_of(session, &id, clip_id)?;
            let mut midi = midi_of(&id, clip_id, &payload)?;
            if length == 0 {
                return Ok(Outcome::new(format!("inserted nothing into the clip `{clip_id}`"))
                    .with_data(serde_json::json!({
                        "clip": clip_id,
                        "cut": 0,
                        "past_end": 0,
                    })));
            }
            let map = tempo_map(session.document());
            let rate = session_of(session.document()).sample_rate;
            let end = played_before(&payload, &map, rate);
            let later = |tick: i64| tick.saturating_add(length);
            let sounding = |notes: &[NotePayload]| notes.iter().filter(|note| note.start < end).count();
            let sounded = sounding(&midi.notes);
            let before = midi.clone();
            let mut cut = 0_usize;
            let mut notes = Vec::with_capacity(midi.notes.len());
            for note in &midi.notes {
                let note_end = note.start.saturating_add(note.length);
                if note.start >= at {
                    notes.push(NotePayload { start: later(note.start), ..note.clone() });
                } else if note_end > at {
                    notes.push(NotePayload { length: at - note.start, ..note.clone() });
                    notes.push(NotePayload { start: later(at), length: note_end - at, ..note.clone() });
                    cut += 1;
                } else {
                    notes.push(note.clone());
                }
            }
            let past = (sounded + cut).saturating_sub(sounding(&notes));
            midi.notes = notes;
            // What the pedals and pitch bend pushed past the clip's end leave
            // in force is also put on the last tick, so a pedal released near
            // the end is still released. The other controllers go with their
            // notes only.
            midi.ctrls.sort_by_key(|ctrl| ctrl.tick);
            let pushed: Vec<CtrlPayload> = midi
                .ctrls
                .iter()
                .filter(|ctrl| {
                    ctrl.tick >= at && ctrl.tick < end && later(ctrl.tick) >= end && needs_release(ctrl)
                })
                .cloned()
                .collect();
            for ctrl in midi.ctrls.iter_mut().filter(|ctrl| ctrl.tick >= at) {
                ctrl.tick = later(ctrl.tick);
            }
            let last = end.saturating_sub(1);
            for ctrl in in_force(&pushed) {
                midi.ctrls.push(CtrlPayload { tick: last, ..ctrl });
            }
            midi.sort();
            // A clip whose notes were merely sorted is not a clip that
            // changed.
            let mut sorted_before = before.clone();
            sorted_before.sort();
            let changed = midi != before && midi != sorted_before;
            if changed {
                payload.midi = Some(midi);
                settle_length(&mut payload, &map, rate);
                write_clip(session, clip_id, &payload)?;
            }
            Ok(Outcome::new(format!("inserted {length} tick(s) into the clip `{clip_id}` at {at}"))
                .with_data(serde_json::json!({
                    "clip": clip_id,
                    "cut": cut,
                    "past_end": past,
                }))
                .changed_if(changed))
        }
    }
}
