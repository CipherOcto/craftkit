//! The **numbering of the lines** of a page: set on a document, and
//! read back.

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

/// The **numbering of the lines**, as the command reads it.
fn numbering_of(session: &mut Session, document: u64) -> Json {
    let outcome = session
        .execute("prose.page.linenumber.read", &json!({ "document": document }))
        .expect("the numbering is read");
    outcome.data["line_numbers"].clone()
}

/// The lines are numbered, and the numbering is read back as it was
/// written.
#[test]
fn the_lines_are_numbered_and_the_numbering_is_read_back() {
    let mut session = session();
    let document = a_document(&mut session);

    session
        .execute(
            "prose.page.linenumber",
            &json!({
                "document": document,
                "mode": "continuous",
                "start": 5,
                "count_by": 2,
                "distance": 12.0,
            }),
        )
        .expect("the numbering is set");

    let numbering = numbering_of(&mut session, document);
    assert_eq!(numbering["mode"], Json::String("continuous".to_string()), "the count runs on");
    assert_eq!(numbering["start"], Json::from(5), "and it starts at five");
    assert_eq!(numbering["count_by"], Json::from(2), "and it goes on every second line");
    assert_eq!(numbering["distance"], Json::from(12.0), "and it stands twelve points away");
}

/// A document whose lines are **not numbered** says so.
#[test]
fn a_document_with_no_numbering_says_so() {
    let mut session = session();
    let document = a_document(&mut session);

    let numbering = numbering_of(&mut session, document);
    assert_eq!(numbering["mode"], Json::String("none".to_string()), "the lines are not numbered");
}

/// A **mode** that is not one of the tree's is refused.
#[test]
fn a_mode_that_is_not_the_tree_s_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);

    let error = session
        .execute("prose.page.linenumber", &json!({ "document": document, "mode": "sideways" }))
        .expect_err("that mode is not one of the tree's");
    assert!(error.to_string().contains("mode"), "the refusal says why, and it says {error}");
}

/// A **start**, a **count by** and a **distance** outside their range
/// are refused: the tree refuses and does not clamp.
#[test]
fn a_number_out_of_range_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);

    let error = session
        .execute("prose.page.linenumber", &json!({ "document": document, "start": 0.0 }))
        .expect_err("a start of zero is not a start");
    assert!(error.to_string().contains("start"), "the refusal says why, and it says {error}");

    let error = session
        .execute("prose.page.linenumber", &json!({ "document": document, "count_by": 500.0 }))
        .expect_err("that is too many lines between the numbers");
    assert!(error.to_string().contains("count by"), "the refusal says why, and it says {error}");

    let error = session
        .execute("prose.page.linenumber", &json!({ "document": document, "distance": 5000.0 }))
        .expect_err("that is too far away");
    assert!(error.to_string().contains("distance"), "the refusal says why, and it says {error}");

    assert_eq!(
        numbering_of(&mut session, document)["mode"],
        Json::String("none".to_string()),
        "and nothing was numbered"
    );
}

/// A part that is **not named** keeps what it was.
#[test]
fn a_part_that_is_not_named_keeps_what_it_was() {
    let mut session = session();
    let document = a_document(&mut session);

    session
        .execute(
            "prose.page.linenumber",
            &json!({ "document": document, "mode": "page", "start": 3, "count_by": 4 }),
        )
        .expect("the numbering is set");
    session
        .execute("prose.page.linenumber", &json!({ "document": document, "distance": 8.0 }))
        .expect("the distance is set");

    let numbering = numbering_of(&mut session, document);
    assert_eq!(numbering["mode"], Json::String("page".to_string()), "the mode kept");
    assert_eq!(numbering["start"], Json::from(3), "the start kept");
    assert_eq!(numbering["count_by"], Json::from(4), "the count by kept");
    assert_eq!(numbering["distance"], Json::from(8.0), "and the distance is the new one");
}

/// A mode of `none` turns the numbering **off**.
#[test]
fn a_mode_of_none_turns_the_numbering_off() {
    let mut session = session();
    let document = a_document(&mut session);

    session
        .execute("prose.page.linenumber", &json!({ "document": document, "mode": "page" }))
        .expect("the numbering is set");
    session
        .execute("prose.page.linenumber", &json!({ "document": document, "mode": "none" }))
        .expect("the numbering is turned off");

    assert_eq!(
        numbering_of(&mut session, document)["mode"],
        Json::String("none".to_string()),
        "the lines are not numbered any more"
    );
}
