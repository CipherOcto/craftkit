//! The **polygon**: a closed shape with an arbitrary number of sides.
//!
//! A polygon is either its **vertices** or the facts a regular polygon
//! is made of, and its edges always close: the last side joins the
//! last vertex to the first one.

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

/// A polygon may be put in a block, and its **edges close**.
#[test]
fn a_polygon_may_be_put_in_a_block() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.polygon.add",
            &json!({
                "block": block,
                "name": "the polygon",
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 10.0, "y": 0.0 },
                    { "x": 10.0, "y": 4.0 },
                ],
            }),
        )
        .expect("the polygon is added");
    let entity = outcome.data["id"].as_u64().expect("the polygon has an id");
    let node = session.document().node(entity).expect("the polygon is there");
    assert_eq!(node.kind, "cad.entity.polygon", "it is a polygon");
    // The **length** of a polygon is its perimeter, and the last side
    // joins the last vertex to the first one: 10 + 4 + the diagonal
    // back to the start.
    let measured =
        session.execute("cad.measure.length", &json!({ "entity": entity })).expect("the length is measured");
    let length = measured.data["length"].as_f64().expect("the length is a number");
    let diagonal = (10.0_f64 * 10.0 + 4.0 * 4.0).sqrt();
    assert!((length - (14.0 + diagonal)).abs() < 1e-9, "the perimeter closes: {length}");
}

/// The **area** of a polygon is the area it encloses.
#[test]
fn the_area_of_a_polygon_is_the_area_it_encloses() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.polygon.add",
            &json!({
                "block": block,
                "name": "the polygon",
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 10.0, "y": 0.0 },
                    { "x": 10.0, "y": 4.0 },
                    { "x": 0.0, "y": 4.0 },
                ],
            }),
        )
        .expect("the polygon is added");
    let entity = outcome.data["id"].as_u64().expect("the polygon has an id");
    let measured =
        session.execute("cad.measure.area", &json!({ "entity": entity })).expect("the area is measured");
    let area = measured.data["area"].as_f64().expect("the area is a number");
    assert!((area - 40.0).abs() < 1e-9, "the area is forty, and it says {area}");
}

/// A **regular** polygon is the vertices its facts make.
#[test]
fn a_regular_polygon_is_the_vertices_its_facts_make() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.polygon.add",
            &json!({
                "block": block,
                "name": "the hexagon",
                "sides": 6,
                "center": { "x": 0.0, "y": 0.0 },
                "radius": 10.0,
                "inscribed": true,
                "angle": 0.0,
            }),
        )
        .expect("the polygon is added");
    let entity = outcome.data["id"].as_u64().expect("the polygon has an id");
    // The **box** of a hexagon of radius ten with a vertex at zero
    // degrees: it is twenty wide, and it is ten tall and not more.
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the polygon is in the plan");
    let width = item.value["extents"]["max"]["x"].as_f64().expect("the box has a max");
    assert!((width - 10.0).abs() < 1e-9, "the hexagon is ten wide: {width}");
    let height = item.value["extents"]["max"]["y"].as_f64().expect("the box has a max");
    assert!((height - 8.660254037844386).abs() < 1e-6, "and it is as tall as a hexagon: {height}");
}

/// A polygon of **too few points** is refused.
#[test]
fn a_polygon_of_too_few_points_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.polygon.add",
            &json!({
                "block": block,
                "name": "the polygon",
                "points": [{ "x": 0.0, "y": 0.0 }, { "x": 1.0, "y": 1.0 }],
            }),
        )
        .expect_err("two points are not a polygon");
    assert!(error.to_string().contains("three sides"), "and the error says why: {error}");
}

/// A polygon with **neither** vertices nor facts is refused.
#[test]
fn a_polygon_with_neither_vertices_nor_facts_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute("cad.entity.polygon.add", &json!({ "block": block, "name": "the polygon" }))
        .expect_err("a polygon is made of something");
    assert!(error.to_string().contains("its vertices or of its sides"), "and the error says why: {error}");
}
