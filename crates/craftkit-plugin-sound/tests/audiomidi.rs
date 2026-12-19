//! The **audio read as MIDI**: two tones become the two notes a MIDI clip
//! holds, and audio that is not there is refused.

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
        craftkit_scratch::dir(&format!("craftkit-v2-audiomidi-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **melody** of two tones, one after the other, in one file.
fn a_melody(path: &str) {
    let rate = 48_000;
    let frames = 19_200;
    let mut samples: Vec<f32> = Vec::with_capacity(frames * 2);
    for frequency in [220.0f64, 330.0] {
        for frame in 0..frames {
            let t = frame as f64 / f64::from(rate);
            samples.push((2.0 * std::f64::consts::PI * frequency * t).sin() as f32 * 0.5);
        }
    }
    let bytes = craftkit_wav::write(1, rate, &samples);
    std::fs::write(path, bytes).expect("the sound is written");
}

/// A session with a track, a source and a clip of the melody, and the
/// clip's id.
fn a_clip(session: &mut Session, path: &str) -> u64 {
    session.execute("sound.source.add", &json!({ "path": path })).expect("the source is added");
    let source = session
        .document()
        .walk()
        .find(|node| node.kind == "sound.source")
        .map(|node| node.id)
        .expect("the source is there");
    session.execute("sound.track.add", &json!({ "name": "audio" })).expect("the track is added");
    let track = session.document().node_by_name("audio").expect("the track is there").id;
    session
        .execute("sound.clip.add", &json!({ "track": track, "start": 0, "length": 38_400, "source": source }))
        .expect("the clip is added");
    session
        .document()
        .walk()
        .find(|node| node.kind == "sound.clip")
        .map(|node| node.id)
        .expect("the clip is there")
}

/// **The notes the reading gives are the notes the session holds**: two
/// tones are read as two notes, and the MIDI clip on the track holds
/// them.
#[test]
fn the_notes_the_reading_gives_are_the_notes_the_session_holds() {
    let mut session = session();
    let directory = directory("reading");
    let path = format!("{directory}/melody.wav");
    a_melody(&path);
    let audio = a_clip(&mut session, &path);
    session.execute("sound.track.add", &json!({ "name": "piano" })).expect("the track is added");
    let track = session.document().node_by_name("piano").expect("the track is there").id;
    let outcome = session
        .execute("sound.audio.to.midi", &json!({ "audio": audio, "track": track }))
        .expect("the audio is read as MIDI");
    assert_eq!(outcome.data["notes"], json!(2), "two tones are two notes");
    assert_eq!(outcome.data["length"], json!(38_400), "the clip is as long as the audio it was read from");
    let clip = outcome.data["clip"].as_u64().expect("the clip has an id");
    let node = session.document().node(clip).expect("the clip is in the document");
    assert_eq!(node.kind, "sound.clip");
    assert_eq!(node.data["content"], json!("midi"));
    let notes: Vec<u64> = node.data["midi"]["notes"]
        .as_array()
        .expect("the notes are there")
        .iter()
        .map(|note| note["pitch"].as_u64().unwrap_or(0))
        .collect();
    assert_eq!(notes, vec![57, 64], "an A and an E are the notes the reading gives");
    let notes = node.data["midi"]["notes"].as_array().expect("the notes are there");
    assert_eq!(notes[0]["start"], json!(0), "the first note starts at the clip's head");
    let second = notes[1]["start"].as_i64().unwrap_or(0);
    assert!(second > 0, "the second note starts after the first: {second}");
    assert!(notes.iter().all(|note| note["length"].as_i64().unwrap_or(0) >= 1));
    // The clip is on the track's playlist.
    let document = session.document();
    let parent = document
        .walk()
        .find(|node| node.children.iter().any(|child| child.id == clip))
        .map(|node| node.id)
        .expect("the clip has a parent");
    let owner = document
        .walk()
        .find(|node| node.children.iter().any(|child| child.id == parent))
        .map(|node| node.id)
        .expect("the playlist has a parent");
    assert_eq!(owner, track, "the MIDI clip is on the track asked for");
}

/// **Audio that is not there is refused**, and so is every other part of
/// the command that names nothing to read: nothing is written.
#[test]
fn audio_that_is_not_there_is_refused() {
    let mut session = session();
    let directory = directory("refused");
    let path = format!("{directory}/melody.wav");
    a_melody(&path);
    let audio = a_clip(&mut session, &path);
    session.execute("sound.track.add", &json!({ "name": "piano" })).expect("the track is added");
    let track = session.document().node_by_name("piano").expect("the track is there").id;
    session
        .execute("sound.clip.midi.add", &json!({ "track": track, "start": 0 }))
        .expect("an empty MIDI clip is made");
    let quiet = session
        .document()
        .walk()
        .find(|node| node.kind == "sound.clip" && node.data["content"] == json!("midi"))
        .map(|node| node.id)
        .expect("the MIDI clip is there");
    let before = session.document().walk().filter(|node| node.kind == "sound.clip").count();
    let refused = session
        .execute("sound.audio.to.midi", &json!({ "audio": 999_999, "track": track }))
        .expect_err("a clip that is not there is refused");
    assert!(refused.to_string().contains("no node"), "the error says why: {refused}");
    let refused = session
        .execute("sound.audio.to.midi", &json!({ "audio": quiet, "track": track }))
        .expect_err("a clip that plays no sound has no audio to read");
    assert!(refused.to_string().contains("no sound"), "the error says why: {refused}");
    let refused = session
        .execute("sound.audio.to.midi", &json!({ "audio": audio, "track": audio }))
        .expect_err("a clip is not a track");
    assert!(refused.to_string().contains("not a track"), "the error says why: {refused}");
    let refused = session
        .execute("sound.audio.to.midi", &json!({ "audio": audio, "track": 999_999 }))
        .expect_err("a track that is not there is refused");
    assert!(refused.to_string().contains("no track"), "the error says why: {refused}");
    let refused = session
        .execute("sound.audio.to.midi", &json!({ "audio": audio, "track": track, "at": -1 }))
        .expect_err("a place before the timeline is refused");
    assert!(refused.to_string().contains("before the beginning"), "the error says why: {refused}");
    assert_eq!(
        session.document().walk().filter(|node| node.kind == "sound.clip").count(),
        before,
        "a refused reading writes no clip"
    );
}
