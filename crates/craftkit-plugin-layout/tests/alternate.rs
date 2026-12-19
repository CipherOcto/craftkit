//! The **layout** of a page: the alternate layout it takes and the liquid
//! rule it follows.
//!
//! The layout a page takes is the one that page says, and a page that says
//! nothing takes the spread's; a layout or a liquid rule the tree does not
//! know is refused by name; and a node that is not a page or a spread is
//! refused.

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

/// A **page** in a spread, and its id.
fn a_page(session: &mut Session, spread: u64, name: &str) -> u64 {
    let outcome = session
        .execute(
            "layout.page.add",
            &json!({ "spread": spread, "name": name, "width": 200.0, "height": 300.0 }),
        )
        .expect("the page is added");
    outcome.data["id"].as_u64().expect("the page has an id")
}

/// The **facts** of a node, as the plan reports them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == node).expect("the node is in the plan");
    entry.value.clone()
}

/// The layout a page takes is the one that page says, and a page that
/// says nothing takes the spread's.
#[test]
fn the_layout_a_page_takes_is_the_pages_or_the_spreads() {
    let mut session = session();
    let document = a_document(&mut session);
    let spread = a_spread(&mut session, document, "the spread");
    let first = a_page(&mut session, spread, "the first page");
    let second = a_page(&mut session, spread, "the second page");
    let facts = facts_of(&session, first);
    assert_eq!(facts["layout"], json!(null), "a page that says nothing has no layout to read");
    let outcome = session
        .execute("layout.alternate.set", &json!({ "node": spread, "layout": "landscape" }))
        .expect("the spread says its layout");
    assert_eq!(outcome.data["layout"], json!("landscape"));
    assert_eq!(facts_of(&session, spread)["layout"], json!("landscape"), "the spread says its layout");
    assert_eq!(facts_of(&session, first)["layout"], json!("landscape"), "the page takes the spread's layout");
    assert_eq!(facts_of(&session, second)["layout"], json!("landscape"), "every page of the spread takes it");
    let outcome = session
        .execute("layout.alternate.set", &json!({ "node": first, "layout": "portrait" }))
        .expect("the page says its layout");
    assert_eq!(outcome.data["layout"], json!("portrait"));
    assert_eq!(facts_of(&session, first)["layout"], json!("portrait"), "the page takes the one it says");
    assert_eq!(
        facts_of(&session, second)["layout"],
        json!("landscape"),
        "the other page still takes the spread's"
    );
    assert_eq!(facts_of(&session, spread)["layout"], json!("landscape"), "the spread keeps its own");
    session
        .execute("layout.alternate.set", &json!({ "node": first, "layout": "" }))
        .expect("the page takes its saying back");
    assert_eq!(
        facts_of(&session, first)["layout"],
        json!("landscape"),
        "an empty layout takes the saying away"
    );
    session
        .execute("layout.alternate.set", &json!({ "node": spread, "layout": "" }))
        .expect("the spread takes its saying back");
    assert_eq!(facts_of(&session, spread)["layout"], json!(null), "the spread says nothing now");
    assert_eq!(facts_of(&session, first)["layout"], json!(null), "the page says nothing now too");
}

/// A layout the tree does not know is refused by name.
#[test]
fn a_layout_the_tree_does_not_know_is_refused_by_name() {
    let mut session = session();
    let document = a_document(&mut session);
    let spread = a_spread(&mut session, document, "the spread");
    let page = a_page(&mut session, spread, "the page");
    let error = session
        .execute("layout.alternate.set", &json!({ "node": page, "layout": "tabloid" }))
        .expect_err("an unknown layout is refused");
    assert!(error.to_string().contains("not a layout"), "the refusal says why: {error}");
    assert!(error.to_string().contains("tabloid"), "the refusal names the layout: {error}");
    let error = session
        .execute("layout.alternate.set", &json!({ "node": document, "layout": "portrait" }))
        .expect_err("a document is not a page or a spread");
    assert!(error.to_string().contains("not a page or a spread"), "the refusal says why: {error}");
    let error = session
        .execute("layout.alternate.set", &json!({ "node": 999_999, "layout": "portrait" }))
        .expect_err("a node that is not there is refused");
    assert!(error.to_string().contains("there is no node"), "the refusal says why: {error}");
    assert_eq!(facts_of(&session, page)["layout"], json!(null), "a refused layout writes nothing");
}

/// The liquid rule a page follows is the one that page says, and a page
/// that says nothing follows the spread's.
#[test]
fn the_liquid_rule_a_page_follows_is_the_pages_or_the_spreads() {
    let mut session = session();
    let document = a_document(&mut session);
    let spread = a_spread(&mut session, document, "the spread");
    let first = a_page(&mut session, spread, "the first page");
    let second = a_page(&mut session, spread, "the second page");
    assert_eq!(
        facts_of(&session, first)["liquid"],
        json!(null),
        "a page that says nothing has no rule to read"
    );
    let outcome = session
        .execute("layout.liquid.set", &json!({ "node": spread, "rule": "scale" }))
        .expect("the spread says its rule");
    assert_eq!(outcome.data["rule"], json!("scale"));
    assert_eq!(facts_of(&session, spread)["liquid"], json!("scale"), "the spread says its rule");
    assert_eq!(facts_of(&session, first)["liquid"], json!("scale"), "the page follows the spread's rule");
    assert_eq!(facts_of(&session, second)["liquid"], json!("scale"), "every page of the spread follows it");
    session
        .execute("layout.liquid.set", &json!({ "node": first, "rule": "guide_based" }))
        .expect("the page says its rule");
    assert_eq!(facts_of(&session, first)["liquid"], json!("guide_based"), "the page follows the one it says");
    assert_eq!(
        facts_of(&session, second)["liquid"],
        json!("scale"),
        "the other page still follows the spread's"
    );
    session
        .execute("layout.liquid.set", &json!({ "node": first, "rule": "" }))
        .expect("the page takes its saying back");
    assert_eq!(facts_of(&session, first)["liquid"], json!("scale"), "an empty rule takes the saying away");
    session
        .execute("layout.liquid.set", &json!({ "node": spread, "rule": "off" }))
        .expect("the spread says off");
    assert_eq!(facts_of(&session, second)["liquid"], json!("off"), "a page follows the rule its spread says");
}

/// A liquid rule the tree does not know is refused by name.
#[test]
fn a_liquid_rule_the_tree_does_not_know_is_refused_by_name() {
    let mut session = session();
    let document = a_document(&mut session);
    let spread = a_spread(&mut session, document, "the spread");
    let page = a_page(&mut session, spread, "the page");
    let error = session
        .execute("layout.liquid.set", &json!({ "node": page, "rule": "stretch" }))
        .expect_err("an unknown rule is refused");
    assert!(error.to_string().contains("not a liquid rule"), "the refusal says why: {error}");
    assert!(error.to_string().contains("stretch"), "the refusal names the rule: {error}");
    let error = session
        .execute("layout.liquid.set", &json!({ "node": document, "rule": "off" }))
        .expect_err("a document is not a page or a spread");
    assert!(error.to_string().contains("not a page or a spread"), "the refusal says why: {error}");
    let error = session
        .execute("layout.liquid.set", &json!({ "node": 999_999, "rule": "off" }))
        .expect_err("a node that is not there is refused");
    assert!(error.to_string().contains("there is no node"), "the refusal says why: {error}");
    assert_eq!(facts_of(&session, page)["liquid"], json!(null), "a refused rule writes nothing");
}
