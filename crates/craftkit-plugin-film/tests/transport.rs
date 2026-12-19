//! The **transport** of a sequence: playing and stopping, and the playhead
//! is where it was left.

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_film::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the film battery.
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

/// A **sequence**: an item with a track and a clip in it, and its id.
fn a_sequence(session: &mut Session) -> u64 {
    let outcome = session.execute("film.bin.add", &json!({ "name": "the bin" })).expect("the bin is added");
    let bin = outcome.data["id"].as_u64().expect("the bin has an id");
    let outcome = session
        .execute("film.item.add", &json!({ "name": "the sequence", "bin": bin, "item": 1, "duration": 100 }))
        .expect("the item is added");
    let sequence = outcome.data["id"].as_u64().expect("the item has an id");
    let outcome = session
        .execute("film.track.add", &json!({ "name": "V1", "sequence": sequence, "kind": "video" }))
        .expect("the track is added");
    let track = outcome.data["id"].as_u64().expect("the track has an id");
    session
        .execute("film.clip.add", &json!({ "track": track, "item": sequence, "start": 0, "duration": 50 }))
        .expect("the clip is added");
    sequence
}

/// What the playhead read says about the sequence.
fn playhead(session: &mut Session, sequence: u64) -> Json {
    session.execute("film.playhead.get", &json!({ "sequence": sequence })).expect("the playhead is read").data
}

/// The **transport plays and stops**, and the playhead is where it was
/// left: play from a frame, stop, and the frame stays.
#[test]
fn the_transport_plays_and_stops() {
    let mut session = session();
    let sequence = a_sequence(&mut session);
    let read = playhead(&mut session, sequence);
    assert_eq!(read["frame"], json!(0), "the playhead begins at the start");
    assert_eq!(read["playing"], json!(false), "and the sequence is stopped");

    let played = session
        .execute("film.transport.play", &json!({ "sequence": sequence, "from": 12 }))
        .expect("the sequence plays");
    assert_eq!(played.data["sequence"], json!(sequence), "the answer names the sequence");
    assert_eq!(played.data["frame"], json!(12), "the playhead moved to the frame asked");
    assert_eq!(played.data["playing"], json!(true), "the transport says it plays");
    assert_eq!(played.data["frames"], json!(50), "and the sequence's length is the last clip's end");
    let read = playhead(&mut session, sequence);
    assert_eq!(read["frame"], json!(12), "the sequence's playhead is at the frame");
    assert_eq!(read["playing"], json!(true), "and the read says it plays");

    let stopped =
        session.execute("film.transport.stop", &json!({ "sequence": sequence })).expect("the sequence stops");
    assert_eq!(stopped.data["frame"], json!(12), "the playhead is where it was left");
    assert_eq!(stopped.data["playing"], json!(false), "and the transport says it stopped");
    let read = playhead(&mut session, sequence);
    assert_eq!(read["frame"], json!(12), "the sequence's playhead did not move");
    assert_eq!(read["playing"], json!(false), "and the read says it stopped");

    // Playing without a frame plays from the playhead where it is.
    let played = session.execute("film.transport.play", &json!({ "sequence": sequence })).expect("it plays");
    assert_eq!(played.data["frame"], json!(12), "the playhead stays where it was");
    assert_eq!(played.data["playing"], json!(true), "and the transport plays");
    session.execute("film.transport.stop", &json!({ "sequence": sequence })).expect("it stops");

    // A frame below the start is the start, the way the playhead's own
    // set takes it.
    let played = session
        .execute("film.transport.play", &json!({ "sequence": sequence, "from": -5 }))
        .expect("the sequence plays");
    assert_eq!(played.data["frame"], json!(0), "a frame before the start is the start");
    session.execute("film.transport.stop", &json!({ "sequence": sequence })).expect("it stops");

    let read = playhead(&mut session, sequence);
    assert_eq!(read["frame"], json!(0), "the playhead is at the start");
    assert_eq!(read["playing"], json!(false), "and the sequence is stopped");
}

/// A **failure restores the session as it was**: a refused play or stop
/// leaves the playhead and the transport exactly as they were.
#[test]
fn a_failure_leaves_the_transport_as_it_was() {
    let mut session = session();
    let sequence = a_sequence(&mut session);
    session
        .execute("film.transport.play", &json!({ "sequence": sequence, "from": 20 }))
        .expect("the sequence plays");
    session.execute("film.transport.stop", &json!({ "sequence": sequence })).expect("the sequence stops");
    let before = playhead(&mut session, sequence);

    let refused = session
        .execute("film.transport.play", &json!({ "sequence": sequence, "from": 1.5 }))
        .expect_err("a frame that is not a whole number is refused");
    assert!(refused.to_string().contains("whole number"), "the refusal says why: {refused}");
    assert_eq!(playhead(&mut session, sequence), before, "the playhead is where it was left");

    let refused = session
        .execute("film.transport.play", &json!({ "sequence": sequence, "from": 2_000_000_000u64 }))
        .expect_err("a frame past the longest is refused");
    assert!(refused.to_string().contains("at most"), "the refusal says why: {refused}");
    assert_eq!(playhead(&mut session, sequence), before, "and nothing moved");

    let refused = session
        .execute("film.transport.play", &json!({ "sequence": 999_999, "from": 10 }))
        .expect_err("a sequence that is not there is refused");
    assert!(refused.to_string().contains("no sequence"), "the refusal says why: {refused}");

    let refused = session
        .execute("film.transport.stop", &json!({ "sequence": 999_999 }))
        .expect_err("a sequence that is not there is refused");
    assert!(refused.to_string().contains("no sequence"), "the refusal says why: {refused}");

    // A node that is not a sequence is refused too.
    let track = session
        .document()
        .node(sequence)
        .and_then(|node| node.children.first().cloned())
        .map(|child| child.id)
        .expect("the sequence has its track");
    let refused = session
        .execute("film.transport.play", &json!({ "sequence": track }))
        .expect_err("a node that is not a sequence is refused");
    assert!(refused.to_string().contains("sequence is an item"), "the refusal says why: {refused}");
    assert_eq!(playhead(&mut session, sequence), before, "the sequence is exactly as it was");
}
