//! How a document is **looked at**: its rulers, the zero point and the
//! preferences.
//!
//! The three are facts of the document and are read back as they were set;
//! a preference or a unit the tree does not know is refused by name; and
//! the facts are read from the document's evaluated plan, without writing.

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

/// A **spread** of a document, and its id.
fn a_spread(session: &mut Session, document: u64) -> u64 {
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    outcome.data["id"].as_u64().expect("the spread has an id")
}

/// The **facts** of a document, as the plan reports them.
fn facts_of(session: &Session, document: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == document).expect("the document is in the plan");
    entry.value.clone()
}

/// The rulers, the zero point and the preference are read back as they
/// were set.
#[test]
fn the_rulers_the_zero_and_the_preference_are_read_back_as_they_were_set() {
    let mut session = session();
    let document = a_document(&mut session);
    let facts = facts_of(&session, document);
    assert_eq!(
        facts["rulers"],
        json!({ "horizontal": null, "vertical": null, "origin": null }),
        "a document that has not set its rulers says nothing"
    );
    assert_eq!(
        facts["zero"],
        json!({ "x": 0.0, "y": 0.0, "locked": false }),
        "the zero point begins at the origin and is not locked"
    );
    assert_eq!(facts["preferences"], json!({}), "a document has no preferences to begin with");
    let outcome = session
        .execute(
            "layout.ruler.set",
            &json!({ "document": document, "horizontal": "millimetres", "vertical": "inches", "origin": "page" }),
        )
        .expect("the rulers are set");
    assert_eq!(
        outcome.data["rulers"],
        json!({ "horizontal": "millimetres", "vertical": "inches", "origin": "page" })
    );
    let facts = facts_of(&session, document);
    assert_eq!(
        facts["rulers"],
        json!({ "horizontal": "millimetres", "vertical": "inches", "origin": "page" }),
        "the rulers are read back as they were set"
    );
    session
        .execute("layout.ruler.set", &json!({ "document": document, "origin": "spine" }))
        .expect("the origin is set on its own");
    let facts = facts_of(&session, document);
    assert_eq!(
        facts["rulers"],
        json!({ "horizontal": "millimetres", "vertical": "inches", "origin": "spine" }),
        "an axis that was not said keeps what it had"
    );
    let outcome = session
        .execute("layout.view.zero.set", &json!({ "document": document, "x": 72.0, "y": 36.0 }))
        .expect("the zero point is set");
    assert_eq!(outcome.data["zero"], json!({ "x": 72.0, "y": 36.0, "locked": false }));
    assert_eq!(
        facts_of(&session, document)["zero"],
        json!({ "x": 72.0, "y": 36.0, "locked": false }),
        "the zero point is read back as it was set"
    );
    session
        .execute(
            "layout.preference.set",
            &json!({ "document": document, "name": "typographers_quotes", "value": true }),
        )
        .expect("the flag is set");
    let outcome = session
        .execute(
            "layout.preference.set",
            &json!({ "document": document, "name": "keyboard_increment", "value": 2.5 }),
        )
        .expect("the length is set");
    assert_eq!(outcome.data["value"], json!(2.5));
    assert_eq!(
        facts_of(&session, document)["preferences"],
        json!({ "typographers_quotes": true, "keyboard_increment": 2.5 }),
        "the preferences are read back as they were set"
    );
    session
        .execute(
            "layout.preference.set",
            &json!({ "document": document, "name": "typographers_quotes", "value": false }),
        )
        .expect("the flag is set again");
    assert_eq!(
        facts_of(&session, document)["preferences"],
        json!({ "typographers_quotes": false, "keyboard_increment": 2.5 }),
        "setting one preference keeps the others"
    );
}

/// A preference or a unit the tree does not know is refused by name.
#[test]
fn a_preference_the_tree_does_not_know_is_refused_by_name() {
    let mut session = session();
    let document = a_document(&mut session);
    let error = session
        .execute(
            "layout.preference.set",
            &json!({ "document": document, "name": "telepathy", "value": true }),
        )
        .expect_err("an unknown preference is refused");
    assert!(error.to_string().contains("not a preference"), "the refusal says why: {error}");
    assert!(error.to_string().contains("telepathy"), "the refusal names the preference: {error}");
    let error = session
        .execute(
            "layout.preference.set",
            &json!({ "document": document, "name": "typographers_quotes", "value": 1 }),
        )
        .expect_err("a flag takes a flag");
    assert!(error.to_string().contains("is a flag"), "the refusal says why: {error}");
    for value in [json!(true), json!(0.0), json!(-2.0), json!("fast")] {
        let error = session
            .execute(
                "layout.preference.set",
                &json!({ "document": document, "name": "keyboard_increment", "value": value }),
            )
            .expect_err("a length takes a number above zero");
        assert!(error.to_string().contains("is a length"), "the refusal says why: {error}");
    }
    let error = session
        .execute("layout.ruler.set", &json!({ "document": document, "horizontal": "furlongs" }))
        .expect_err("an unknown unit is refused");
    assert!(error.to_string().contains("not a unit"), "the refusal says why: {error}");
    let error = session
        .execute("layout.ruler.set", &json!({ "document": document, "origin": "nowhere" }))
        .expect_err("an unknown origin is refused");
    assert!(error.to_string().contains("not a ruler origin"), "the refusal says why: {error}");
    let error = session
        .execute("layout.ruler.set", &json!({ "document": document }))
        .expect_err("a ruler command with nothing to say is refused");
    assert!(error.to_string().contains("nothing to change"), "the refusal says why: {error}");
    let error = session
        .execute("layout.view.zero.set", &json!({ "document": document, "x": 1.0, "reset": true }))
        .expect_err("a zero point is reset or moved, and not both");
    assert!(error.to_string().contains("not both"), "the refusal says why: {error}");
    let facts = facts_of(&session, document);
    assert_eq!(
        facts["rulers"],
        json!({ "horizontal": null, "vertical": null, "origin": null }),
        "a refused ruler writes nothing"
    );
    assert_eq!(
        facts["zero"],
        json!({ "x": 0.0, "y": 0.0, "locked": false }),
        "a refused zero writes nothing"
    );
    assert_eq!(facts["preferences"], json!({}), "a refused preference writes nothing");
}

/// The zero point locks, and a locked zero point refuses to move or reset.
#[test]
fn the_zero_point_locks_and_resets() {
    let mut session = session();
    let document = a_document(&mut session);
    session
        .execute("layout.view.zero.set", &json!({ "document": document, "x": 10.0, "y": 20.0 }))
        .expect("the zero point is set");
    session
        .execute("layout.view.zero.set", &json!({ "document": document, "locked": true }))
        .expect("the zero point is locked");
    assert_eq!(
        facts_of(&session, document)["zero"],
        json!({ "x": 10.0, "y": 20.0, "locked": true }),
        "locking keeps the place and says it is locked"
    );
    for option in [json!({ "x": 1.0 }), json!({ "y": 1.0 }), json!({ "reset": true })] {
        let mut params = option.as_object().cloned().unwrap_or_default();
        params.insert("document".to_string(), json!(document));
        let error = session
            .execute("layout.view.zero.set", &Json::Object(params))
            .expect_err("a locked zero point does not move or reset");
        assert!(error.to_string().contains("locked"), "the refusal says why: {error}");
    }
    assert_eq!(
        facts_of(&session, document)["zero"],
        json!({ "x": 10.0, "y": 20.0, "locked": true }),
        "a refused move leaves the zero point where it was"
    );
    session
        .execute("layout.view.zero.set", &json!({ "document": document, "locked": false }))
        .expect("the zero point is unlocked");
    assert_eq!(
        facts_of(&session, document)["zero"],
        json!({ "x": 10.0, "y": 20.0, "locked": false }),
        "unlocking does not move it"
    );
    session
        .execute("layout.view.zero.set", &json!({ "document": document, "reset": true }))
        .expect("the zero point is reset");
    assert_eq!(
        facts_of(&session, document)["zero"],
        json!({ "x": 0.0, "y": 0.0, "locked": false }),
        "a reset puts it back at the origin"
    );
    session
        .execute("layout.view.zero.set", &json!({ "document": document, "x": -5.0 }))
        .expect("the zero point moves on one axis");
    assert_eq!(
        facts_of(&session, document)["zero"],
        json!({ "x": -5.0, "y": 0.0, "locked": false }),
        "an axis that is not said keeps its place"
    );
}

/// The front end reads the facts from the document, and a node that is not
/// a document is refused by name.
#[test]
fn the_front_end_reads_the_facts_and_a_node_that_is_not_a_document_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    session
        .execute("layout.ruler.set", &json!({ "document": document, "horizontal": "picas" }))
        .expect("the rulers are set");
    let before = session.document().node(document).expect("the document is there").data.clone();
    let first = facts_of(&session, document);
    let second = facts_of(&session, document);
    assert_eq!(first, second, "the facts read the same twice");
    assert_eq!(first["rulers"], json!({ "horizontal": "picas", "vertical": null, "origin": null }));
    assert_eq!(
        session.document().node(document).expect("the document is there").data,
        before,
        "reading the facts writes nothing into the document"
    );
    let spread = a_spread(&mut session, document);
    let error = session
        .execute("layout.ruler.set", &json!({ "document": spread, "horizontal": "picas" }))
        .expect_err("a spread is not a document");
    assert!(error.to_string().contains("not a document"), "the refusal says why: {error}");
    let error = session
        .execute("layout.view.zero.set", &json!({ "document": spread, "reset": true }))
        .expect_err("a spread is not a document");
    assert!(error.to_string().contains("not a document"), "the refusal says why: {error}");
    let error = session
        .execute(
            "layout.preference.set",
            &json!({ "document": spread, "name": "glyph_fallback", "value": true }),
        )
        .expect_err("a spread is not a document");
    assert!(error.to_string().contains("not a document"), "the refusal says why: {error}");
    let error = session
        .execute("layout.ruler.set", &json!({ "document": 999_999, "horizontal": "picas" }))
        .expect_err("a document that is not there is refused");
    assert!(error.to_string().contains("there is no document"), "the refusal says why: {error}");
}
