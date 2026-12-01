//! The **text** of a drawing: what it says, and the paragraphs it
//! says it in.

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

/// The **geometry** of an entity, read from the plan.
fn geometry_of(session: &mut Session, entity: u64) -> Json {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the entity is in the plan");
    item.value["geometry"].clone()
}

/// A text carries **paragraphs**, and not one line.
#[test]
fn a_text_carries_paragraphs() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "paragraphs": ["the first", "the second"],
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the text is added");
    let text = outcome.data["id"].as_u64().expect("the text has an id");
    assert_eq!(outcome.data["paragraphs"], json!(2), "and it says how many paragraphs it has");
    let geometry = geometry_of(&mut session, text);
    let paragraphs = geometry["paragraphs"].as_array().expect("the text holds its paragraphs");
    assert_eq!(paragraphs.len(), 2, "and there are two of them");
    assert_eq!(paragraphs[0], json!("the first"), "and they are what was said");
    assert_eq!(paragraphs[1], json!("the second"), "and the other one too");
}

/// A text that says one thing is a text with **one paragraph**.
#[test]
fn a_text_that_says_one_thing_is_one_paragraph() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "text": "the only line",
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the text is added");
    let text = outcome.data["id"].as_u64().expect("the text has an id");
    assert_eq!(outcome.data["paragraphs"], json!(1), "and it has one paragraph");
    let geometry = geometry_of(&mut session, text);
    assert_eq!(geometry["paragraphs"][0], json!("the only line"), "and it is what it says");
}

/// A text that says its paragraphs **and** its text is refused.
#[test]
fn a_text_that_says_both_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "text": "the only line",
                "paragraphs": ["the first"],
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect_err("a text says one thing");
    assert!(error.to_string().contains("not both"), "and the error says why: {error}");
}

/// A text that says **nothing** is refused.
#[test]
fn a_text_that_says_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "text": "   ",
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect_err("a text that says nothing is not a text");
    assert!(error.to_string().contains("says nothing"), "and the error says why: {error}");
}

/// A **paragraph that says nothing** is not a paragraph.
#[test]
fn a_paragraph_that_says_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "paragraphs": ["the first", "  "],
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect_err("a paragraph that says nothing is not a paragraph");
    assert!(error.to_string().contains("not a paragraph"), "and the error says why: {error}");
}

/// The text is **drawn** as its lines: one under the other.
#[test]
fn a_text_is_drawn_as_its_lines() {
    let mut session = session();
    let block = a_block(&mut session);
    session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "paragraphs": ["one\ntwo", "three"],
                "at": { "x": 0.0, "y": 0.0 },
                "height": 2.0,
            }),
        )
        .expect("the text is added");
    // The drawing is painted into a **recorder**: a paragraph of two
    // lines and a paragraph of one are three lines and a blank one.
    let mut canvas = craftkit_sdk::RecordingCanvas::default();
    session.paint(&mut canvas);
    let drawn: Vec<&String> = canvas.drawn.iter().filter(|line| line.starts_with("text(")).collect();
    assert_eq!(drawn.len(), 3, "the text is drawn as its three lines: {drawn:?}");
    assert!(drawn[0].contains("one"), "the first line is the first");
    assert!(drawn[1].contains("two"), "the second is the second");
    assert!(drawn[2].contains("three"), "and the third is the other paragraph");
}
