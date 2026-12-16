//! The **range's own operations**: clearing it, shifting it and nudging it.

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

/// Where a clip starts.
fn start_of(session: &Session, clip: u64) -> i64 {
    session
        .document()
        .node(clip)
        .and_then(|node| node.data.get("start").and_then(|start| start.as_i64()))
        .expect("the clip has a start")
}

/// A **cleared range holds no material**: the clips inside it are gone and
/// the clips outside it stay.
#[test]
fn a_cleared_range_holds_no_material() {
    let mut session = session();
    let track = a_track(&mut session);
    let first = a_clip(&mut session, track, 0, 500);
    let second = a_clip(&mut session, track, 2_000, 500);
    session
        .execute("sound.range.clear", &json!({ "track": track, "start": 0, "end": 1_000 }))
        .expect("the range is cleared");
    assert!(session.document().node(first).is_none(), "the clip inside the range is gone");
    assert_eq!(start_of(&session, second), 2_000, "the clip outside the range stays where it was");
}

/// A **shifted range's material moved** and the rest did not.
#[test]
fn a_shifted_range_moves_its_material_and_not_the_rest() {
    let mut session = session();
    let track = a_track(&mut session);
    let first = a_clip(&mut session, track, 0, 500);
    let second = a_clip(&mut session, track, 2_000, 500);
    let outcome = session
        .execute("sound.range.shift", &json!({ "track": track, "start": 0, "end": 500, "by": 1_000 }))
        .expect("the range is shifted later");
    assert_eq!(outcome.data["moved"], json!(1), "one clip moved");
    assert_eq!(start_of(&session, first), 1_000, "the range's material moved later");
    assert_eq!(start_of(&session, second), 2_000, "and the rest did not");
    session
        .execute(
            "sound.range.shift",
            &json!({ "track": track, "start": 1_000, "end": 1_500, "by": 500, "later": false }),
        )
        .expect("the range is shifted earlier");
    assert_eq!(start_of(&session, first), 500, "and it moves earlier as well");
}

/// A **nudged range moved by one step of the current unit**: the session's
/// grid.
#[test]
fn a_nudged_range_moves_by_one_step_of_the_current_unit() {
    let mut session = session();
    let track = a_track(&mut session);
    let clip = a_clip(&mut session, track, 0, 500);
    session.execute("sound.grid.set", &json!({ "value": "1/8" })).expect("the grid is an eighth");
    let step = session
        .execute("sound.grid.read", &json!({ "at": 0 }))
        .expect("the grid is read")
        .data["step_samples"]
        .as_i64()
        .expect("the step is a number of samples");
    assert!(step > 0, "the grid has a step: {step}");
    let outcome = session
        .execute("sound.range.nudge", &json!({ "track": track, "start": 0, "end": 500 }))
        .expect("the range is nudged later");
    assert_eq!(outcome.data["by"], json!(step), "one step of the grid");
    assert_eq!(start_of(&session, clip), step, "the range's material moved one grid step");
    session
        .execute(
            "sound.range.nudge",
            &json!({ "track": track, "start": step, "end": step + 500, "direction": -1 }),
        )
        .expect("the range is nudged earlier");
    assert_eq!(start_of(&session, clip), 0, "and back again");
}

/// A **range that is not there** is refused: a track that is not there, a
/// range with no length, and a missed range.
#[test]
fn a_range_that_is_not_there_is_refused() {
    let mut session = session();
    let refused = session
        .execute("sound.range.clear", &json!({ "track": 999_999_u64, "start": 0, "end": 1_000 }))
        .expect_err("a missing track is refused");
    assert!(refused.to_string().contains("no track"), "the refusal names the missing track: {refused}");
    let track = a_track(&mut session);
    let _clip = a_clip(&mut session, track, 0, 500);
    let refused = session
        .execute("sound.range.clear", &json!({ "track": track, "start": 1_000, "end": 1_000 }))
        .expect_err("a range with no length is refused");
    assert!(refused.to_string().contains("range"), "the refusal names the range: {refused}");
    let refused = session
        .execute("sound.range.shift", &json!({ "track": track, "start": 0, "end": 500, "by": -10.0 }))
        .expect_err("a negative distance is refused");
    assert!(refused.to_string().contains("distance"), "the refusal says what a shift is: {refused}");
    let refused = session
        .execute("sound.range.nudge", &json!({ "track": track, "start": 0, "end": 500, "direction": 0 }))
        .expect_err("a direction of zero is refused");
    assert!(refused.to_string().contains("direction"), "the refusal says what a direction is: {refused}");
}
