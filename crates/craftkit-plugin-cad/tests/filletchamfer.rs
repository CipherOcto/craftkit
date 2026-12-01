//! The **corner** of a polyline: rounded or broken, by a command.

use craftkit_sdk::serde_json::{Value as Json, json};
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

/// A **block** to put things in.
fn a_block(session: &mut Session) -> u64 {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    outcome.data["id"].as_u64().expect("the block has an id")
}

/// A **polyline** of three points: a corner in the middle.
fn a_polyline(session: &mut Session, block: u64) -> u64 {
    let outcome = session
        .execute(
            "cad.entity.polyline.add",
            &json!({
                "block": block,
                "name": "the path",
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 10.0, "y": 0.0 },
                    { "x": 10.0, "y": 10.0 },
                ],
            }),
        )
        .expect("the polyline is added");
    outcome.data["id"].as_u64().expect("the polyline has an id")
}

/// The **geometry** of an entity, read from the plan.
fn geometry_of(session: &mut Session, entity: u64) -> Json {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the entity is in the plan");
    item.value["geometry"].clone()
}

/// The **points** of a polyline, read from the plan.
fn points_of(session: &mut Session, entity: u64) -> Vec<(f64, f64)> {
    let geometry = geometry_of(session, entity);
    geometry["points"]
        .as_array()
        .expect("the polyline has points")
        .iter()
        .map(|point| {
            (point["x"].as_f64().expect("a point has an x"), point["y"].as_f64().expect("a point has a y"))
        })
        .collect()
}

/// A corner is **rounded** with an arc, and the polyline is cut in
/// two.
#[test]
fn a_corner_is_rounded_with_an_arc() {
    let mut session = session();
    let block = a_block(&mut session);
    let polyline = a_polyline(&mut session, block);
    let outcome = session
        .execute("cad.entity.fillet", &json!({ "entity": polyline, "corner": 1, "radius": 2.0 }))
        .expect("the corner is rounded");
    let first = outcome.data["entity"].as_u64().expect("the first part has an id");
    let other = outcome.data["other"].as_u64().expect("the second part has an id");
    let arc = outcome.data["arc"].as_u64().expect("the arc has an id");
    // The **arc**: its centre is at the right distance from the corner
    // and its ends are the tangent points.
    let geometry = geometry_of(&mut session, arc);
    assert_eq!(geometry["radius"], json!(2.0), "the arc has the radius that was asked for");
    let centre = (
        geometry["center"]["x"].as_f64().expect("the arc has a centre"),
        geometry["center"]["y"].as_f64().expect("the arc has a centre"),
    );
    // The centre is two from **each** edge: two along from the
    // vertical edge and two up from the horizontal one.
    assert!((centre.0 - 8.0).abs() < 1.0e-6, "and its centre is two from the vertical edge");
    assert!((centre.1 - 2.0).abs() < 1.0e-6, "and two from the horizontal one");
    // The **two parts**: the first ends at the tangent point and the
    // second starts at the other one.
    let before = points_of(&mut session, first);
    let after = points_of(&mut session, other);
    assert_eq!(before.len(), 2, "the first part has two points");
    assert_eq!(after.len(), 2, "and the second part has two");
    assert!((before[1].0 - 8.0).abs() < 1.0e-6, "and the first part ends at the tangent point");
    assert!((before[1].1 - 0.0).abs() < 1.0e-6, "on the first edge");
    assert!((after[0].0 - 10.0).abs() < 1.0e-6, "and the second part starts at the other one");
    assert!((after[0].1 - 2.0).abs() < 1.0e-6, "on the second edge");
}

/// A corner is **broken** with a straight cut.
#[test]
fn a_corner_is_broken_with_a_straight_cut() {
    let mut session = session();
    let block = a_block(&mut session);
    let polyline = a_polyline(&mut session, block);
    let outcome = session
        .execute("cad.entity.chamfer", &json!({ "entity": polyline, "corner": 1, "distance": 2.0 }))
        .expect("the corner is broken");
    let entity = outcome.data["entity"].as_u64().expect("the polyline has an id");
    let points = points_of(&mut session, entity);
    assert_eq!(points.len(), 4, "the polyline has the two points of the cut as well");
    assert!((points[1].0 - 8.0).abs() < 1.0e-6, "the cut is two before the corner");
    assert!((points[1].1 - 0.0).abs() < 1.0e-6, "on the first edge");
    assert!((points[2].0 - 10.0).abs() < 1.0e-6, "and two after it");
    assert!((points[2].1 - 2.0).abs() < 1.0e-6, "on the second edge");
}

/// A corner that is **not a corner** is refused.
#[test]
fn a_corner_that_is_not_a_corner_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let polyline = a_polyline(&mut session, block);
    let error = session
        .execute("cad.entity.fillet", &json!({ "entity": polyline, "corner": 0, "radius": 2.0 }))
        .expect_err("the end of a polyline is not a corner");
    assert!(error.to_string().contains("not a corner"), "and the error says why: {error}");
}

/// A **line** has no corner, and it is refused.
#[test]
fn a_line_has_no_corner() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.line.add",
            &json!({
                "block": block,
                "name": "the line",
                "from": { "x": 0.0, "y": 0.0 },
                "to": { "x": 10.0, "y": 0.0 },
            }),
        )
        .expect("the line is added");
    let line = outcome.data["id"].as_u64().expect("the line has an id");
    let error = session
        .execute("cad.entity.fillet", &json!({ "entity": line, "corner": 1, "radius": 2.0 }))
        .expect_err("a line has no corner");
    assert!(error.to_string().contains("vertex of a polyline"), "and the error says why: {error}");
}

/// A fillet that is **longer than the edge** it is on is refused.
#[test]
fn a_fillet_longer_than_the_edge_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let polyline = a_polyline(&mut session, block);
    let error = session
        .execute("cad.entity.fillet", &json!({ "entity": polyline, "corner": 1, "radius": 50.0 }))
        .expect_err("the fillet does not fit");
    assert!(error.to_string().contains("longer than the edge"), "and the error says why: {error}");
}

/// A **radius of nothing** is refused.
#[test]
fn a_radius_of_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let polyline = a_polyline(&mut session, block);
    let error = session
        .execute("cad.entity.fillet", &json!({ "entity": polyline, "corner": 1, "radius": 0.0 }))
        .expect_err("a radius of nothing is not a radius");
    assert!(error.to_string().contains("above nothing"), "and the error says why: {error}");
}
