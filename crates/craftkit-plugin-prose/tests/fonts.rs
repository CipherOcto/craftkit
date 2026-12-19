//! The **fonts** of a document: a resource the document holds, and a fact of
//! a run.
//!
//! The plan's own proof: the font the document holds is the font it was added
//! as, a run's font is the font it was given, and a run that refers to a font
//! the document does not hold is refused by name.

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

/// A **paragraph** of a document, with its text.
fn a_paragraph(session: &mut Session, document: u64, text: &str) -> u64 {
    let outcome = session
        .execute("prose.block.paragraph.add", &json!({ "document": document, "text": text }))
        .expect("the paragraph is added");
    outcome.data["id"].as_u64().expect("the paragraph has an id")
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// The **runs** of a block, as the reading holds them.
fn runs_of(session: &mut Session, block: u64) -> Vec<Json> {
    let outcome =
        session.execute("prose.block.runs.read", &json!({ "block": block })).expect("the runs are read");
    outcome.data["runs"].as_array().expect("the runs are a list").clone()
}

/// The **font the document holds** is the font it was added as, and a run's
/// font is the font it was given.
#[test]
fn a_font_is_held_by_the_document_as_it_was_added_and_a_run_takes_the_font_it_is_given() {
    let mut session = session();
    let document = a_document(&mut session);
    let body = session
        .execute("prose.font.add", &json!({ "document": document, "name": "Body", "family": "Source Serif" }))
        .expect("the body font is added");
    assert_eq!(body.data["name"], json!("Body"), "the answer names the font");
    assert_eq!(body.data["family"], json!("Source Serif"), "and its family");
    let head = session
        .execute("prose.font.add", &json!({ "document": document, "name": "Head", "family": "Source Sans" }))
        .expect("the head font is added");
    let head_id = head.data["id"].as_u64().expect("the font has an id");
    let kind = session
        .evaluate()
        .items
        .into_iter()
        .find(|item| item.node == head_id)
        .expect("the font is in the plan")
        .kind;
    assert_eq!(kind, "prose.font", "the font is a node of the font kind");
    let facts = facts_of(&session, head_id);
    assert_eq!(facts["name"], json!("Head"), "the font's name is read back");
    assert_eq!(facts["family"], json!("Source Sans"), "and its family is read back");
    // The document's facts report the fonts it holds, in the order they
    // were added.
    let held = facts_of(&session, document);
    let fonts = held["fonts"].as_array().expect("the document reports its fonts");
    assert_eq!(fonts.len(), 2, "the document holds two fonts");
    assert_eq!(fonts[0]["name"], json!("Body"), "the first is the one added first");
    assert_eq!(fonts[0]["family"], json!("Source Serif"), "with its family");
    assert_eq!(fonts[1]["name"], json!("Head"), "and the second the one added next");
    assert_eq!(fonts[1]["family"], json!("Source Sans"), "with its family");

    // A run's font is the font it was given, on the range and no other.
    let paragraph = a_paragraph(&mut session, document, "one two");
    session
        .execute(
            "prose.run.font.set",
            &json!({ "block": paragraph, "start": 0, "length": 3, "font": "Head" }),
        )
        .expect("the font of the range is set");
    let runs = runs_of(&mut session, paragraph);
    assert_eq!(runs.len(), 2, "the text is cut into the range and the rest");
    assert_eq!(runs[0]["text"], json!("one"), "the range is the first word");
    assert_eq!(runs[0]["font"], json!("Head"), "its font is the font it was given");
    assert!(
        runs.get(1).and_then(|run| run.get("font")).map(|font| font.is_null()).unwrap_or(true),
        "the rest has no font"
    );
    let facts = facts_of(&session, paragraph);
    let held_runs = facts["runs"].as_array().expect("the paragraph reports its runs");
    assert_eq!(held_runs[0]["font"], json!("Head"), "the paragraph's facts report the run's font");
    assert_eq!(held_runs[1]["font"], Json::Null, "and report none for the run that has none");

    // A second font over part of the first run splits it again.
    session
        .execute(
            "prose.run.font.set",
            &json!({ "block": paragraph, "start": 1, "length": 1, "font": "Body" }),
        )
        .expect("the font of one character is set");
    let runs = runs_of(&mut session, paragraph);
    assert_eq!(runs.len(), 4, "the range is cut into the pieces on either side and within");
    assert_eq!(runs[0]["text"], json!("o"), "the piece before the character");
    assert_eq!(runs[0]["font"], json!("Head"), "keeps the font the run it was cut from had");
    assert_eq!(runs[1]["text"], json!("n"), "the character");
    assert_eq!(runs[1]["font"], json!("Body"), "has the font it was given");
    assert_eq!(runs[2]["text"], json!("e"), "the piece after it");
    assert_eq!(runs[2]["font"], json!("Head"), "keeps the font it had");
    assert_eq!(runs[3]["text"], json!(" two"), "and the rest of the text");
    assert!(runs[3].get("font").map(|font| font.is_null()).unwrap_or(true), "still has no font");

    // A second font of the same name is refused, as are an empty name and an
    // empty family.
    let refused = session
        .execute("prose.font.add", &json!({ "document": document, "name": "Body", "family": "Other" }))
        .expect_err("a second font of the same name is refused");
    assert!(
        refused.to_string().contains("already has a font named `Body`"),
        "the refusal names it: {refused}"
    );
    let refused = session
        .execute("prose.font.add", &json!({ "document": document, "name": " ", "family": "Other" }))
        .expect_err("an empty name is refused");
    assert!(refused.to_string().contains("has a name"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.font.add", &json!({ "document": document, "name": "Other", "family": "" }))
        .expect_err("an empty family is refused");
    assert!(refused.to_string().contains("has a family"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.font.add", &json!({ "document": paragraph, "name": "Other", "family": "A" }))
        .expect_err("a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
}

/// A **run that refers to a font the document does not hold** is refused by
/// name, and nothing is written.
#[test]
fn a_run_that_refers_to_a_font_the_document_does_not_hold_is_refused_by_name() {
    let mut session = session();
    let document = a_document(&mut session);
    session
        .execute("prose.font.add", &json!({ "document": document, "name": "Body", "family": "Source Serif" }))
        .expect("the font is added");
    let paragraph = a_paragraph(&mut session, document, "one two");
    let refused = session
        .execute(
            "prose.run.font.set",
            &json!({ "block": paragraph, "start": 0, "length": 3, "font": "Missing" }),
        )
        .expect_err("a font the document does not hold is refused");
    assert!(refused.to_string().contains("no font named `Missing`"), "the refusal names the font: {refused}");
    let runs = runs_of(&mut session, paragraph);
    assert!(runs.is_empty(), "nothing was written to the runs");

    // The runs may not be given a font the document does not hold either.
    let refused = session
        .execute(
            "prose.block.runs",
            &json!({ "block": paragraph, "runs": [{ "len": 7, "font": "Missing" }] }),
        )
        .expect_err("a run set to a font the document does not hold is refused");
    assert!(refused.to_string().contains("no font named `Missing`"), "the refusal names the font: {refused}");

    // A range outside the text is refused, and a block that is not a block
    // is refused.
    let refused = session
        .execute(
            "prose.run.font.set",
            &json!({ "block": paragraph, "start": 5, "length": 10, "font": "Body" }),
        )
        .expect_err("a range past the end of the text is refused");
    assert!(refused.to_string().contains("the text has 7 characters"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.run.font.set", &json!({ "block": document, "start": 0, "length": 1, "font": "Body" }))
        .expect_err("a node that is not a block is refused");
    assert!(refused.to_string().contains("and not a block"), "the refusal says: {refused}");
}
