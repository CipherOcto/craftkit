//! **Push Together**: slide paths along an axis until their outlines touch.

use craftkit_sdk::serde_json::{Value as Json, json};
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

/// A **closed path** through the points, and its id.
fn polygon(session: &mut Session, points: &[(f64, f64)]) -> u64 {
    let anchors: Vec<Json> = points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
    let outcome = session
        .execute("vector.path.create", &json!({ "anchors": anchors, "closed": true }))
        .expect("the path is added");
    outcome.data["id"].as_u64().expect("the path has an id")
}

/// The **place** of a path.
fn place(session: &Session, id: u64) -> (f64, f64, f64, f64) {
    let node = session.document().node(id).expect("the path is there");
    let rect = node.rect.expect("the path has a place");
    (rect.x, rect.y, rect.w, rect.h)
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: Json) -> String {
    session.execute(command, &params).expect_err("the command is refused").to_string()
}

/// Two rectangles slide **together horizontally** until their sides touch.
#[test]
fn two_rectangles_slide_together_until_their_sides_touch() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 40.0, 3.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let outcome =
        session.execute("vector.path.push.together", &json!({})).expect("the paths are pushed together");
    assert_eq!(outcome.data["key"].as_u64(), Some(first), "the first stays put");
    let (x, _, _, _) = place(&session, first);
    assert!((x - 0.0).abs() < 1e-9, "the key does not move: {x}");
    let (x, y, _, _) = place(&session, second);
    assert!((x - 10.0).abs() < 1e-9, "the second touches the first: {x}");
    assert!((y - 3.0).abs() < 1e-9, "and keeps its height: {y}");
}

/// The **spacing** is left between the outlines.
#[test]
fn the_spacing_is_left_between_the_outlines() {
    let mut session = session();
    let _first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 40.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.path.push.together", &json!({ "spacing": 2.0 }))
        .expect("the paths are pushed together");
    let (x, _, _, _) = place(&session, second);
    assert!((x - 12.0).abs() < 1e-9, "there are two units of gap: {x}");
}

/// The axis may be **vertical**.
#[test]
fn the_paths_may_be_pushed_together_vertically() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 3.0, 40.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.path.push.together", &json!({ "axis": "vertical" }))
        .expect("the paths are pushed together");
    let (x, y, _, _) = place(&session, second);
    assert!((x - 3.0).abs() < 1e-9, "it keeps its place across: {x}");
    assert!((y - 10.0).abs() < 1e-9, "its top touches the first's bottom: {y}");
    let (_, key_y, _, _) = place(&session, first);
    assert!((key_y - 0.0).abs() < 1e-9, "the key does not move: {key_y}");
}

/// A **slanted** side meets the corner of the other path: the boxes overlap.
#[test]
fn a_slanted_side_meets_the_corner_of_the_other_path() {
    let mut session = session();
    let triangle = polygon(&mut session, &[(0.0, 0.0), (100.0, 100.0), (0.0, 100.0)]);
    let square = rectangle(&mut session, 300.0, 20.0, 30.0, 30.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.path.push.together", &json!({})).expect("the paths are pushed together");
    let (x, _, _, _) = place(&session, square);
    assert!((x - 50.0).abs() < 1e-6, "the square's corner meets the slant: {x}");
    let (key_x, _, _, _) = place(&session, triangle);
    assert!((key_x - 0.0).abs() < 1e-9, "the triangle does not move: {key_x}");
}

/// A **point** goes into the **notch** of the other path.
#[test]
fn a_point_goes_into_a_notch() {
    let mut session = session();
    let notched =
        polygon(&mut session, &[(0.0, 0.0), (100.0, 0.0), (40.0, 50.0), (100.0, 100.0), (0.0, 100.0)]);
    let pointed = polygon(&mut session, &[(200.0, 50.0), (260.0, 0.0), (260.0, 100.0)]);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.path.push.together", &json!({})).expect("the paths are pushed together");
    let (x, _, _, _) = place(&session, pointed);
    assert!((x - 40.0).abs() < 1e-6, "the point reaches the notch: {x}");
    let (key_x, _, _, _) = place(&session, notched);
    assert!((key_x - 0.0).abs() < 1e-9, "the notched path does not move: {key_x}");
}

/// The **key** stays put and the path before it comes to it.
#[test]
fn the_paths_before_the_key_come_to_it() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 100.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let outcome = session
        .execute("vector.path.push.together", &json!({ "key": second }))
        .expect("the paths are pushed together");
    assert_eq!(outcome.data["key"].as_u64(), Some(second), "the key is the one named");
    let (x, _, _, _) = place(&session, first);
    assert!((x - 90.0).abs() < 1e-9, "the first touches the key's left side: {x}");
    let (key_x, _, _, _) = place(&session, second);
    assert!((key_x - 100.0).abs() < 1e-9, "the key does not move: {key_x}");
}

/// A path that leans over another **in its way** stops just after the
/// other's start, keeping their order.
#[test]
fn a_path_does_not_pass_the_start_of_the_one_before_it() {
    let mut session = session();
    let _square = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let arm = polygon(
        &mut session,
        &[(100.0, 12.0), (170.0, 12.0), (170.0, 0.0), (190.0, 0.0), (190.0, 20.0), (100.0, 20.0)],
    );
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.path.push.together", &json!({})).expect("the paths are pushed together");
    let (x, _, _, _) = place(&session, arm);
    assert!((x - 0.001).abs() < 1e-9, "the starts stay a line apart: {x}");
}

/// Two paths that only **share an edge across the axis** pass each other
/// and both stay where they are.
#[test]
fn paths_that_do_not_share_a_span_do_not_touch() {
    let mut session = session();
    let upper = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let lower = rectangle(&mut session, 50.0, 10.0 - 1e-12, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let outcome =
        session.execute("vector.path.push.together", &json!({})).expect("the paths are pushed together");
    assert_eq!(outcome.data["moved"].as_array().map(Vec::len), Some(0), "nothing moves");
    let (x, _, _, _) = place(&session, upper);
    assert!((x - 0.0).abs() < 1e-9, "the upper stays: {x}");
    let (x, _, _, _) = place(&session, lower);
    assert!((x - 50.0).abs() < 1e-9, "the lower stays: {x}");
}

/// The axis, the key and the selection are **refused by name** when they
/// are not valid.
#[test]
fn an_unknown_axis_or_key_is_refused() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 40.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let message = error(&mut session, "vector.path.push.together", json!({ "axis": "diagonal" }));
    assert!(message.contains("diagonal"), "the axis is named: {message}");
    let message = error(&mut session, "vector.path.push.together", json!({ "key": 9999 }));
    assert!(message.contains("9999"), "the key is named: {message}");
    session.execute("select.none", &json!({})).expect("nothing is selected");
    let message = error(&mut session, "vector.path.push.together", json!({}));
    assert!(message.contains("two paths"), "the selection is named: {message}");
    let _ = (first, second);
}
