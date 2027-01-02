//! **Route and send moves**: routing a track's output into another track,
//! and moving or copying a send with its automation lanes.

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

/// Add a track of that name and give its id.
fn a_track(session: &mut Session, name: &str) -> u64 {
    let made = session
        .execute("sound.track.add", &json!({ "name": name, "channels": 2 }))
        .expect("the track is added");
    made.data["id"].as_u64().expect("the track has an id")
}

/// Add a bus of that name and give its id.
fn a_bus(session: &mut Session, name: &str) -> u64 {
    let made = session.execute("sound.bus.add", &json!({ "name": name })).expect("the bus is added");
    made.data["id"].as_u64().expect("the bus has an id")
}

/// The buses a track routes to.
fn routes_of(session: &Session, track: u64) -> Vec<u64> {
    session.document().relations_from(track, Some("route")).into_iter().map(|relation| relation.to).collect()
}

/// The bus a track reads, if it reads one.
fn input_of(session: &Session, track: u64) -> Option<u64> {
    session.document().relations_from(track, Some("input")).into_iter().map(|relation| relation.to).next()
}

/// Add a volume lane to a track so that a send can borrow it, and add a
/// send from the track to the bus.
fn a_send_with_a_lane(session: &mut Session, track: u64, bus: u64) -> u64 {
    session
        .execute("sound.lane.add", &json!({ "track": track, "param": "volume", "points": [[0, -3.0]] }))
        .expect("the track's volume lane is added");
    let send = session
        .execute(
            "sound.send.add",
            &json!({
                "track": track,
                "bus": bus,
                "level_db": -6.0,
                "pan": 0.25,
                "pre_fader": true,
            }),
        )
        .expect("the send is added");
    let send = send.data["id"].as_u64().expect("the send has an id");
    session
        .execute("sound.send.automation.copy", &json!({ "track": track, "send": send }))
        .expect("the lane is copied onto the send");
    send
}

/// The number of `sound.lane` children under a node.
fn lanes_under(session: &Session, node: u64) -> usize {
    session
        .document()
        .node(node)
        .map(|node| node.children.iter().filter(|child| child.kind == "sound.lane").count())
        .unwrap_or(0)
}

/// Routing into a destination that reads no bus gives it one named after it,
/// as wide as it is, and one undo takes the whole move away.
#[test]
fn routing_to_a_destination_with_no_input_makes_a_bus_for_it() {
    let mut session = session();
    let gtr = a_track(&mut session, "Gtr");
    let verb = session
        .execute("sound.track.add", &json!({ "name": "Verb", "track_kind": "aux", "channels": 1 }))
        .expect("the aux is added")
        .data["id"]
        .as_u64()
        .expect("the aux has an id");
    let buses_before = session.document().walk().filter(|node| node.kind == "sound.bus").count();
    let moved = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": verb }))
        .expect("the track is routed into the destination");
    assert_eq!(moved.data["bus_name"], json!("Verb"), "the bus takes the destination's name");
    assert_eq!(moved.data["created"], json!(true));
    let bus = moved.data["bus"].as_u64().expect("the answer names the bus");
    assert_eq!(input_of(&session, verb), Some(bus), "the destination reads its bus");
    assert_eq!(routes_of(&session, gtr), vec![bus], "the source's output goes to it");
    let bus_node = session.document().node(bus).expect("the bus is there");
    assert_eq!(bus_node.data["channels"], json!(1), "the bus is as wide as the destination");
    assert_eq!(session.document().walk().filter(|node| node.kind == "sound.bus").count(), buses_before + 1);
    session.undo().expect("the move is undone");
    assert_eq!(
        session.document().walk().filter(|node| node.kind == "sound.bus").count(),
        buses_before,
        "one undo removes the bus"
    );
    assert_eq!(input_of(&session, verb), None, "and the destination reads nothing");
    assert!(routes_of(&session, gtr).is_empty(), "and the source's output is back in the main mix");
}

/// A destination that already reads a bus takes the source on that bus, and
/// the source's old route is moved off it.
#[test]
fn routing_uses_the_destinations_bus_and_moves_the_old_route_off() {
    let mut session = session();
    let gtr = a_track(&mut session, "Gtr");
    let room = a_track(&mut session, "Room");
    let room_bus = a_bus(&mut session, "Room Bus");
    let other = a_bus(&mut session, "Other");
    session
        .execute("sound.track.input", &json!({ "track": room, "bus": room_bus }))
        .expect("the room reads its bus");
    session
        .execute("sound.route.add", &json!({ "track": gtr, "bus": other }))
        .expect("the track feeds another bus");
    let buses_before = session.document().walk().filter(|node| node.kind == "sound.bus").count();
    let moved = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": room }))
        .expect("the track is routed into the room");
    assert_eq!(moved.data["bus"], json!(room_bus));
    assert_eq!(moved.data["bus_name"], json!("Room Bus"));
    assert_eq!(moved.data["created"], json!(false));
    assert_eq!(routes_of(&session, gtr), vec![room_bus], "the old route is taken away");
    assert_eq!(input_of(&session, room), Some(room_bus), "the destination is unchanged");
    assert_eq!(
        session.document().walk().filter(|node| node.kind == "sound.bus").count(),
        buses_before,
        "no bus was made"
    );
}

/// A bus name already taken is numbered, and one taken in any case is too.
#[test]
fn a_bus_name_already_taken_is_numbered() {
    let mut session = session();
    let gtr = a_track(&mut session, "Gtr");
    let verb = a_track(&mut session, "Verb");
    let _taken = a_bus(&mut session, "verb");
    let moved = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": verb }))
        .expect("the track is routed");
    assert_eq!(moved.data["bus_name"], json!("Verb 2"), "a taken name gets a number");
}

/// Routing where it already goes changes nothing and keeps the redo history.
#[test]
fn routing_where_it_already_goes_keeps_the_redo_history() {
    let mut session = session();
    let gtr = a_track(&mut session, "Gtr");
    let room = a_track(&mut session, "Room");
    let room_bus = a_bus(&mut session, "Room Bus");
    session
        .execute("sound.track.input", &json!({ "track": room, "bus": room_bus }))
        .expect("the room reads its bus");
    session
        .execute("sound.route.add", &json!({ "track": gtr, "bus": room_bus }))
        .expect("the track feeds the bus");
    session
        .execute("sound.track.rename", &json!({ "track": gtr, "name": "Guitar" }))
        .expect("the track is renamed");
    session.undo().expect("the rename is undone");
    let again = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": room }))
        .expect("routing where it already goes is no change");
    assert!(!again.changed, "nothing changed, and there is no undo step");
    assert_eq!(again.data["changed"], json!(false));
    assert_eq!(again.data["bus"], json!(room_bus));
    session.redo(None).expect("the rename is redone");
    assert_eq!(
        session.document().node(gtr).map(|node| node.name.clone()),
        Some("Guitar".to_string()),
        "the redo history was not dropped"
    );
}

/// Ineligible destinations, a source with no output, a source with more than
/// one route and a loop are refused and change nothing.
#[test]
fn what_cannot_be_routed_is_refused_and_changes_nothing() {
    let mut session = session();
    let gtr = a_track(&mut session, "Gtr");
    let inactive = a_track(&mut session, "Off");
    session
        .execute("sound.track.inactive", &json!({ "track": inactive, "inactive": true }))
        .expect("the track is made inactive");
    let master = session
        .execute("sound.track.add", &json!({ "name": "Master", "track_kind": "master" }))
        .expect("the master is added")
        .data["id"]
        .as_u64()
        .expect("the master has an id");
    let refused = session
        .execute("sound.route.move", &json!({ "track": master, "destination": gtr }))
        .expect_err("a master has no output");
    assert!(refused.to_string().contains("no output"), "{refused}");
    let refused = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": gtr }))
        .expect_err("a track cannot feed itself");
    assert!(refused.to_string().contains("own input"), "{refused}");
    let refused = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": inactive }))
        .expect_err("an inactive destination is refused");
    assert!(refused.to_string().contains("inactive"), "{refused}");
    let first = a_bus(&mut session, "first");
    let second = a_bus(&mut session, "second");
    session
        .execute("sound.route.add", &json!({ "track": gtr, "bus": first }))
        .expect("the track feeds one bus");
    session
        .execute("sound.route.add", &json!({ "track": gtr, "bus": second }))
        .expect("the track feeds a second bus");
    let refused = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": inactive }))
        .expect_err("the track is refused");
    assert!(refused.to_string().contains("inactive"), "{refused}");
    let room = a_track(&mut session, "Room");
    let refused = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": room }))
        .expect_err("a track with two routes is refused");
    assert!(refused.to_string().contains("more than one bus"), "{refused}");
    // A loop: `room` reads A and feeds B, and `gtr` reads B.
    session
        .execute("sound.route.remove", &json!({ "track": gtr, "bus": first }))
        .expect("first route removed");
    session
        .execute("sound.route.remove", &json!({ "track": gtr, "bus": second }))
        .expect("second route removed");
    let a = a_bus(&mut session, "A");
    let b = a_bus(&mut session, "B");
    session.execute("sound.track.input", &json!({ "track": room, "bus": a })).expect("room reads A");
    session.execute("sound.route.add", &json!({ "track": room, "bus": b })).expect("room feeds B");
    session.execute("sound.track.input", &json!({ "track": gtr, "bus": b })).expect("gtr reads B");
    let relations_before = session.document().relations.len();
    let buses_before = session.document().walk().filter(|node| node.kind == "sound.bus").count();
    let refused = session
        .execute("sound.route.move", &json!({ "track": gtr, "destination": room }))
        .expect_err("the loop is refused");
    assert!(refused.to_string().contains("loop"), "{refused}");
    assert_eq!(session.document().relations.len(), relations_before, "nothing changed");
    assert_eq!(
        session.document().walk().filter(|node| node.kind == "sound.bus").count(),
        buses_before,
        "no bus was made"
    );
    let refused = session
        .execute("sound.route.move", &json!({ "track": 999_999, "destination": room }))
        .expect_err("a missing track is refused");
    assert!(refused.to_string().contains("there is no track"), "{refused}");
}

/// Moving a send to another track keeps its settings, its bus and its lanes,
/// and one undo puts it back.
#[test]
fn moving_a_send_takes_its_settings_and_lanes_with_it() {
    let mut session = session();
    let gtr = a_track(&mut session, "Gtr");
    let keys = a_track(&mut session, "Keys");
    let fx = a_bus(&mut session, "FX");
    let send = a_send_with_a_lane(&mut session, gtr, fx);
    assert_eq!(lanes_under(&session, send), 1, "the send has its lane");
    let before = session.document().node(send).expect("the send is there").data.clone();
    let moved = session
        .execute("sound.send.move", &json!({ "send": send, "to_track": keys }))
        .expect("the send moves to the keys");
    assert_eq!(moved.data["send"], json!(send));
    assert_eq!(moved.data["track"], json!(keys));
    assert_eq!(moved.data["bus"], json!(fx));
    assert_eq!(moved.data["copy"], json!(false));
    assert_eq!(moved.data["lanes"], json!(1));
    let parent = session
        .document()
        .walk()
        .find(|node| node.children.iter().any(|child| child.id == send))
        .map(|node| node.id);
    assert_eq!(parent, Some(keys), "the send is under its new track");
    let node = session.document().node(send).expect("the send is still there");
    assert_eq!(node.data, before, "its settings are unchanged");
    assert_eq!(
        session.document().relations_from(send, Some("send")).into_iter().map(|r| r.to).collect::<Vec<_>>(),
        vec![fx],
        "it still sends to the same bus"
    );
    assert_eq!(lanes_under(&session, send), 1, "its lane went with it");
    session.undo().expect("the move is undone");
    let parent = session
        .document()
        .walk()
        .find(|node| node.children.iter().any(|child| child.id == send))
        .map(|node| node.id);
    assert_eq!(parent, Some(gtr), "the send is back on its track");
    assert_eq!(lanes_under(&session, send), 1, "and its lane is still there");
}

/// Copying a send makes a second send with the same settings and lanes of its
/// own, and a send can be pointed at another bus.
#[test]
fn copying_a_send_gives_lanes_of_its_own_and_a_send_can_retarget() {
    let mut session = session();
    let gtr = a_track(&mut session, "Gtr");
    let keys = a_track(&mut session, "Keys");
    let fx = a_bus(&mut session, "FX");
    let other = a_bus(&mut session, "Other");
    let send = a_send_with_a_lane(&mut session, gtr, fx);
    let copied = session
        .execute("sound.send.move", &json!({ "send": send, "to_track": keys, "copy": true }))
        .expect("the send is copied");
    assert_eq!(copied.data["copy"], json!(true));
    assert_eq!(copied.data["lanes"], json!(1));
    let copy = copied.data["send"].as_u64().expect("the copy has an id");
    assert_ne!(copy, send, "a copy is a send of its own");
    assert_eq!(lanes_under(&session, copy), 1, "the copy has a lane of its own");
    assert_eq!(lanes_under(&session, send), 1, "the original keeps its lane");
    let original = session.document().node(send).expect("the original is there");
    assert_eq!(original.data, session.document().node(copy).expect("the copy is there").data);
    assert_eq!(
        session.document().relations_from(copy, Some("send")).into_iter().map(|r| r.to).collect::<Vec<_>>(),
        vec![fx]
    );
    // The copy's lane is a node of its own.
    let copy_lane = session
        .document()
        .node(copy)
        .and_then(|node| node.children.iter().find(|child| child.kind == "sound.lane").map(|child| child.id));
    let original_lane = session
        .document()
        .node(send)
        .and_then(|node| node.children.iter().find(|child| child.kind == "sound.lane").map(|child| child.id));
    assert_ne!(copy_lane, original_lane);
    // Retarget the original to another bus on the same track.
    let retargeted = session
        .execute("sound.send.move", &json!({ "send": send, "to_track": gtr, "to_bus": other }))
        .expect("the send points at another bus");
    assert_eq!(retargeted.data["bus"], json!(other));
    assert_eq!(
        session.document().relations_from(send, Some("send")).into_iter().map(|r| r.to).collect::<Vec<_>>(),
        vec![other],
        "the send feeds the new bus"
    );
    assert_eq!(lanes_under(&session, send), 1, "and keeps its lane");
    session.undo().expect("the retarget is undone");
    assert_eq!(
        session.document().relations_from(send, Some("send")).into_iter().map(|r| r.to).collect::<Vec<_>>(),
        vec![fx],
        "undo puts the old bus back"
    );
}

/// A send move that cannot be accepted is refused and changes nothing.
#[test]
fn send_moves_that_cannot_be_accepted_are_refused() {
    let mut session = session();
    let gtr = a_track(&mut session, "Gtr");
    let reader = a_track(&mut session, "Return");
    let fx = a_bus(&mut session, "FX");
    let other = a_bus(&mut session, "Other");
    session
        .execute("sound.track.input", &json!({ "track": reader, "bus": other }))
        .expect("the return reads a bus");
    let send = a_send_with_a_lane(&mut session, gtr, fx);
    let lanes_before = lanes_under(&session, send);
    for (params, reason) in [
        (json!({ "send": 999_999, "to_track": gtr }), "there is no send"),
        (json!({ "send": gtr, "to_track": gtr }), "not a send"),
        (json!({ "send": send, "to_track": 999_999 }), "there is no track"),
        (json!({ "send": send, "to_track": gtr }), "already on the track"),
        (json!({ "send": send, "to_track": reader }), "has no sends"),
        (json!({ "send": send, "to_track": gtr, "to_bus": reader }), "not a bus"),
        (json!({ "send": send, "to_track": gtr, "to_bus": 999_999 }), "there is no bus"),
    ] {
        let refused = session.execute("sound.send.move", &params);
        let message = match refused {
            Ok(_) => panic!("{params} is refused"),
            Err(error) => error.to_string(),
        };
        assert!(message.contains(reason), "{params}: {message}");
    }
    assert_eq!(lanes_under(&session, send), lanes_before, "the send is as it was");
    assert_eq!(
        session.document().relations_from(send, Some("send")).into_iter().map(|r| r.to).collect::<Vec<_>>(),
        vec![fx],
        "and it still sends to its bus"
    );
}
