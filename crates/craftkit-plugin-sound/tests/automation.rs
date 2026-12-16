//! A **lane of automation copied** from a track onto a send: the copy is a
//! lane of the send's own, and the lane it came from is unchanged.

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

/// A track called `name`, and its id.
fn a_track(session: &mut Session, name: &str) -> u64 {
    session.execute("sound.track.add", &json!({ "name": name })).expect("the track is added");
    session.document().node_by_name(name).expect("the track is there").id
}

/// A send on a track to a bus of its own, and its id.
fn a_send(session: &mut Session, track: u64, bus: &str) -> u64 {
    let outcome = session.execute("sound.bus.add", &json!({ "name": bus })).expect("the bus is added");
    let bus = outcome.data["id"].as_u64().expect("the bus has an id");
    let outcome =
        session.execute("sound.send.add", &json!({ "track": track, "bus": bus })).expect("the send is added");
    outcome.data["id"].as_u64().expect("the send has an id")
}

/// The **copied lane** is on the send and reads as the lane it came from;
/// the lane it came from is unchanged.
#[test]
fn the_copied_lane_is_on_the_send_and_reads_as_the_lane_it_came_from() {
    let mut session = session();
    let track = a_track(&mut session, "drums");
    let send = a_send(&mut session, track, "verb");
    let lane = session
        .execute(
            "sound.lane.add",
            &json!({
                "track": track,
                "param": "volume",
                "points": [[0, 0.0], [4_800, -3.5], [9_600, -6.0]],
            }),
        )
        .expect("the lane is added")
        .data["id"]
        .as_u64()
        .expect("the lane has an id");
    let source = session.document().node(lane).expect("the lane is there").data.clone();

    let outcome = session
        .execute("sound.send.automation.copy", &json!({ "track": track, "send": send }))
        .expect("the lane is copied");
    let copied = outcome.data["lane"].as_u64().expect("the copy has an id");
    assert_eq!(outcome.data["created"], json!(true), "the send had no lane of the parameter");
    assert_eq!(outcome.data["param"], json!("volume"), "the copy names the lane it came from");
    assert_eq!(
        outcome.data["points"],
        json!([[0, 0.0], [4_800, -3.5], [9_600, -6.0]]),
        "the copy holds the breakpoints of the lane it came from"
    );
    assert_ne!(copied, lane, "the copy is a lane of its own");
    let node = session.document().node(copied).expect("the copied lane is in the document");
    assert_eq!(node.kind, "sound.lane", "the copy is a lane");
    assert_eq!(session.document().parent_of(copied), Some(Some(send)), "the copy is on the send");
    assert_eq!(node.data["param"], json!("volume"), "the copy holds the parameter");
    assert_eq!(
        node.data["points"],
        json!([[0, 0.0], [4_800, -3.5], [9_600, -6.0]]),
        "the copy holds the same breakpoints"
    );
    let after = session.document().node(lane).expect("the source lane is still there");
    assert_eq!(after.data, source, "the lane it came from is unchanged");
    assert_eq!(
        session.document().parent_of(lane),
        Some(Some(track)),
        "the lane it came from is still on the track"
    );
}

/// A **copy of nothing** is refused, and so is a send that is not on the
/// track; copying again writes the send's one lane instead of making a
/// second.
#[test]
fn a_track_with_no_lane_to_copy_is_refused() {
    let mut session = session();
    let track = a_track(&mut session, "drums");
    let send = a_send(&mut session, track, "verb");
    let refused = session
        .execute("sound.send.automation.copy", &json!({ "track": track, "send": send }))
        .expect_err("a track with no lane has nothing to copy");
    assert!(refused.to_string().contains("no `volume` lane"), "the refusal names the lane: {refused}");

    session
        .execute(
            "sound.lane.add",
            &json!({ "track": track, "param": "volume", "points": [[0, -1.0], [2_400, -4.0]] }),
        )
        .expect("the volume lane is added");
    let refused = session
        .execute("sound.send.automation.copy", &json!({ "track": track, "send": send, "param": "pan" }))
        .expect_err("a lane the track does not have is refused");
    assert!(refused.to_string().contains("`pan`"), "the refusal names the parameter: {refused}");

    let other = a_track(&mut session, "bass");
    let other_send = a_send(&mut session, other, "delay");
    let refused = session
        .execute("sound.send.automation.copy", &json!({ "track": track, "send": other_send }))
        .expect_err("a send that is not on the track is refused");
    assert!(refused.to_string().contains("is not on the track"), "the refusal says why: {refused}");

    let first = session
        .execute("sound.send.automation.copy", &json!({ "track": track, "send": send }))
        .expect("the lane is copied");
    assert_eq!(first.data["created"], json!(true), "the first copy makes the send's lane");
    let second = session
        .execute("sound.send.automation.copy", &json!({ "track": track, "send": send }))
        .expect("the lane is copied again");
    assert_eq!(second.data["created"], json!(false), "the second writes the send's lane");
    assert_eq!(second.data["lane"], first.data["lane"], "the send keeps its one lane");
    let lanes = session
        .document()
        .walk()
        .filter(|node| node.kind == "sound.lane" && session.document().parent_of(node.id) == Some(Some(send)))
        .count();
    assert_eq!(lanes, 1, "the send holds one lane of the parameter");
}
