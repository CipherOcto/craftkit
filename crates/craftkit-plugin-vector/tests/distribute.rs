//! The **distribute** of objects along a span.
//!
//! The objects of a selection are spread evenly, and the first and the
//! last of the span stay put.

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
fn place(session: &Session, id: u64) -> (f64, f64) {
    let node = session.document().node(id).expect("the path is there");
    let rect = node.rect.expect("the path has a place");
    (rect.x, rect.y)
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: craftkit_sdk::serde_json::Value) -> String {
    let failure = session.execute(command, &params).expect_err("the command is refused");
    failure.to_string()
}

/// Three objects are spread **evenly** over the span.
#[test]
fn three_objects_are_spread_evenly() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let between = rectangle(&mut session, 30.0, 0.0, 10.0, 10.0);
    let last = rectangle(&mut session, 100.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.distribute.objects", &json!({ "axis": "horizontal" }))
        .expect("the paths are spread");
    let (x, _) = place(&session, between);
    let (first_x, _) = place(&session, first);
    let (last_x, _) = place(&session, last);
    assert!((first_x - 0.0).abs() < 0.001, "the first stays put: {first_x}");
    assert!((last_x - 100.0).abs() < 0.001, "and the last: {last_x}");
    assert!((x - 50.0).abs() < 0.001, "and the one between them is in the middle: {x}");
}

/// The objects are spread in **their order along the axis**.
#[test]
fn the_objects_are_spread_in_their_order_along_the_axis() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let between = rectangle(&mut session, 30.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 100.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.distribute.objects", &json!({ "axis": "horizontal" }))
        .expect("the paths are spread");
    let (x, _) = place(&session, between);
    assert!((x - 50.0).abs() < 0.001, "the one between them is in the middle of the span: {x}");
}

/// The objects are spread **down** when the axis is vertical.
#[test]
fn the_objects_are_spread_down() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let between = rectangle(&mut session, 0.0, 30.0, 10.0, 10.0);
    rectangle(&mut session, 0.0, 100.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.distribute.objects", &json!({ "axis": "vertical" }))
        .expect("the paths are spread");
    let (_, y) = place(&session, between);
    assert!((y - 50.0).abs() < 0.001, "the one between them is in the middle of the span: {y}");
}

/// With **two** paths nothing moves: they are the ends of the span.
#[test]
fn with_two_paths_nothing_moves() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 50.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.distribute.objects", &json!({ "axis": "horizontal" }))
        .expect("the paths are spread");
    let (x, _) = place(&session, first);
    let (other, _) = place(&session, second);
    assert!((x - 0.0).abs() < 0.001, "the first stays put: {x}");
    assert!((other - 50.0).abs() < 0.001, "and the last: {other}");
}

/// One path has **no span** to be spread over.
#[test]
fn one_path_has_no_span_to_be_spread_over() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the path is selected");
    let message = error(&mut session, "vector.distribute.objects", json!({ "axis": "horizontal" }));
    assert!(message.contains("nothing to distribute"), "the error says why: {message}");
}

/// An axis that is **not one** is refused by name.
#[test]
fn an_axis_that_is_not_one_is_refused() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 50.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let message = error(&mut session, "vector.distribute.objects", json!({ "axis": "sideways" }));
    assert!(message.contains("sideways"), "the error names it: {message}");
}

/// An edge that is **not one** of the axis's is refused by name.
#[test]
fn an_edge_that_is_not_one_is_refused() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 50.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let message =
        error(&mut session, "vector.distribute.objects", json!({ "axis": "horizontal", "edge": "top" }));
    assert!(message.contains("top"), "the error names it: {message}");
}
