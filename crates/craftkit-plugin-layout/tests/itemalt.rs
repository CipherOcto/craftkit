//! The **alt text** of an item: what it says it is.
//!
//! The alt text is a fact of the item, and an item that says nothing
//! reports none, not an empty string.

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

/// A **document** with a **spread** in it.
fn a_spread(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    (document, spread)
}

/// An **item** on a spread.
fn an_item(session: &mut Session, spread: u64) -> u64 {
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({
                "spread": spread,
                "name": "the shape",
                "kind": "layout.item.graphic",
                "shape": "rectangle",
                "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 50.0 },
            }),
        )
        .expect("the item is added");
    outcome.data["id"].as_u64().expect("the item has an id")
}

/// The **facts** of an item, as the plan reports them.
fn facts_of(session: &Session, item: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == item).expect("the item is in the plan");
    entry.value.clone()
}

/// The alt text is read back as it was set.
#[test]
fn the_alt_text_is_read_back_as_it_was_set() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    let outcome = session
        .execute("layout.item.alt", &json!({ "item": item, "alt": "  a red rectangle  " }))
        .expect("the alt text is put");
    assert_eq!(outcome.data["alt"], json!("a red rectangle"), "the text is trimmed");
    assert_eq!(facts_of(&session, item)["alt"], json!("a red rectangle"), "the item says what it was set to");
    let node = session.document().node(item).expect("the item is there");
    assert_eq!(node.data["alt"], json!("a red rectangle"));
}

/// An item with no alt text reports none, not an empty string.
#[test]
fn an_item_with_no_alt_text_reports_none() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    assert!(facts_of(&session, item)["alt"].is_null(), "an item says nothing to begin with");
    session
        .execute("layout.item.alt", &json!({ "item": item, "alt": "a blue circle" }))
        .expect("the alt text is put");
    assert_eq!(facts_of(&session, item)["alt"], json!("a blue circle"));
    let outcome = session
        .execute("layout.item.alt", &json!({ "item": item, "alt": "   " }))
        .expect("the alt text is taken away");
    assert!(outcome.data["alt"].is_null(), "an empty text takes the alt text away");
    let facts = facts_of(&session, item);
    assert!(facts["alt"].is_null(), "the item reports none");
    assert_ne!(facts["alt"], json!(""), "not an empty string");
    assert!(session.document().node(item).expect("the item is there").data.get("alt").is_none());
}

/// A locked item refuses the alt text.
#[test]
fn a_locked_item_refuses_the_alt_text() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session
        .execute("layout.item.alt", &json!({ "item": item, "alt": "the first word" }))
        .expect("the alt text is put");
    session.execute("layout.item.lock", &json!({ "item": item })).expect("the item is locked");
    let error = session
        .execute("layout.item.alt", &json!({ "item": item, "alt": "another word" }))
        .expect_err("the edit is refused");
    assert!(error.to_string().contains("a locked item may not be edited"), "the refusal says why: {error}");
    assert_eq!(facts_of(&session, item)["alt"], json!("the first word"), "the alt text did not change");
}

/// A node that is not an item is refused.
#[test]
fn a_node_that_is_not_an_item_is_refused() {
    let mut session = session();
    let (document, _spread) = a_spread(&mut session);
    let error = session
        .execute("layout.item.alt", &json!({ "item": document, "alt": "a document" }))
        .expect_err("the item is refused");
    assert!(error.to_string().contains("and not an item"), "the refusal says why: {error}");
}
