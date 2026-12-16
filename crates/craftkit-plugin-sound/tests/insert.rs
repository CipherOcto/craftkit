//! An insert's **bypass**: the flag that keeps the plugin on the chain and
//! skips it while it is on.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-insert-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A session with a track called `drums`, a sound on it, and a gain insert
/// turned down by six decibels.
fn a_track_with_a_gain(session: &mut Session, directory: &str) -> (u64, u64) {
    let path = format!("{directory}/sound.wav");
    let bytes = craftkit_wav::write(1, 48_000, &[0.5]);
    std::fs::write(&path, bytes).expect("the sound is written");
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
        .execute("sound.clip.add", &json!({ "track": track, "start": 0, "length": 1, "source": source }))
        .expect("the clip is added");
    let insert = session
        .execute("sound.insert.add", &json!({ "track": track, "plugin": "gain" }))
        .expect("the insert is added")
        .data["id"]
        .as_u64()
        .expect("the insert has an id");
    session
        .execute("sound.insert.set", &json!({ "insert": insert, "parameters": { "gain_db": -6.0 } }))
        .expect("the gain is down");
    (track, insert)
}

/// The **chain** of a track: the names of its inserts.
fn chain_of(session: &Session, track: u64) -> Vec<String> {
    let node = session.document().node(track).expect("the track is there");
    node.children
        .iter()
        .filter(|child| child.kind == "sound.insert")
        .map(|child| child.name.clone())
        .collect()
}

/// The first sample of what was rendered.
fn rendered(path: &str) -> f32 {
    let written = std::fs::read(path).expect("the sound is on the disk");
    let sound = craftkit_wav::read(&written, &craftkit_wav::Limits::default()).expect("the sound is read");
    sound.samples[0]
}

/// A bypassed insert **says so** and **stays on the chain**.
#[test]
fn a_bypassed_insert_says_so_and_stays_on_the_chain() {
    let mut session = session();
    let directory = directory("bypassed");
    let (track, insert) = a_track_with_a_gain(&mut session, &directory);
    let outcome = session
        .execute("sound.insert.bypass", &json!({ "insert": insert, "bypass": true }))
        .expect("the insert is bypassed");
    assert_eq!(outcome.data["bypass"], json!(true), "the answer says it is bypassed");
    assert_eq!(chain_of(&session, track), vec!["gain".to_string()], "the insert is still on the chain");
    let node = session.document().node(insert).expect("the insert is there");
    assert_eq!(node.data["bypass"], json!(true), "the insert carries the flag");
    assert_eq!(node.data["params"]["gain_db"], json!(-6.0), "and keeps its parameters");
    let output = format!("{directory}/out.wav");
    session.execute("sound.render", &json!({ "path": output })).expect("the sound is rendered");
    let sample = rendered(&output);
    assert!((sample - 0.5).abs() < 1e-3, "the bypassed insert is skipped: {sample}");
}

/// **Un-bypassing** it says so otherwise, and the gain is heard again.
#[test]
fn un_bypassing_an_insert_says_so_otherwise() {
    let mut session = session();
    let directory = directory("unbypassed");
    let (track, insert) = a_track_with_a_gain(&mut session, &directory);
    session
        .execute("sound.insert.bypass", &json!({ "insert": insert, "bypass": true }))
        .expect("the insert is bypassed");
    // Without a bypass given, the flag is toggled.
    let outcome = session
        .execute("sound.insert.bypass", &json!({ "insert": insert }))
        .expect("the insert is un-bypassed");
    assert_eq!(outcome.data["bypass"], json!(false), "the answer says it is not bypassed");
    assert_eq!(chain_of(&session, track), vec!["gain".to_string()], "the insert is still on the chain");
    let output = format!("{directory}/out.wav");
    session.execute("sound.render", &json!({ "path": output })).expect("the sound is rendered");
    let sample = rendered(&output);
    let expected = 0.5 * 10.0_f32.powf(-6.0 / 20.0);
    assert!((sample - expected).abs() < 1e-3, "the gain is heard again: {sample}");
}

/// Bypassing an insert that is **not there** is refused, and so is
/// bypassing a node that is not an insert.
#[test]
fn bypassing_an_insert_that_is_not_there_is_refused() {
    let mut session = session();
    let directory = directory("missing");
    let (track, _) = a_track_with_a_gain(&mut session, &directory);
    let refused = session
        .execute("sound.insert.bypass", &json!({ "insert": 1_000_000_u64, "bypass": true }))
        .expect_err("a missing insert is refused");
    assert!(refused.to_string().contains("no node"), "the refusal names the missing node: {refused}");
    let refused = session
        .execute("sound.insert.bypass", &json!({ "insert": track, "bypass": true }))
        .expect_err("a track is not an insert");
    assert!(refused.to_string().contains("not an insert"), "the refusal says why: {refused}");
}
