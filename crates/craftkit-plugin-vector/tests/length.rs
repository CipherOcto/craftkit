//! The **length** of a path: measured as it is drawn, and scaled to a
//! length.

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

/// A **path** of two anchors, a hundred units long.
fn a_line(session: &mut Session) -> u64 {
    let outcome = session
        .execute(
            "vector.path.create",
            &json!({ "anchors": [{ "x": 0.0, "y": 0.0 }, { "x": 100.0, "y": 0.0 }] }),
        )
        .expect("the path is added");
    outcome.data["id"].as_u64().expect("the path has an id")
}

/// A **rectangle**, ten by ten.
fn a_rectangle(session: &mut Session) -> u64 {
    let outcome = session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the rectangle is added");
    outcome.data["id"].as_u64().expect("the rectangle has an id")
}

/// The **length** the command reports.
fn length(session: &mut Session, path: u64) -> f64 {
    session
        .execute("vector.path.length", &json!({ "path": path }))
        .expect("the length is measured")
        .data["length"]
        .as_f64()
        .expect("the length is a number")
}

/// The **place** of a path.
fn place(session: &Session, path: u64) -> (f64, f64, f64, f64) {
    let node = session.document().node(path).expect("the path is there");
    let rect = node.rect.expect("the path has a place");
    (rect.x, rect.y, rect.w, rect.h)
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: Json) -> String {
    session.execute(command, &params).expect_err("the command is refused").to_string()
}

/// A **line** is as long as the distance between its ends.
#[test]
fn the_length_of_a_line_is_the_distance_between_its_ends() {
    let mut session = session();
    let line = a_line(&mut session);
    let measured = length(&mut session, line);
    assert!((measured - 100.0).abs() < 1e-9, "the line is a hundred long: {measured}");
}

/// A **closed** rectangle is as long as its four sides.
#[test]
fn the_length_of_a_rectangle_is_its_perimeter() {
    let mut session = session();
    let rectangle = a_rectangle(&mut session);
    let measured = length(&mut session, rectangle);
    assert!((measured - 40.0).abs() < 1e-9, "the rectangle is forty round: {measured}");
}

/// A path is **scaled to a length** about the centre of its bounds, which
/// stays put.
#[test]
fn a_path_is_scaled_to_a_length_about_its_centre() {
    let mut session = session();
    let line = a_line(&mut session);
    let outcome = session
        .execute("vector.path.set.length", &json!({ "path": line, "length": 50.0 }))
        .expect("the path is scaled");
    assert!((outcome.data["factor"].as_f64().expect("a factor") - 0.5).abs() < 1e-9, "the scale is a half");
    let about = &outcome.data["about"];
    assert!((about["x"].as_f64().expect("a number") - 50.0).abs() < 1e-9, "about the middle across");
    assert!((about["y"].as_f64().expect("a number") - 0.0).abs() < 1e-9, "and down");
    let measured = length(&mut session, line);
    assert!((measured - 50.0).abs() < 1e-6, "the path is fifty long afterwards: {measured}");
    let (x, y, w, h) = place(&session, line);
    assert!((x - 25.0).abs() < 1e-6, "its start moved in: {x}");
    assert!((y - 0.0).abs() < 1e-6, "and it did not move down: {y}");
    assert!((w - 50.0).abs() < 1e-6, "it is fifty wide: {w}");
    assert!((h - 0.0).abs() < 1e-6, "and flat: {h}");
}

/// A path is **scaled about the point it is given**.
#[test]
fn a_path_is_scaled_to_a_length_about_the_point_it_is_given() {
    let mut session = session();
    let line = a_line(&mut session);
    let outcome = session
        .execute(
            "vector.path.set.length",
            &json!({ "path": line, "length": 200.0, "about": { "x": 0.0, "y": 0.0 } }),
        )
        .expect("the path is scaled");
    assert!((outcome.data["factor"].as_f64().expect("a factor") - 2.0).abs() < 1e-9, "the scale is two");
    let measured = length(&mut session, line);
    assert!((measured - 200.0).abs() < 1e-6, "the path is two hundred long: {measured}");
    let (x, y, w, h) = place(&session, line);
    assert!((x - 0.0).abs() < 1e-6, "the point it scales about stayed: {x}");
    assert!((y - 0.0).abs() < 1e-6, "across and down: {y}");
    assert!((w - 200.0).abs() < 1e-6, "and it is two hundred wide: {w}");
    assert!((h - 0.0).abs() < 1e-6, "and flat: {h}");
}

/// A **curve** is measured by its samples, and it scales to a length too.
#[test]
fn a_curve_is_measured_and_scaled_to_a_length() {
    let mut session = session();
    let outcome = session
        .execute("vector.ellipse", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the ellipse is added");
    let ellipse = outcome.data["id"].as_u64().expect("the ellipse has an id");
    let measured = length(&mut session, ellipse);
    // A circle of diameter ten is about 31.4 round; the length is
    // sampled from the curves, so it is near and not exact.
    assert!(
        (measured - std::f64::consts::PI * 10.0).abs() < 0.05,
        "the circle is about pi times ten: {measured}"
    );
    session
        .execute("vector.path.set.length", &json!({ "path": ellipse, "length": 100.0 }))
        .expect("the ellipse is scaled");
    let scaled = length(&mut session, ellipse);
    assert!((scaled - 100.0).abs() < 1e-6, "the curve is a hundred long afterwards: {scaled}");
}

/// A **modifier** is part of the path as it is drawn.
#[test]
fn a_trimmed_path_is_measured_as_it_is_drawn() {
    let mut session = session();
    let line = a_line(&mut session);
    session
        .execute("vector.modifier.trim", &json!({ "node": line, "start": 10.0, "end": 90.0 }))
        .expect("the trim is set");
    let measured = length(&mut session, line);
    assert!((measured - 80.0).abs() < 1e-6, "eighty of the hundred are drawn: {measured}");
}

/// What has no length, or a length it cannot take, is refused by name.
#[test]
fn what_cannot_be_scaled_to_a_length_is_refused_by_name() {
    let mut session = session();
    let line = a_line(&mut session);
    let message = error(&mut session, "vector.path.set.length", json!({ "path": line, "length": 0.0 }));
    assert!(message.contains("0.01 or more"), "a length of nothing is refused: {message}");
    let message = error(&mut session, "vector.path.set.length", json!({ "path": line, "length": 0.001 }));
    assert!(message.contains("0.01 or more"), "and a length below the shortest: {message}");
    let message =
        error(&mut session, "vector.path.set.length", json!({ "path": 999_999u64, "length": 10.0 }));
    assert!(message.contains("there is no node"), "a missing path is refused: {message}");
    let outcome = session
        .execute(
            "vector.path.create",
            &json!({ "anchors": [{ "x": 0.0, "y": 0.0 }, { "x": 0.0, "y": 0.0 }] }),
        )
        .expect("the empty path is added");
    let empty = outcome.data["id"].as_u64().expect("the path has an id");
    let message = error(&mut session, "vector.path.set.length", json!({ "path": empty, "length": 10.0 }));
    assert!(message.contains("no length to set"), "a path of no length is refused: {message}");
    let message = error(
        &mut session,
        "vector.path.set.length",
        json!({ "path": line, "length": 10.0, "about": { "x": 0.0 } }),
    );
    assert!(message.contains("across and down"), "a point without a down is refused: {message}");
    let message = error(&mut session, "vector.path.length", json!({ "path": 999_999u64 }));
    assert!(message.contains("there is no node"), "a missing path has no length: {message}");
}
