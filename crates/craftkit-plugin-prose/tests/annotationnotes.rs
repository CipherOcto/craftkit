//! The **annotation notes** of a document: a note on the document, and the
//! parts a note is split into.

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

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// A **note** is read back as it was written.
#[test]
fn a_note_is_read_back_as_it_was_written() {
    let mut session = session();
    let document = a_document(&mut session);
    let outcome = session
        .execute("prose.note.add", &json!({ "document": document, "text": " alpha beta ", "author": "Ada" }))
        .expect("the note is added");
    let note = outcome.data["note"].as_u64().expect("the note has an id");
    assert_eq!(outcome.data["text"], json!("alpha beta"), "the text is trimmed");
    assert_eq!(outcome.data["author"], json!("Ada"), "the author is there");
    let kind = session
        .evaluate()
        .items
        .into_iter()
        .find(|item| item.node == note)
        .expect("the note is in the plan")
        .kind;
    assert_eq!(kind, "prose.note", "the note is a node of the note kind");
    let facts = facts_of(&session, note);
    assert_eq!(facts["text"], json!("alpha beta"), "the note's text is read back");
    assert_eq!(facts["author"], json!("Ada"), "the note's author is read back");
    assert_eq!(facts["parts"], json!(["alpha beta"]), "an unsplit note is one part");
    let outcome = session
        .execute("prose.note.add", &json!({ "document": document, "text": "a second note" }))
        .expect("the second note is added");
    let other = outcome.data["note"].as_u64().expect("the note has an id");
    assert_eq!(outcome.data["author"], Json::Null, "a note without an author says none");
    let facts = facts_of(&session, other);
    assert_eq!(facts["author"], Json::Null, "and its fact says none, not an empty string");
}

/// A split note gives the **parts** it was split into.
#[test]
fn a_split_note_gives_the_parts_it_was_split_into() {
    let mut session = session();
    let document = a_document(&mut session);
    let outcome = session
        .execute("prose.note.add", &json!({ "document": document, "text": "abcdefghij" }))
        .expect("the note is added");
    let note = outcome.data["note"].as_u64().expect("the note has an id");
    let outcome =
        session.execute("prose.note.split", &json!({ "note": note, "parts": 3 })).expect("the note is split");
    let parts = outcome.data["parts"].as_array().expect("the parts are a list").clone();
    assert_eq!(
        parts,
        vec![json!("abcd"), json!("efg"), json!("hij")],
        "the parts are of nearly equal length, counted in characters"
    );
    let facts = facts_of(&session, note);
    assert_eq!(facts["parts"], json!(["abcd", "efg", "hij"]), "the note gives the parts it was split into");
    let whole: String = facts["parts"]
        .as_array()
        .expect("the parts are a list")
        .iter()
        .map(|part| part.as_str().expect("a part is text"))
        .collect();
    assert_eq!(whole, "abcdefghij", "the parts are the whole text");
    let outcome = session
        .execute("prose.note.split", &json!({ "note": note, "parts": 2 }))
        .expect("the note is split again");
    assert_eq!(
        outcome.data["parts"],
        json!(["abcde", "fghij"]),
        "a new split replaces the parts of the first"
    );
}

/// Splitting a note that has **one part** is refused, and so is a split the
/// note cannot hold, a node that is not a note and a note with no text.
#[test]
fn splitting_a_note_that_has_one_part_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let outcome = session
        .execute("prose.note.add", &json!({ "document": document, "text": "abcdefghij" }))
        .expect("the note is added");
    let note = outcome.data["note"].as_u64().expect("the note has an id");
    let refused = session
        .execute("prose.note.split", &json!({ "note": note, "parts": 1 }))
        .expect_err("the split is refused");
    assert!(refused.to_string().contains("one part"), "the refusal says: {refused}");
    for parts in [0.0, -2.0, 1.5] {
        let refused = session
            .execute("prose.note.split", &json!({ "note": note, "parts": parts }))
            .expect_err("the split is refused");
        assert!(refused.to_string().contains("is not a number of parts"), "the refusal says: {refused}");
    }
    let refused = session
        .execute("prose.note.split", &json!({ "note": note, "parts": 20 }))
        .expect_err("the split is refused");
    assert!(refused.to_string().contains("cannot be split into 20 parts"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.note.split", &json!({ "note": document, "parts": 2 }))
        .expect_err("the split is refused");
    assert!(refused.to_string().contains("not a note"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.note.split", &json!({ "note": 999999, "parts": 2 }))
        .expect_err("the split is refused");
    assert!(refused.to_string().contains("there is no note"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.note.add", &json!({ "document": document, "text": "   " }))
        .expect_err("the empty note is refused");
    assert!(refused.to_string().contains("a note has text"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.note.add", &json!({ "document": 999999, "text": "a note" }))
        .expect_err("the missing document is refused");
    assert!(refused.to_string().contains("there is no document"), "the refusal says: {refused}");
    let facts = facts_of(&session, note);
    assert_eq!(facts["parts"], json!(["abcdefghij"]), "nothing is written by a refused split");
}
