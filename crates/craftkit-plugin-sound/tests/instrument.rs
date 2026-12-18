//! The **instrument of a track**: a fact of the track, and an instrument
//! the tree does not have is refused by name.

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

/// A track of the given kind, and its id.
fn a_track(session: &mut Session, name: &str, kind: &str) -> u64 {
    session
        .execute("sound.track.add", &json!({ "name": name, "track_kind": kind }))
        .expect("the track is added")
        .data["id"]
        .as_u64()
        .expect("the track has an id")
}

/// What the plan says about a track.
fn said_of(session: &Session, track: u64) -> craftkit_sdk::serde_json::Value {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == track).expect("the track is in the plan");
    item.value.clone()
}

/// The **instrument of a track** is the instrument that was set, and
/// another track command keeps it.
#[test]
fn the_instrument_of_a_track_is_the_one_that_was_set() {
    let mut session = session();
    let track = a_track(&mut session, "bass", "instrument");
    assert_eq!(said_of(&session, track)["instrument"], json!(null), "a track has no instrument at first");
    let outcome = session
        .execute("sound.track.instrument.set", &json!({ "track": track, "instrument": "subtractive_synth" }))
        .expect("the instrument is set");
    assert_eq!(outcome.data["instrument"], json!("subtractive_synth"), "the answer says which one");
    let node = session.document().node(track).expect("the track is there");
    assert_eq!(node.data["instrument"], json!("subtractive_synth"), "the track carries the instrument");
    assert_eq!(
        said_of(&session, track)["instrument"],
        json!("subtractive_synth"),
        "and the plan says which instrument it carries"
    );
    session.execute("sound.track.pan", &json!({ "track": track, "pan": -0.5 })).expect("the pan is set");
    let node = session.document().node(track).expect("the track is there");
    assert_eq!(node.data["instrument"], json!("subtractive_synth"), "another track command keeps it");
    let outcome = session
        .execute("sound.track.instrument.set", &json!({ "track": track, "instrument": "drum_synth" }))
        .expect("the instrument is changed");
    assert_eq!(outcome.data["instrument"], json!("drum_synth"), "the answer says which one");
}

/// An **instrument the tree does not have** is refused by name, and so are
/// a track that is not there, a node that is not a track and a track that
/// is not an instrument track.
#[test]
fn an_instrument_the_tree_does_not_have_is_refused_by_name() {
    let mut session = session();
    let track = a_track(&mut session, "bass", "instrument");
    session
        .execute("sound.track.instrument.set", &json!({ "track": track, "instrument": "sampler" }))
        .expect("the instrument is set");
    let refused = session
        .execute("sound.track.instrument.set", &json!({ "track": track, "instrument": "trumpet" }))
        .expect_err("an unknown instrument is refused");
    let message = refused.to_string();
    assert!(message.contains("trumpet"), "the refusal names the instrument: {message}");
    assert!(message.contains("drum_synth"), "and says which instruments the tree has: {message}");
    let node = session.document().node(track).expect("the track is there");
    assert_eq!(node.data["instrument"], json!("sampler"), "the track keeps the instrument it had");
    let refused = session
        .execute("sound.track.instrument.set", &json!({ "track": 999_999, "instrument": "sampler" }))
        .expect_err("a track that is not there is refused");
    assert!(refused.to_string().contains("no track"), "the refusal says why: {refused}");
    let audio = a_track(&mut session, "drums", "audio");
    let refused = session
        .execute("sound.track.instrument.set", &json!({ "track": audio, "instrument": "sampler" }))
        .expect_err("an audio track has no instrument");
    assert!(refused.to_string().contains("instrument track"), "the refusal says why: {refused}");
    let playlist = session
        .document()
        .node(track)
        .and_then(|node| node.children.first().map(|child| child.id))
        .expect("the track has a take");
    let refused = session
        .execute("sound.track.instrument.set", &json!({ "track": playlist, "instrument": "sampler" }))
        .expect_err("a node that is not a track is refused");
    assert!(refused.to_string().contains("not a track"), "the refusal says what it is: {refused}");
}
