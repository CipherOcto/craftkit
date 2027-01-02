//! **Editing the notes of a MIDI clip** as a selection and as a tick range:
//! copying, cutting, pasting, duplicating, and deleting, inserting and cutting
//! a range of ticks.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_sound::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the sound battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
fn session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// A session with a track, a MIDI clip of no notes on it, and the clip's id.
fn a_clip(session: &mut Session, name: &str) -> (u64, u64) {
    session.execute("sound.track.add", &json!({ "name": name })).expect("the track is added");
    let track = session.document().node_by_name(name).expect("the track is there").id;
    let made = session
        .execute("sound.clip.midi.add", &json!({ "track": track, "start": 0 }))
        .expect("the clip is made");
    let clip = made.data["id"].as_u64().expect("the clip has an id");
    (track, clip)
}

/// Add a note to a clip.
fn add_note(session: &mut Session, clip: u64, pitch: u8, start: i64, length: i64) {
    session
        .execute(
            "sound.clip.midi.note.add",
            &json!({ "clip": clip, "pitch": pitch, "start": start, "length": length }),
        )
        .expect("the note is added");
}

/// Add a controller to a clip.
fn add_ctrl(session: &mut Session, clip: u64, kind: &str, at: i64, value: i64, number: Option<u8>) {
    let mut params = json!({ "clip": clip, "kind": kind, "at": at, "value": value });
    if let Some(number) = number {
        params["number"] = json!(number);
    }
    session.execute("sound.clip.midi.ctrl.add", &params).expect("the controller is added");
}

/// The notes of the clip, as `(pitch, start, length)`.
fn notes_of(session: &Session, clip: u64) -> Vec<(u8, i64, i64)> {
    let node = session.document().node(clip).expect("the clip is there");
    node.data["midi"]["notes"]
        .as_array()
        .expect("the notes are there")
        .iter()
        .map(|note| {
            (
                note["pitch"].as_u64().unwrap_or(0) as u8,
                note["start"].as_i64().unwrap_or(0),
                note["length"].as_i64().unwrap_or(0),
            )
        })
        .collect()
}

/// The controllers of the clip, as `(kind, number, tick, value)`.
fn ctrls_of(session: &Session, clip: u64) -> Vec<(String, Option<u8>, i64, i64)> {
    let node = session.document().node(clip).expect("the clip is there");
    node.data["midi"]["ctrls"]
        .as_array()
        .expect("the controllers are there")
        .iter()
        .map(|ctrl| {
            (
                ctrl["kind"].as_str().unwrap_or("").to_string(),
                ctrl["number"].as_u64().map(|number| number as u8),
                ctrl["tick"].as_i64().unwrap_or(0),
                ctrl["value"].as_i64().unwrap_or(0),
            )
        })
        .collect()
}

/// A cut and a paste keep the notes' spacing and work across clips.
#[test]
fn cut_and_paste_keep_the_spacing_and_work_across_clips() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "first");
    add_note(&mut session, clip, 60, 100, 100);
    add_note(&mut session, clip, 64, 250, 100);
    add_note(&mut session, clip, 67, 900, 100);
    let cut = session
        .execute("sound.clip.midi.notes.cut", &json!({ "clip": clip, "indices": [0, 1] }))
        .expect("the notes are cut");
    assert_eq!(cut.data["copied"], json!(2), "two notes went into the clipboard");
    assert_eq!(cut.data["length_ticks"], json!(250), "the clipboard spans from the first to the last end");
    assert_eq!(notes_of(&session, clip), [(67, 900, 100)], "only the third note is left");

    let (_, other) = a_clip(&mut session, "second");
    let pasted = session
        .execute("sound.clip.midi.notes.paste", &json!({ "clip": other, "at": 1000 }))
        .expect("the notes are pasted");
    assert_eq!(pasted.data["pasted"], json!(2));
    assert_eq!(
        notes_of(&session, other),
        [(60, 1000, 100), (64, 1150, 100)],
        "the notes land at the place asked for, with their spacing kept"
    );
}

/// A duplicate follows the selection and returns the copies, and undo takes
/// the copies away in one step.
#[test]
fn duplicate_follows_the_selection_and_returns_the_copies() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "keys");
    add_note(&mut session, clip, 60, 0, 100);
    add_note(&mut session, clip, 64, 200, 100);
    let copied = session
        .execute("sound.clip.midi.notes.duplicate", &json!({ "clip": clip, "indices": [0, 1] }))
        .expect("the notes are duplicated");
    assert_eq!(copied.data["duplicated"], json!(2));
    assert_eq!(copied.data["indices"], json!([2, 3]), "the copies are named by their indices");
    assert_eq!(
        notes_of(&session, clip),
        [(60, 0, 100), (64, 200, 100), (60, 300, 100), (64, 500, 100)],
        "the copies start where the originals ended"
    );
    session.undo().expect("the duplicate is undone");
    assert_eq!(notes_of(&session, clip).len(), 2, "one undo takes both copies away");
}

/// A copy of a range keeps its silence and cuts the notes to it; the cut
/// deletes the range from the clip.
#[test]
fn a_copied_range_keeps_its_silence_and_cuts_notes_to_it() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "range");
    add_note(&mut session, clip, 60, 0, 100);
    add_note(&mut session, clip, 64, 200, 100);
    let cut = session
        .execute("sound.clip.midi.range.cut", &json!({ "clip": clip, "start": 50, "end": 250 }))
        .expect("the range is cut");
    assert_eq!(cut.data["copied"], json!(2), "both notes sound in the range");
    assert_eq!(cut.data["length_ticks"], json!(200), "the range's own length is kept");
    assert_eq!(cut.data["cut"], json!(2), "both notes crossed an edge and were cut");
    assert_eq!(
        notes_of(&session, clip),
        [(60, 0, 50), (64, 250, 50)],
        "the notes outside the range are cut at its edges"
    );
    session
        .execute("sound.clip.midi.notes.paste", &json!({ "clip": clip, "at": 1000 }))
        .expect("the range is pasted");
    let notes = notes_of(&session, clip);
    assert_eq!(notes.len(), 4);
    assert_eq!((notes[2].0, notes[2].1), (60, 1000), "the first copied note lands at the paste tick");
    assert_eq!((notes[3].0, notes[3].1), (64, 1150), "the second keeps its distance");
}

/// Deleting a range cuts the notes that cross it, and shifting closes the
/// gap; inserting room and shifting back reopens it.
#[test]
fn deleting_with_shift_closes_the_gap_and_insert_reopens_it() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "gap");
    add_note(&mut session, clip, 60, 0, 50);
    add_note(&mut session, clip, 62, 300, 50);
    let before = notes_of(&session, clip);
    session
        .execute(
            "sound.clip.midi.range.delete",
            &json!({ "clip": clip, "start": 100, "end": 200, "shift": true }),
        )
        .expect("the range is deleted");
    assert_eq!(notes_of(&session, clip), [(60, 0, 50), (62, 200, 50)], "the later note moved back");
    let inserted = session
        .execute("sound.clip.midi.range.insert", &json!({ "clip": clip, "at": 100, "length": 100 }))
        .expect("the room is inserted");
    assert_eq!(inserted.data["cut"], json!(0), "no note crossed the inserted tick");
    assert_eq!(notes_of(&session, clip), before, "the gap is back where it was");
}

/// Without a shift a deleted range leaves the gap, and a note lying inside it
/// is deleted while the notes that cross it are cut.
#[test]
fn deleting_a_range_cuts_the_notes_that_cross_it() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "crossthe");
    add_note(&mut session, clip, 60, 0, 150);
    add_note(&mut session, clip, 61, 120, 50);
    add_note(&mut session, clip, 62, 150, 150);
    add_note(&mut session, clip, 63, 0, 400);
    let deleted = session
        .execute("sound.clip.midi.range.delete", &json!({ "clip": clip, "start": 100, "end": 200 }))
        .expect("the range is deleted");
    assert_eq!(deleted.data["deleted"], json!(1), "the note inside the range is gone");
    assert_eq!(deleted.data["cut"], json!(3), "three notes crossed an edge");
    assert_eq!(
        notes_of(&session, clip),
        [(60, 0, 100), (63, 0, 100), (62, 200, 100), (63, 200, 200)],
        "the crossing notes keep the parts outside the range"
    );
}

/// Inserting room inside a note cuts it at the insertion tick.
#[test]
fn inserting_inside_a_note_cuts_it_there() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "insert");
    add_note(&mut session, clip, 60, 0, 200);
    let inserted = session
        .execute("sound.clip.midi.range.insert", &json!({ "clip": clip, "at": 50, "length": 1000 }))
        .expect("the room is inserted");
    assert_eq!(inserted.data["cut"], json!(1));
    assert_eq!(
        notes_of(&session, clip),
        [(60, 0, 50), (60, 1050, 150)],
        "the note is split at the insertion tick and its second half moved on"
    );
}

/// A controller released in a deleted range is still released after it.
#[test]
fn a_controller_released_in_the_deleted_range_is_still_released_after_it() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "pedal");
    add_ctrl(&mut session, clip, "control", 50, 127, Some(64));
    add_ctrl(&mut session, clip, "control", 120, 100, Some(64));
    add_ctrl(&mut session, clip, "control", 150, 0, Some(64));
    add_ctrl(&mut session, clip, "control", 300, 127, Some(64));
    session
        .execute(
            "sound.clip.midi.range.delete",
            &json!({ "clip": clip, "start": 100, "end": 200, "shift": true }),
        )
        .expect("the range is deleted");
    let ctrls: Vec<(i64, i64)> =
        ctrls_of(&session, clip).into_iter().map(|(_, _, tick, value)| (tick, value)).collect();
    assert_eq!(ctrls, [(50, 127), (100, 0), (200, 127)], "the pedal's release moved to the far edge");
}

/// A pasted pedal press is released where the paste ends, and a pasted program
/// gives back the old one with its banks.
#[test]
fn a_pasted_pedal_is_released_where_the_paste_ends() {
    let mut session = session();
    let (_, source) = a_clip(&mut session, "source");
    add_ctrl(&mut session, source, "control", 20, 127, Some(64));
    let copied = session
        .execute("sound.clip.midi.range.copy", &json!({ "clip": source, "start": 0, "end": 100 }))
        .expect("the range is copied");
    assert_eq!(copied.data["controllers"], json!(1));
    assert_eq!(copied.data["copied"], json!(0), "the source clip has no notes");
    let (_, target) = a_clip(&mut session, "target");
    session
        .execute("sound.clip.midi.notes.paste", &json!({ "clip": target, "at": 500 }))
        .expect("the range is pasted");
    let ctrls: Vec<(i64, i64)> =
        ctrls_of(&session, target).into_iter().map(|(_, _, tick, value)| (tick, value)).collect();
    assert_eq!(ctrls, [(520, 127), (600, 0)], "the press comes in and is released at the paste's end");
}

/// A copied range keeps a program with its bank that was waiting for it, and
/// drops an All Notes Off.
#[test]
fn a_copied_range_keeps_a_programs_bank_and_drops_all_notes_off() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "bank");
    add_ctrl(&mut session, clip, "control", 10, 1, Some(0));
    add_ctrl(&mut session, clip, "program", 20, 6, None);
    add_ctrl(&mut session, clip, "control", 30, 0, Some(123));
    add_ctrl(&mut session, clip, "control", 50, 2, Some(0));
    session
        .execute("sound.clip.midi.range.copy", &json!({ "clip": clip, "start": 50, "end": 100 }))
        .expect("the range is copied");
    let (_, target) = a_clip(&mut session, "banktarget");
    session
        .execute("sound.clip.midi.notes.paste", &json!({ "clip": target, "at": 0 }))
        .expect("the range is pasted");
    let ctrls = ctrls_of(&session, target);
    let kinds: Vec<(String, Option<u8>, i64)> =
        ctrls.iter().map(|(kind, number, tick, _)| (kind.clone(), *number, *tick)).collect();
    assert_eq!(
        kinds,
        [
            ("control".to_string(), Some(0), 0),
            ("program".to_string(), None, 0),
            ("control".to_string(), Some(0), 0),
        ],
        "the bank that the program takes, the program, and the bank set at the range's head"
    );
}

/// A pasted program gives back the old one in its own bank at the paste's end.
#[test]
fn a_pasted_program_gives_back_the_old_one_in_its_own_bank() {
    let mut session = session();
    let (_, source) = a_clip(&mut session, "program");
    add_ctrl(&mut session, source, "program", 0, 6, None);
    session
        .execute("sound.clip.midi.range.copy", &json!({ "clip": source, "start": 0, "end": 10 }))
        .expect("the program is copied");
    let (_, target) = a_clip(&mut session, "programtarget");
    add_ctrl(&mut session, target, "control", 0, 1, Some(0));
    add_ctrl(&mut session, target, "program", 1, 5, None);
    add_ctrl(&mut session, target, "control", 2, 2, Some(0));
    session
        .execute("sound.clip.midi.notes.paste", &json!({ "clip": target, "at": 100 }))
        .expect("the program is pasted");
    let back: Vec<(String, Option<u8>, i64)> = ctrls_of(&session, target)
        .into_iter()
        .filter(|(_, _, tick, _)| *tick == 110)
        .map(|(kind, number, _, value)| (kind, number, value))
        .collect();
    assert_eq!(
        back,
        [
            ("control".to_string(), Some(0), 1),
            ("program".to_string(), None, 5),
            ("control".to_string(), Some(0), 2),
        ],
        "the old program and its banks go back together"
    );
}

/// A range that changes nothing leaves no undo step and keeps the redo
/// history.
#[test]
fn a_range_that_changes_nothing_keeps_the_redo_history() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "redo");
    add_note(&mut session, clip, 60, 0, 50);
    add_note(&mut session, clip, 62, 100, 50);
    session.undo().expect("the second note is undone");
    let deleted = session
        .execute("sound.clip.midi.range.delete", &json!({ "clip": clip, "start": 500, "end": 600 }))
        .expect("an empty range is deleted");
    assert!(!deleted.changed, "deleting an empty range changes nothing");
    let inserted = session
        .execute("sound.clip.midi.range.insert", &json!({ "clip": clip, "at": 500, "length": 100 }))
        .expect("room past the notes is inserted");
    assert!(!inserted.changed, "inserting past the notes changes nothing");
    session.redo(None).expect("the second note is redone");
    assert_eq!(notes_of(&session, clip).len(), 2, "the redo history was not dropped");
}

/// Notes put past the clip's end are reported and the clip grows to hold them.
#[test]
fn notes_past_the_clips_end_are_reported() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "past");
    add_note(&mut session, clip, 60, 0, 100);
    add_note(&mut session, clip, 64, 200, 100);
    session
        .execute("sound.clip.midi.notes.copy", &json!({ "clip": clip, "indices": [0, 1] }))
        .expect("the notes are copied");
    // The clip's length is derived from the notes, so its end is tick 300.
    let pasted = session
        .execute("sound.clip.midi.notes.paste", &json!({ "clip": clip, "at": 4000 }))
        .expect("the notes are pasted");
    assert_eq!(pasted.data["past_end"], json!(2), "both pasted notes landed past the old end");
    let duplicated = session
        .execute("sound.clip.midi.notes.duplicate", &json!({ "clip": clip, "indices": [0], "ticks": 10000 }))
        .expect("a note is duplicated past the old end");
    assert_eq!(duplicated.data["past_end"], json!(1));
}

/// Malformed requests are refused and leave the clip as it was.
#[test]
fn malformed_requests_are_refused() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "refuse");
    add_note(&mut session, clip, 60, 0, 100);
    add_note(&mut session, clip, 64, 200, 100);
    for (command, params) in [
        ("sound.clip.midi.notes.copy", json!({ "clip": clip, "indices": [0, "1"] })),
        ("sound.clip.midi.notes.cut", json!({ "clip": clip, "indices": [0, -1] })),
        ("sound.clip.midi.notes.cut", json!({ "clip": clip, "indices": [0, 999] })),
        ("sound.clip.midi.notes.duplicate", json!({ "clip": clip, "indices": [0], "ticks": "480" })),
        ("sound.clip.midi.range.copy", json!({ "clip": clip, "start": 100, "end": 100 })),
        ("sound.clip.midi.range.delete", json!({ "clip": clip, "start": 0, "end": -1 })),
    ] {
        let refused = session.execute(command, &params);
        assert!(refused.is_err(), "{command} {params} is refused");
    }
    assert_eq!(notes_of(&session, clip).len(), 2, "and no note changed");
}

/// Nothing to copy or paste is refused, and a failed cut names itself and the
/// missing clip.
#[test]
fn nothing_to_copy_or_paste_is_refused() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "nothing");
    add_note(&mut session, clip, 60, 0, 100);
    let paste = session
        .execute("sound.clip.midi.notes.paste", &json!({ "clip": clip, "at": 0 }))
        .expect_err("there is nothing to paste");
    assert!(paste.to_string().contains("no notes have been copied"), "{paste}");
    let copy = session
        .execute("sound.clip.midi.notes.copy", &json!({ "clip": clip, "indices": [] }))
        .expect_err("an empty selection copies nothing");
    assert!(copy.to_string().contains("names no note"), "{copy}");
    let missing = session
        .execute("sound.clip.midi.notes.cut", &json!({ "clip": 999_999, "indices": [0] }))
        .expect_err("the clip is not there");
    let message = missing.to_string();
    assert!(message.contains("sound.clip.midi.notes.cut"), "{message}");
    assert!(message.contains("there is no node"), "{message}");
    let too_far = session
        .execute("sound.clip.midi.notes.copy", &json!({ "clip": clip, "indices": [0] }))
        .expect("the note is copied");
    assert!(too_far.changed, "the clipboard changed");
    let far = session
        .execute("sound.clip.midi.notes.paste", &json!({ "clip": clip, "at": i64::MAX }))
        .expect_err("a paste too far along is refused");
    assert!(far.to_string().contains("too far along the timeline"), "{far}");
}
