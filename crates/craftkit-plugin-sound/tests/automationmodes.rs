//! The **mode of an automation lane**: a fact of the lane's payload, and a
//! mode the battery does not know is refused by name.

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

/// A volume lane on a track called `drums`, and its id.
fn a_lane(session: &mut Session) -> u64 {
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    session
        .execute(
            "sound.lane.add",
            &json!({ "track": track, "param": "volume", "points": [[0, 0.0], [4_800, -3.0]] }),
        )
        .expect("the lane is added")
        .data["id"]
        .as_u64()
        .expect("the lane has an id")
}

/// The mode of a lane, as its payload holds it.
fn mode_of(session: &Session, lane: u64) -> String {
    session
        .document()
        .node(lane)
        .and_then(|node| node.data.get("mode").and_then(|mode| mode.as_str()).map(str::to_string))
        .unwrap_or_default()
}

/// The **mode of a lane** is the mode that was set, and another lane
/// command keeps it.
#[test]
fn the_mode_of_a_lane_is_the_mode_that_was_set() {
    let mut session = session();
    let lane = a_lane(&mut session);
    assert_eq!(mode_of(&session, lane), "read", "a lane with no mode named reads");
    let outcome = session
        .execute("sound.automation.mode.set", &json!({ "lane": lane, "mode": "touch" }))
        .expect("the mode is set");
    assert_eq!(outcome.data["mode"], json!("touch"), "the outcome says the mode");
    assert_eq!(mode_of(&session, lane), "touch", "the lane's payload holds the mode");
    session
        .execute("sound.lane.point.set", &json!({ "lane": lane, "at": 9_600, "value": -6.0 }))
        .expect("a breakpoint is set");
    assert_eq!(mode_of(&session, lane), "touch", "another lane command keeps the mode");
}

/// A **mode the battery does not know** is refused by name, and a node
/// that is not a lane is refused too.
#[test]
fn a_mode_the_battery_does_not_know_is_refused_by_name() {
    let mut session = session();
    let lane = a_lane(&mut session);
    session
        .execute("sound.automation.mode.set", &json!({ "lane": lane, "mode": "latch" }))
        .expect("the mode is set");
    let refused = session
        .execute("sound.automation.mode.set", &json!({ "lane": lane, "mode": "warp" }))
        .expect_err("an unknown mode is refused");
    let message = refused.to_string();
    assert!(message.contains("warp"), "the refusal names the mode: {message}");
    assert_eq!(mode_of(&session, lane), "latch", "the lane keeps the mode it had");
    let refused = session
        .execute("sound.automation.mode.set", &json!({ "lane": 999_999, "mode": "read" }))
        .expect_err("a lane that is not there is refused");
    assert!(refused.to_string().contains("no lane"), "the refusal says why: {refused}");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    let refused = session
        .execute("sound.automation.mode.set", &json!({ "lane": track, "mode": "read" }))
        .expect_err("a node that is not a lane is refused");
    assert!(refused.to_string().contains("not a lane"), "the refusal says what it is: {refused}");
}
