//! The **modification** of an entity.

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

/// A **block** with a line and a circle in it.
fn a_block(session: &mut Session) -> (u64, u64, u64) {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    let block = outcome.data["id"].as_u64().expect("the block has an id");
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
    let outcome = session
        .execute(
            "cad.entity.circle.add",
            &json!({
                "block": block,
                "name": "the circle",
                "center": { "x": 0.0, "y": 0.0 },
                "radius": 5.0,
            }),
        )
        .expect("the circle is added");
    let circle = outcome.data["id"].as_u64().expect("the circle has an id");
    (block, line, circle)
}

/// The **geometry** of an entity, read from the plan.
fn geometry_of(session: &mut Session, entity: u64) -> Json {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the entity is in the plan");
    item.value["geometry"].clone()
}

/// An entity may be **moved**.
#[test]
fn an_entity_may_be_moved() {
    let mut session = session();
    let (_block, line, _circle) = a_block(&mut session);
    session
        .execute("cad.entity.move", &json!({ "entity": line, "by": { "x": 5.0, "y": 3.0 } }))
        .expect("the entity is moved");
    let geometry = geometry_of(&mut session, line);
    assert_eq!(geometry["from"]["x"], json!(5.0), "the line moved across");
    assert_eq!(geometry["from"]["y"], json!(3.0), "and up");
    assert_eq!(geometry["to"]["x"], json!(15.0), "and the other end moved too");
}

/// An entity may be **turned**.
#[test]
fn an_entity_may_be_turned() {
    let mut session = session();
    let (_block, line, _circle) = a_block(&mut session);
    session
        .execute(
            "cad.entity.rotate",
            &json!({ "entity": line, "about": { "x": 0.0, "y": 0.0 }, "degrees": 90.0 }),
        )
        .expect("the entity is turned");
    let geometry = geometry_of(&mut session, line);
    // A quarter turn about the origin: the end of the line is up. The
    // turn is a sine and a cosine, and so the answer is near the
    // number and not the number.
    let x = geometry["to"]["x"].as_f64().expect("a number");
    let y = geometry["to"]["y"].as_f64().expect("a number");
    assert!(x.abs() < 1e-9, "the line is turned: {x}");
    assert!((y - 10.0).abs() < 1e-9, "and it is up: {y}");
}

/// An entity may be **scaled**.
#[test]
fn an_entity_may_be_scaled() {
    let mut session = session();
    let (_block, _line, circle) = a_block(&mut session);
    session
        .execute(
            "cad.entity.scale",
            &json!({ "entity": circle, "about": { "x": 0.0, "y": 0.0 }, "factor": 2.0 }),
        )
        .expect("the entity is scaled");
    let geometry = geometry_of(&mut session, circle);
    assert_eq!(geometry["radius"], json!(10.0), "the circle is twice as big");
    let error = session
        .execute(
            "cad.entity.scale",
            &json!({ "entity": circle, "about": { "x": 0.0, "y": 0.0 }, "factor": 0.0 }),
        )
        .expect_err("a factor of nothing is refused");
    assert!(error.to_string().contains("nothing"), "and the error says why");
}

/// An entity may be **taken away**.
#[test]
fn an_entity_may_be_taken_away() {
    let mut session = session();
    let (block, line, _circle) = a_block(&mut session);
    session.execute("cad.entity.remove", &json!({ "entity": line })).expect("the entity is taken away");
    let outcome =
        session.execute("cad.entity.list", &json!({ "block": block })).expect("the entities are read");
    let entities = outcome.data["entities"].as_array().expect("the entities are there");
    assert_eq!(entities.len(), 1, "and the block has one entity left");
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

/// A **polyline** in a block.
fn a_polyline(session: &mut Session, block: u64, name: &str, points: &[(f64, f64)], closed: bool) -> u64 {
    let points: Vec<Json> = points.iter().map(|point| json!({ "x": point.0, "y": point.1 })).collect();
    let outcome = session
        .execute(
            "cad.entity.polyline.add",
            &json!({ "block": block, "name": name, "points": points, "closed": closed }),
        )
        .expect("the polyline is added");
    outcome.data["id"].as_u64().expect("the polyline has an id")
}

/// A line is **trimmed** at a cutting edge, and the piece the pick was
/// on is taken away.
#[test]
fn a_line_is_trimmed_at_its_cutting_edge() {
    let mut session = session();
    let (block, _line, _circle) = a_block(&mut session);
    let line = a_line(&mut session, block, "the bar", (0.0, 0.0), (10.0, 0.0));
    let edge = a_line(&mut session, block, "the edge", (5.0, -5.0), (5.0, 5.0));
    let outcome = session
        .execute("cad.entity.trim", &json!({ "entity": line, "at": { "x": 7.0, "y": 0.0 }, "edges": [edge] }))
        .expect("the line is trimmed");
    assert_eq!(outcome.data["erased"], json!(false), "the line is not gone");
    assert_eq!(outcome.data["removed"], json!(5.0), "the piece the pick was on is five long");
    let geometry = geometry_of(&mut session, line);
    assert_eq!(geometry["to"]["x"], json!(5.0), "and the line stops at the cut");
    assert_eq!(geometry["from"]["x"], json!(0.0), "and it starts where it did");
}

/// A trim in the **middle** of a line leaves two pieces, and the
/// second is an entity of its own.
#[test]
fn a_trim_in_the_middle_leaves_two_pieces() {
    let mut session = session();
    let (block, _line, _circle) = a_block(&mut session);
    let line = a_line(&mut session, block, "the bar", (0.0, 0.0), (10.0, 0.0));
    let first = a_line(&mut session, block, "the first edge", (3.0, -5.0), (3.0, 5.0));
    let second = a_line(&mut session, block, "the second edge", (7.0, -5.0), (7.0, 5.0));
    let outcome = session
        .execute(
            "cad.entity.trim",
            &json!({ "entity": line, "at": { "x": 5.0, "y": 0.0 }, "edges": [first, second] }),
        )
        .expect("the line is trimmed");
    let piece = outcome.data["piece"].as_u64().expect("there is a second piece");
    let geometry = geometry_of(&mut session, line);
    assert_eq!(geometry["to"]["x"], json!(3.0), "the line keeps the piece before the first cut");
    let other = geometry_of(&mut session, piece);
    assert_eq!(other["from"]["x"], json!(7.0), "and the other piece is after the second cut");
    assert_eq!(other["to"]["x"], json!(10.0), "and it runs to the end");
}

/// A **circle** is a cutting edge, and the crossing is a real one.
#[test]
fn a_circle_cuts_a_line_where_it_crosses_it() {
    let mut session = session();
    let (block, _line, circle) = a_block(&mut session);
    // The circle is at the centre with a radius of five, and the line
    // runs through it.
    let line = a_line(&mut session, block, "the bar", (-10.0, 0.0), (10.0, 0.0));
    session
        .execute("cad.entity.move", &json!({ "entity": circle, "by": { "x": 0.0, "y": 0.0 } }))
        .expect("the circle is moved");
    let outcome = session
        .execute(
            "cad.entity.trim",
            &json!({ "entity": line, "at": { "x": 0.0, "y": 0.0 }, "edges": [circle] }),
        )
        .expect("the line is trimmed");
    let piece = outcome.data["piece"].as_u64().expect("there is a second piece");
    let geometry = geometry_of(&mut session, line);
    assert_eq!(geometry["to"]["x"], json!(-5.0), "the line stops at the circle");
    let other = geometry_of(&mut session, piece);
    assert_eq!(other["from"]["x"], json!(5.0), "and the other piece starts at the other crossing");
}

/// A pick that is **not on** the entity is refused.
#[test]
fn a_pick_that_is_not_on_the_entity_is_refused() {
    let mut session = session();
    let (block, _line, _circle) = a_block(&mut session);
    let line = a_line(&mut session, block, "the bar", (0.0, 0.0), (10.0, 0.0));
    let edge = a_line(&mut session, block, "the edge", (5.0, -5.0), (5.0, 5.0));
    let error = session
        .execute("cad.entity.trim", &json!({ "entity": line, "at": { "x": 7.0, "y": 3.0 }, "edges": [edge] }))
        .expect_err("the pick is not on the line");
    assert!(error.to_string().contains("not on the entity"), "and the error says why: {error}");
}

/// An edge that does **not** cut the entity is refused: nothing is cut
/// by nothing.
#[test]
fn an_edge_that_does_not_cut_the_entity_is_refused() {
    let mut session = session();
    let (block, _line, _circle) = a_block(&mut session);
    let line = a_line(&mut session, block, "the bar", (0.0, 0.0), (10.0, 0.0));
    let edge = a_line(&mut session, block, "the edge", (0.0, 5.0), (10.0, 5.0));
    let error = session
        .execute("cad.entity.trim", &json!({ "entity": line, "at": { "x": 7.0, "y": 0.0 }, "edges": [edge] }))
        .expect_err("the edge does not cut the line");
    assert!(error.to_string().contains("nothing cuts"), "and the error says why: {error}");
}

/// A **closed** polyline has no end to trim at, and is refused.
#[test]
fn a_closed_polyline_is_refused() {
    let mut session = session();
    let (block, _line, _circle) = a_block(&mut session);
    let square = a_polyline(
        &mut session,
        block,
        "the square",
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
        true,
    );
    let edge = a_line(&mut session, block, "the edge", (2.0, -5.0), (2.0, 5.0));
    let error = session
        .execute(
            "cad.entity.trim",
            &json!({ "entity": square, "at": { "x": 4.0, "y": 2.0 }, "edges": [edge] }),
        )
        .expect_err("a closed polyline is not trimmed");
    assert!(error.to_string().contains("no end"), "and the error says why: {error}");
}

/// A line is **extended** until it meets a cutting edge.
#[test]
fn a_line_is_extended_until_it_meets_an_edge() {
    let mut session = session();
    let (block, _line, _circle) = a_block(&mut session);
    let line = a_line(&mut session, block, "the bar", (0.0, 0.0), (10.0, 0.0));
    let edge = a_line(&mut session, block, "the edge", (15.0, -5.0), (15.0, 5.0));
    let outcome = session
        .execute("cad.entity.extend", &json!({ "entity": line, "edges": [edge] }))
        .expect("the line is extended");
    assert_eq!(outcome.data["by"], json!(5.0), "the line grew by five");
    let geometry = geometry_of(&mut session, line);
    assert_eq!(geometry["to"]["x"], json!(15.0), "and it stops at the edge");
    assert_eq!(geometry["from"]["x"], json!(0.0), "and its start did not move");
}

/// A **polyline** is extended along its own last part.
#[test]
fn a_polyline_is_extended_along_its_last_part() {
    let mut session = session();
    let (block, _line, _circle) = a_block(&mut session);
    let polyline = a_polyline(&mut session, block, "the path", &[(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)], false);
    let edge = a_line(&mut session, block, "the edge", (0.0, 10.0), (10.0, 10.0));
    session
        .execute("cad.entity.extend", &json!({ "entity": polyline, "edges": [edge] }))
        .expect("the polyline is extended");
    let geometry = geometry_of(&mut session, polyline);
    let points = geometry["points"].as_array().expect("the polyline has points");
    assert_eq!(points.len(), 3, "the polyline still has three points");
    assert_eq!(points[2]["y"], json!(10.0), "and its last point is on the edge");
    assert_eq!(points[1]["y"], json!(0.0), "and the point before it did not move");
}

/// An extension that meets **nothing** is refused.
#[test]
fn an_extension_that_meets_nothing_is_refused() {
    let mut session = session();
    let (block, _line, _circle) = a_block(&mut session);
    let line = a_line(&mut session, block, "the bar", (0.0, 0.0), (10.0, 0.0));
    let edge = a_line(&mut session, block, "the edge", (15.0, 5.0), (15.0, 10.0));
    let error = session
        .execute("cad.entity.extend", &json!({ "entity": line, "edges": [edge] }))
        .expect_err("the edge is not in the way");
    assert!(error.to_string().contains("nothing extends"), "and the error says why: {error}");
}
