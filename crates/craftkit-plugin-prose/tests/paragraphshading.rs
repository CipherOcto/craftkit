//! The **shading** of a paragraph.
//!
//! The colour a paragraph is painted with, behind its text.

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

/// The **shading** of a paragraph, as the command reads it.
fn shading_of(session: &mut Session, block: u64) -> Json {
    let outcome = session
        .execute("prose.block.paragraph.shading.read", &json!({ "block": block }))
        .expect("the shading is read");
    outcome.data["shading"].clone()
}

/// A paragraph is **shaded** with a colour, and the shading is read
/// back as it was written.
#[test]
fn a_paragraph_is_shaded_and_the_shading_is_read_back() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.shading", &json!({ "block": paragraph, "colour": "#ddeeff" }))
        .expect("the paragraph is shaded");

    assert_eq!(shading_of(&mut session, paragraph), Json::String("#ddeeff".to_string()), "it is shaded");
}

/// A paragraph with **no shading** says so.
#[test]
fn a_paragraph_with_no_shading_says_so() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    assert_eq!(shading_of(&mut session, paragraph), Json::Null, "it is not shaded");
}

/// An **empty colour** takes the shading away.
#[test]
fn an_empty_colour_takes_the_shading_away() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.shading", &json!({ "block": paragraph, "colour": "#ddeeff" }))
        .expect("the paragraph is shaded");
    session
        .execute("prose.block.paragraph.shading", &json!({ "block": paragraph, "colour": "" }))
        .expect("the shading is taken away");

    assert_eq!(shading_of(&mut session, paragraph), Json::Null, "it is not shaded any more");
}

/// A colour that is **not a colour** is refused.
#[test]
fn a_colour_that_is_not_a_colour_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let error = session
        .execute("prose.block.paragraph.shading", &json!({ "block": paragraph, "colour": "not a colour" }))
        .expect_err("that colour is not a colour");
    assert!(error.to_string().contains("colour"), "the refusal says why, and it says {error}");

    assert_eq!(shading_of(&mut session, paragraph), Json::Null, "and nothing was shaded");
}

/// The shading of a **paragraph** is not the colour of the **page**:
/// they are two facts, and one does not follow from the other.
#[test]
fn the_shading_of_a_paragraph_is_not_the_colour_of_the_page() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.page.background", &json!({ "document": document, "colour": "#123456" }))
        .expect("the page is painted");

    assert_eq!(shading_of(&mut session, paragraph), Json::Null, "the paragraph is not shaded");

    session
        .execute("prose.block.paragraph.shading", &json!({ "block": paragraph, "colour": "#ddeeff" }))
        .expect("the paragraph is shaded");

    let outcome =
        session.execute("prose.page.get", &json!({ "document": document })).expect("the page is read");
    assert_eq!(outcome.data["colour"], Json::String("#123456".to_string()), "the page still has its own");
}
