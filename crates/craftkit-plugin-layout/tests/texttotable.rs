//! The **conversion** of text into a table and of documents into a book.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands linked
/// into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_layout::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the layout battery.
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
fn a_document(session: &mut Session, name: &str) -> u64 {
    let outcome =
        session.execute("layout.document.add", &json!({ "name": name })).expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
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

/// The **converted table** holds the text that was converted.
#[test]
fn the_converted_table_holds_the_text_that_was_converted() {
    let mut session = session();
    let document = a_document(&mut session, "the document");
    let outcome = session
        .execute(
            "layout.text.to.table",
            &json!({ "document": document, "name": "the table", "text": "a\tb\nc\td\n" }),
        )
        .expect("the text is converted");
    assert_eq!(outcome.data["rows"], json!([["a", "b"], ["c", "d"]]), "the rows are the lines");
    assert_eq!(outcome.data["columns"], json!(2), "the columns are the cells of a row");
    assert_eq!(outcome.data["cells"], json!(4), "the cells are the rows times the columns");
    let table = outcome.data["id"].as_u64().expect("the table has an id");
    assert_eq!(kind_of(&session, table), "layout.table", "the table is a node of the table kind");
    let facts = facts_of(&session, table);
    assert_eq!(facts["rows"], json!([["a", "b"], ["c", "d"]]), "the table holds the text");
    assert_eq!(facts["columns"], json!(2), "the table reports its columns");
    assert_eq!(facts["cells"], json!(4), "the table reports its cells");
    let refused = session
        .execute("layout.text.to.table", &json!({ "document": document, "name": "empty", "text": "   " }))
        .expect_err("an empty text is refused");
    assert!(refused.to_string().contains("there is no text to convert"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.text.to.table",
            &json!({ "document": document, "name": "ragged", "text": "a\tb\nc" }),
        )
        .expect_err("a text with rows of different widths is refused");
    assert!(refused.to_string().contains("have the same number of cells"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.text.to.table", &json!({ "document": document, "name": " ", "text": "a" }))
        .expect_err("a table with no name is refused");
    assert!(refused.to_string().contains("a table has a name"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.text.to.table", &json!({ "document": 999999, "name": "x", "text": "a" }))
        .expect_err("a missing document is refused");
    assert!(refused.to_string().contains("there is no document"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.text.to.table", &json!({ "document": table, "name": "x", "text": "a" }))
        .expect_err("a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    let tables = session.document().walk().filter(|node| node.kind == "layout.table").count();
    assert_eq!(tables, 1, "nothing is written by a refused conversion");
}

/// The **book** holds the documents it was built from, in the order they
/// were given.
#[test]
fn the_book_holds_the_documents_it_was_built_from_in_order() {
    let mut session = session();
    let first = a_document(&mut session, "the first");
    let second = a_document(&mut session, "the second");
    let third = a_document(&mut session, "the third");
    let outcome = session
        .execute(
            "layout.book.build",
            &json!({ "document": first, "name": "the book", "documents": [third, second] }),
        )
        .expect("the book is built");
    assert_eq!(outcome.data["documents"], json!([third, second]), "the documents are in the order given");
    assert_eq!(outcome.data["count"], json!(2), "the book counts its documents");
    let book = outcome.data["id"].as_u64().expect("the book has an id");
    assert_eq!(kind_of(&session, book), "layout.book", "the book is a node of the book kind");
    let facts = facts_of(&session, book);
    assert_eq!(facts["documents"], json!([third, second]), "the book reports its documents in order");
    assert_eq!(facts["count"], json!(2), "the book reports how many documents it holds");
    let refused = session
        .execute("layout.book.build", &json!({ "document": first, "name": "bad", "documents": "nothing" }))
        .expect_err("documents that are not a list are refused");
    assert!(refused.to_string().contains("is not a list of documents"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.book.build", &json!({ "document": first, "name": "empty", "documents": [] }))
        .expect_err("a book with no documents is refused");
    assert!(refused.to_string().contains("a book has documents"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.book.build", &json!({ "document": first, "name": "lost", "documents": [999999] }))
        .expect_err("a document that is not there is refused");
    assert!(refused.to_string().contains("there is no document"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.book.build", &json!({ "document": first, "name": "odd", "documents": ["one"] }))
        .expect_err("a document that is not named by its id is refused");
    assert!(refused.to_string().contains("is not a document"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.book.build", &json!({ "document": first, "name": " ", "documents": [second] }))
        .expect_err("a book with no name is refused");
    assert!(refused.to_string().contains("a book has a name"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.book.build", &json!({ "document": second, "name": "x", "documents": [book] }))
        .expect_err("a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.book.build", &json!({ "document": 999999, "name": "x", "documents": [second] }))
        .expect_err("a missing document to build in is refused");
    assert!(refused.to_string().contains("there is no document"), "the refusal says: {refused}");
    let books = session.document().walk().filter(|node| node.kind == "layout.book").count();
    assert_eq!(books, 1, "nothing is written by a refused build");
}
