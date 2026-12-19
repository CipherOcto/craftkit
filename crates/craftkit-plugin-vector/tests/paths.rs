//! The **modifiers** of a path.
//!
//! A path may be trimmed, repeated, or have its corners rounded before
//! it is drawn — and what it is after that is derived from the
//! modifiers it holds.

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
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

/// A path of **two** anchors, a hundred units long.
fn a_line() -> Json {
    json!([
        { "x": 0.0, "y": 0.0 },
        { "x": 100.0, "y": 0.0 }
    ])
}

/// A path with **three** corners, a square.
fn a_square() -> Json {
    json!([
        { "x": 0.0, "y": 0.0 },
        { "x": 10.0, "y": 0.0 },
        { "x": 10.0, "y": 10.0 },
        { "x": 0.0, "y": 10.0 }
    ])
}

/// The path as it is **drawn**.
fn drawn(session: &mut Session) -> Json {
    let node = session.document().walk().find(|node| node.kind == "vector.path").expect("there is a path");
    let outcome = session.execute("vector.path.get", &json!({ "node": node.id })).expect("the path is read");
    outcome.data["path"].clone()
}

/// The **contours** of the path as it is drawn.
fn contours(session: &mut Session) -> Vec<Json> {
    drawn(session)["subpaths"].as_array().expect("the path has contours").clone()
}

/// The **segments** of the first contour of the path as it is drawn.
fn segments(session: &mut Session) -> Vec<Json> {
    contours(session)[0]["segments"].as_array().expect("the contour has segments").clone()
}

/// The **end** of a segment.
fn end_of(segment: &Json) -> (f64, f64) {
    let end = segment
        .get("line")
        .and_then(|line| line.get("to"))
        .or_else(|| segment.get("cubic").and_then(|cubic| cubic.get("to")))
        .expect("the segment has an end");
    (
        end.get("x").and_then(|x| x.as_f64()).expect("the end is across"),
        end.get("y").and_then(|y| y.as_f64()).expect("the end is down"),
    )
}

/// The **modifiers** the path holds.
fn modifiers(session: &Session) -> Vec<Json> {
    let node = session.document().walk().find(|node| node.kind == "vector.path").expect("there is a path");
    node.data.get("modifiers").and_then(|list| list.as_array()).cloned().unwrap_or_default()
}

/// The modifiers **round-trip**: they are held on the path and read
/// back as they were written.
#[test]
fn the_modifiers_round_trip() {
    let mut session = session();
    session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    session
        .execute("vector.modifier.trim", &json!({ "node": 1, "start": 10, "end": 90 }))
        .expect("the trim is set");
    session
        .execute("vector.modifier.repeat", &json!({ "node": 1, "copies": 3, "offset": [0, 10] }))
        .expect("the repeater is set");
    session
        .execute("vector.modifier.round", &json!({ "node": 1, "radius": 2 }))
        .expect("the roundness is set");
    let held = modifiers(&session);
    assert_eq!(held.len(), 3, "the path holds three modifiers");
    assert_eq!(held[0]["kind"], "trim", "the trim");
    assert_eq!(held[0]["start"], 10.0, "with its start");
    assert_eq!(held[1]["kind"], "repeat", "the repeater");
    assert_eq!(held[1]["copies"], 3, "with its copies");
    assert_eq!(held[2]["kind"], "round", "and the roundness");
    assert_eq!(held[2]["radius"], 2.0, "with its radius");
}

/// A **trim** changes what the path is: the drawn path is the part
/// between the two percentages.
#[test]
fn a_trim_changes_what_the_path_is() {
    let mut session = session();
    session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    session
        .execute("vector.modifier.trim", &json!({ "node": 1, "start": 25, "end": 75 }))
        .expect("the trim is set");
    let segments = segments(&mut session);
    assert_eq!(segments.len(), 1, "the drawn path has one side");
    let (x, y) = end_of(&segments[0]);
    assert!((x - 75.0).abs() < 0.5, "the path ends at three quarters of its length: {x}");
    assert!(y.abs() < 0.5, "and it is still on the line: {y}");
}

/// A **repeat** changes what the path is: the copies are there, each
/// one moved.
#[test]
fn a_repeat_changes_what_the_path_is() {
    let mut session = session();
    session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    session
        .execute("vector.modifier.repeat", &json!({ "node": 1, "copies": 3, "offset": [0, 10] }))
        .expect("the repeater is set");
    let contours = contours(&mut session);
    assert_eq!(contours.len(), 3, "the drawn path has three contours");
    let first = contours[0]["segments"].as_array().expect("the contour has segments");
    let (_, first_y) = end_of(&first[0]);
    let second = contours[1]["segments"].as_array().expect("the contour has segments");
    let (_, second_y) = end_of(&second[0]);
    assert!((first_y - 0.0).abs() < 0.5, "the first copy is where the path was: {first_y}");
    assert!((second_y - 10.0).abs() < 0.5, "and the second is moved: {second_y}");
}

/// A **round** changes what the path is: the corners are curves.
#[test]
fn a_round_changes_what_the_path_is() {
    let mut session = session();
    session
        .execute("vector.path.create", &json!({ "anchors": a_square(), "closed": true }))
        .expect("the path is added");
    let before = segments(&mut session).len();
    session
        .execute("vector.modifier.round", &json!({ "node": 1, "radius": 1 }))
        .expect("the roundness is set");
    let after = segments(&mut session);
    assert!(after.len() > before, "the corners are curves now: {} segments", after.len());
    assert!(after.iter().any(|segment| segment.get("cubic").is_some()), "and one of them is a curve");
}

/// A trim with **only one** end is refused: a trim has a start and an
/// end.
#[test]
fn a_trim_with_one_end_is_refused() {
    let mut session = session();
    session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    let error = session
        .execute("vector.modifier.trim", &json!({ "node": 1, "start": 10 }))
        .expect_err("the trim is refused");
    assert!(error.to_string().contains("name both"), "the error says so: {error}");
}

/// A trim outside its **range** is refused.
#[test]
fn a_trim_outside_its_range_is_refused() {
    let mut session = session();
    session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    let error = session
        .execute("vector.modifier.trim", &json!({ "node": 1, "start": 10, "end": 120 }))
        .expect_err("the trim is refused");
    assert!(error.to_string().contains("between 0 and 100 percent"), "the error says so: {error}");
}

/// A repeater with **no** copies is refused, and so is one with too
/// many.
#[test]
fn a_repeater_out_of_bounds_is_refused() {
    let mut session = session();
    session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    let error = session
        .execute("vector.modifier.repeat", &json!({ "node": 1, "copies": 0, "offset": [0, 10] }))
        .expect_err("the repeater is refused");
    assert!(error.to_string().contains("whole number of copies"), "the error says so: {error}");
    let error = session
        .execute("vector.modifier.repeat", &json!({ "node": 1, "copies": 100000, "offset": [0, 10] }))
        .expect_err("the repeater is refused");
    assert!(error.to_string().contains("at most"), "the error says so: {error}");
}

/// A modifier may be **taken away**, and a modifier that is not there
/// may not.
#[test]
fn a_modifier_may_be_taken_away() {
    let mut session = session();
    session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    session
        .execute("vector.modifier.trim", &json!({ "node": 1, "start": 10, "end": 90 }))
        .expect("the trim is set");
    session.execute("vector.modifier.trim", &json!({ "node": 1 })).expect("the trim is taken away");
    assert!(modifiers(&session).is_empty(), "the path holds no modifier");
    let error =
        session.execute("vector.modifier.trim", &json!({ "node": 1 })).expect_err("the trim is refused");
    assert!(error.to_string().contains("no trim to take away"), "the error says so: {error}");
}

/// The path is **the path it holds** when it has no modifiers.
#[test]
fn a_path_with_no_modifiers_is_the_path_it_holds() {
    let mut session = session();
    session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    let segments = segments(&mut session);
    assert_eq!(segments.len(), 1, "the drawn path has one side");
    assert_eq!(end_of(&segments[0]), (100.0, 0.0), "and it is the whole path");
}

/// The **facts** of a path, as the plan reports them.
fn facts_of(session: &mut Session, path: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == path).expect("the path is in the plan");
    entry.value.clone()
}

/// The **points** of a path are the points it was given, and its facts are
/// read back as they were set.
#[test]
fn the_points_of_a_path_are_the_points_it_was_given() {
    let mut session = session();
    let added =
        session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    let path = added.data["id"].as_u64().expect("the path has an id");
    let points = json!([
        { "x": 2.0, "y": 3.0 },
        { "x": 12.0, "y": 3.0 },
        { "x": 12.0, "y": 9.0 }
    ]);
    session
        .execute("vector.path.set", &json!({ "path": path, "points": points, "closed": true }))
        .expect("the points are set");
    let facts = facts_of(&mut session, path);
    let read: Vec<(f64, f64)> = facts["points"]
        .as_array()
        .expect("the facts have points")
        .iter()
        .map(|point| (point["x"].as_f64().expect("across"), point["y"].as_f64().expect("down")))
        .collect();
    assert_eq!(read, vec![(2.0, 3.0), (12.0, 3.0), (12.0, 9.0)], "the points are the points given");
    assert_eq!(facts["closed"], json!(true), "and the path is closed as it was set");
    assert_eq!(facts["contours"], json!(1), "the path has one contour");
    assert_eq!(facts["segments"], json!(3), "and three sides");
    // The drawn path is the path the points make.
    let drawn = drawn(&mut session);
    let contour = &drawn["subpaths"][0];
    assert_eq!(contour["start"]["x"], json!(2.0), "it starts at the first point");
    assert_eq!(contour["start"]["y"], json!(3.0), "across and down");
}

/// A path of **fewer than two points** is refused, and nothing is written.
#[test]
fn a_path_with_fewer_than_two_points_is_refused() {
    let mut session = session();
    let added =
        session.execute("vector.path.create", &json!({ "anchors": a_line() })).expect("the path is added");
    let path = added.data["id"].as_u64().expect("the path has an id");
    let refused = session
        .execute("vector.path.set", &json!({ "path": path, "points": [{ "x": 1.0, "y": 2.0 }] }))
        .expect_err("a path of one point is refused");
    assert!(refused.to_string().contains("at least two points"), "the refusal says: {refused}");
    let refused = session
        .execute("vector.path.set", &json!({ "path": path, "points": [] }))
        .expect_err("a path of no points is refused");
    assert!(refused.to_string().contains("at least two points"), "the refusal says: {refused}");
    let refused = session
        .execute("vector.path.set", &json!({ "path": path, "points": "not a list" }))
        .expect_err("points that are not a list are refused");
    assert!(refused.to_string().contains("not a list"), "the refusal says: {refused}");
    let facts = facts_of(&mut session, path);
    let read: Vec<(f64, f64)> = facts["points"]
        .as_array()
        .expect("the facts have points")
        .iter()
        .map(|point| (point["x"].as_f64().expect("across"), point["y"].as_f64().expect("down")))
        .collect();
    assert_eq!(read, vec![(0.0, 0.0), (100.0, 0.0)], "the path is the line it was");
}
