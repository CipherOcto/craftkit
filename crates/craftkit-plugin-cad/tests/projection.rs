//! The **projection**: a body projects onto a drawing as the views the
//! drawing names, the projection is the drawing's own entities, a dimension
//! on a projected view measures the body and not the projection, and a body
//! that cannot be projected is refused by name.

use std::f64::consts::PI;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The cad battery's **anchor**: the one name that keeps its commands linked.
#[allow(dead_code)]
static CAD_ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_cad::CRAFTKIT_PLUGIN_ANCHOR;

/// The solid battery's **anchor**: a projection needs a body to project, and
/// the body is the solid battery's derived facts.
#[allow(dead_code)]
static SOLID_ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_solid::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of both batteries.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over both batteries' contributions.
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

/// A **solid document**.
fn a_document(session: &mut Session, name: &str) -> u64 {
    let outcome =
        session.execute("solid.document.add", &json!({ "name": name })).expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **feature** of a solid document.
fn a_feature(session: &mut Session, document: u64, kind: &str, name: &str, values: Json) -> u64 {
    let outcome = session
        .execute(
            "solid.feature.add",
            &json!({ "document": document, "kind": kind, "name": name, "values": values }),
        )
        .expect("the feature is added");
    outcome.data["id"].as_u64().expect("the feature has an id")
}

/// A **box** solid document.
fn a_box(session: &mut Session, name: &str, length: f64, width: f64, height: f64) -> u64 {
    let document = a_document(session, name);
    a_feature(session, document, "box", name, json!({ "length": length, "width": width, "height": height }));
    document
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// The children of a node of one kind.
fn children_of(session: &Session, parent: u64, kind: &str) -> Vec<(u64, String)> {
    let Some(node) = session.document().node(parent) else {
        return Vec::new();
    };
    node.children
        .iter()
        .filter(|child| child.kind == kind)
        .map(|child| (child.id, child.name.clone()))
        .collect()
}

/// The number of nodes of a kind in the document.
fn count_of(session: &Session, kind: &str) -> usize {
    session.document().walk().filter(|node| node.kind == kind).count()
}

/// The **geometry** of an entity.
fn geometry_of(session: &Session, entity: u64) -> Json {
    session.document().node(entity).expect("the entity is there").data["geometry"].clone()
}

/// The **length** of a line entity.
fn line_length(session: &Session, entity: u64) -> f64 {
    let geometry = geometry_of(session, entity);
    let from = &geometry["from"];
    let to = &geometry["to"];
    let dx = to["x"].as_f64().expect("x") - from["x"].as_f64().expect("x");
    let dy = to["y"].as_f64().expect("y") - from["y"].as_f64().expect("y");
    dx.hypot(dy)
}

/// Whether two numbers agree to a tolerance.
fn close(one: f64, other: f64, tolerance: f64) -> bool {
    (one - other).abs() <= tolerance
}

/// **A body** projects onto a drawing as the views it names, the drawing is
/// the cad battery's own, and a dimension on a projected view measures the
/// body and not the projection.
#[test]
fn a_body_projects_onto_a_drawing_and_a_dimension_measures_the_body() {
    let mut session = session();
    let block = a_box(&mut session, "block", 40.0, 30.0, 20.0);
    let body = facts_of(&session, block);
    let bounds = &body["body"]["bounds"];
    let length = bounds["max"][0].as_f64().expect("x") - bounds["min"][0].as_f64().expect("x");
    let width = bounds["max"][1].as_f64().expect("y") - bounds["min"][1].as_f64().expect("y");
    let height = bounds["max"][2].as_f64().expect("z") - bounds["min"][2].as_f64().expect("z");
    assert!(close(length, 40.0, 1e-9), "the body is forty long");
    assert!(close(width, 30.0, 1e-9), "thirty wide");
    assert!(close(height, 20.0, 1e-9), "and twenty high");

    let outcome = session
        .execute(
            "cad.drawing.project",
            &json!({ "body": block, "name": "block drawing", "views": ["front", "top", "right"] }),
        )
        .expect("the body projects");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    assert_eq!(outcome.data["views"], json!(["front", "top", "right"]), "the drawing names its views");
    assert_eq!(outcome.data["entities"], json!(12), "three views of a box are twelve lines");
    assert_eq!(session.document().node(drawing).expect("the drawing is there").kind, "cad.drawing");
    assert_eq!(session.document().parent_of(drawing), Some(None), "the drawing is at the top level");

    // One block per view, each named for its view.
    let blocks = children_of(&session, drawing, "cad.block");
    let names: Vec<&str> = blocks.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["front", "top", "right"], "each view has its own block");
    let find_block = |name: &str| -> u64 {
        blocks.iter().find(|(_, block_name)| block_name == name).expect("the view block").0
    };

    // The front view is the x-z rectangle: forty wide and twenty high.
    let front = find_block("front");
    let lines = children_of(&session, front, "cad.entity.line");
    assert_eq!(lines.len(), 4, "the front view is a rectangle of four lines");
    let front_bottom = lines.iter().find(|(_, name)| name == "outline 1-1").expect("the bottom edge").0;
    assert!(close(line_length(&session, front_bottom), length, 1e-9), "the bottom edge is the body's length");
    let front_side = lines.iter().find(|(_, name)| name == "outline 1-2").expect("the right edge").0;
    assert!(close(line_length(&session, front_side), height, 1e-9), "the right edge is the body's height");

    // The top view is the x-y rectangle: forty wide and thirty high.
    let top = find_block("top");
    let lines = children_of(&session, top, "cad.entity.line");
    assert_eq!(lines.len(), 4, "the top view is a rectangle of four lines");
    let top_side = lines.iter().find(|(_, name)| name == "outline 1-2").expect("the right edge").0;
    assert!(close(line_length(&session, top_side), width, 1e-9), "the top view's side is the body's width");

    // The right view is the y-z rectangle: thirty wide and twenty high.
    let right_view = find_block("right");
    let lines = children_of(&session, right_view, "cad.entity.line");
    assert_eq!(lines.len(), 4, "the right view is a rectangle of four lines");
    let right_foot = lines.iter().find(|(_, name)| name == "outline 1-1").expect("the bottom edge").0;
    assert!(
        close(line_length(&session, right_foot), width, 1e-9),
        "the right view's foot is the body's width"
    );

    // A dimension on the front view measures the body's length: it measures
    // the projected line, which is the body's edge, and not a stored copy.
    let outcome = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": front,
                "name": "length",
                "entity": front_bottom,
                "at": { "x": 20.0, "y": -5.0 },
            }),
        )
        .expect("the dimension is added");
    let dimension = outcome.data["id"].as_u64().expect("the dimension has an id");
    assert!(
        close(outcome.data["value"].as_f64().expect("a value"), length, 1e-9),
        "the dimension is forty: {}",
        outcome.data["value"]
    );
    let facts = facts_of(&session, dimension);
    assert_eq!(facts["measures"], json!("outline 1-1"), "it measures the projected line");
    assert!(close(facts["value"].as_f64().expect("a value"), length, 1e-9), "and says forty");
    assert_eq!(facts["text"], json!("40.000"), "the dimension's text is the measurement");
}

/// **A cylinder** projects to its two rectangles and its circle, a faceted
/// solid or a body that cannot be built is refused, and no refusal writes a
/// drawing.
#[test]
fn a_cylinder_projects_to_its_circle_and_a_body_that_cannot_be_projected_is_refused() {
    let mut session = session();
    let pin = a_document(&mut session, "pin");
    a_feature(&mut session, pin, "cylinder", "shaft", json!({ "radius": 5.0, "height": 20.0 }));
    let outcome = session
        .execute(
            "cad.drawing.project",
            &json!({ "body": pin, "name": "pin drawing", "views": ["front", "top"] }),
        )
        .expect("the cylinder projects");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    assert_eq!(outcome.data["entities"], json!(5), "two side-view lines and one circle per view");

    let blocks = children_of(&session, drawing, "cad.block");
    let front = blocks.iter().find(|(_, name)| name == "front").expect("the front block").0;
    let top = blocks.iter().find(|(_, name)| name == "top").expect("the top block").0;
    let lines = children_of(&session, front, "cad.entity.line");
    assert_eq!(lines.len(), 4, "the front view is a rectangle");
    let side = lines.iter().find(|(_, name)| name == "outline 1-2").expect("the side edge").0;
    assert!(close(line_length(&session, side), 20.0, 1e-9), "the side of the cylinder is its height");
    let foot = lines.iter().find(|(_, name)| name == "outline 1-1").expect("the foot").0;
    assert!(close(line_length(&session, foot), 10.0, 1e-9), "the foot is the diameter");

    let circles = children_of(&session, top, "cad.entity.circle");
    assert_eq!(circles.len(), 1, "the top view is one circle");
    let circle = circles[0].0;
    let geometry = geometry_of(&session, circle);
    assert!(
        close(geometry["radius"].as_f64().expect("radius"), 5.0, 1e-9),
        "the circle's radius is the shaft's"
    );
    assert!(close(geometry["center"]["x"].as_f64().expect("x"), 0.0, 1e-9), "centred on the axis");
    assert!(close(geometry["center"]["y"].as_f64().expect("y"), 0.0, 1e-9), "on both axes");

    // A dimension on the circle measures its circumference: twice pi times
    // the radius of the body.
    let outcome = session
        .execute(
            "cad.dimension.add",
            &json!({ "block": top, "name": "around", "entity": circle, "at": { "x": 8.0, "y": 8.0 } }),
        )
        .expect("the dimension is added");
    assert!(
        close(outcome.data["value"].as_f64().expect("a value"), 2.0 * PI * 5.0, 1e-9),
        "the dimension measures the body's circle: {}",
        outcome.data["value"]
    );

    // The refusals, none of which writes a drawing.
    let drawings_before = count_of(&session, "cad.drawing");
    let blocks_before = count_of(&session, "cad.block");
    let entities_before = count_of(&session, "cad.entity.line") + count_of(&session, "cad.entity.circle");
    let refused = |session: &mut Session, body: u64, name: &str, views: Json| {
        session
            .execute("cad.drawing.project", &json!({ "body": body, "name": name, "views": views }))
            .expect_err("the projection is refused")
            .to_string()
    };

    let message = refused(&mut session, 999_999, "nothing", json!(["front"]));
    assert!(message.contains("there is no solid document"), "a body that is not there: {message}");
    let message = refused(&mut session, drawing, "a drawing", json!(["front"]));
    assert!(message.contains("and not a solid document"), "a body that is no solid document: {message}");

    let empty = a_document(&mut session, "empty");
    let message = refused(&mut session, empty, "no body", json!(["front"]));
    assert!(message.contains("the body cannot be projected"), "a body with no feature: {message}");

    let faceted = a_document(&mut session, "faceted");
    a_feature(
        &mut session,
        faceted,
        "faceted",
        "tetra",
        json!({
            "positions": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            "triangles": [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]],
        }),
    );
    let message = refused(&mut session, faceted, "tetra drawing", json!(["front"]));
    assert!(message.contains("not its silhouette"), "a faceted solid: {message}");

    let message = refused(&mut session, pin, " ", json!(["front"]));
    assert!(message.contains("a drawing has a name"), "an empty name: {message}");
    let message = refused(&mut session, pin, "pin drawing", json!(["front"]));
    assert!(message.contains("already has a drawing named"), "a second drawing of one name: {message}");
    let message = refused(&mut session, pin, "text views", json!("front"));
    assert!(message.contains("the views of a drawing are a list"), "views that are not a list: {message}");
    let message = refused(&mut session, pin, "no views", json!([]));
    assert!(message.contains("a drawing names at least one view"), "no view at all: {message}");
    let message = refused(
        &mut session,
        pin,
        "many views",
        json!(["front", "back", "top", "bottom", "left", "right", "front"]),
    );
    assert!(message.contains("at most 6 views"), "more views than the table: {message}");
    let message = refused(&mut session, pin, "unknown view", json!(["diagonal"]));
    assert!(message.contains("is not a view"), "an unknown view: {message}");
    let message = refused(&mut session, pin, "twice", json!(["front", "front"]));
    assert!(message.contains("names `front` twice"), "a view named twice: {message}");

    assert_eq!(count_of(&session, "cad.drawing"), drawings_before, "no refused projection wrote a drawing");
    assert_eq!(count_of(&session, "cad.block"), blocks_before, "nor a block");
    let entities_after = count_of(&session, "cad.entity.line") + count_of(&session, "cad.entity.circle");
    assert_eq!(entities_after, entities_before, "nor an entity");
}
