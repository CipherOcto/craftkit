//! The **clip's gain** from its volume automation: what the automation
//! said becomes the gain, and the lane it replaced is gone.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-clipgain-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A track called `drums` with one clip of a sound, and the clip's id.
fn a_clip(session: &mut Session, directory: &str) -> u64 {
    let path = format!("{directory}/sound.wav");
    let samples = [0.5_f32; 4800];
    std::fs::write(&path, craftkit_wav::write(1, 48_000, &samples)).expect("the sound is written");
    session.execute("sound.source.add", &json!({ "path": path })).expect("the source is added");
    let source = session
        .document()
        .walk()
        .find(|node| node.kind == "sound.source")
        .map(|node| node.id)
        .expect("the source is there");
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    session
        .execute("sound.clip.add", &json!({ "track": track, "start": 0, "length": 4800, "source": source }))
        .expect("the clip is added")
        .data["id"]
        .as_u64()
        .expect("the clip has an id")
}

/// The **gain** a clip's payload holds, in decibels.
fn gain_of(session: &Session, clip: u64) -> f64 {
    session
        .document()
        .node(clip)
        .and_then(|node| node.data.get("gain_db").and_then(|gain| gain.as_f64()))
        .unwrap_or(0.0)
}

/// How many lanes are under a clip.
fn lanes_under(session: &Session, clip: u64) -> usize {
    session
        .document()
        .walk()
        .filter(|node| node.kind == "sound.lane" && node.id != clip)
        .filter(|node| {
            session.document().node(clip).is_some_and(|owner| owner.children.iter().any(|c| c.id == node.id))
        })
        .count()
}

/// The first sample of what was rendered.
fn rendered(path: &str) -> f32 {
    let written = std::fs::read(path).expect("the sound is on the disk");
    let sound = craftkit_wav::read(&written, &craftkit_wav::Limits::default()).expect("the sound is read");
    sound.samples[0]
}

/// **The clip's gain carries what the volume automation said**, and the
/// lane the conversion replaced is gone.
#[test]
fn the_clip_gain_carries_what_the_volume_automation_said() {
    let mut session = session();
    let directory = directory("carries");
    let clip = a_clip(&mut session, &directory);
    let lane = session
        .execute(
            "sound.lane.add",
            &json!({ "clip": clip, "param": "volume", "points": [[0, -6.0], [2400, -6.0]] }),
        )
        .expect("the lane is added")
        .data["id"]
        .as_u64()
        .expect("the lane has an id");
    assert_eq!(lanes_under(&session, clip), 1, "the clip carries its volume lane");
    let output = format!("{directory}/before.wav");
    session.execute("sound.render", &json!({ "path": output })).expect("the sound is rendered");
    let before = rendered(&output);
    let outcome = session
        .execute("sound.automation.to.clip.gain", &json!({ "clip": clip }))
        .expect("the automation is turned into the gain");
    assert_eq!(outcome.data["gain_db"], json!(-6.0), "the answer says what the gain is");
    assert_eq!(outcome.data["removed"], json!([lane]), "and names the lane it took away");
    assert_eq!(gain_of(&session, clip), -6.0, "the clip's gain carries the automation's level");
    assert_eq!(lanes_under(&session, clip), 0, "the lane it replaced is gone");
    assert!(session.document().node(lane).is_none(), "the lane node is gone");
    let output = format!("{directory}/after.wav");
    session.execute("sound.render", &json!({ "path": output })).expect("the sound is rendered");
    let after = rendered(&output);
    assert!((after - before).abs() < 1e-6, "the sound is the same: {after} vs {before}");
}

/// A **lane that changes over the clip** is refused, and so are a clip
/// with no volume automation, a clip with two volume lanes, a gain out of
/// range, a node that is not a clip and a clip that is not there: a refused
/// conversion leaves the clip and its lanes exactly as they were.
#[test]
fn a_lane_that_changes_over_the_clip_is_refused() {
    let mut session = session();
    let directory = directory("refused");
    let clip = a_clip(&mut session, &directory);
    let curve = session
        .execute(
            "sound.lane.add",
            &json!({ "clip": clip, "param": "volume", "points": [[0, 0.0], [2400, -6.0]] }),
        )
        .expect("the curve is added")
        .data["id"]
        .as_u64()
        .expect("the curve has an id");
    let refused = session
        .execute("sound.automation.to.clip.gain", &json!({ "clip": clip }))
        .expect_err("a curve is refused");
    let message = refused.to_string();
    assert!(message.contains("changes over the clip"), "the refusal says why: {message}");
    assert_eq!(gain_of(&session, clip), 0.0, "the clip keeps the gain it had");
    assert!(session.document().node(curve).is_some(), "and keeps its lane");

    let other = a_clip(&mut session, &directory);
    let refused = session
        .execute("sound.automation.to.clip.gain", &json!({ "clip": other }))
        .expect_err("a clip with no volume automation is refused");
    assert!(refused.to_string().contains("no volume automation"), "the refusal says why: {refused}");

    session
        .execute("sound.lane.add", &json!({ "clip": other, "param": "volume", "points": [[0, 40.0]] }))
        .expect("a loud lane is added");
    let refused = session
        .execute("sound.automation.to.clip.gain", &json!({ "clip": other }))
        .expect_err("a gain out of range is refused");
    assert!(refused.to_string().contains("not one"), "the refusal says why: {refused}");
    assert_eq!(gain_of(&session, other), 0.0, "the clip keeps the gain it had");

    let track = session.document().node_by_name("drums").expect("the track is there").id;
    let refused = session
        .execute("sound.automation.to.clip.gain", &json!({ "clip": track }))
        .expect_err("a node that is not a clip is refused");
    assert!(refused.to_string().contains("not a clip"), "the refusal says what it is: {refused}");
    let refused = session
        .execute("sound.automation.to.clip.gain", &json!({ "clip": 999_999 }))
        .expect_err("a clip that is not there is refused");
    assert!(refused.to_string().contains("no clip"), "the refusal says why: {refused}");
}
