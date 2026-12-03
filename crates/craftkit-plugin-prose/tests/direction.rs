//! The **direction** of a paragraph: set on a paragraph, and read back.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_prose::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the prose battery.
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

/// A **document**.
fn a_document(session: &mut Session) -> u64 {
    let outcome = session
        .execute("prose.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **paragraph** of a document, with its text.
fn a_paragraph(session: &mut Session, document: u64, text: &str) -> u64 {
    let outcome = session
        .execute("prose.block.paragraph.add", &json!({ "document": document, "text": text }))
        .expect("the paragraph is added");
    outcome.data["id"].as_u64().expect("the paragraph has an id")
}

/// The **direction** of a paragraph, as the command reads it.
fn direction_of(session: &mut Session, block: u64) -> Json {
    let outcome = session
        .execute("prose.block.paragraph.direction.read", &json!({ "block": block }))
        .expect("the direction is read");
    outcome.data.clone()
}

/// The direction is set on a paragraph, and it is read back as it was
/// set.
#[test]
fn the_direction_is_set_and_read_back() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute(
            "prose.block.paragraph.direction",
            &json!({ "block": paragraph, "direction": "right_to_left" }),
        )
        .expect("the direction is set");

    let answer = direction_of(&mut session, paragraph);
    assert_eq!(
        answer["direction"],
        Json::String("right_to_left".to_string()),
        "the paragraph is read from the right"
    );
}

/// A paragraph with **no direction** is read from the left to the
/// right: that is the tree's own.
#[test]
fn a_paragraph_with_no_direction_is_read_from_the_left() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let answer = direction_of(&mut session, paragraph);
    assert_eq!(answer["direction"], Json::String("left_to_right".to_string()), "the tree's own");
}

/// A direction that is **not one of the tree's** is refused.
#[test]
fn a_direction_that_is_not_the_tree_s_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let error = session
        .execute("prose.block.paragraph.direction", &json!({ "block": paragraph, "direction": "sideways" }))
        .expect_err("that direction is not one of the tree's");
    assert!(error.to_string().contains("direction"), "the refusal says why, and it says {error}");
}

/// The alignment **as it is seen on the page** is derived: a paragraph
/// that is read from the right to the left has its left and its right
/// swapped.
#[test]
fn the_alignment_on_the_page_is_derived() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.align", &json!({ "block": paragraph, "align": "left" }))
        .expect("the paragraph stands to the left");

    let answer = direction_of(&mut session, paragraph);
    assert_eq!(answer["alignment"], Json::String("left".to_string()), "it stands to the left on the page");

    session
        .execute(
            "prose.block.paragraph.direction",
            &json!({ "block": paragraph, "direction": "right_to_left" }),
        )
        .expect("the direction is set");

    let answer = direction_of(&mut session, paragraph);
    assert_eq!(answer["alignment"], Json::String("right".to_string()), "and now it stands to the right");
}

/// A paragraph that stands in the **middle** is in the middle in either
/// direction.
#[test]
fn a_paragraph_in_the_middle_stays_in_the_middle() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.align", &json!({ "block": paragraph, "align": "center" }))
        .expect("the paragraph stands in the middle");
    session
        .execute(
            "prose.block.paragraph.direction",
            &json!({ "block": paragraph, "direction": "right_to_left" }),
        )
        .expect("the direction is set");

    let answer = direction_of(&mut session, paragraph);
    assert_eq!(answer["alignment"], Json::String("center".to_string()), "it stands in the middle");
}
