//! The **style** of a dimension: a named set of facts, and the
//! dimension that names it.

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

/// A **drawing** with a block and a line in it.
fn a_drawing(session: &mut Session) -> (u64, u64, u64) {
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
    (drawing, block, line)
}

/// What a dimension **says**, read from the plan.
fn text_of(session: &mut Session, dimension: u64) -> String {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == dimension).expect("the dimension is in the plan");
    item.value["text"].as_str().expect("the dimension says something").to_string()
}

/// A style is an **entry** in the drawing's library.
#[test]
fn a_style_is_an_entry_in_the_library() {
    let mut session = session();
    let (drawing, _block, _line) = a_drawing(&mut session);
    let outcome = session
        .execute(
            "cad.dimension.style.add",
            &json!({ "drawing": drawing, "name": "the millimetres", "decimals": 2, "suffix": " mm" }),
        )
        .expect("the style is added");
    let style = outcome.data["id"].as_u64().expect("the style has an id");
    let node = session.document().node(style).expect("the style is there");
    assert_eq!(node.kind, "cad.dimensionstyle", "it is a style");
    assert_eq!(node.name, "the millimetres", "and it is in the library under its name");
}

/// A dimension is **written with** a style, and the style's facts are
/// worked out from the style.
#[test]
fn a_dimension_is_written_with_its_style() {
    let mut session = session();
    let (drawing, block, line) = a_drawing(&mut session);
    session
        .execute(
            "cad.dimension.style.add",
            &json!({ "drawing": drawing, "name": "the millimetres", "decimals": 2, "suffix": " mm" }),
        )
        .expect("the style is added");
    let outcome = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the length",
                "entity": line,
                "at": { "x": 5.0, "y": 2.0 },
                "style": "the millimetres",
            }),
        )
        .expect("the dimension is added");
    let dimension = outcome.data["id"].as_u64().expect("the dimension has an id");
    assert_eq!(text_of(&mut session, dimension), "10.00 mm", "and it says what the style says");
    // The facts of the style are **derived**: the dimension holds the
    // name and the edge, and not the decimals.
    let node = session.document().node(dimension).expect("the dimension is there");
    assert_eq!(node.data["style"], json!("the millimetres"), "and it holds the name of its style");
    assert!(node.data.get("decimals").is_none(), "and not the decimals of the style");
    let relations = session.document().relations_from(dimension, Some("cad.style"));
    assert_eq!(relations.len(), 1, "and it holds the edge to the style");
}

/// A dimension with **no style** has the tree's own facts.
#[test]
fn a_dimension_with_no_style_has_the_trees_own_facts() {
    let mut session = session();
    let (_drawing, block, line) = a_drawing(&mut session);
    let outcome = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the length",
                "entity": line,
                "at": { "x": 5.0, "y": 2.0 },
            }),
        )
        .expect("the dimension is added");
    let dimension = outcome.data["id"].as_u64().expect("the dimension has an id");
    assert_eq!(text_of(&mut session, dimension), "10.000", "and it has three decimals and nothing after");
}

/// A style that is **not in the library** is refused by name.
#[test]
fn a_style_that_is_not_in_the_library_is_refused() {
    let mut session = session();
    let (drawing, block, line) = a_drawing(&mut session);
    session
        .execute("cad.dimension.style.add", &json!({ "drawing": drawing, "name": "the millimetres" }))
        .expect("the style is added");
    let error = session
        .execute(
            "cad.dimension.add",
            &json!({
                "block": block,
                "name": "the length",
                "entity": line,
                "at": { "x": 5.0, "y": 2.0 },
                "style": "the other style",
            }),
        )
        .expect_err("the library has no such style");
    assert!(error.to_string().contains("the other style"), "and the error says why: {error}");
}

/// A style with **too many decimals** is refused.
#[test]
fn a_style_with_too_many_decimals_is_refused() {
    let mut session = session();
    let (drawing, _block, _line) = a_drawing(&mut session);
    let error = session
        .execute(
            "cad.dimension.style.add",
            &json!({ "drawing": drawing, "name": "the many", "decimals": 12 }),
        )
        .expect_err("there is no such number of decimals");
    assert!(error.to_string().contains("decimals"), "and the error says why: {error}");
}
