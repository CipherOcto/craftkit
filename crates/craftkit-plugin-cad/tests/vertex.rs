//! The **vertices** of a line and a polyline, and moving them.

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

/// A **drawing** with a model block, and its block id and layer id.
fn a_block(session: &mut Session) -> (u64, u64) {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.layer.add", &json!({ "drawing": drawing, "name": "the walls" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    let block = outcome.data["id"].as_u64().expect("the block has an id");
    (block, layer)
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
fn a_polyline(session: &mut Session, block: u64, name: &str, points: &[(f64, f64)]) -> u64 {
    let points: Vec<Json> = points.iter().map(|point| json!({ "x": point.0, "y": point.1 })).collect();
    let outcome = session
        .execute(
            "cad.entity.polyline.add",
            &json!({ "block": block, "name": name, "points": points, "closed": false }),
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

/// A chosen vertex of a **line** moves, and the other end stays.
#[test]
fn a_chosen_vertex_of_a_line_moves_and_the_other_end_stays() {
    let mut session = session();
    let (block, _layer) = a_block(&mut session);
    let line = a_line(&mut session, block, "the line", (0.0, 0.0), (10.0, 0.0));
    let outcome = session
        .execute(
            "cad.entity.vertex.move",
            &json!({
                "entities": [line],
                "delta": { "x": 2.0, "y": 3.0 },
                "vertices": [{ "entity": line, "index": 0 }],
            }),
        )
        .expect("the vertex is moved");
    assert_eq!(outcome.data["vertices"], json!(1), "one vertex moved");
    let geometry = geometry_of(&mut session, line);
    assert_eq!(geometry["from"]["x"], json!(2.0));
    assert_eq!(geometry["from"]["y"], json!(3.0));
    assert_eq!(geometry["to"]["x"], json!(10.0), "the other end stays");
    assert_eq!(geometry["to"]["y"], json!(0.0));
}

/// A **window** moves every vertex of a polyline inside it and nothing
/// outside it.
#[test]
fn a_window_moves_the_vertices_of_a_polyline_inside_it() {
    let mut session = session();
    let (block, _layer) = a_block(&mut session);
    let polyline = a_polyline(&mut session, block, "the path", &[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]);
    let outcome = session
        .execute(
            "cad.entity.vertex.move",
            &json!({
                "entities": [polyline],
                "delta": { "x": 0.0, "y": 5.0 },
                "first": { "x": -0.1, "y": -0.1 },
                "second": { "x": 1.1, "y": 0.1 },
            }),
        )
        .expect("the vertices in the window are moved");
    assert_eq!(outcome.data["vertices"], json!(2), "two vertices are in the window");
    let geometry = geometry_of(&mut session, polyline);
    let points = geometry["points"].as_array().expect("the points are there");
    assert_eq!(points[0]["y"], json!(5.0));
    assert_eq!(points[1]["y"], json!(5.0));
    assert_eq!(points[2]["y"], json!(0.0), "the point outside the window stays");
}

/// A **closed** polyline keeps its closed flag and its other fields
/// when a vertex moves.
#[test]
fn moving_a_vertex_keeps_the_rest_of_the_geometry() {
    let mut session = session();
    let (block, _layer) = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.polyline.add",
            &json!({
                "block": block,
                "name": "the room",
                "points": [
                    { "x": 0.0, "y": 0.0 },
                    { "x": 2.0, "y": 0.0 },
                    { "x": 2.0, "y": 1.0 },
                ],
                "closed": true,
            }),
        )
        .expect("the polyline is added");
    let polyline = outcome.data["id"].as_u64().expect("the polyline has an id");
    session
        .execute(
            "cad.entity.vertex.move",
            &json!({
                "entities": [polyline],
                "delta": { "x": 1.0, "y": -1.0 },
                "vertices": [{ "entity": polyline, "index": 2 }],
            }),
        )
        .expect("the vertex is moved");
    let geometry = geometry_of(&mut session, polyline);
    assert_eq!(geometry["closed"], json!(true), "the polyline is still closed");
    assert_eq!(geometry["points"][2]["x"], json!(3.0));
    assert_eq!(geometry["points"][2]["y"], json!(0.0));
}

/// A circle is not a line or a polyline, a vertex past the end is
/// refused, and a window that chooses no vertex is refused.
#[test]
fn what_cannot_be_moved_is_refused_by_name() {
    let mut session = session();
    let (block, _layer) = a_block(&mut session);
    let line = a_line(&mut session, block, "the line", (0.0, 0.0), (10.0, 0.0));
    let outcome = session
        .execute(
            "cad.entity.circle.add",
            &json!({ "block": block, "name": "the circle", "center": { "x": 0.0, "y": 0.0 }, "radius": 5.0 }),
        )
        .expect("the circle is added");
    let circle = outcome.data["id"].as_u64().expect("the circle has an id");
    let error = session
        .execute(
            "cad.entity.vertex.move",
            &json!({
                "entities": [circle],
                "delta": { "x": 1.0, "y": 0.0 },
                "vertices": [{ "entity": circle, "index": 0 }],
            }),
        )
        .expect_err("a circle has no vertices to move");
    assert!(error.to_string().contains("only lines and polylines"), "the refusal says why: {error}");
    let error = session
        .execute(
            "cad.entity.vertex.move",
            &json!({
                "entities": [line],
                "delta": { "x": 1.0, "y": 0.0 },
                "vertices": [{ "entity": line, "index": 2 }],
            }),
        )
        .expect_err("a line has two vertices");
    assert!(error.to_string().contains("outside the selection"), "the refusal says why: {error}");
    let error = session
        .execute(
            "cad.entity.vertex.move",
            &json!({
                "entities": [line],
                "delta": { "x": 1.0, "y": 0.0 },
                "first": { "x": 100.0, "y": 100.0 },
                "second": { "x": 200.0, "y": 200.0 },
            }),
        )
        .expect_err("no vertex is in that window");
    assert!(error.to_string().contains("no vertices selected"), "the refusal says why: {error}");
    let error = session
        .execute(
            "cad.entity.vertex.move",
            &json!({
                "entities": [line],
                "delta": { "x": 1.0, "y": 0.0 },
                "vertices": [{ "entity": line, "index": 0 }],
                "first": { "x": 0.0, "y": 0.0 },
                "second": { "x": 10.0, "y": 10.0 },
            }),
        )
        .expect_err("a window and vertices at once is refused");
    assert!(
        error.to_string().contains("choose a window or explicit vertices"),
        "the refusal says why: {error}"
    );
}

/// A vertex on a **locked** layer refuses the move and nothing is
/// written.
#[test]
fn a_locked_layer_refuses_the_move_and_writes_nothing() {
    let mut session = session();
    let (block, layer) = a_block(&mut session);
    let line = a_line(&mut session, block, "the line", (0.0, 0.0), (10.0, 0.0));
    session.execute("cad.entity.layer", &json!({ "entity": line, "layer": layer })).expect("on the layer");
    session.execute("cad.layer.lock", &json!({ "layer": layer, "on": true })).expect("the layer is locked");
    let error = session
        .execute(
            "cad.entity.vertex.move",
            &json!({
                "entities": [line],
                "delta": { "x": 1.0, "y": 0.0 },
                "vertices": [{ "entity": line, "index": 0 }],
            }),
        )
        .expect_err("a locked layer refuses the change");
    assert!(error.to_string().contains("locked"), "the refusal says why: {error}");
    let geometry = geometry_of(&mut session, line);
    assert_eq!(geometry["from"]["x"], json!(0.0), "nothing was written");
}
