//! The **warp** of a clip: removed, the clip plays its source as it is.
//!
//! A clip's warp is its stretch, and the sound is derived from the source
//! and the stretch when it is played. Removing the warp sets the stretch
//! back to one and leaves the rest of the clip as it was.

use craftkit_sdk::serde_json;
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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-warp-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **tone** of 440 hertz, a second long, at half the scale.
fn a_tone(path: &str) {
    let samples: Vec<f32> = (0..48_000)
        .map(|frame| 0.5 * (2.0 * std::f32::consts::PI * 440.0 * frame as f32 / 48_000.0).sin())
        .collect();
    let bytes = craftkit_wav::write(1, 48_000, &samples);
    std::fs::write(path, bytes).expect("the sound is written");
}

/// A session with a track called `drums`, a source of the tone and a clip
/// of a second on it.
fn a_clip(session: &mut Session, source_path: &str) -> (u64, u64) {
    session.execute("sound.source.add", &json!({ "path": source_path })).expect("the source is added");
    let source = session
        .document()
        .walk()
        .find(|node| node.kind == "sound.source")
        .map(|node| node.id)
        .expect("the source is there");
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    session
        .execute("sound.clip.add", &json!({ "track": track, "start": 0, "length": 48_000, "source": source }))
        .expect("the clip is added");
    let clip = session
        .document()
        .walk()
        .find(|node| node.kind == "sound.clip")
        .map(|node| node.id)
        .expect("the clip is there");
    (track, clip)
}

/// The clip's payload, as the document holds it.
fn payload_of(session: &Session, clip: u64) -> serde_json::Value {
    session.document().node(clip).expect("the clip is there").data.clone()
}

/// The rendered sound, read back from the file.
fn rendered(path: &str) -> craftkit_wav::Sound {
    let bytes = std::fs::read(path).expect("the sound is on the disk");
    craftkit_wav::read(&bytes, &craftkit_wav::Limits::default()).expect("the sound is read")
}

/// The **pitch** of the sound: the average number of samples between its
/// upward zero crossings.
fn pitch(samples: &[f32]) -> f64 {
    let mut crossings = Vec::new();
    for index in 1..samples.len() {
        if samples[index - 1] <= 0.0 && samples[index] > 0.0 {
            crossings.push(index);
        }
    }
    assert!(crossings.len() >= 10, "the sound crosses zero often: {}", crossings.len());
    let total: usize = crossings.windows(2).map(|pair| pair[1] - pair[0]).sum();
    total as f64 / (crossings.len() - 1) as f64
}

/// **Removing a warp** sets the stretch back to one and leaves the rest
/// of the clip as it was: the source, the offset, the length, the gain,
/// the fades, the pitch and the processes.
#[test]
fn removing_a_warp_restores_the_clip() {
    let directory = directory("restores");
    let source_path = format!("{directory}/tone.wav");
    let output_path = format!("{directory}/out.wav");
    a_tone(&source_path);
    let mut session = session();
    let (_, clip) = a_clip(&mut session, &source_path);
    session
        .execute("sound.clip.stretch", &json!({ "clip": clip, "stretch": 2.0 }))
        .expect("the clip is warped");
    session.execute("sound.clip.gain", &json!({ "clips": [clip], "db": -6.0 })).expect("the gain is set");
    // The warped clip plays the tone an octave down.
    session.execute("sound.render", &json!({ "path": output_path })).expect("the sound is rendered");
    let warped = rendered(&output_path);
    let warped_pitch = pitch(&warped.samples[..warped.frames as usize]);
    let tone = 48_000.0 / 440.0;
    assert!(
        warped_pitch > tone * 1.8,
        "the warped clip plays the tone lower: {warped_pitch} and the tone's {tone}"
    );
    let before = payload_of(&session, clip);
    let outcome =
        session.execute("sound.clip.warp.remove", &json!({ "clip": clip })).expect("the warp is removed");
    assert_eq!(outcome.data["stretch"], json!(1.0), "the answer says the stretch is one");
    let after = payload_of(&session, clip);
    assert_eq!(after["stretch"], json!(1.0), "the clip holds no warp");
    let mut expected = before.clone();
    expected["stretch"] = json!(1.0);
    assert_eq!(after, expected, "the rest of the clip is as it was");
    // And the rendered sound is the tone at its own pitch again.
    session.execute("sound.render", &json!({ "path": output_path })).expect("the sound is rendered again");
    let restored = rendered(&output_path);
    let restored_pitch = pitch(&restored.samples[..restored.frames as usize]);
    assert!(
        (restored_pitch - tone).abs() < tone * 0.02,
        "the clip plays the tone as it is: {restored_pitch} and the tone's {tone}"
    );
}

/// A clip that cannot have a warp removed is **refused** by name, and the
/// clip keeps the stretch it had.
#[test]
fn a_clip_with_no_warp_to_remove_is_refused() {
    let directory = directory("refused");
    let source_path = format!("{directory}/tone.wav");
    a_tone(&source_path);
    let mut session = session();
    let refused = session
        .execute("sound.clip.warp.remove", &json!({ "clip": 99999 }))
        .expect_err("a clip that is not there has no warp");
    assert!(refused.to_string().contains("there is no clip"), "the error says why: {refused}");
    let (track, clip) = a_clip(&mut session, &source_path);
    let refused = session
        .execute("sound.clip.warp.remove", &json!({ "clip": track }))
        .expect_err("a track is not a clip");
    assert!(refused.to_string().contains("not a clip"), "the error says why: {refused}");
    let refused = session
        .execute("sound.clip.warp.remove", &json!({ "clip": clip }))
        .expect_err("a clip that is not warped has no warp to remove");
    assert!(refused.to_string().contains("not warped"), "the error says why: {refused}");
    session
        .execute("sound.clip.stretch", &json!({ "clip": clip, "stretch": 2.0 }))
        .expect("the clip is warped");
    session
        .execute("sound.clip.lock.edit", &json!({ "clip": clip, "locked": true }))
        .expect("the clip is locked");
    let refused = session
        .execute("sound.clip.warp.remove", &json!({ "clip": clip }))
        .expect_err("a locked clip is not unwarped");
    assert!(refused.to_string().contains("locked"), "the error says why: {refused}");
    assert_eq!(payload_of(&session, clip)["stretch"], json!(2.0), "the clip keeps its warp");
}
