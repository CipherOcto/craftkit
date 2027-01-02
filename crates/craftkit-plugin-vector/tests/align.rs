//! The **align** of objects to one another.
//!
//! The objects of a selection are lined up on the key object's line, and
//! the key object is the first of the selection.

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

/// A **rectangle**, and its id.
fn rectangle(session: &mut Session, x: f64, y: f64, width: f64, height: f64) -> u64 {
    let outcome = session
        .execute("vector.rectangle", &json!({ "x": x, "y": y, "width": width, "height": height }))
        .expect("the rectangle is added");
    outcome.data["id"].as_u64().expect("the rectangle has an id")
}

/// The **place** of a path.
fn place(session: &Session, id: u64) -> (f64, f64, f64, f64) {
    let node = session.document().node(id).expect("the path is there");
    let rect = node.rect.expect("the path has a place");
    (rect.x, rect.y, rect.w, rect.h)
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: craftkit_sdk::serde_json::Value) -> String {
    let failure = session.execute(command, &params).expect_err("the command is refused");
    failure.to_string()
}

/// Two objects may be lined up on each other's **left edge**.
#[test]
fn two_objects_may_be_lined_up_on_the_left_edge() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 40.0, 30.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.align.objects", &json!({ "align": "left" })).expect("the paths are aligned");
    let (x, _, _, _) = place(&session, second);
    let (key_x, _, _, _) = place(&session, first);
    assert!((x - key_x).abs() < 0.001, "the left edges are level: {x} and {key_x}");
}

/// The **key** — the first of the selection — stays put.
#[test]
fn the_key_object_stays_put() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 40.0, 30.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.align.objects", &json!({ "align": "left" })).expect("the paths are aligned");
    let (x, y, _, _) = place(&session, first);
    assert!((x - 0.0).abs() < 0.001, "the key is where it was: {x}");
    assert!((y - 0.0).abs() < 0.001, "and it has not moved down: {y}");
}

/// The **centres** may be lined up.
#[test]
fn the_centres_may_be_lined_up() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 20.0);
    let second = rectangle(&mut session, 40.0, 30.0, 30.0, 20.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.align.objects", &json!({ "align": "centre" })).expect("the paths are aligned");
    let (x, _, w, _) = place(&session, second);
    let (key_x, _, key_w, _) = place(&session, first);
    assert!((x + w / 2.0 - (key_x + key_w / 2.0)).abs() < 0.001, "the centres are level");
}

/// The **selection's** own line is the common box of the set.
#[test]
fn the_selection_line_is_the_common_box() {
    let mut session = session();
    let first = rectangle(&mut session, 10.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 40.0, 30.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.align.objects", &json!({ "align": "left", "line": "selection" }))
        .expect("the paths are aligned");
    let (x, _, _, _) = place(&session, second);
    let (key_x, _, _, _) = place(&session, first);
    assert!((x - key_x).abs() < 0.001, "the left edges are on the common box: {x} and {key_x}");
}

/// An alignment that is **not one** is refused by name.
#[test]
fn an_alignment_that_is_not_one_is_refused() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 40.0, 30.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let message = error(&mut session, "vector.align.objects", json!({ "align": "sideways" }));
    assert!(message.contains("sideways"), "the error names it: {message}");
}

/// One path has **nothing** to be lined up with.
#[test]
fn one_path_has_nothing_to_be_lined_up_with() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the path is selected");
    let message = error(&mut session, "vector.align.objects", json!({ "align": "left" }));
    assert!(message.contains("nothing to align"), "the error says why: {message}");
}

/// A **closed path** through the points, and its id.
fn polygon(session: &mut Session, points: &[(f64, f64)]) -> u64 {
    let anchors: Vec<craftkit_sdk::serde_json::Value> =
        points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
    let outcome = session
        .execute("vector.path.create", &json!({ "anchors": anchors, "closed": true }))
        .expect("the path is added");
    outcome.data["id"].as_u64().expect("the path has an id")
}

/// An **L shape**: a hundred wide, twenty high, with a twenty by eighty
/// stem down at the left. Its area is 3600 and its area centre is
/// (1160/36, 1160/36) — about (32.222, 32.222), not the bounds centre
/// (50, 50).
fn an_l(session: &mut Session, x: f64, y: f64) -> u64 {
    let points: Vec<(f64, f64)> = vec![
        (x, y),
        (x + 100.0, y),
        (x + 100.0, y + 20.0),
        (x + 20.0, y + 20.0),
        (x + 20.0, y + 100.0),
        (x, y + 100.0),
    ];
    polygon(session, &points)
}

/// The **area centre** of the L shape is where its enclosed area is.
#[test]
fn two_objects_are_aligned_by_the_centre_of_their_enclosed_area() {
    let mut session = session();
    let l = an_l(&mut session, 0.0, 0.0);
    let square = rectangle(&mut session, 200.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.align.objects", &json!({ "align": "centre", "by": "area" }))
        .expect("the paths are aligned");
    let (x, _, _, _) = place(&session, square);
    let centre = 1160.0 / 36.0;
    assert!((x - (centre - 5.0)).abs() < 1e-6, "the square's centre is the L's area centre: {x}");
    let (key_x, _, _, _) = place(&session, l);
    assert!((key_x - 0.0).abs() < 1e-9, "the key does not move: {key_x}");
}

/// The **vertical centre** by area uses the area centre's height.
#[test]
fn the_middle_alignment_may_use_the_area_centre() {
    let mut session = session();
    let _l = an_l(&mut session, 0.0, 0.0);
    let square = rectangle(&mut session, 200.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.align.objects", &json!({ "align": "middle", "by": "area" }))
        .expect("the paths are aligned");
    let (x, y, _, _) = place(&session, square);
    assert!((x - 200.0).abs() < 1e-9, "it does not move across: {x}");
    let centre = 1160.0 / 36.0;
    assert!((y - (centre - 5.0)).abs() < 1e-6, "the square's centre is the L's area centre: {y}");
}

/// A path with **no enclosed area** falls back to its bounds centre.
#[test]
fn a_path_with_no_area_falls_back_to_its_bounds_centre() {
    let mut session = session();
    let outcome = session
        .execute(
            "vector.path.create",
            &json!({ "anchors": [{ "x": 0.0, "y": 0.0 }, { "x": 100.0, "y": 0.0 }] }),
        )
        .expect("the line is added");
    let line = outcome.data["id"].as_u64().expect("the line has an id");
    let square = rectangle(&mut session, 200.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.align.objects", &json!({ "align": "centre", "by": "area" }))
        .expect("the paths are aligned");
    let (x, _, _, _) = place(&session, square);
    assert!((x - 45.0).abs() < 1e-6, "the line's bounds centre is fifty: {x}");
    let (line_x, _, _, _) = place(&session, line);
    assert!((line_x - 0.0).abs() < 1e-9, "the line does not move: {line_x}");
}

/// The **selection line** by area weighs the centres by area: the L's
/// 3600 and the square's 100 put the target at 136500/3700.
#[test]
fn the_selection_line_by_area_weighs_the_centres_by_area() {
    let mut session = session();
    let l = an_l(&mut session, 0.0, 0.0);
    let square = rectangle(&mut session, 200.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.align.objects", &json!({ "align": "centre", "line": "selection", "by": "area" }))
        .expect("the paths are aligned");
    let target = 136500.0 / 3700.0;
    let (x, _, _, _) = place(&session, square);
    assert!((x - (target - 5.0)).abs() < 1e-6, "the square's centre is the weighed centre: {x}");
    let (l_x, l_y, _, _) = place(&session, l);
    assert!((l_x - 0.0).abs() < 1e-9, "the key stays where it is: {l_x}");
    assert!((l_y - 0.0).abs() < 1e-9, "and not down: {l_y}");
}

/// The `by` parameter is **refused by name** when it is not a centre, and
/// the area centre is only used for the two centre alignments.
#[test]
fn an_unknown_centre_is_refused() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let _second = rectangle(&mut session, 40.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let message =
        error(&mut session, "vector.align.objects", json!({ "align": "centre", "by": "centre-of-mass" }));
    assert!(message.contains("centre-of-mass"), "the name is in the refusal: {message}");
    let message = error(&mut session, "vector.align.objects", json!({ "align": "left", "by": "area" }));
    assert!(message.contains("area"), "the refusal names the centre: {message}");
    let (x, _, _, _) = place(&session, first);
    assert!((x - 0.0).abs() < 1e-9, "nothing moved on a refusal: {x}");
}
