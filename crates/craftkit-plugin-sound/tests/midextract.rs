//! A **track's notes written out** to a file: the file is a MIDI file, and
//! it holds the notes of the track.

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
        craftkit_scratch::dir(&format!("craftkit-v2-midextract-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A note of that pitch, that many ticks long.
fn note(pitch: u8, start: i64, length: i64) -> Note {
    Note { pitch, velocity: 100, release_velocity: 64, channel: 0, start, length }
}

/// A MIDI file of those notes, on the disk, and its path.
fn a_file(directory: &str, notes: Vec<Note>) -> String {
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
    path
}

/// The **file written holds the notes of the track**, placed where the
/// clips are.
#[test]
fn the_file_written_holds_the_notes_of_the_track() {
    let mut session = session();
    let directory = directory("extract");
    let path = a_file(&directory, vec![note(60, 0, 960), note(64, 960, 480)]);
    session.execute("sound.track.add", &json!({ "name": "piano" })).expect("the track is added");
    let track = session.document().node_by_name("piano").expect("the track is there").id;
    session
        .execute("sound.clip.midi.import", &json!({ "track": track, "start": 0, "path": path }))
        .expect("the first clip is imported");
    // A second clip a second later: at 120 beats a minute that is two
    // beats, and a beat is 960 ticks.
    session
        .execute("sound.clip.midi.import", &json!({ "track": track, "start": 48_000, "path": path }))
        .expect("the second clip is imported");
    let out = format!("{directory}/extracted.mid");
    let outcome = session
        .execute("sound.track.midi.extract", &json!({ "track": track, "path": out }))
        .expect("the notes are extracted");
    assert_eq!(outcome.data["notes"], json!(4), "the outcome counts the notes of the track");
    assert_eq!(outcome.data["clips"], json!(2), "and the clips they came from");
    let bytes = std::fs::read(&out).expect("the file was written");
    let file = craftkit_midi::read_smf(&bytes).expect("the file is a MIDI file");
    assert_eq!(file.tracks.len(), 1, "the file holds one track");
    assert_eq!(file.tracks[0].name, "piano", "named by the track it came from");
    let mut found: Vec<(u8, i64)> =
        file.tracks[0].sequence.notes.iter().map(|note| (note.pitch, note.start)).collect();
    found.sort_by_key(|(pitch, start)| (*start, *pitch));
    assert_eq!(
        found,
        vec![(60, 0), (64, 960), (60, 1_920), (64, 2_880)],
        "the notes are at the places their clips are"
    );
}

/// A **track that is not there** and a track with no notes are refused.
#[test]
fn a_track_that_is_not_there_is_refused() {
    let mut session = session();
    let directory = directory("refused");
    let refused = session
        .execute(
            "sound.track.midi.extract",
            &json!({ "track": 999_999, "path": format!("{directory}/none.mid") }),
        )
        .expect_err("a track that is not there is refused");
    assert!(refused.to_string().contains("no track"), "the refusal names the track: {refused}");
    session.execute("sound.track.add", &json!({ "name": "empty" })).expect("the track is added");
    let track = session.document().node_by_name("empty").expect("the track is there").id;
    let refused = session
        .execute(
            "sound.track.midi.extract",
            &json!({ "track": track, "path": format!("{directory}/empty.mid") }),
        )
        .expect_err("a track with no notes is refused");
    assert!(refused.to_string().contains("holds no notes"), "the refusal says why: {refused}");
    let bus =
        session.execute("sound.bus.add", &json!({ "name": "verb" })).expect("the bus is added").data["id"]
            .as_u64()
            .expect("the bus has an id");
    let refused = session
        .execute("sound.track.midi.extract", &json!({ "track": bus, "path": format!("{directory}/bus.mid") }))
        .expect_err("a node that is not a track is refused");
    assert!(refused.to_string().contains("not a track"), "the refusal says what it is: {refused}");
}
