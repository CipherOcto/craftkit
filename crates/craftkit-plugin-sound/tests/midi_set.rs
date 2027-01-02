//! **Batch edits over the notes of a MIDI clip**: fixing overlaps between
//! notes of one pitch and channel, and setting exact properties on several
//! notes at once.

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

/// Add a note of the default velocity and channel.
fn add_note(session: &mut Session, clip: u64, pitch: u8, start: i64, length: i64) {
    session
        .execute(
            "sound.clip.midi.note.add",
            &json!({ "clip": clip, "pitch": pitch, "start": start, "length": length }),
        )
        .expect("the note is added");
}

/// Add a note with its own velocity and channel.
fn add_voice(
    session: &mut Session,
    clip: u64,
    pitch: u8,
    start: i64,
    length: i64,
    velocity: u8,
    channel: u8,
) {
    session
        .execute(
            "sound.clip.midi.note.add",
            &json!({
                "clip": clip,
                "pitch": pitch,
                "start": start,
                "length": length,
                "velocity": velocity,
                "channel": channel,
            }),
        )
        .expect("the note is added");
}

/// The notes of the clip, as `(pitch, start, length, velocity, channel)`.
fn notes_of(session: &Session, clip: u64) -> Vec<(u8, i64, i64, u8, u8)> {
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
                note["velocity"].as_u64().unwrap_or(0) as u8,
                note["channel"].as_u64().unwrap_or(0) as u8,
            )
        })
        .collect()
}

/// The spans of the clip, as `(pitch, start, length)`.
fn spans(session: &Session, clip: u64) -> Vec<(u8, i64, i64)> {
    notes_of(session, clip).into_iter().map(|(pitch, start, length, _, _)| (pitch, start, length)).collect()
}

/// Notes of one pitch stop overlapping, the shorter note struck together goes,
/// and notes of another pitch are left as they are.
#[test]
fn same_pitch_notes_stop_overlapping_and_other_pitches_are_left() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "overlap");
    add_note(&mut session, clip, 60, 0, 300);
    add_note(&mut session, clip, 60, 100, 50);
    add_note(&mut session, clip, 60, 200, 100);
    add_note(&mut session, clip, 62, 400, 80);
    add_note(&mut session, clip, 62, 400, 40);
    add_note(&mut session, clip, 64, 0, 500);
    let fixed = session
        .execute("sound.clip.midi.notes.overlaps.fix", &json!({ "clip": clip }))
        .expect("the overlaps are fixed");
    assert_eq!(fixed.data["trimmed"], json!(1), "one note was trimmed");
    assert_eq!(fixed.data["removed"], json!(1), "one note struck together was removed");
    assert_eq!(
        spans(&session, clip),
        [(60, 0, 100), (64, 0, 500), (60, 100, 50), (60, 200, 100), (62, 400, 80)],
        "the earlier note stops where the next begins, and the other pitch keeps its notes"
    );
}

/// Notes that only touch, and notes of the same pitch on another channel, are
/// left as they are, and the command says it changed nothing.
#[test]
fn notes_that_only_touch_or_are_on_other_channels_are_left() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "touch");
    add_note(&mut session, clip, 60, 0, 100);
    add_note(&mut session, clip, 60, 100, 100);
    add_voice(&mut session, clip, 60, 50, 100, 100, 1);
    let before = notes_of(&session, clip);
    let fixed = session
        .execute("sound.clip.midi.notes.overlaps.fix", &json!({ "clip": clip }))
        .expect("the clip is checked");
    assert_eq!(fixed.data["trimmed"], json!(0));
    assert_eq!(fixed.data["removed"], json!(0));
    assert!(!fixed.changed, "nothing changed, and there is no undo step");
    assert_eq!(notes_of(&session, clip), before, "the clip is as it was");
}

/// Fixing what is already fixed leaves no undo step and keeps the redo
/// history.
#[test]
fn nothing_to_fix_keeps_the_redo_history() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "redo");
    add_note(&mut session, clip, 60, 0, 50);
    add_note(&mut session, clip, 62, 100, 50);
    session.undo().expect("the second note is undone");
    let fixed = session
        .execute("sound.clip.midi.notes.overlaps.fix", &json!({ "clip": clip }))
        .expect("the clip is checked");
    assert!(!fixed.changed, "there was nothing to fix");
    session.redo(None).expect("the second note is redone");
    assert_eq!(notes_of(&session, clip).len(), 2, "the redo history was not dropped");
}

/// Only the named notes are compared, and an empty list chooses nothing.
#[test]
fn only_the_named_notes_are_changed() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "named");
    add_note(&mut session, clip, 60, 0, 300);
    add_note(&mut session, clip, 60, 100, 300);
    add_note(&mut session, clip, 60, 200, 300);
    let fixed = session
        .execute("sound.clip.midi.notes.overlaps.fix", &json!({ "clip": clip, "indices": [0, 2] }))
        .expect("the named notes are compared");
    assert_eq!(
        spans(&session, clip),
        [(60, 0, 200), (60, 100, 300), (60, 200, 300)],
        "the middle note is not one of the named notes and keeps its length"
    );
    assert_eq!(fixed.data["indices"], json!([0, 2]), "the named notes keep their places");
    let none = session
        .execute("sound.clip.midi.notes.overlaps.fix", &json!({ "clip": clip, "indices": [] }))
        .expect("an empty list chooses nothing");
    assert_eq!(none.data["trimmed"], json!(0));
    assert!(!none.changed, "an empty list changes nothing");
}

/// A malformed `indices` is refused and does not widen the edit; a missing
/// note is refused by name; a null reads as absent.
#[test]
fn malformed_indices_do_not_widen_the_edit() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "malformed");
    add_note(&mut session, clip, 60, 0, 100);
    add_note(&mut session, clip, 60, 50, 100);
    for indices in [json!("0"), json!([0, "1"]), json!([0, 999])] {
        let refused = session
            .execute("sound.clip.midi.notes.overlaps.fix", &json!({ "clip": clip, "indices": indices }));
        assert!(refused.is_err(), "indices {indices} is refused");
    }
    assert_eq!(spans(&session, clip), [(60, 0, 100), (60, 50, 100)], "and the notes did not move");
    // A null is absent to this battery's parameter reader, so it fixes every
    // note as an omitted `indices` does.
    let all = session
        .execute("sound.clip.midi.notes.overlaps.fix", &json!({ "clip": clip, "indices": null }))
        .expect("a null fixes every note");
    assert_eq!(all.data["trimmed"], json!(1));
    assert_eq!(spans(&session, clip), [(60, 0, 50), (60, 50, 100)]);
}

/// Velocity is set exactly on the named notes only, and a change is counted
/// only when the note really changed.
#[test]
fn velocity_is_set_on_the_named_notes_only() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "velocity");
    add_voice(&mut session, clip, 60, 0, 480, 40, 0);
    add_voice(&mut session, clip, 61, 0, 480, 80, 0);
    add_voice(&mut session, clip, 62, 0, 480, 100, 0);
    let set = session
        .execute("sound.clip.midi.notes.set", &json!({ "clip": clip, "indices": [0, 1], "velocity": 90 }))
        .expect("the velocities are set");
    assert_eq!(set.data["changed"], json!(2));
    let velocities: Vec<u8> = notes_of(&session, clip).into_iter().map(|note| note.3).collect();
    assert_eq!(velocities, [90, 90, 100], "only the named notes changed");
    let again = session
        .execute("sound.clip.midi.notes.set", &json!({ "clip": clip, "indices": [0, 1, 2], "velocity": 90 }))
        .expect("the same value is set again");
    assert_eq!(again.data["changed"], json!(1), "only the third note changed");
    assert!(
        !session
            .execute("sound.clip.midi.notes.set", &json!({ "clip": clip, "indices": [0], "velocity": 90 }),)
            .expect("setting what is already set")
            .changed
    );
}

/// A pitch change returns where the note went, and the other properties are
/// set exactly.
#[test]
fn a_pitch_change_returns_where_the_note_went() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "pitch");
    add_voice(&mut session, clip, 60, 0, 480, 40, 0);
    add_voice(&mut session, clip, 61, 0, 480, 80, 0);
    let set = session
        .execute(
            "sound.clip.midi.notes.set",
            &json!({ "clip": clip, "indices": [0], "pitch": 72, "length": 10, "velocity": 90 }),
        )
        .expect("the note is set");
    assert_eq!(set.data["changed"], json!(1));
    assert_eq!(set.data["indices"], json!([1]), "the note moved past its neighbour in the order");
    assert_eq!(
        notes_of(&session, clip),
        [(61, 0, 480, 80, 0), (72, 0, 10, 90, 0)],
        "the pitch, the length and the velocity were set exactly"
    );
}

/// Channel and start are set exactly on the named notes only.
#[test]
fn channel_and_start_are_set_exactly() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "channel");
    add_voice(&mut session, clip, 60, 0, 480, 40, 0);
    add_voice(&mut session, clip, 64, 100, 480, 80, 0);
    let set = session
        .execute(
            "sound.clip.midi.notes.set",
            &json!({ "clip": clip, "indices": [1], "channel": 5, "start": 300 }),
        )
        .expect("the note is set");
    assert_eq!(set.data["changed"], json!(1));
    let notes = notes_of(&session, clip);
    let moved = notes.iter().find(|note| note.0 == 64).copied().expect("the note is there");
    assert_eq!(moved, (64, 300, 480, 80, 5), "the start and the channel were set, the rest kept");
    assert_eq!(notes.iter().find(|note| note.0 == 60).copied(), Some((60, 0, 480, 40, 0)));
}

/// Setting what is already set keeps the redo history.
#[test]
fn setting_what_is_already_set_keeps_the_redo_history() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "redoset");
    add_voice(&mut session, clip, 60, 0, 480, 40, 0);
    add_voice(&mut session, clip, 72, 100, 480, 100, 0);
    session.undo().expect("the second note is undone");
    let set = session
        .execute("sound.clip.midi.notes.set", &json!({ "clip": clip, "indices": [0], "velocity": 40 }))
        .expect("the same velocity is set");
    assert_eq!(set.data["changed"], json!(0));
    assert!(!set.changed, "the note did not change");
    session.redo(None).expect("the second note is redone");
    assert_eq!(notes_of(&session, clip).len(), 2, "the redo history was not dropped");
}

/// Values out of range and a call that names no property change nothing.
#[test]
fn values_out_of_range_change_nothing() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "ranges");
    add_voice(&mut session, clip, 60, 0, 480, 40, 0);
    for params in [
        json!({ "clip": clip, "indices": [0] }),
        json!({ "clip": clip, "velocity": 5 }),
        json!({ "clip": clip, "indices": [0, "1"], "velocity": 5 }),
        json!({ "clip": clip, "indices": [0], "velocity": 0 }),
        json!({ "clip": clip, "indices": [0], "velocity": 128 }),
        json!({ "clip": clip, "indices": [0], "pitch": 128 }),
        json!({ "clip": clip, "indices": [0], "channel": 16 }),
        json!({ "clip": clip, "indices": [0], "length": 0 }),
        json!({ "clip": clip, "indices": [0], "start": -1 }),
        json!({ "clip": clip, "indices": [0, 999], "velocity": 5 }),
    ] {
        let refused = session.execute("sound.clip.midi.notes.set", &params);
        assert!(refused.is_err(), "{params} is refused");
    }
    assert_eq!(notes_of(&session, clip), [(60, 0, 480, 40, 0)], "and no note changed");
}
