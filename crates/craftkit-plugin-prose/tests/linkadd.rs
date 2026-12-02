//! The **link** on a range of text: put on a range, and read back.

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

/// The **links** of a block, as the answer holds them.
fn links_of(session: &mut Session, block: u64) -> Vec<Json> {
    let outcome =
        session.execute("prose.block.links", &json!({ "block": block })).expect("the links are read");
    outcome.data["links"].as_array().expect("the links are a list").clone()
}

/// A link is put on a **range**, and the range is listed.
#[test]
fn a_link_added_to_a_range_is_listed() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute(
            "prose.block.link.add",
            &json!({
                "block": paragraph,
                "start": 4,
                "length": 5,
                "target": "https://example.com",
            }),
        )
        .expect("the link is added");

    let links = links_of(&mut session, paragraph);
    assert_eq!(links.len(), 1, "there is one link");
    assert_eq!(links[0]["text"], Json::String("words".to_string()), "it covers the range");
    assert_eq!(
        links[0]["target"],
        Json::String("https://example.com".to_string()),
        "and it points at the target"
    );
    assert_eq!(links[0]["may_be_opened"], Json::Bool(true), "and it may be opened");
}

/// A range that is **not in the block** is refused: a range that reaches
/// past the end of the text is not cut short.
#[test]
fn a_range_that_is_not_in_the_block_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words");

    let value = session
        .execute(
            "prose.block.link.add",
            &json!({
                "block": paragraph,
                "start": 4,
                "length": 40,
                "target": "https://example.com",
            }),
        )
        .expect_err("a range past the end is refused");
    assert!(value.to_string().contains("characters"), "the refusal says why, and it says {}", value);

    let value = session
        .execute(
            "prose.block.link.add",
            &json!({
                "block": paragraph,
                "start": 40,
                "length": 2,
                "target": "https://example.com",
            }),
        )
        .expect_err("a range past the end is refused");
    assert!(value.to_string().contains("characters"), "the refusal says why, and it says {}", value);
}

/// A link with **no target** is refused.
#[test]
fn a_link_with_no_target_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words");

    let value = session
        .execute(
            "prose.block.link.add",
            &json!({ "block": paragraph, "start": 0, "length": 3, "target": "" }),
        )
        .expect_err("a link with no target is refused");
    assert!(value.to_string().contains("target"), "the refusal says why, and it says {}", value);
}

/// A target the tree may **not** open is refused, and the refusal says
/// why.
#[test]
fn a_target_that_may_not_be_opened_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words");

    let value = session
        .execute(
            "prose.block.link.add",
            &json!({
                "block": paragraph,
                "start": 0,
                "length": 3,
                "target": "javascript:alert(1)",
            }),
        )
        .expect_err("a script is not a link that may be opened");
    assert!(value.to_string().contains("script"), "the refusal says why, and it says {}", value);
}

/// A link to a **place in this document** is a link too, and it needs a
/// bookmark of that name.
#[test]
fn a_link_to_a_place_in_the_document_needs_a_bookmark() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words");

    let value = session
        .execute(
            "prose.block.link.add",
            &json!({
                "block": paragraph,
                "start": 0,
                "length": 3,
                "target": "#nowhere",
            }),
        )
        .expect_err("a link to a place that is not there is refused");
    assert!(value.to_string().contains("bookmark"), "the refusal says why, and it says {}", value);
}

/// The words of the range carry the link, and the words outside it do
/// not.
#[test]
fn only_the_words_of_the_range_carry_the_link() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "one two three");

    session
        .execute(
            "prose.block.link.add",
            &json!({
                "block": paragraph,
                "start": 4,
                "length": 3,
                "target": "https://example.com",
            }),
        )
        .expect("the link is added");

    let links = links_of(&mut session, paragraph);
    assert_eq!(links.len(), 1, "there is one link");
    assert_eq!(links[0]["text"], Json::String("two".to_string()), "and it covers the words of the range");
    assert_eq!(links[0]["len"], Json::from(3), "and it is as long as the range");
}
