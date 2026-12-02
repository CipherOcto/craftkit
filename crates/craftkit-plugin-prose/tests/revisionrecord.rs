//! The **recording** of the changes of a document: on and off, and what
//! the battery stores when it is on.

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

/// The **revisions** of a block, as the answer holds them.
fn revisions_of(session: &mut Session, block: u64) -> Vec<Json> {
    let outcome =
        session.execute("prose.block.revisions", &json!({ "block": block })).expect("the revisions are read");
    outcome.data["revisions"].as_array().expect("the revisions are a list").clone()
}

/// Whether the document **records** its changes.
fn recording(session: &mut Session, document: u64) -> bool {
    let outcome = session
        .execute("prose.revision.record", &json!({ "document": document }))
        .expect("the recording is read");
    outcome.data["record"].as_bool().expect("the recording is a flag")
}

/// The **recording** is **off** until a document says it is on.
#[test]
fn the_recording_is_off_until_a_document_says_it_is_on() {
    let mut session = session();
    let document = a_document(&mut session);
    assert!(!recording(&mut session, document), "the recording is off, and it says it is");
}

/// The recording is **switched on**, and it is read back.
#[test]
fn the_recording_is_switched_on_and_off() {
    let mut session = session();
    let document = a_document(&mut session);
    let outcome = session
        .execute("prose.revision.record", &json!({ "document": document, "record": true }))
        .expect("the recording is switched on");
    assert!(outcome.data["record"].as_bool().expect("the recording is a flag"), "the answer says it is on");
    assert!(recording(&mut session, document), "and it is on");

    session
        .execute("prose.revision.record", &json!({ "document": document, "record": false }))
        .expect("the recording is switched off");
    assert!(!recording(&mut session, document), "and it is off");
}

/// A change made while the recording is **on** is **recorded**: the old
/// words are a deletion and the new words are an insertion.
#[test]
fn a_change_made_while_the_recording_is_on_is_recorded() {
    let mut session = session();
    let document = a_document(&mut session);
    session
        .execute("prose.document.properties", &json!({ "document": document, "author": "Ada" }))
        .expect("the author is set");
    let paragraph = a_paragraph(&mut session, document, "the old words");
    session
        .execute("prose.revision.record", &json!({ "document": document, "record": true }))
        .expect("the recording is switched on");

    let outcome = session
        .execute("prose.block.paragraph.text", &json!({ "block": paragraph, "text": "the new words" }))
        .expect("the paragraph is changed");
    assert!(
        outcome.data["recorded"].as_bool().expect("the answer says whether it was recorded"),
        "the answer says the change was recorded"
    );

    let revisions = revisions_of(&mut session, paragraph);
    assert_eq!(revisions.len(), 2, "there are two revisions");
    assert_eq!(revisions[0]["kind"], Json::String("delete".to_string()), "the first is a deletion");
    assert_eq!(
        revisions[0]["text"],
        Json::String("the old words".to_string()),
        "and it covers the old words"
    );
    assert_eq!(revisions[0]["author"], Json::String("Ada".to_string()), "by Ada");
    assert_eq!(revisions[1]["kind"], Json::String("insert".to_string()), "the second is an insertion");
    assert_eq!(
        revisions[1]["text"],
        Json::String("the new words".to_string()),
        "and it covers the new words"
    );
}

/// A change made while the recording is **off** stores nothing.
#[test]
fn a_change_made_while_the_recording_is_off_stores_nothing() {
    let mut session = session();
    let document = a_document(&mut session);
    session
        .execute("prose.document.properties", &json!({ "document": document, "author": "Ada" }))
        .expect("the author is set");
    let paragraph = a_paragraph(&mut session, document, "the old words");

    let outcome = session
        .execute("prose.block.paragraph.text", &json!({ "block": paragraph, "text": "the new words" }))
        .expect("the paragraph is changed");
    assert!(
        !outcome.data["recorded"].as_bool().expect("the answer says whether it was recorded"),
        "the answer says the change was not recorded"
    );
    let revisions = revisions_of(&mut session, paragraph);
    assert!(revisions.is_empty(), "and the block holds no revision");
}

/// A change is recorded **by an author**, and a document that has none
/// cannot record one.
#[test]
fn a_document_with_no_author_cannot_record_a_change() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the old words");
    session
        .execute("prose.revision.record", &json!({ "document": document, "record": true }))
        .expect("the recording is switched on");

    let value = session
        .execute("prose.block.paragraph.text", &json!({ "block": paragraph, "text": "the new words" }))
        .expect_err("the change is refused");
    assert!(value.to_string().contains("author"), "the refusal says why, and it says {}", value);
}

/// A paragraph that **holds a revision** is not touched.
#[test]
fn a_paragraph_that_holds_a_revision_is_not_touched() {
    let mut session = session();
    let document = a_document(&mut session);
    session
        .execute("prose.document.properties", &json!({ "document": document, "author": "Ada" }))
        .expect("the author is set");
    let paragraph = a_paragraph(&mut session, document, "the old words");
    session
        .execute("prose.revision.record", &json!({ "document": document, "record": true }))
        .expect("the recording is switched on");
    session
        .execute("prose.block.paragraph.text", &json!({ "block": paragraph, "text": "the new words" }))
        .expect("the paragraph is changed");

    let value = session
        .execute("prose.block.paragraph.text", &json!({ "block": paragraph, "text": "the other words" }))
        .expect_err("the paragraph is not touched again");
    assert!(value.to_string().contains("revision"), "the refusal says why, and it says {}", value);
}

/// A recorded change is a **real** change: it may be resolved, and the
/// resolution is the tree's own.
#[test]
fn a_recorded_change_may_be_resolved() {
    let mut session = session();
    let document = a_document(&mut session);
    session
        .execute("prose.document.properties", &json!({ "document": document, "author": "Ada" }))
        .expect("the author is set");
    let paragraph = a_paragraph(&mut session, document, "the old words");
    session
        .execute("prose.revision.record", &json!({ "document": document, "record": true }))
        .expect("the recording is switched on");
    session
        .execute("prose.block.paragraph.text", &json!({ "block": paragraph, "text": "the new words" }))
        .expect("the paragraph is changed");

    // The deletion is **accepted**: the old words are really gone.
    session
        .execute("prose.revision.accept", &json!({ "block": paragraph, "run": 0 }))
        .expect("the deletion is accepted");
    let revisions = revisions_of(&mut session, paragraph);
    assert_eq!(revisions.len(), 1, "one revision is left");
    assert_eq!(revisions[0]["kind"], Json::String("insert".to_string()), "and it is the insertion");

    // The insertion is **rejected**: the new words are taken away.
    session
        .execute("prose.revision.reject", &json!({ "block": paragraph, "run": 0 }))
        .expect("the insertion is rejected");
    let revisions = revisions_of(&mut session, paragraph);
    assert!(revisions.is_empty(), "and no revision is left");
}
