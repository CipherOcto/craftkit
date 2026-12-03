//! The **office formats**: a document read from a file, and written to
//! one, through one door.

use craftkit_sdk::serde_json::json;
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

/// A **path** in the scratch, with a name of the test's own.
fn a_path(name: &str) -> String {
    let path = craftkit_scratch::file(name).expect("the scratch is made");
    path.to_string_lossy().to_string()
}

/// A **document** with two paragraphs in it, and the ids of them.
fn a_document(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("prose.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("prose.block.paragraph.add", &json!({ "document": document, "text": "The letter is here." }))
        .expect("the paragraph is added");
    let block = outcome.data["id"].as_u64().expect("the paragraph has an id");
    (document, block)
}

/// The **texts** of the blocks of a document, in order.
fn texts_of(session: &mut Session, document: u64) -> Vec<String> {
    let plan = session.evaluate();
    let item = plan
        .items
        .iter()
        .find(|item| item.node == document && item.kind == "prose.blocks")
        .expect("the blocks are in the plan");
    item.value["blocks"]
        .as_array()
        .expect("the blocks are a list")
        .iter()
        .map(|block| block["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// A document **written** to a file is **read** back as a document of
/// the tree.
#[test]
fn a_document_written_to_a_file_is_read_back() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);
    let path = a_path("the-letter.md");

    let outcome = session
        .execute("prose.document.write", &json!({ "document": document, "path": path }))
        .expect("the document is written");
    assert_eq!(outcome.data["format"], json!("markdown"), "the format is the one the path names");
    assert_eq!(outcome.data["blocks"], json!(1), "and the document holds one block");

    let outcome = session.execute("prose.document.read", &json!({ "path": path })).expect("the file is read");
    let read = outcome.data["document"].as_u64().expect("the document has an id");
    assert_eq!(outcome.data["blocks"], json!(1), "the document that is read holds one block");
    assert_eq!(texts_of(&mut session, read), vec!["The letter is here."], "and it says what it said");
}

/// A document is written as a **package**, and read back as one.
#[test]
fn a_document_is_written_as_a_package_and_read_back() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);
    let path = a_path("the-letter.docx");

    session
        .execute("prose.document.write", &json!({ "document": document, "path": path }))
        .expect("the document is written");
    let outcome = session.execute("prose.document.read", &json!({ "path": path })).expect("the file is read");
    let read = outcome.data["document"].as_u64().expect("the document has an id");
    assert_eq!(outcome.data["format"], json!("docx"), "the format is the one the path names");
    assert_eq!(texts_of(&mut session, read), vec!["The letter is here."], "and it says what it said");
}

/// A format the library does **not** hold is refused by name.
#[test]
fn a_format_that_is_not_held_is_refused_by_name() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);
    let path = a_path("the-letter.odt");

    let error = session
        .execute("prose.document.write", &json!({ "document": document, "path": path }))
        .expect_err("the library holds no such format");
    assert!(error.to_string().contains("odt"), "the refusal names the format: {error}");
}

/// A path that says **no format** is refused.
#[test]
fn a_path_that_says_no_format_is_refused() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);
    let path = a_path("the-letter");

    let error = session
        .execute("prose.document.write", &json!({ "document": document, "path": path }))
        .expect_err("the path says no format");
    assert!(error.to_string().contains("format"), "the refusal says why, and it says {error}");
}

/// A file that is **not there** is refused.
#[test]
fn a_file_that_is_not_there_is_refused() {
    let mut session = session();
    let path = a_path("the-letter-that-is-not-there.md");

    let error =
        session.execute("prose.document.read", &json!({ "path": path })).expect_err("the file is not there");
    assert!(error.to_string().contains("could not be read"), "the refusal says why, and it says {error}");
}

/// The **format** may be named, whatever the path ends with.
#[test]
fn the_format_may_be_named() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);
    let path = a_path("the-letter.dat");

    session
        .execute("prose.document.write", &json!({ "document": document, "path": path, "format": "markdown" }))
        .expect("the document is written");
    let outcome = session
        .execute("prose.document.read", &json!({ "path": path, "format": "markdown" }))
        .expect("the file is read");
    assert_eq!(outcome.data["format"], json!("markdown"), "the format is the one that was named");
}
