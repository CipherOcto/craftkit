//! The **placeholder** text of a frame.
//!
//! A frame — the paragraph that holds the text — may be filled with
//! placeholder text of a length that is asked for, so that the length can
//! be seen: the frame holds exactly that many characters; a length of
//! zero or less is refused; and the fill changes the text and nothing
//! else about the frame.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands linked
/// into the program.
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

/// A **paragraph** in a document, and its id.
fn a_paragraph(session: &mut Session, document: u64, text: &str) -> u64 {
    let outcome = session
        .execute("prose.block.paragraph.add", &json!({ "document": document, "text": text }))
        .expect("the paragraph is added");
    outcome.data["id"].as_u64().expect("the paragraph has an id")
}

/// A **table** in a document, and its id.
fn a_table(session: &mut Session, document: u64) -> u64 {
    let outcome = session
        .execute("prose.block.table.add", &json!({ "document": document, "rows": [["a", "b"]] }))
        .expect("the table is added");
    outcome.data["id"].as_u64().expect("the table has an id")
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// The frame is filled with text of the length that was asked for.
#[test]
fn the_frame_is_filled_with_the_length_that_was_asked_for() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "");
    let outcome = session
        .execute("prose.block.placeholder.fill", &json!({ "block": paragraph, "length": 120 }))
        .expect("the frame is filled");
    let text = outcome.data["text"].as_str().expect("the fill answers with its text").to_string();
    assert_eq!(outcome.data["length"], json!(120), "the answer names the length it filled");
    assert_eq!(text.chars().count(), 120, "the frame holds the length that was asked for");
    let facts = facts_of(&session, paragraph);
    assert_eq!(
        facts["text"].as_str().expect("the frame says something").chars().count(),
        120,
        "the evaluated frame says the length that was asked for"
    );
    assert_eq!(facts["text"], json!(text), "the evaluated text is the text the fill answered with");
    let outcome = session
        .execute("prose.block.placeholder.fill", &json!({ "block": paragraph, "length": 7 }))
        .expect("the frame is filled again");
    let shorter = outcome.data["text"].as_str().expect("the fill answers with its text").to_string();
    assert_eq!(shorter.chars().count(), 7, "the frame holds the shorter length");
    assert!(text.starts_with(&shorter), "the shorter placeholder is the start of the longer one");
    session
        .execute("prose.block.placeholder.fill", &json!({ "block": paragraph, "length": 1 }))
        .expect("the frame is filled with one character");
    assert_eq!(
        facts_of(&session, paragraph)["text"].as_str().expect("the frame says something").chars().count(),
        1,
        "one character is one character"
    );
}

/// A length of zero or less is refused.
#[test]
fn a_length_of_zero_or_less_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "keep me");
    for length in [0.0, -1.0, -5.0, 1.5, 100_001.0] {
        let error = session
            .execute("prose.block.placeholder.fill", &json!({ "block": paragraph, "length": length }))
            .expect_err("the length is refused");
        assert!(error.to_string().contains("not a length"), "the refusal says why: {error}");
    }
    assert_eq!(facts_of(&session, paragraph)["text"], json!("keep me"), "a refused fill writes nothing");
}

/// The fill does not change the frame's own facts.
#[test]
fn the_fill_does_not_change_the_frames_own_facts() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "a paragraph");
    let style = session
        .execute("prose.style.add", &json!({ "document": document, "name": "Body" }))
        .expect("the style is added");
    let style = style.data["id"].as_u64().expect("the style has an id");
    session
        .execute("prose.block.style", &json!({ "block": paragraph, "style": style }))
        .expect("the block is in the style");
    session
        .execute("prose.block.runs", &json!({ "block": paragraph, "runs": [{ "len": 4, "bold": true }] }))
        .expect("the runs are set");
    let before = session.document().node(paragraph).expect("the paragraph is there").clone();
    let relations_before = session.document().relations.clone();
    let children_before = session.document().node(document).expect("the document is there").children.len();
    session
        .execute("prose.block.placeholder.fill", &json!({ "block": paragraph, "length": 90 }))
        .expect("the frame is filled");
    let after = session.document().node(paragraph).expect("the paragraph is there").clone();
    assert_eq!(after.kind, "prose.block.paragraph", "the frame is still a paragraph");
    assert_eq!(after.name, before.name, "the frame keeps its name");
    assert_eq!(after.id, paragraph, "the frame keeps its identity");
    assert_eq!(
        session.document().relations,
        relations_before,
        "the frame keeps its edges: its document and its style are as they were"
    );
    assert_eq!(after.data.get("runs"), before.data.get("runs"), "the frame keeps its runs");
    assert_eq!(
        session.document().node(document).expect("the document is there").children.len(),
        children_before,
        "no node is added to the document"
    );
    assert_eq!(
        facts_of(&session, paragraph)["text"].as_str().expect("the frame says something").chars().count(),
        90,
        "the text is the placeholder of the length that was asked for"
    );
}

/// A block that is not a frame, or a block that is not there, is refused.
#[test]
fn a_block_that_is_not_a_frame_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);
    let error = session
        .execute("prose.block.placeholder.fill", &json!({ "block": table, "length": 10 }))
        .expect_err("a table is not a frame");
    assert!(error.to_string().contains("not a frame"), "the refusal says why: {error}");
    let error = session
        .execute("prose.block.placeholder.fill", &json!({ "block": document, "length": 10 }))
        .expect_err("a document is not a frame");
    assert!(error.to_string().contains("not a frame"), "the refusal says why: {error}");
    let error = session
        .execute("prose.block.placeholder.fill", &json!({ "block": 999_999, "length": 10 }))
        .expect_err("a block that is not there is refused");
    assert!(error.to_string().contains("there is no block"), "the refusal says why: {error}");
    assert_eq!(
        facts_of(&session, table)["rows"],
        json!([["a", "b"]]),
        "a refused fill writes nothing into the table"
    );
}
