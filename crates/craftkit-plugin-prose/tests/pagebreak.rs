//! The **breaks** of a document: a page break and a column break, and
//! where they stand.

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

/// The **break** of a block, as the command reads it.
fn break_of(session: &mut Session, block: u64) -> Json {
    let outcome =
        session.execute("prose.page.break.read", &json!({ "block": block })).expect("the break is read");
    outcome.data["break"].clone()
}

/// A **page break** stands before the block that is named, and it is
/// read back as it was written.
#[test]
fn a_page_break_stands_before_the_block_it_was_asked_for() {
    let mut session = session();
    let document = a_document(&mut session);
    let first = a_paragraph(&mut session, document, "the first paragraph");
    let second = a_paragraph(&mut session, document, "the second paragraph");

    session
        .execute("prose.page.break", &json!({ "block": second, "kind": "page" }))
        .expect("the break is placed");

    assert_eq!(break_of(&mut session, second), Json::String("page".to_string()), "the break is a page break");
    assert_eq!(break_of(&mut session, first), Json::Null, "and the other block has none");
}

/// A **column break** is a break of its own.
#[test]
fn a_column_break_is_a_break_of_its_own() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the paragraph");

    session
        .execute("prose.page.break", &json!({ "block": paragraph, "kind": "column" }))
        .expect("the break is placed");

    assert_eq!(
        break_of(&mut session, paragraph),
        Json::String("column".to_string()),
        "the break is a column break"
    );
}

/// A break may be **taken away**, and a block with no break says so.
#[test]
fn a_break_may_be_taken_away() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the paragraph");

    session
        .execute("prose.page.break", &json!({ "block": paragraph, "kind": "page" }))
        .expect("the break is placed");
    session
        .execute("prose.page.break", &json!({ "block": paragraph, "kind": "none" }))
        .expect("the break is taken away");

    assert_eq!(break_of(&mut session, paragraph), Json::Null, "the block has no break");
}

/// A **kind of break** that is not one of the tree's is refused.
#[test]
fn a_kind_of_break_that_is_not_the_tree_s_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the paragraph");

    let error = session
        .execute("prose.page.break", &json!({ "block": paragraph, "kind": "line" }))
        .expect_err("that kind of break is not one of the tree's");
    assert!(error.to_string().contains("break"), "the refusal says why, and it says {error}");

    assert_eq!(break_of(&mut session, paragraph), Json::Null, "and no break was placed");
}

/// A break stands before a **block**, and a node that is not a block
/// is refused.
#[test]
fn a_break_stands_before_a_block() {
    let mut session = session();
    let document = a_document(&mut session);

    let error = session
        .execute("prose.page.break", &json!({ "block": document, "kind": "page" }))
        .expect_err("a document is not a block");
    assert!(error.to_string().contains("block"), "the refusal says why, and it says {error}");
}

/// A break may stand before a **table** as well as before a
/// paragraph.
#[test]
fn a_break_may_stand_before_a_table() {
    let mut session = session();
    let document = a_document(&mut session);
    let outcome = session
        .execute("prose.block.table.add", &json!({ "document": document, "rows": vec![vec![json!(1)]] }))
        .expect("the table is added");
    let table = outcome.data["id"].as_u64().expect("the table has an id");

    session
        .execute("prose.page.break", &json!({ "block": table, "kind": "page" }))
        .expect("the break is placed");

    assert_eq!(
        break_of(&mut session, table),
        Json::String("page".to_string()),
        "the break is before the table"
    );
}
