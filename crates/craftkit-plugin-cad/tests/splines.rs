//! The **spline**: a curve that runs through the points it is given.
//!
//! The reference's spline is a NURBS — knots, weights and a degree —
//! and this tree's is not: the tree's rule is that the tree's own rules
//! win, and a curve that passes through the points it is given is a
//! curve the tree can draw, hit and measure.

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

/// A **drawing** with a **block** in it: the drawing, and the block.
fn a_block(session: &mut Session) -> (u64, u64) {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    let block = outcome.data["id"].as_u64().expect("the block has an id");
    (drawing, block)
}

/// The three points of a curve that bends.
fn control() -> craftkit_sdk::serde_json::Value {
    json!([
        { "x": 0.0, "y": 0.0 },
        { "x": 10.0, "y": 20.0 },
        { "x": 20.0, "y": 0.0 },
    ])
}

/// A **spline** may be put in a block.
#[test]
fn a_spline_may_be_put_in_a_block() {
    let mut session = session();
    let (_drawing, block) = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.spline.add",
            &json!({ "block": block, "name": "the curve", "control": control() }),
        )
        .expect("the spline is added");
    let entity = outcome.data["id"].as_u64().expect("the spline has an id");
    let node = session.document().node(entity).expect("the spline is there");
    assert_eq!(node.kind, "cad.entity.spline", "it is a spline");
}

/// The curve runs **through** the points it is given: the box of the
/// spline is the box of the curve, and the curve bends above the
/// points.
#[test]
fn the_curve_runs_through_the_points_it_is_given() {
    let mut session = session();
    let (_drawing, block) = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.spline.add",
            &json!({ "block": block, "name": "the curve", "control": control() }),
        )
        .expect("the spline is added");
    let entity = outcome.data["id"].as_u64().expect("the spline has an id");
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the spline is in the plan");
    let extents = &item.value["extents"];
    let x = extents["min"]["x"].as_f64().expect("the box has a min");
    let x_max = extents["max"]["x"].as_f64().expect("the box has a max");
    let y_max = extents["max"]["y"].as_f64().expect("the box has a max");
    // The curve starts at the first point and ends at the last.
    assert!((x - 0.0).abs() < 1e-9, "the curve starts at the first point");
    assert!((x_max - 20.0).abs() < 1e-9, "and ends at the last");
    // And it runs through the middle point, which is at twenty.
    assert!((y_max - 20.0).abs() < 1e-9, "the curve runs through the point it was given");
}

/// A spline of **no points** is refused.
#[test]
fn a_spline_of_no_points_is_refused() {
    let mut session = session();
    let (_drawing, block) = a_block(&mut session);
    let error = session
        .execute("cad.entity.spline.add", &json!({ "block": block, "name": "the curve", "control": [] }))
        .expect_err("a spline is made of points");
    assert!(
        error.to_string().contains("a spline is made of points"),
        "the refusal says what is wrong: {error}"
    );
}

/// A spline whose points are **not points** is refused.
#[test]
fn a_spline_of_something_that_is_not_points_is_refused() {
    let mut session = session();
    let (_drawing, block) = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.spline.add",
            &json!({ "block": block, "name": "the curve", "control": [{ "x": "here", "y": 0.0 }] }),
        )
        .expect_err("a control point is a point");
    assert!(
        error.to_string().contains("a point in the world's units"),
        "the refusal says what is wrong: {error}"
    );
}

/// A spline **round-trips** through a DXF file.
#[test]
fn a_spline_round_trips_through_a_dxf_file() {
    let mut session = session();
    let (drawing, block) = a_block(&mut session);
    session
        .execute(
            "cad.entity.spline.add",
            &json!({ "block": block, "name": "the curve", "control": control() }),
        )
        .expect("the spline is added");
    let path = craftkit_scratch::file(&format!("craftkit-v2-cadspline-{}", std::process::id()))
        .expect("the scratch is made");
    session
        .execute("cad.export.dxf", &json!({ "path": path.to_string_lossy(), "drawing": drawing }))
        .expect("the drawing is written");
    let text = std::fs::read_to_string(&path).expect("the file is there");
    assert!(text.contains("SPLINE"), "the file holds a spline");
    assert!(text.contains("\n10\n20\n"), "and it holds the point that was given");

    let mut other = self::session();
    let outcome = other
        .execute("cad.import.dxf", &json!({ "path": path.to_string_lossy(), "name": "the drawing again" }))
        .expect("the drawing is read");
    let drawing = outcome.data["drawing"].as_u64().expect("the drawing has an id: {outcome:?}");
    let node = other.document().node(drawing).expect("the drawing is there");
    let block = node.children.iter().find(|child| child.kind == "cad.block").expect("there is a block");
    let spline =
        block.children.iter().find(|child| child.kind == "cad.entity.spline").expect("there is a spline");
    assert_eq!(
        spline.data["geometry"]["control"][1],
        json!({ "x": 10.0, "y": 20.0 }),
        "the spline came back with its points: {spline:?}"
    );
}
