//! The **sections** of a document: a range of pages that carries a number
//! of its own.
//!
//! A section holds the range of pages it was given and the number it was
//! given; a range that runs backwards is refused, not reordered; a
//! section's number may be set afterwards; and a node that is not a
//! document is refused.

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
fn a_document(session: &mut Session) -> u64 {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **spread** in a document, and its id.
fn a_spread(session: &mut Session, document: u64, name: &str) -> u64 {
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": name }))
        .expect("the spread is added");
    outcome.data["id"].as_u64().expect("the spread has an id")
}

/// A **page** in a spread.
fn a_page(session: &mut Session, spread: u64, name: &str) -> u64 {
    let outcome = session
        .execute(
            "layout.page.add",
            &json!({ "spread": spread, "name": name, "width": 200.0, "height": 300.0 }),
        )
        .expect("the page is added");
    outcome.data["id"].as_u64().expect("the page has an id")
}

/// A **document of pages**: a document with the given number of pages,
/// standing one after another.
fn a_document_of_pages(session: &mut Session, pages: usize) -> u64 {
    let document = a_document(session);
    let spread = a_spread(session, document, "the spread");
    for index in 0..pages {
        a_page(session, spread, &format!("page {index}"));
    }
    document
}

/// The **facts** of a node, as the plan reports them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == node).expect("the node is in the plan");
    entry.value.clone()
}

/// A section holds the range of pages it was given and the number it was
/// given.
#[test]
fn a_section_holds_the_range_of_pages_and_the_number_it_was_given() {
    let mut session = session();
    let document = a_document_of_pages(&mut session, 6);
    assert_eq!(facts_of(&session, document)["sections"], json!([]), "a document begins with no section");
    let outcome = session
        .execute(
            "layout.section.add",
            &json!({ "document": document, "first": 1.0, "last": 3.0, "number": 1.0 }),
        )
        .expect("the first section is added");
    assert_eq!(outcome.data["section"], json!({ "first": 1, "last": 3, "number": 1 }));
    assert_eq!(
        facts_of(&session, document)["sections"],
        json!([{ "first": 1, "last": 3, "number": 1 }]),
        "the section holds the range and the number it was given"
    );
    session
        .execute(
            "layout.section.add",
            &json!({ "document": document, "first": 4.0, "last": 6.0, "number": 5.0 }),
        )
        .expect("the second section is added");
    assert_eq!(
        facts_of(&session, document)["sections"],
        json!([
            { "first": 1, "last": 3, "number": 1 },
            { "first": 4, "last": 6, "number": 5 },
        ]),
        "the sections stand in the order of their pages"
    );
    session
        .execute(
            "layout.section.add",
            &json!({ "document": document, "first": 2.0, "last": 2.0, "number": 9.0 }),
        )
        .expect_err("a page belongs to one section");
    session
        .execute(
            "layout.section.add",
            &json!({ "document": document, "first": 1.0, "last": 2.0, "number": 9.0 }),
        )
        .expect_err("the range overlaps the first section");
    assert_eq!(
        facts_of(&session, document)["sections"],
        json!([
            { "first": 1, "last": 3, "number": 1 },
            { "first": 4, "last": 6, "number": 5 },
        ]),
        "a refused section writes nothing"
    );
}

/// A range that runs backwards is refused, not reordered.
#[test]
fn a_range_that_runs_backwards_is_refused_not_reordered() {
    let mut session = session();
    let document = a_document_of_pages(&mut session, 6);
    let error = session
        .execute(
            "layout.section.add",
            &json!({ "document": document, "first": 5.0, "last": 2.0, "number": 1.0 }),
        )
        .expect_err("a range that runs backwards is refused");
    assert!(error.to_string().contains("runs backwards"), "the refusal says why: {error}");
    for first in [0.0, -1.0, 1.5] {
        let error = session
            .execute(
                "layout.section.add",
                &json!({ "document": document, "first": first, "last": 3.0, "number": 1.0 }),
            )
            .expect_err("a page is a whole number from one");
        assert!(error.to_string().contains("a page is a whole number"), "the refusal says why: {error}");
    }
    let error = session
        .execute(
            "layout.section.add",
            &json!({ "document": document, "first": 1.0, "last": 7.0, "number": 1.0 }),
        )
        .expect_err("there is no seventh page");
    assert!(error.to_string().contains("there is no page 7"), "the refusal says why: {error}");
    for number in [0.0, -2.0, 1.5, 100_000.0] {
        let error = session
            .execute(
                "layout.section.add",
                &json!({ "document": document, "first": 1.0, "last": 3.0, "number": number }),
            )
            .expect_err("a number is a whole number above zero");
        assert!(error.to_string().contains("not a section's number"), "the refusal says why: {error}");
    }
    assert_eq!(facts_of(&session, document)["sections"], json!([]), "no refused section was written");
    let empty = a_document(&mut session);
    a_spread(&mut session, empty, "the empty spread");
    let error = session
        .execute(
            "layout.section.add",
            &json!({ "document": empty, "first": 1.0, "last": 1.0, "number": 1.0 }),
        )
        .expect_err("a document with no page has no section");
    assert!(error.to_string().contains("has no page"), "the refusal says why: {error}");
}

/// A section's number may be set afterwards.
#[test]
fn a_sections_number_may_be_set_afterwards() {
    let mut session = session();
    let document = a_document_of_pages(&mut session, 6);
    session
        .execute(
            "layout.section.add",
            &json!({ "document": document, "first": 1.0, "last": 3.0, "number": 1.0 }),
        )
        .expect("the first section is added");
    session
        .execute(
            "layout.section.add",
            &json!({ "document": document, "first": 4.0, "last": 6.0, "number": 4.0 }),
        )
        .expect("the second section is added");
    let outcome = session
        .execute(
            "layout.section.number.set",
            &json!({ "document": document, "section": 2.0, "number": 10.0 }),
        )
        .expect("the second section's number is set");
    assert_eq!(outcome.data["section"], json!({ "first": 4, "last": 6, "number": 10 }));
    let facts = facts_of(&session, document);
    assert_eq!(
        facts["sections"],
        json!([
            { "first": 1, "last": 3, "number": 1 },
            { "first": 4, "last": 6, "number": 10 },
        ]),
        "the section's number is the one that was set, and its range is the range it had"
    );
    let error = session
        .execute("layout.section.number.set", &json!({ "document": document, "section": 5.0, "number": 2.0 }))
        .expect_err("there is no fifth section");
    assert!(error.to_string().contains("there is no section 5"), "the refusal says why: {error}");
    for section in [0.0, 1.5] {
        let error = session
            .execute(
                "layout.section.number.set",
                &json!({ "document": document, "section": section, "number": 2.0 }),
            )
            .expect_err("a section is counted from one");
        assert!(error.to_string().contains("counted from one"), "the refusal says why: {error}");
    }
    let error = session
        .execute("layout.section.number.set", &json!({ "document": document, "section": 1.0, "number": 0.0 }))
        .expect_err("a number is above zero");
    assert!(error.to_string().contains("not a section's number"), "the refusal says why: {error}");
    assert_eq!(
        facts_of(&session, document)["sections"],
        json!([
            { "first": 1, "last": 3, "number": 1 },
            { "first": 4, "last": 6, "number": 10 },
        ]),
        "a refused number writes nothing"
    );
}

/// A node that is not a document is refused.
#[test]
fn a_node_that_is_not_a_document_is_refused() {
    let mut session = session();
    let document = a_document_of_pages(&mut session, 3);
    let spread = a_spread(&mut session, document, "another spread");
    let error = session
        .execute(
            "layout.section.add",
            &json!({ "document": spread, "first": 1.0, "last": 1.0, "number": 1.0 }),
        )
        .expect_err("a spread is not a document");
    assert!(error.to_string().contains("not a document"), "the refusal says why: {error}");
    let error = session
        .execute("layout.section.number.set", &json!({ "document": spread, "section": 1.0, "number": 1.0 }))
        .expect_err("a spread is not a document");
    assert!(error.to_string().contains("not a document"), "the refusal says why: {error}");
    let error = session
        .execute(
            "layout.section.add",
            &json!({ "document": 999_999, "first": 1.0, "last": 1.0, "number": 1.0 }),
        )
        .expect_err("a document that is not there is refused");
    assert!(error.to_string().contains("there is no document"), "the refusal says why: {error}");
    assert_eq!(facts_of(&session, document)["sections"], json!([]), "nothing was written");
}
