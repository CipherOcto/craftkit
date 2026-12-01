//! The **offset** of a curve.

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

/// A **line** in a block.
fn a_line(session: &mut Session, block: u64, name: &str, from: (f64, f64), to: (f64, f64)) -> u64 {
    let outcome = session
        .execute(
            "cad.entity.line.add",
            &json!({
                "block": block,
                "name": name,
                "from": { "x": from.0, "y": from.1 },
                "to": { "x": to.0, "y": to.1 },
            }),
        )
        .expect("the line is added");
    outcome.data["id"].as_u64().expect("the line has an id")
}

/// The **geometry** of an entity, read from the plan.
fn geometry_of(session: &mut Session, entity: u64) -> Json {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the entity is in the plan");
    item.value["geometry"].clone()
}

/// A line is offset by **the distance asked for**, towards the point.
#[test]
fn a_line_is_offset_by_the_distance_asked_for() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block, "the wall", (0.0, 0.0), (10.0, 0.0));
    let outcome = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": line, "distance": 3.0, "towards": { "x": 5.0, "y": 4.0 } }),
        )
        .expect("the line is offset");
    let offset = outcome.data["entity"].as_u64().expect("the offset has an id");
    assert_eq!(outcome.data["distance"], json!(3.0), "and the answer says the distance");
    let geometry = geometry_of(&mut session, offset);
    assert_eq!(geometry["from"]["y"], json!(3.0), "the offset is three above the line");
    assert_eq!(geometry["to"]["y"], json!(3.0), "and it is three above it all along");
    assert_eq!(geometry["from"]["x"], json!(0.0), "and it is the same line, moved over");
    assert_eq!(geometry["to"]["x"], json!(10.0), "and it is as long as the line was");
    // The line it was made from is **not** touched.
    let source = geometry_of(&mut session, line);
    assert_eq!(source["from"]["y"], json!(0.0), "and the line is where it was");
}

/// The offset goes to the **side of the point**, and the other side is
/// the other way.
#[test]
fn the_offset_goes_to_the_side_of_the_point() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block, "the wall", (0.0, 0.0), (10.0, 0.0));
    let outcome = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": line, "distance": 2.0, "towards": { "x": 5.0, "y": -4.0 } }),
        )
        .expect("the line is offset");
    let offset = outcome.data["entity"].as_u64().expect("the offset has an id");
    let geometry = geometry_of(&mut session, offset);
    assert_eq!(geometry["from"]["y"], json!(-2.0), "the offset is two below the line");
}

/// A **circle** is offset outwards and inwards, and the distance is
/// exact.
#[test]
fn a_circle_is_offset_outwards_and_inwards() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.circle.add",
            &json!({
                "block": block,
                "name": "the ring",
                "center": { "x": 0.0, "y": 0.0 },
                "radius": 5.0,
            }),
        )
        .expect("the circle is added");
    let circle = outcome.data["id"].as_u64().expect("the circle has an id");
    let outcome = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": circle, "distance": 2.0, "towards": { "x": 20.0, "y": 0.0 } }),
        )
        .expect("the circle is offset");
    let outside = outcome.data["entity"].as_u64().expect("the offset has an id");
    let geometry = geometry_of(&mut session, outside);
    assert_eq!(geometry["radius"], json!(7.0), "the offset circle is two bigger");
    let outcome = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": circle, "distance": 2.0, "towards": { "x": 1.0, "y": 0.0 } }),
        )
        .expect("the circle is offset inwards");
    let inside = outcome.data["entity"].as_u64().expect("the offset has an id");
    let geometry = geometry_of(&mut session, inside);
    assert_eq!(geometry["radius"], json!(3.0), "and the other way it is two smaller");
}

/// An **arc** keeps its angles and takes the new radius.
#[test]
fn an_arc_keeps_its_angles() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.arc.add",
            &json!({
                "block": block,
                "name": "the bow",
                "center": { "x": 0.0, "y": 0.0 },
                "radius": 5.0,
                "start": 0.0,
                "end": std::f64::consts::FRAC_PI_2,
            }),
        )
        .expect("the arc is added");
    let arc = outcome.data["id"].as_u64().expect("the arc has an id");
    let outcome = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": arc, "distance": 1.0, "towards": { "x": 20.0, "y": 0.0 } }),
        )
        .expect("the arc is offset");
    let offset = outcome.data["entity"].as_u64().expect("the offset has an id");
    let geometry = geometry_of(&mut session, offset);
    assert_eq!(geometry["radius"], json!(6.0), "the offset arc is one bigger");
    assert_eq!(geometry["start"]["x"], json!(6.0), "and its start is on the same angle");
    assert_eq!(geometry["start"]["y"], json!(0.0), "on the same angle");
    assert_eq!(geometry["end"]["y"], json!(6.0), "and its end is too");
}

/// An offset that would be **smaller than nothing** is refused.
#[test]
fn an_offset_smaller_than_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.circle.add",
            &json!({
                "block": block,
                "name": "the ring",
                "center": { "x": 0.0, "y": 0.0 },
                "radius": 5.0,
            }),
        )
        .expect("the circle is added");
    let circle = outcome.data["id"].as_u64().expect("the circle has an id");
    let error = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": circle, "distance": 10.0, "towards": { "x": 1.0, "y": 0.0 } }),
        )
        .expect_err("the offset would be smaller than nothing");
    assert!(error.to_string().contains("smaller than nothing"), "and the error says why: {error}");
}

/// A **distance of nothing** is refused.
#[test]
fn a_distance_of_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block, "the wall", (0.0, 0.0), (10.0, 0.0));
    let error = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": line, "distance": 0.0, "towards": { "x": 5.0, "y": 4.0 } }),
        )
        .expect_err("a distance of nothing is not an offset");
    assert!(error.to_string().contains("above nothing"), "and the error says why: {error}");
}

/// A **polyline** is refused: its offset has corners, and a corner is
/// not the distance asked for.
#[test]
fn a_polyline_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.polyline.add",
            &json!({
                "block": block,
                "name": "the path",
                "points": [{ "x": 0.0, "y": 0.0 }, { "x": 5.0, "y": 0.0 }, { "x": 5.0, "y": 5.0 }],
            }),
        )
        .expect("the polyline is added");
    let polyline = outcome.data["id"].as_u64().expect("the polyline has an id");
    let error = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": polyline, "distance": 1.0, "towards": { "x": 1.0, "y": 1.0 } }),
        )
        .expect_err("a polyline is not offset here");
    assert!(error.to_string().contains("approximated"), "and the error says why: {error}");
}

/// A point that is **on the curve** says which side nothing, and is
/// refused.
#[test]
fn a_point_on_the_curve_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block, "the wall", (0.0, 0.0), (10.0, 0.0));
    let error = session
        .execute(
            "cad.entity.offset",
            &json!({ "entity": line, "distance": 1.0, "towards": { "x": 5.0, "y": 0.0 } }),
        )
        .expect_err("the point is on the line");
    assert!(error.to_string().contains("which side nothing"), "and the error says why: {error}");
}
