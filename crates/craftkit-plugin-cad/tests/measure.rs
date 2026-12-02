//! The **measure** of a path: how far apart two points are, how long the
//! boundary of a shape is, and how much room it takes.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_cad::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the cad battery.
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

/// A **drawing** with a **block** in it.
fn a_block(session: &mut Session) -> u64 {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    outcome.data["id"].as_u64().expect("the block has an id")
}

/// A **closed polyline** of points in a block.
fn a_closed_polyline(session: &mut Session, block: u64, points: Vec<(f64, f64)>) -> u64 {
    let listed: Vec<craftkit_sdk::serde_json::Value> =
        points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
    let outcome = session
        .execute(
            "cad.entity.polyline.add",
            &json!({
                "block": block,
                "name": "the polyline",
                "points": listed,
                "closed": true,
            }),
        )
        .expect("the polyline is added");
    outcome.data["id"].as_u64().expect("the polyline has an id")
}

/// The **distance** between two points.
fn distance(session: &mut Session, points: Vec<(f64, f64)>) -> f64 {
    let listed: Vec<craftkit_sdk::serde_json::Value> =
        points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
    let outcome = session
        .execute("cad.measure.path.distance", &json!({ "points": listed }))
        .expect("the distance is measured");
    outcome.data["distance"].as_f64().expect("the distance is a number")
}

/// The **perimeter** of a closed path.
fn perimeter(session: &mut Session, points: Vec<(f64, f64)>) -> f64 {
    let listed: Vec<craftkit_sdk::serde_json::Value> =
        points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
    let outcome = session
        .execute("cad.measure.path.perimeter", &json!({ "points": listed }))
        .expect("the perimeter is measured");
    outcome.data["perimeter"].as_f64().expect("the perimeter is a number")
}

/// The **area** a closed path encloses.
fn area(session: &mut Session, points: Vec<(f64, f64)>) -> f64 {
    let listed: Vec<craftkit_sdk::serde_json::Value> =
        points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
    let outcome =
        session.execute("cad.measure.path.area", &json!({ "points": listed })).expect("the area is measured");
    outcome.data["area"].as_f64().expect("the area is a number")
}

/// The **distance** between two points is the length of the line between
/// them, and it is the **same answer** the tree gives for that line.
#[test]
fn the_distance_between_two_points_is_the_length_of_the_line_between_them() {
    let mut session = session();
    let measured = distance(&mut session, vec![(0.0, 0.0), (3.0, 4.0)]);
    assert!((measured - 5.0).abs() < 1e-9, "the two points are five apart, and it says {}", measured);

    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.line.add",
            &json!({
                "block": block,
                "name": "the line",
                "from": { "x": 0.0, "y": 0.0 },
                "to": { "x": 3.0, "y": 4.0 },
            }),
        )
        .expect("the line is added");
    let line = outcome.data["id"].as_u64().expect("the line has an id");
    let outcome =
        session.execute("cad.measure.length", &json!({ "entity": line })).expect("the length is measured");
    let length = outcome.data["length"].as_f64().expect("the length is a number");
    assert!((measured - length).abs() < 1e-9, "the path says {} and the line says {}", measured, length);
}

/// A distance of **two** points and no more: one point is not a
/// distance, and three are a path and not a distance.
#[test]
fn a_distance_of_the_wrong_number_of_points_is_refused() {
    let mut session = session();
    let value = session
        .execute("cad.measure.path.distance", &json!({ "points": [{ "x": 0.0, "y": 0.0 }] }))
        .expect_err("a distance of one point is refused");
    assert!(value.to_string().contains("two points"), "the refusal says why, and it says {}", value);

    let value = session
        .execute(
            "cad.measure.path.distance",
            &json!({
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 1.0, "y": 0.0 },
                    { "x": 2.0, "y": 0.0 },
                ],
            }),
        )
        .expect_err("a distance of three points is refused");
    assert!(value.to_string().contains("two points"), "the refusal says why, and it says {}", value);
}

/// Two points that are the **same** point are not a distance.
#[test]
fn a_distance_between_two_points_that_are_the_same_point_is_refused() {
    let mut session = session();
    let value = session
        .execute(
            "cad.measure.path.distance",
            &json!({
                "points": [
                    { "x": 2.0, "y": 2.0 },
                    { "x": 2.0, "y": 2.0 },
                ],
            }),
        )
        .expect_err("a distance of no length is refused");
    assert!(value.to_string().contains("two points"), "the refusal says why, and it says {}", value);
}

/// The **perimeter** of a closed path is every edge of its boundary, and
/// it is the **same answer** the tree gives for the polyline of those
/// points.
#[test]
fn the_perimeter_of_a_closed_path_is_the_length_of_its_boundary() {
    let mut session = session();
    let closed = vec![(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0), (0.0, 0.0)];
    let measured = perimeter(&mut session, closed.clone());
    assert!((measured - 14.0).abs() < 1e-9, "the perimeter is fourteen, and it says {}", measured);

    let block = a_block(&mut session);
    let polyline =
        a_closed_polyline(&mut session, block, vec![(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)]);
    let outcome = session
        .execute("cad.measure.length", &json!({ "entity": polyline }))
        .expect("the length is measured");
    let length = outcome.data["length"].as_f64().expect("the length is a number");
    assert!((measured - length).abs() < 1e-9, "the path says {} and the polyline says {}", measured, length);
}

/// A path that does not close has **no perimeter**: a perimeter is of a
/// closed boundary.
#[test]
fn the_perimeter_of_a_path_that_does_not_close_is_refused() {
    let mut session = session();
    let value = session
        .execute(
            "cad.measure.path.perimeter",
            &json!({
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 4.0, "y": 0.0 },
                    { "x": 4.0, "y": 3.0 },
                ],
            }),
        )
        .expect_err("the perimeter of an open path is refused");
    assert!(value.to_string().contains("does not close"), "the refusal says why, and it says {}", value);
}

/// The **area** of a closed path is the area it encloses, and it is the
/// **same answer** the tree gives for the polyline of those points.
#[test]
fn the_area_of_a_closed_path_is_the_area_it_encloses() {
    let mut session = session();
    let closed = vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (0.0, 0.0)];
    let measured = area(&mut session, closed);
    assert!((measured - 16.0).abs() < 1e-9, "the square is sixteen big, and it says {}", measured);

    let block = a_block(&mut session);
    let polyline =
        a_closed_polyline(&mut session, block, vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]);
    let outcome =
        session.execute("cad.measure.area", &json!({ "entity": polyline })).expect("the area is measured");
    let entity_area = outcome.data["area"].as_f64().expect("the area is a number");
    assert!(
        (measured - entity_area).abs() < 1e-9,
        "the path says {} and the polyline says {}",
        measured,
        entity_area
    );
}

/// A path that does not close encloses **nothing**, and it is refused
/// rather than answered with a zero.
#[test]
fn the_area_of_a_path_that_does_not_close_is_refused() {
    let mut session = session();
    let value = session
        .execute(
            "cad.measure.path.area",
            &json!({
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 4.0, "y": 0.0 },
                    { "x": 4.0, "y": 4.0 },
                ],
            }),
        )
        .expect_err("the area of an open path is refused");
    assert!(value.to_string().contains("does not close"), "the refusal says why, and it says {}", value);
}

/// Fewer than three points enclose **nothing**.
#[test]
fn the_area_of_a_path_of_fewer_than_three_points_is_refused() {
    let mut session = session();
    let value = session
        .execute(
            "cad.measure.path.area",
            &json!({
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 4.0, "y": 0.0 },
                    { "x": 0.0, "y": 0.0 },
                ],
            }),
        )
        .expect_err("the area of two points is refused");
    assert!(value.to_string().contains("fewer than three"), "the refusal says why, and it says {}", value);
}

/// The boundary of a path that **crosses itself** encloses no area, and
/// it is refused.
#[test]
fn the_area_of_a_path_whose_boundary_crosses_itself_is_refused() {
    let mut session = session();
    let value = session
        .execute(
            "cad.measure.path.area",
            &json!({
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 4.0, "y": 4.0 },
                    { "x": 4.0, "y": 0.0 },
                    { "x": 0.0, "y": 4.0 },
                    { "x": 0.0, "y": 0.0 },
                ],
            }),
        )
        .expect_err("the area of a crossed boundary is refused");
    assert!(value.to_string().contains("cross itself"), "the refusal says why, and it says {}", value);
}

/// The vertices of a path are **different points**.
#[test]
fn the_area_of_a_path_with_a_repeated_vertex_is_refused() {
    let mut session = session();
    let value = session
        .execute(
            "cad.measure.path.area",
            &json!({
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 4.0, "y": 0.0 },
                    { "x": 4.0, "y": 0.0 },
                    { "x": 0.0, "y": 0.0 },
                ],
            }),
        )
        .expect_err("the area of a repeated vertex is refused");
    assert!(value.to_string().contains("different points"), "the refusal says why, and it says {}", value);
}

/// A point that is **not** a point is refused: the points of a path are
/// in the world's units.
#[test]
fn a_path_with_a_point_that_is_not_a_point_is_refused() {
    let mut session = session();
    let value = session
        .execute(
            "cad.measure.path.distance",
            &json!({
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": "far", "y": 4.0 },
                ],
            }),
        )
        .expect_err("a point that is not a point is refused");
    assert!(value.to_string().contains("world's units"), "the refusal says why, and it says {}", value);
}

/// A path of more points than the tree holds is **refused**, and it is
/// not measured first.
#[test]
fn a_path_of_too_many_points_is_refused() {
    let mut session = session();
    let mut listed: Vec<craftkit_sdk::serde_json::Value> = Vec::with_capacity(2049);
    for index in 0..2049 {
        listed.push(json!({ "x": index as f64, "y": 0.0 }));
    }
    let value = session
        .execute("cad.measure.path.distance", &json!({ "points": listed }))
        .expect_err("a path of too many points is refused");
    assert!(value.to_string().contains("at most"), "the refusal says why, and it says {}", value);
}
