//! The **dimension** of a drawing.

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

/// A **line** in a block, from one point to another.
fn a_line(session: &mut Session, block: u64) -> u64 {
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
    outcome.data["id"].as_u64().expect("the line has an id")
}

/// A **dimension** of an entity, in a block.
fn a_dimension(session: &mut Session, block: u64, entity: u64) -> u64 {
    let outcome = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the dimension",
                "entity": entity,
                "at": { "x": 1.0, "y": 1.0 },
            }),
        )
        .expect("the dimension is added");
    outcome.data["id"].as_u64().expect("the dimension has an id")
}

/// What a dimension **means**, as the plan reports it.
fn facts_of(session: &mut Session, dimension: u64) -> Json {
    let plan = session.evaluate();
    let entry =
        plan.items.iter().find(|entry| entry.node == dimension).expect("the dimension is in the plan");
    entry.value.clone()
}

/// A dimension is a **kind** of its own.
///
/// The kind is what the document holds: a node of that kind, and the
/// kind is what the plan and the drawing read.
#[test]
fn a_dimension_is_a_kind_of_its_own() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block);
    let dimension = a_dimension(&mut session, block, line);
    let node = session.document().node(dimension).expect("the dimension is there");
    assert_eq!(node.kind, "cad.entity.dimension", "the node is a dimension");
    assert!(session.kinds().get("cad.entity.dimension").is_some(), "and the kind is one the session knows");
}

/// **A dimension measures the length of an entity.**
#[test]
fn a_dimension_measures_the_length_of_an_entity() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block);
    let dimension = a_dimension(&mut session, block, line);
    let facts = facts_of(&mut session, dimension);
    assert_eq!(facts["value"], json!(5.0), "the line is five long");
    assert_eq!(facts["measures"], json!("the line"), "and the dimension says what it measures");
}

/// The **text** of a dimension is the measurement.
#[test]
fn the_text_of_a_dimension_is_the_measurement() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block);
    let dimension = a_dimension(&mut session, block, line);
    let facts = facts_of(&mut session, dimension);
    assert_eq!(facts["text"], json!("5.000"), "the measurement is written with three decimals");
}

/// A dimension may say something **of its own**.
#[test]
fn a_dimension_may_say_something_of_its_own() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block);
    let dimension = a_dimension(&mut session, block, line);
    session
        .execute("cad.dimension.text", &json!({ "dimension": dimension, "text": "the length" }))
        .expect("the dimension says its own text");
    let facts = facts_of(&mut session, dimension);
    assert_eq!(facts["text"], json!("the length"), "the text is what it says");
    assert_eq!(facts["value"], json!(5.0), "and the measurement is still there");
}

/// An **empty** text takes the text away.
#[test]
fn an_empty_text_takes_the_text_away() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block);
    let dimension = a_dimension(&mut session, block, line);
    session
        .execute("cad.dimension.text", &json!({ "dimension": dimension, "text": "the length" }))
        .expect("the dimension says its own text");
    session
        .execute("cad.dimension.text", &json!({ "dimension": dimension, "text": "" }))
        .expect("the text is taken away");
    let facts = facts_of(&mut session, dimension);
    assert_eq!(facts["text"], json!("5.000"), "the measurement shows again");
}

/// The measurement is **derived**, so it cannot be out of date.
#[test]
fn the_measurement_is_derived() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block);
    let dimension = a_dimension(&mut session, block, line);
    session
        .execute(
            "cad.entity.scale",
            &json!({ "entity": line, "about": { "x": 0.0, "y": 0.0 }, "factor": 2.0 }),
        )
        .expect("the line is scaled");
    let facts = facts_of(&mut session, dimension);
    assert_eq!(facts["value"], json!(10.0), "the dimension measures the line as it is now");
}

/// An entity that has **no length** may not be measured.
#[test]
fn an_entity_that_has_no_length_may_not_be_measured() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the text",
                "text": "hello",
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the text is added");
    let text = outcome.data["id"].as_u64().expect("the text has an id");
    let refused = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the dimension",
                "entity": text,
                "at": { "x": 1.0, "y": 1.0 },
            }),
        )
        .expect_err("the dimension is refused");
    assert!(refused.to_string().contains("no length"), "the refusal says why");
}

/// A node that is **not an entity** may not be measured.
#[test]
fn a_node_that_is_not_an_entity_may_not_be_measured() {
    let mut session = session();
    let block = a_block(&mut session);
    let refused = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the dimension",
                "entity": block,
                "at": { "x": 1.0, "y": 1.0 },
            }),
        )
        .expect_err("the dimension is refused");
    assert!(refused.to_string().contains("not an entity"), "the refusal says why");
}

/// A node that is **not a dimension** may not be given a text.
#[test]
fn a_node_that_is_not_a_dimension_may_not_be_given_a_text() {
    let mut session = session();
    let block = a_block(&mut session);
    let line = a_line(&mut session, block);
    let refused = session
        .execute("cad.dimension.text", &json!({ "dimension": line, "text": "the length" }))
        .expect_err("the text is refused");
    assert!(refused.to_string().contains("not a dimension"), "the refusal says why");
}

/// A dimension of a **kind** measures what its name says.
///
/// - an **aligned** dimension measures the distance between two points;
/// - an **angular** dimension measures the angle at a vertex, in
///   degrees;
/// - a **radius** dimension measures the distance from a centre to a
///   point;
/// - a **diameter** dimension measures twice that distance.
#[test]
fn a_dimension_measures_what_its_kind_says() {
    let mut session = session();
    let block = a_block(&mut session);
    // The **aligned** dimension: the distance between two points.
    let aligned = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the aligned dimension",
                "kind": "aligned",
                "p1": { "x": 0.0, "y": 0.0 },
                "p2": { "x": 3.0, "y": 4.0 },
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the dimension is added");
    let aligned = aligned.data["id"].as_u64().expect("the dimension has an id");
    let facts = facts_of(&mut session, aligned);
    assert_eq!(facts["value"], json!(5.0), "the distance is five");
    assert_eq!(facts["kind"], json!("aligned"), "and it is an aligned dimension");

    // The **angular** dimension: the angle at a vertex.
    let angular = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the angular dimension",
                "kind": "angular",
                "vertex": { "x": 0.0, "y": 0.0 },
                "p1": { "x": 1.0, "y": 0.0 },
                "p2": { "x": 0.0, "y": 1.0 },
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the dimension is added");
    let angular = angular.data["id"].as_u64().expect("the dimension has an id");
    let facts = facts_of(&mut session, angular);
    assert_eq!(facts["value"], json!(90.0), "the angle is ninety degrees");
    assert_eq!(facts["text"], json!("90.000\u{b0}"), "and the text says so");

    // The **radius** and the **diameter**: the distance from a centre
    // to a point, and twice it.
    let radius = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the radius",
                "kind": "radius",
                "p1": { "x": 0.0, "y": 0.0 },
                "p2": { "x": 3.0, "y": 4.0 },
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the dimension is added");
    let radius = radius.data["id"].as_u64().expect("the dimension has an id");
    assert_eq!(facts_of(&mut session, radius)["value"], json!(5.0), "the radius is five");
    let diameter = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the diameter",
                "kind": "diameter",
                "p1": { "x": 0.0, "y": 0.0 },
                "p2": { "x": 3.0, "y": 4.0 },
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the dimension is added");
    let diameter = diameter.data["id"].as_u64().expect("the dimension has an id");
    assert_eq!(facts_of(&mut session, diameter)["value"], json!(10.0), "the diameter is ten");
}

/// A **kind** the battery does not know is refused by name.
#[test]
fn a_kind_of_dimension_that_is_not_known_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the dimension",
                "kind": "sideways",
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect_err("`sideways` is not a kind of dimension");
    assert!(error.to_string().contains("not a kind of dimension"), "and the error says why: {error}");
}

/// A kind that measures **facts** and is given none is refused.
#[test]
fn a_dimension_of_facts_and_none_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the dimension",
                "kind": "aligned",
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect_err("an aligned dimension measures two points");
    assert!(error.to_string().contains("not given enough of them"), "and the error says why: {error}");
}
