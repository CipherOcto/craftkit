//! The **silence**: a range with no material in it, and the material
//! around it where it was.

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

/// A track called `drums`, and its id.
fn a_track(session: &mut Session) -> u64 {
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    session.document().node_by_name("drums").expect("the track is there").id
}

/// A clip on a track, and its id.
fn a_clip(session: &mut Session, track: u64, start: i64, length: i64) -> u64 {
    session
        .execute("sound.clip.add", &json!({ "track": track, "start": start, "length": length }))
        .expect("the clip is added")
        .data["id"]
        .as_u64()
        .expect("the clip has an id")
}

/// A clip's start and length.
fn place_of(session: &Session, clip: u64) -> (i64, i64) {
    let node = session.document().node(clip).expect("the clip is there");
    (
        node.data.get("start").and_then(|start| start.as_i64()).expect("the clip has a start"),
        node.data.get("length").and_then(|length| length.as_i64()).expect("the clip has a length"),
    )
}

/// Whether **any** clip overlaps a range.
fn any_clip_in(session: &Session, start: i64, end: i64) -> bool {
    session.document().walk().filter(|node| node.kind == "sound.clip").any(|clip| {
        let at = clip.data.get("start").and_then(|at| at.as_i64()).unwrap_or(0);
        let length = clip.data.get("length").and_then(|length| length.as_i64()).unwrap_or(0);
        at < end && at + length > start
    })
}

/// The **silence is the length asked for** and holds no material.
#[test]
fn the_silence_is_the_length_asked_for_and_holds_no_material() {
    let mut session = session();
    let track = a_track(&mut session);
    let inside = a_clip(&mut session, track, 1_200, 500);
    let before = a_clip(&mut session, track, 0, 1_000);
    let after = a_clip(&mut session, track, 3_000, 1_000);
    let outcome = session
        .execute("sound.time.insert.silence", &json!({ "start": 1_000, "end": 2_000 }))
        .expect("the silence is inserted");
    assert_eq!(outcome.data["length"], json!(1_000), "the silence is the length asked for");
    assert!(!any_clip_in(&session, 1_000, 2_000), "the silence holds no material");
    assert!(session.document().node(inside).is_none(), "the clip inside the silence is gone");
    assert_eq!(place_of(&session, before), (0, 1_000), "the clip before it is where it was");
    assert_eq!(place_of(&session, after), (3_000, 1_000), "the clip after it is where it was");
}

/// The material **around** the silence stays where it was: a clip that
/// crosses the edge keeps the part outside it at its own place.
#[test]
fn the_material_around_the_silence_stays_where_it_was() {
    let mut session = session();
    let track = a_track(&mut session);
    let crossing = a_clip(&mut session, track, 500, 1_000);
    session
        .execute("sound.time.insert.silence", &json!({ "start": 1_000, "end": 2_000 }))
        .expect("the silence is inserted");
    assert_eq!(place_of(&session, crossing), (500, 500), "the part before the silence stays where it was");
    assert!(!any_clip_in(&session, 1_000, 2_000), "and the silence holds no material");
    let refused = session.execute("sound.time.insert.silence", &json!({ "start": 1_000, "end": 1_000 }));
    assert!(refused.is_err(), "a silence with no length is refused");
}
