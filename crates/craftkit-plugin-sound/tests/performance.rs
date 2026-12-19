//! The **performance**: the notes a MIDI clip came in with, put back by a
//! restore after the clip has been changed.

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
        craftkit_scratch::dir(&format!("craftkit-v2-performance-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A note of that pitch, that many ticks long.
fn note(pitch: u8, start: i64, length: i64) -> Note {
    Note { pitch, velocity: 100, release_velocity: 64, channel: 0, start, length }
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

/// A session with a track and a MIDI clip of those notes, and the clip's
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

/// **The session after a restore is the session as it was when the
/// performance was taken**: the notes come back, and the clip's length
/// is the length those notes need.
#[test]
fn a_restore_puts_the_performance_back() {
    let mut session = session();
    let (_, clip) =
        a_clip(&mut session, "restore", vec![note(60, 0, 960), note(64, 960, 480), note(67, 1920, 960)]);
    let original = notes_of(&session, clip);
    let original_length = session.document().node(clip).expect("the clip is there").data["length"]
        .as_i64()
        .expect("the clip has a length");
    assert_eq!(original, vec![(60, 0, 960), (64, 960, 480), (67, 1920, 960)]);
    // Change the notes: transpose them, then take one away.
    session
        .execute("sound.clip.midi.transpose", &json!({ "clip": clip, "semitones": 5 }))
        .expect("the notes are transposed");
    let notes = notes_of(&session, clip);
    assert_eq!(notes[0].0, 65, "the transpose moves the first note");
    session
        .execute("sound.clip.midi.note.remove", &json!({ "clip": clip, "indices": [1] }))
        .expect("the second note is removed");
    assert_eq!(notes_of(&session, clip).len(), 2, "a note is gone before the restore");
    // The restore puts the performance back, and the clip is as it was.
    let outcome = session
        .execute("sound.performance.restore", &json!({ "clip": clip }))
        .expect("the performance is restored");
    assert_eq!(outcome.data["clip"], json!(clip));
    assert_eq!(outcome.data["notes"], json!(3));
    assert_eq!(outcome.data["length"], json!(original_length));
    assert_eq!(notes_of(&session, clip), original, "the notes are the notes the performance was taken with");
    assert_eq!(
        session.document().node(clip).expect("the clip is there").data["length"].as_i64(),
        Some(original_length),
        "the length is the length the original notes need"
    );
}

/// **A clip with no performance to restore is refused**, and so is a
/// clip that is not there or a node that is not a clip; nothing is
/// written.
#[test]
fn a_clip_with_no_performance_is_refused() {
    let mut session = session();
    session.execute("sound.track.add", &json!({ "name": "piano" })).expect("the track is added");
    let track = session.document().node_by_name("piano").expect("the track is there").id;
    session
        .execute("sound.clip.midi.add", &json!({ "track": track, "start": 0 }))
        .expect("an empty MIDI clip is made");
    let clip =
        session.document().walk().find(|node| node.kind == "sound.clip").expect("the clip is there").id;
    let refused = session
        .execute("sound.performance.restore", &json!({ "clip": clip }))
        .expect_err("an empty clip has no performance");
    assert!(refused.to_string().contains("no performance"), "the error says why: {refused}");
    let refused = session
        .execute("sound.performance.restore", &json!({ "clip": track }))
        .expect_err("a track is not a clip");
    assert!(refused.to_string().contains("not a clip"), "the error says why: {refused}");
    let refused = session
        .execute("sound.performance.restore", &json!({ "clip": 999_999 }))
        .expect_err("a clip that is not there is refused");
    assert!(refused.to_string().contains("no node"), "the error says why: {refused}");
}
