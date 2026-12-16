//! The **rules over the notes** of a clip: a note split in two and the
//! chords of the notes that fall together.

use craftkit_midi::{Note, Sequence, Smf, SmfTrack, write_smf};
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

/// A directory of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path =
        craftkit_scratch::dir(&format!("craftkit-v2-midinotes-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A note of that pitch, that many ticks long.
fn note(pitch: u8, start: i64, length: i64) -> Note {
    Note { pitch, velocity: 100, release_velocity: 64, channel: 0, start, length }
}

/// A session with a track, a MIDI clip of those notes, and the clip's
/// id.
fn a_clip(session: &mut Session, name: &str, notes: Vec<Note>) -> (u64, u64) {
    let directory = directory(name);
    let path = format!("{directory}/the-notes.mid");
    let file = Smf {
        format: 1,
        tracks: vec![SmfTrack {
            name: "the notes".to_string(),
            sequence: Sequence { notes, ctrls: Vec::new() },
        }],
        ..Smf::default()
    };
    std::fs::write(&path, write_smf(&file).expect("the file is written")).expect("the file is on the disk");
    session.execute("sound.track.add", &json!({ "name": "piano" })).expect("the track is added");
    let track = session.document().node_by_name("piano").expect("the track is there").id;
    session
        .execute("sound.clip.midi.import", &json!({ "track": track, "start": 0, "path": path }))
        .expect("the file is imported");
    let clip =
        session.document().walk().find(|node| node.kind == "sound.clip").expect("the clip is there").id;
    (track, clip)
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

/// A **split note** makes two notes that meet at the split point.
#[test]
fn a_split_note_makes_two_notes_that_meet_at_the_split_point() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "split", vec![note(60, 0, 960)]);
    session
        .execute("sound.clip.midi.note.split", &json!({ "clip": clip, "index": 0, "at": 480 }))
        .expect("the note is split");
    let notes = notes_of(&session, clip);
    assert_eq!(notes.len(), 2, "the note became two: {notes:?}");
    assert_eq!(notes[0], (60, 0, 480), "the first half runs up to the split point");
    assert_eq!(notes[1], (60, 480, 480), "and the second half starts there");
    assert_eq!(notes[0].1 + notes[0].2, notes[1].1, "the two meet at the split point");
}

/// The **chords of a clip** are the notes that fall together.
#[test]
fn the_chords_of_a_clip_are_the_notes_that_fall_together() {
    let mut session = session();
    let (_, clip) =
        a_clip(&mut session, "chords", vec![note(64, 0, 480), note(60, 0, 480), note(67, 480, 480)]);
    let outcome =
        session.execute("sound.clip.midi.chords", &json!({ "clip": clip })).expect("the chords are read");
    let chords = outcome.data["chords"].as_array().expect("the chords are there");
    assert_eq!(chords.len(), 1, "one chord: two notes fall together, and the third is alone");
    assert_eq!(chords[0]["at"], json!(0), "the chord starts where its notes start");
    assert_eq!(chords[0]["pitches"], json!([60, 64]), "its pitches are in ascending order");
    assert_eq!(chords[0]["notes"], json!(2), "and it holds two notes");
}

/// A **note that is not there** is refused, and so is a split point
/// outside the note.
#[test]
fn a_note_that_is_not_there_is_refused() {
    let mut session = session();
    let (_, clip) = a_clip(&mut session, "missing", vec![note(60, 0, 960)]);
    let missing = session
        .execute("sound.clip.midi.note.split", &json!({ "clip": clip, "index": 5, "at": 480 }))
        .expect_err("a missing note is refused");
    assert!(missing.to_string().contains("has no note `5`"), "the refusal names the note: {missing}");
    let outside = session
        .execute("sound.clip.midi.note.split", &json!({ "clip": clip, "index": 0, "at": 960 }))
        .expect_err("a split point outside the note is refused");
    assert!(outside.to_string().contains("is not inside it"), "the refusal says why: {outside}");
}
