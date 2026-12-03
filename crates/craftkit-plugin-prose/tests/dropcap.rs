//! The **drop cap** of a paragraph: set on a paragraph, and read back.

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

/// The **cap** of a paragraph, as the command reads it.
fn cap_of(session: &mut Session, block: u64) -> Json {
    let outcome = session
        .execute("prose.block.paragraph.dropcap.read", &json!({ "block": block }))
        .expect("the cap is read");
    outcome.data["drop_cap"].clone()
}

/// A cap is set on a paragraph, and it is read back as it was written.
#[test]
fn a_cap_is_set_and_read_back() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.dropcap", &json!({ "block": paragraph, "lines": 3 }))
        .expect("the cap is set");

    let cap = cap_of(&mut session, paragraph);
    assert_eq!(cap["lines"], Json::from(3.0), "the cap stands in three lines");
    assert_eq!(cap["position"], Json::String("dropped".to_string()), "and it is dropped into the text");
}

/// The cap may **hang in the margin**, stand **away** from the text and
/// stand in a **font** of its own.
#[test]
fn a_cap_may_hang_in_the_margin() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute(
            "prose.block.paragraph.dropcap",
            &json!({
                "block": paragraph,
                "lines": 4,
                "position": "margin",
                "distance": 6.0,
                "font": "Serif",
            }),
        )
        .expect("the cap is set");

    let cap = cap_of(&mut session, paragraph);
    assert_eq!(cap["lines"], Json::from(4.0), "the cap stands in four lines");
    assert_eq!(cap["position"], Json::String("margin".to_string()), "and it hangs in the margin");
    assert_eq!(cap["distance"], Json::from(6.0), "and it stands six points from the text");
    assert_eq!(cap["font"], Json::String("Serif".to_string()), "and it stands in its own font");
}

/// A paragraph with **no cap** says so.
#[test]
fn a_paragraph_with_no_cap_says_so() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    assert_eq!(cap_of(&mut session, paragraph), Json::Null, "there is no cap");
}

/// A cap may be **taken away**: a cap with no lines is no cap.
#[test]
fn a_cap_may_be_taken_away() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.dropcap", &json!({ "block": paragraph, "lines": 3 }))
        .expect("the cap is set");
    session
        .execute("prose.block.paragraph.dropcap", &json!({ "block": paragraph }))
        .expect("the cap is taken away");

    assert_eq!(cap_of(&mut session, paragraph), Json::Null, "there is no cap any more");
}

/// A **position** that is not one of the tree's is refused, and so are
/// lines that are out of range and a distance that is out of range.
#[test]
fn a_cap_that_is_not_the_tree_s_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let error = session
        .execute(
            "prose.block.paragraph.dropcap",
            &json!({ "block": paragraph, "lines": 3, "position": "sideways" }),
        )
        .expect_err("that position is not one of the tree's");
    assert!(error.to_string().contains("position"), "the refusal says why, and it says {error}");

    let error = session
        .execute("prose.block.paragraph.dropcap", &json!({ "block": paragraph, "lines": 30 }))
        .expect_err("that is too many lines");
    assert!(error.to_string().contains("lines"), "the refusal says why, and it says {error}");

    let error = session
        .execute(
            "prose.block.paragraph.dropcap",
            &json!({ "block": paragraph, "lines": 3, "distance": 5000.0 }),
        )
        .expect_err("that distance is out of range");
    assert!(error.to_string().contains("distance"), "the refusal says why, and it says {error}");

    assert_eq!(cap_of(&mut session, paragraph), Json::Null, "and no cap was set");
}

/// A cap with **no lines** but a position is refused: the lines are
/// what make the cap.
#[test]
fn a_cap_with_no_lines_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let error = session
        .execute("prose.block.paragraph.dropcap", &json!({ "block": paragraph, "position": "margin" }))
        .expect_err("a cap with no lines is no cap");
    assert!(error.to_string().contains("lines"), "the refusal says why, and it says {error}");
}
