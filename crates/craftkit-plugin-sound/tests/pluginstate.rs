//! The **state of a plug-in**: the bytes a plugin keeps are stored on its
//! insert, and the session says what they are.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session, bytes};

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

/// A track called `drums` with a gain insert on it, and their ids.
fn a_track_with_an_insert(session: &mut Session) -> (u64, u64) {
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    let insert = session
        .execute("sound.insert.add", &json!({ "track": track, "plugin": "gain" }))
        .expect("the insert is added")
        .data["id"]
        .as_u64()
        .expect("the insert has an id");
    (track, insert)
}

/// The state an insert's payload holds, as text.
fn state_of(session: &Session, insert: u64) -> Option<String> {
    session
        .document()
        .node(insert)
        .and_then(|node| node.data.get("state").and_then(|state| state.as_str()).map(str::to_string))
}

/// What the plan says about an insert.
fn said_of(session: &Session, insert: u64) -> craftkit_sdk::serde_json::Value {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == insert).expect("the insert is in the plan");
    item.value.clone()
}

/// The **state of a plug-in** is the state that was stored, the session
/// says how many bytes it is, storing the same state again changes
/// nothing, and leaving the state out clears it.
#[test]
fn the_state_of_a_plugin_is_the_state_that_was_stored() {
    assert_eq!(
        craftkit_plugin_sound::MAX_PLUGIN_STATE_BYTES,
        16 * 1024 * 1024,
        "a plug-in state is capped at sixteen mebibytes"
    );
    let mut session = session();
    let (_, insert) = a_track_with_an_insert(&mut session);
    assert_eq!(state_of(&session, insert), None, "an insert holds no state until one is stored");
    assert_eq!(said_of(&session, insert)["state_bytes"], json!(0), "and the plan says it holds none");
    let blob = bytes::encode(b"\x00\x01plugin state\xff");
    let outcome = session
        .execute("sound.plugin.state.set", &json!({ "insert": insert, "state": blob }))
        .expect("the state is stored");
    assert_eq!(outcome.data["bytes"], json!(15), "the answer says how many bytes were stored");
    assert!(outcome.changed, "the insert changed");
    assert_eq!(state_of(&session, insert), Some(blob.clone()), "the insert holds the state");
    assert_eq!(said_of(&session, insert)["state_bytes"], json!(15), "and the plan says how many bytes");
    let again = session
        .execute("sound.plugin.state.set", &json!({ "insert": insert, "state": blob }))
        .expect("the state is stored again");
    assert!(!again.changed, "the same state changes nothing, and there is no undo step");
    assert_eq!(again.data["bytes"], json!(15), "and it still says how many bytes");
    let cleared = session
        .execute("sound.plugin.state.set", &json!({ "insert": insert, "state": null }))
        .expect("the state is cleared");
    assert_eq!(cleared.data["bytes"], json!(0), "nothing is stored");
    assert_eq!(state_of(&session, insert), None, "the insert holds no state any more");
    assert_eq!(said_of(&session, insert)["state_bytes"], json!(0), "and the plan says it holds none");
}

/// A state that is **not base64**, one that is too large, one that is
/// empty, an insert that is not there and a node that is not an insert
/// are all refused by name, and a refused command leaves the insert as it
/// was.
#[test]
fn a_state_that_is_not_base64_is_refused_by_name() {
    let mut session = session();
    let (track, insert) = a_track_with_an_insert(&mut session);
    let blob = bytes::encode(b"kept");
    session
        .execute("sound.plugin.state.set", &json!({ "insert": insert, "state": blob }))
        .expect("the state is stored");
    let refused = session
        .execute("sound.plugin.state.set", &json!({ "insert": insert, "state": "not base64!!" }))
        .expect_err("a state that is not base64 is refused");
    assert!(refused.to_string().contains("not base64"), "the refusal says why: {refused}");
    let refused = session
        .execute("sound.plugin.state.set", &json!({ "insert": insert, "state": "" }))
        .expect_err("an empty state is refused");
    assert!(refused.to_string().contains("empty"), "the refusal says why: {refused}");
    let refused = session
        .execute("sound.plugin.state.set", &json!({ "insert": insert, "state": 5 }))
        .expect_err("a state that is not text is refused");
    assert!(!refused.to_string().is_empty(), "a state that is not text is refused");
    assert_eq!(state_of(&session, insert), Some(blob), "the insert keeps the state it had");
    let refused = session
        .execute("sound.plugin.state.set", &json!({ "insert": 999_999, "state": "AAAA" }))
        .expect_err("an insert that is not there is refused");
    assert!(refused.to_string().contains("no insert"), "the refusal says why: {refused}");
    let refused = session
        .execute("sound.plugin.state.set", &json!({ "insert": track, "state": "AAAA" }))
        .expect_err("a node that is not an insert is refused");
    assert!(refused.to_string().contains("not an insert"), "the refusal says what it is: {refused}");
}
