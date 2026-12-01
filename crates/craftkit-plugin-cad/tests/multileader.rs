//! The **leader** and the **heads** it carries.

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

/// Two **heads**, at their places, saying what they say.
fn two_heads() -> Json {
    json!([
        { "at": { "x": 20.0, "y": 10.0 }, "text": "the first" },
        { "at": { "x": 40.0, "y": 10.0 }, "text": "the second" },
    ])
}

/// The **geometry** of an entity, read from the plan.
fn geometry_of(session: &mut Session, entity: u64) -> Json {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the entity is in the plan");
    item.value["geometry"].clone()
}

/// A multileader carries **more than one head**, and it points at one
/// place.
#[test]
fn a_multileader_carries_more_than_one_head() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.multileader.add",
            &json!({
                "block": block,
                "name": "the leader",
                "at": { "x": 0.0, "y": 0.0 },
                "heads": two_heads(),
            }),
        )
        .expect("the multileader is added");
    let leader = outcome.data["id"].as_u64().expect("the multileader has an id");
    assert_eq!(outcome.data["heads"], json!(2), "and it carries two heads");
    let geometry = geometry_of(&mut session, leader);
    let heads = geometry["heads"].as_array().expect("the multileader holds its heads");
    assert_eq!(heads.len(), 2, "and there are two of them");
    assert_eq!(heads[0]["text"], json!("the first"), "and they say what they say");
    // The **landing** is derived: it is not written into the
    // multileader.
    assert!(geometry.get("landing").is_none(), "the landing is not stored");
    let landing = outcome.data["landing"].as_object().expect("and the answer says where it is");
    assert!(
        landing["y"].as_f64().expect("the landing has a y") > 0.0,
        "and it is above the place it points at"
    );
}

/// A multileader with **one head** is a leader, and it is refused.
#[test]
fn a_multileader_with_one_head_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.multileader.add",
            &json!({
                "block": block,
                "name": "the leader",
                "at": { "x": 0.0, "y": 0.0 },
                "heads": [{ "at": { "x": 20.0, "y": 10.0 }, "text": "the only one" }],
            }),
        )
        .expect_err("one head is a leader");
    assert!(error.to_string().contains("more than one head"), "and the error says why: {error}");
}

/// A head that says **nothing** is not a head.
#[test]
fn a_head_that_says_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.multileader.add",
            &json!({
                "block": block,
                "name": "the leader",
                "at": { "x": 0.0, "y": 0.0 },
                "heads": [
                    { "at": { "x": 20.0, "y": 10.0 }, "text": "the first" },
                    { "at": { "x": 40.0, "y": 10.0 }, "text": "  " },
                ],
            }),
        )
        .expect_err("a head that says nothing is not a head");
    assert!(error.to_string().contains("not a head"), "and the error says why: {error}");
}

/// A multileader is a **kind** of its own, and a node of it says so.
#[test]
fn a_multileader_is_a_kind_of_its_own() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.multileader.add",
            &json!({
                "block": block,
                "name": "the leader",
                "at": { "x": 0.0, "y": 0.0 },
                "heads": two_heads(),
            }),
        )
        .expect("the multileader is added");
    let leader = outcome.data["id"].as_u64().expect("the multileader has an id");
    let node = session.document().node(leader).expect("the multileader is there");
    assert_eq!(node.kind, "cad.entity.multileader", "it is a multileader");
}

/// The multileader is **drawn**: the line to the landing, a line to
/// each head, and the text of each head.
#[test]
fn a_multileader_is_drawn_with_its_own_geometry() {
    let mut session = session();
    let block = a_block(&mut session);
    session
        .execute(
            "cad.entity.multileader.add",
            &json!({
                "block": block,
                "name": "the leader",
                "at": { "x": 0.0, "y": 0.0 },
                "heads": two_heads(),
            }),
        )
        .expect("the multileader is added");
    let mut canvas = craftkit_sdk::RecordingCanvas::default();
    session.paint(&mut canvas);
    // The line to the landing, a line to each head: three lines.
    let paths = canvas.drawn.iter().filter(|line| line.starts_with("path(")).count();
    assert_eq!(paths, 3, "the multileader is drawn as three lines: {paths}");
    // And the text of each head.
    let texts: Vec<&String> = canvas.drawn.iter().filter(|line| line.starts_with("text(")).collect();
    assert_eq!(texts.len(), 2, "and the text of both heads");
    assert!(texts[0].contains("the first"), "the first head's text");
    assert!(texts[1].contains("the second"), "and the second head's text");
}
