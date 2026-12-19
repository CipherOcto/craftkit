//! The **shuffled spread**: the pages of a spread stand in the order a rule
//! puts them in.
//!
//! The pages of a shuffled spread are the pages the rule put in that order;
//! a rule that names a page that is not in the spread, that names one twice
//! or that leaves one out is refused; and a node that is not a spread is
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

/// The **pages** of a spread, in the order they stand.
fn pages_of(session: &Session, spread: u64) -> Vec<u64> {
    let node = session.document().node(spread).expect("the spread is there");
    node.children.iter().filter(|child| child.kind == "layout.page").map(|child| child.id).collect()
}

/// The **facts** of a node, as the plan reports them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == node).expect("the node is in the plan");
    entry.value.clone()
}

/// The pages of a shuffled spread are the pages the rule put in that order.
#[test]
fn the_pages_of_a_shuffled_spread_are_the_pages_the_rule_put_in_that_order() {
    let mut session = session();
    let document = a_document(&mut session);
    let spread = a_spread(&mut session, document, "the spread");
    let first = a_page(&mut session, spread, "the first page");
    let second = a_page(&mut session, spread, "the second page");
    let third = a_page(&mut session, spread, "the third page");
    assert_eq!(pages_of(&session, spread), vec![first, second, third]);
    assert_eq!(
        facts_of(&session, spread)["shuffle"],
        json!(null),
        "a spread that was not shuffled has no rule"
    );
    let outcome = session
        .execute("layout.spread.shuffle.set", &json!({ "spread": spread, "pages": [third, first, second] }))
        .expect("the pages are put in the rule's order");
    assert_eq!(outcome.data["pages"], json!([third, first, second]));
    assert_eq!(
        pages_of(&session, spread),
        vec![third, first, second],
        "the pages of the spread stand in the rule's order"
    );
    assert_eq!(
        facts_of(&session, spread)["shuffle"],
        json!([third, first, second]),
        "the rule is kept on the spread"
    );
    session
        .execute("layout.spread.shuffle.set", &json!({ "spread": spread, "pages": [second, third, first] }))
        .expect("a second rule is set");
    assert_eq!(
        pages_of(&session, spread),
        vec![second, third, first],
        "the pages follow the rule that was last set"
    );
    assert_eq!(facts_of(&session, spread)["shuffle"], json!([second, third, first]));
    assert_eq!(facts_of(&session, spread)["pages"], json!(3), "the spread still holds three pages");
}

/// A rule that names a page that is not in the spread is refused.
#[test]
fn a_rule_that_names_a_page_that_is_not_in_the_spread_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let spread = a_spread(&mut session, document, "the spread");
    let first = a_page(&mut session, spread, "the first page");
    let second = a_page(&mut session, spread, "the second page");
    let other = a_spread(&mut session, document, "another spread");
    let stranger = a_page(&mut session, other, "a page of another spread");
    let error = session
        .execute("layout.spread.shuffle.set", &json!({ "spread": spread, "pages": [first, stranger] }))
        .expect_err("a page of another spread is not in this spread");
    assert!(error.to_string().contains("not in the spread"), "the refusal says why: {error}");
    let error = session
        .execute("layout.spread.shuffle.set", &json!({ "spread": spread, "pages": "first then second" }))
        .expect_err("a rule is a list");
    assert!(error.to_string().contains("a list of pages"), "the refusal says why: {error}");
    let error = session
        .execute("layout.spread.shuffle.set", &json!({ "spread": spread, "pages": [first, "second"] }))
        .expect_err("a page is a number");
    assert!(error.to_string().contains("not a page"), "the refusal says why: {error}");
    assert_eq!(pages_of(&session, spread), vec![first, second], "a refused rule moves nothing");
    assert_eq!(facts_of(&session, spread)["shuffle"], json!(null), "a refused rule writes nothing");
}

/// A rule that names a page twice or leaves a page out is refused.
#[test]
fn a_rule_that_names_a_page_twice_or_leaves_one_out_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let spread = a_spread(&mut session, document, "the spread");
    let first = a_page(&mut session, spread, "the first page");
    let second = a_page(&mut session, spread, "the second page");
    let third = a_page(&mut session, spread, "the third page");
    let error = session
        .execute(
            "layout.spread.shuffle.set",
            &json!({ "spread": spread, "pages": [first, first, second, third] }),
        )
        .expect_err("a page appears once in a rule");
    assert!(error.to_string().contains("twice"), "the refusal says why: {error}");
    let error = session
        .execute("layout.spread.shuffle.set", &json!({ "spread": spread, "pages": [first, second] }))
        .expect_err("the rule leaves the third page out");
    assert!(error.to_string().contains("leaves out"), "the refusal says why: {error}");
    assert_eq!(pages_of(&session, spread), vec![first, second, third], "a refused rule moves nothing");
    assert_eq!(facts_of(&session, spread)["shuffle"], json!(null), "a refused rule writes nothing");
}

/// A node that is not a spread is refused.
#[test]
fn a_node_that_is_not_a_spread_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let spread = a_spread(&mut session, document, "the spread");
    let page = a_page(&mut session, spread, "the page");
    let error = session
        .execute("layout.spread.shuffle.set", &json!({ "spread": page, "pages": [page] }))
        .expect_err("a page is not a spread");
    assert!(error.to_string().contains("not a spread"), "the refusal says why: {error}");
    let error = session
        .execute("layout.spread.shuffle.set", &json!({ "spread": 999_999, "pages": [] }))
        .expect_err("a spread that is not there is refused");
    assert!(error.to_string().contains("there is no spread"), "the refusal says why: {error}");
    assert_eq!(facts_of(&session, spread)["shuffle"], json!(null), "nothing was written");
}
