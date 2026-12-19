//! The **separations** the ink divides into: one separation for each colour
//! of the ink, and each separation a picture of its own.

use craftkit_plugin_image::{INK_DRAW, INK_KIND, INK_SEPARATE, SEPARATION_KIND};
use craftkit_sdk::Registry;
use craftkit_sdk::Session;
use craftkit_sdk::command::CommandSpec;
use craftkit_sdk::document::NodeKindSpec;
use craftkit_sdk::serde_json::{Value as Json, json};

/// A session with this battery's commands in it.
fn session() -> Session {
    let mut commands: Registry<CommandSpec> = Registry::new();
    commands.register(INK_DRAW.clone()).expect("the command is registered");
    commands.register(INK_SEPARATE.clone()).expect("the command is registered");
    let mut kinds: Registry<NodeKindSpec> = Registry::new();
    kinds.register(INK_KIND).expect("the kind is registered");
    kinds.register(SEPARATION_KIND).expect("the kind is registered");
    Session::with_formats(
        commands,
        kinds,
        Registry::<craftkit_sdk::format::FormatSpec>::new(),
        Registry::<craftkit_sdk::format::MigrationSpec>::new(),
        Registry::<craftkit_sdk::evaluator::EvaluatorSpec>::new(),
    )
}

/// Draw an **ink** drawing in a colour and give back its id.
fn draw(session: &mut Session, colour: &str, name: &str) -> u64 {
    let outcome = session
        .execute(
            "image.ink.draw",
            &json!({
                "points": [[0.0, 0.0], [10.0, 0.0]],
                "colour": colour,
                "name": name,
            }),
        )
        .expect("the ink is drawn");
    outcome.data["id"].as_u64().expect("the ink has an id")
}

/// The **facts** of a node, as the plan reports them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == node).expect("the node is in the plan");
    entry.value.clone()
}

/// The **kind** of a node, as the plan reports it.
fn kind_of(session: &Session, node: u64) -> String {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == node).expect("the node is in the plan");
    entry.kind.clone()
}

/// Ink with **one colour** does not divide into more than one separation.
#[test]
fn ink_with_one_colour_does_not_divide_into_more_than_one_separation() {
    let mut session = session();
    let ink = draw(&mut session, "#112233", "the ink");
    let outcome = session.execute("image.ink.separate", &json!({})).expect("the ink is separated");
    assert_eq!(outcome.data["count"], json!(1), "the ink divides into one separation");
    let separations = outcome.data["separations"].as_array().expect("the separations are a list");
    assert_eq!(separations.len(), 1, "there is one separation");
    assert_eq!(separations[0]["colour"], json!("#112233"), "the separation is the colour of the ink");
    assert_eq!(separations[0]["inks"], json!([ink]), "and it holds the drawing of that colour");
    let separation = separations[0]["id"].as_u64().expect("the separation has an id");
    assert_ne!(separation, ink, "the separation is a node of its own");
    assert_eq!(kind_of(&session, separation), "image.separation", "a separation is its own kind");
    let node = session.document().node(separation).expect("the separation is there");
    assert!(node.rect.is_some(), "a separation is a picture of its own with a place");
    let facts = facts_of(&session, separation);
    assert_eq!(facts["colour"], json!("#112233"), "the separation reports its colour");
    assert_eq!(facts["inks"], json!([ink]), "and the drawings it holds");
    assert_eq!(facts["count"], json!(1), "and how many there are");
}

/// The **separations** are the separations the ink divides into.
#[test]
fn the_separations_are_the_separations_the_ink_divides_into() {
    let mut session = session();
    let red = draw(&mut session, "#ff0000", "the red");
    let blue = draw(&mut session, "#0000ff", "the blue");
    let other = draw(&mut session, "#ff0000", "the other red");
    let outcome = session.execute("image.ink.separate", &json!({})).expect("the ink is separated");
    assert_eq!(outcome.data["count"], json!(2), "two colours make two separations");
    let separations = outcome.data["separations"].as_array().expect("the separations are a list");
    assert_eq!(separations.len(), 2, "there are two separations");
    assert_eq!(separations[0]["colour"], json!("#ff0000"), "the first colour found comes first");
    assert_eq!(separations[0]["inks"], json!([red, other]), "both red drawings are in one separation");
    assert_eq!(separations[1]["colour"], json!("#0000ff"), "the other colour is its own separation");
    assert_eq!(separations[1]["inks"], json!([blue]), "with the blue drawing");
    let first = separations[0]["id"].as_u64().expect("the first separation has an id");
    let second = separations[1]["id"].as_u64().expect("the second separation has an id");
    assert_ne!(first, second, "each separation is a picture of its own");
    let facts = facts_of(&session, first);
    assert_eq!(facts["count"], json!(2), "the first separation holds two drawings");
    let facts = facts_of(&session, second);
    assert_eq!(facts["inks"], json!([blue]), "the second separation holds its one drawing");
    for separation in [first, second] {
        let node = session.document().node(separation).expect("the separation is there");
        assert!(node.rect.is_some(), "each separation is a picture of its own with a place");
    }
}

/// Ink that is **not there** is refused rather than separated into nothing.
#[test]
fn ink_that_is_not_there_is_refused() {
    let mut session = session();
    let refused = session.execute("image.ink.separate", &json!({})).expect_err("nothing to separate");
    assert!(refused.to_string().contains("there is no ink to separate"), "the refusal says: {refused}");
}
