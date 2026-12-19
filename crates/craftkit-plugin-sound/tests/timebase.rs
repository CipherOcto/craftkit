//! The **timebase of a track**: a fact of the track, and a timebase the
//! battery does not know is refused by name.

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

/// What the plan says about a track.
fn said_of(session: &Session, track: u64) -> craftkit_sdk::serde_json::Value {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == track).expect("the track is in the plan");
    item.value.clone()
}

/// A track called `drums`, and its id.
fn a_track(session: &mut Session) -> u64 {
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added").data["id"]
        .as_u64()
        .expect("the track has an id")
}

/// The **timebase of a track** is the timebase that was set, and another
/// track command keeps it.
#[test]
fn the_timebase_of_a_track_is_the_one_that_was_set() {
    let mut session = session();
    let track = a_track(&mut session);
    assert_eq!(said_of(&session, track)["timebase"], json!("samples"), "a track counts in samples at first");
    let outcome = session
        .execute("sound.track.timebase.set", &json!({ "track": track, "timebase": "ticks" }))
        .expect("the timebase is set");
    assert_eq!(outcome.data["timebase"], json!("ticks"), "the answer says which timebase");
    let node = session.document().node(track).expect("the track is there");
    assert_eq!(node.data["timebase"], json!("ticks"), "the track carries the timebase");
    assert_eq!(said_of(&session, track)["timebase"], json!("ticks"), "and the plan says it");
    session.execute("sound.track.pan", &json!({ "track": track, "pan": 0.25 })).expect("the pan is set");
    let node = session.document().node(track).expect("the track is there");
    assert_eq!(node.data["timebase"], json!("ticks"), "another track command keeps the timebase");
    session
        .execute("sound.track.timebase.set", &json!({ "track": track, "timebase": "samples" }))
        .expect("the timebase is changed back");
    assert_eq!(said_of(&session, track)["timebase"], json!("samples"), "the plan follows");
}

/// A **timebase the battery does not know** is refused by name, and so are
/// a track that is not there and a node that is not a track.
#[test]
fn a_timebase_the_battery_does_not_know_is_refused_by_name() {
    let mut session = session();
    let track = a_track(&mut session);
    session
        .execute("sound.track.timebase.set", &json!({ "track": track, "timebase": "ticks" }))
        .expect("the timebase is set");
    let refused = session
        .execute("sound.track.timebase.set", &json!({ "track": track, "timebase": "bars" }))
        .expect_err("an unknown timebase is refused");
    let message = refused.to_string();
    assert!(message.contains("bars"), "the refusal names the timebase: {message}");
    assert!(message.contains("samples"), "and says which timebases there are: {message}");
    let node = session.document().node(track).expect("the track is there");
    assert_eq!(node.data["timebase"], json!("ticks"), "the track keeps the timebase it had");
    let refused = session
        .execute("sound.track.timebase.set", &json!({ "track": 999_999, "timebase": "ticks" }))
        .expect_err("a track that is not there is refused");
    assert!(refused.to_string().contains("no track"), "the refusal says why: {refused}");
    let playlist = session
        .document()
        .node(track)
        .and_then(|node| node.children.first().map(|child| child.id))
        .expect("the track has a take");
    let refused = session
        .execute("sound.track.timebase.set", &json!({ "track": playlist, "timebase": "ticks" }))
        .expect_err("a node that is not a track is refused");
    assert!(refused.to_string().contains("not a track"), "the refusal says what it is: {refused}");
}
