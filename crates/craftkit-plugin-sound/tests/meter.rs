//! The **metering of the session**: the levels of the main mix and of a
//! track, read through a command, and a track that is not there refused.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-meter-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **mono** sound of a constant amplitude, and its path.
fn a_sound(name: &str, frames: usize, amplitude: f32) -> String {
    let directory = directory(name);
    let path = format!("{directory}/{name}.wav");
    let samples = vec![amplitude; frames];
    std::fs::write(&path, craftkit_wav::write(1, 48_000, &samples)).expect("the file is on the disk");
    path
}

/// A session of one **mono** sound of a thousand frames at half scale, on
/// one track: the source, the track and the clip.
fn a_sound_of_one_track() -> (Session, u64, u64) {
    let mut session = session();
    let path = a_sound("half", 1000, 0.5);
    let source = session
        .execute("sound.source.import", &json!({ "path": path }))
        .expect("the source is imported")
        .data["id"]
        .as_u64()
        .expect("the source has an id");
    let track = session
        .execute("sound.track.add", &json!({ "name": "drums" }))
        .expect("the track is added")
        .data["id"]
        .as_u64()
        .expect("the track has an id");
    session
        .execute("sound.clip.add", &json!({ "track": track, "start": 0, "length": 1000, "source": source }))
        .expect("the clip is added");
    (session, track, source)
}

/// The **levels** a meter says are the levels the sound has: the peak
/// and the root mean square of every channel, in the track's strip and
/// in the main mix.
#[test]
fn the_metering_reads_the_levels_it_says() {
    let (mut session, track, _source) = a_sound_of_one_track();
    let read = session.execute("sound.meter.read", &json!({ "track": track })).expect("the track is metered");
    assert_eq!(read.data["track"], json!(track), "the answer names the track");
    assert_eq!(read.data["channels"], json!(1), "the sound is mono");
    assert_eq!(read.data["frames"], json!(1000), "the sound is a thousand frames");
    assert_eq!(read.data["rate"], json!(48_000), "at the session's rate");
    let level = &read.data["levels"][0];
    assert!((level["peak"].as_f64().expect("a peak") - 0.5).abs() < 1e-6, "the peak is half scale: {level}");
    assert!((level["rms"].as_f64().expect("an rms") - 0.5).abs() < 1e-6, "the rms is half scale too");
    assert!(
        (level["peak_db"].as_f64().expect("a level") - (-6.0206)).abs() < 1e-3,
        "the peak is six decibels down: {level}"
    );
    assert!(
        (level["rms_db"].as_f64().expect("a level") - (-6.0206)).abs() < 1e-3,
        "and so is the rms: {level}"
    );

    // The main mix is the master, and its meter is read without a track.
    let mix = session.execute("sound.meter.read", &json!({})).expect("the main mix is metered");
    assert_eq!(mix.data["track"], json!(null), "the main mix is not a track");
    assert_eq!(mix.data["frames"], json!(1000), "the mix is as long as the clip");
    assert!((mix.data["levels"][0]["peak"].as_f64().expect("a peak") - 0.5).abs() < 1e-6, "half scale");

    // The fader moves the track's level: six decibels down is half again.
    session
        .execute("sound.track.fader", &json!({ "track": track, "db": -6.0206 }))
        .expect("the fader is set");
    let read = session.execute("sound.meter.read", &json!({ "track": track })).expect("the track is metered");
    assert!(
        (read.data["levels"][0]["peak"].as_f64().expect("a peak") - 0.25).abs() < 1e-3,
        "the fader halves the peak: {}",
        read.data["levels"][0]
    );
    let mix = session.execute("sound.meter.read", &json!({})).expect("the main mix is metered");
    assert!(
        (mix.data["levels"][0]["peak"].as_f64().expect("a peak") - 0.25).abs() < 1e-3,
        "and the main mix with it"
    );

    // A muted track is not heard, and its meter reads the floor.
    session
        .execute("sound.track.mute", &json!({ "track": track, "muted": true }))
        .expect("the track is muted");
    let read = session.execute("sound.meter.read", &json!({ "track": track })).expect("the track is metered");
    assert_eq!(read.data["levels"][0]["peak"], json!(0.0), "a muted track has no peak");
    assert_eq!(read.data["levels"][0]["peak_db"], json!(-144.0), "its level is the floor");
    let mix = session.execute("sound.meter.read", &json!({})).expect("the main mix is metered");
    assert_eq!(mix.data["levels"][0]["peak"], json!(0.0), "the main mix is silent too");
    session
        .execute("sound.track.mute", &json!({ "track": track, "muted": false }))
        .expect("the track is heard again");

    // A track that feeds a bus is not in the main mix's tracks, and its
    // own strip is still metered.
    let bus = session
        .execute("sound.bus.add", &json!({ "name": "stereo bus" }))
        .expect("the bus is added")
        .data["id"]
        .as_u64()
        .expect("the bus has an id");
    session
        .execute("sound.route.add", &json!({ "track": track, "bus": bus }))
        .expect("the track feeds the bus");
    let read = session.execute("sound.meter.read", &json!({ "track": track })).expect("the track is metered");
    assert!(
        (read.data["levels"][0]["peak"].as_f64().expect("a peak") - 0.25).abs() < 1e-3,
        "a routed track still reads its own strip: {}",
        read.data["levels"][0]
    );

    // A track that is not in the mix reads silence.
    session
        .execute("sound.track.inactive", &json!({ "track": track, "inactive": true }))
        .expect("the track is inactive");
    let read = session.execute("sound.meter.read", &json!({ "track": track })).expect("the track is metered");
    assert_eq!(read.data["levels"][0]["peak"], json!(0.0), "an inactive track has no peak");
    assert_eq!(read.data["levels"][0]["peak_db"], json!(-144.0), "its level is the floor");
}

/// A **track that is not there** is refused by name, and so is a node
/// that is not a track; a session with no sound reads silence.
#[test]
fn a_track_that_is_not_there_is_refused() {
    let mut session = session();
    let empty = session.execute("sound.meter.read", &json!({})).expect("the main mix is metered");
    assert_eq!(empty.data["frames"], json!(0), "an empty session has no frames");
    assert_eq!(empty.data["levels"][0]["peak"], json!(0.0), "and no peak");
    assert_eq!(empty.data["levels"][0]["peak_db"], json!(-144.0), "its level is the floor");

    let refused = session
        .execute("sound.meter.read", &json!({ "track": 999_999 }))
        .expect_err("a track that is not there is refused");
    assert!(refused.to_string().contains("no track"), "the refusal says why: {refused}");

    let (mut session, _track, source) = a_sound_of_one_track();
    let refused = session
        .execute("sound.meter.read", &json!({ "track": source }))
        .expect_err("a node that is not a track is refused");
    assert!(refused.to_string().contains("not a track"), "the refusal says why: {refused}");
}
