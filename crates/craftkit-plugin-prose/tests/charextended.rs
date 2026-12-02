//! The **character** of a piece of text: the facts that mark a run, and
//! the reading back of them.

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

/// The **runs** of a block, as the answer holds them.
fn runs_of(session: &mut Session, block: u64) -> Vec<Json> {
    let outcome =
        session.execute("prose.block.runs.read", &json!({ "block": block })).expect("the runs are read");
    outcome.data["runs"].as_array().expect("the runs are a list").clone()
}

/// The **character** of the first run of a block.
fn character_of(session: &mut Session, block: u64) -> Json {
    let runs = runs_of(session, block);
    runs.first().cloned().expect("the block has a run")
}

/// Every fact that **marks** a run is read back as it was set.
#[test]
fn every_fact_that_marks_a_run_is_read_back_as_it_was_set() {
    let mut session = session();
    let document = a_document(&mut session);

    // **Strike**.
    let paragraph = a_paragraph(&mut session, document, "the words");
    session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 0, "length": 3, "strike": true }))
        .expect("the strike is set");
    assert_eq!(
        character_of(&mut session, paragraph)["strike"],
        Json::Bool(true),
        "the run is struck through"
    );

    // The **vertical alignment**.
    let paragraph = a_paragraph(&mut session, document, "the words");
    session
        .execute(
            "prose.run.format",
            &json!({ "block": paragraph, "start": 0, "length": 3, "vert_align": "superscript" }),
        )
        .expect("the alignment is set");
    assert_eq!(
        character_of(&mut session, paragraph)["vert_align"],
        Json::String("superscript".to_string()),
        "the run is raised"
    );

    // **Capitals**.
    let paragraph = a_paragraph(&mut session, document, "the words");
    session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 0, "length": 3, "caps": true }))
        .expect("the capitals are set");
    assert_eq!(character_of(&mut session, paragraph)["caps"], Json::Bool(true), "the run is in capitals");

    // **Small capitals**.
    let paragraph = a_paragraph(&mut session, document, "the words");
    session
        .execute(
            "prose.run.format",
            &json!({ "block": paragraph, "start": 0, "length": 3, "small_caps": true }),
        )
        .expect("the small capitals are set");
    assert_eq!(
        character_of(&mut session, paragraph)["small_caps"],
        Json::Bool(true),
        "the run is in small capitals"
    );

    // The **highlight**.
    let paragraph = a_paragraph(&mut session, document, "the words");
    session
        .execute(
            "prose.run.format",
            &json!({ "block": paragraph, "start": 0, "length": 3, "highlight": "#ffcc00" }),
        )
        .expect("the highlight is set");
    assert_eq!(
        character_of(&mut session, paragraph)["highlight"],
        Json::String("#ffcc00".to_string()),
        "the run is highlighted"
    );

    // **Hidden**.
    let paragraph = a_paragraph(&mut session, document, "the words");
    session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 0, "length": 3, "hidden": true }))
        .expect("the hidden is set");
    assert_eq!(character_of(&mut session, paragraph)["hidden"], Json::Bool(true), "the run is hidden");
}

/// A fact that was **not set** is absent, and not there as a false.
#[test]
fn a_fact_that_was_not_set_is_absent_and_not_false() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words");

    session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 0, "length": 3, "bold": true }))
        .expect("the bold is set");

    let character = character_of(&mut session, paragraph);
    assert_eq!(character["bold"], Json::Bool(true), "the bold is there");
    assert!(character.get("strike").is_none(), "and the strike is absent, and not false");
    assert!(character.get("hidden").is_none(), "and the hidden is absent, and not false");
    assert!(character.get("caps").is_none(), "and the capitals are absent, and not false");
}

/// A fact set to a value the run **does not take** is refused.
#[test]
fn a_fact_set_to_a_value_the_run_does_not_take_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words");

    // An alignment that is not one of the tree's two.
    let value = session
        .execute(
            "prose.run.format",
            &json!({ "block": paragraph, "start": 0, "length": 3, "vert_align": "sideways" }),
        )
        .expect_err("an alignment that is not one of the tree's two is refused");
    assert!(value.to_string().contains("superscript"), "the refusal says why, and it says {}", value);

    // A highlight that is not a colour.
    let value = session
        .execute(
            "prose.run.format",
            &json!({ "block": paragraph, "start": 0, "length": 3, "highlight": "yellow" }),
        )
        .expect_err("a highlight that is not a colour is refused");
    assert!(value.to_string().contains("colour"), "the refusal says why, and it says {}", value);
}

/// The facts are set on a **range**, and the words outside it keep their
/// own character.
#[test]
fn only_the_words_of_the_range_carry_the_fact() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "one two three");

    session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 4, "length": 3, "strike": true }))
        .expect("the strike is set");

    let runs = runs_of(&mut session, paragraph);
    assert_eq!(runs.len(), 3, "the text is in three runs");
    assert_eq!(runs[0].get("strike"), None, "the first run is not struck through");
    assert_eq!(runs[1]["strike"], Json::Bool(true), "the second run is struck through");
    assert_eq!(runs[1]["text"], Json::String("two".to_string()), "and it covers the range");
    assert_eq!(runs[2].get("strike"), None, "and the third run is not struck through");
}
