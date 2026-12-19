//! The **parent spread** and the overrides of its facts.
//!
//! A spread may follow a parent spread, and a page of it reads the
//! parent's inherited facts — its margins and its columns — from the page
//! at the same place in the parent until the page overrides them and reads
//! its own. An override on a page whose parent spread has no page at its
//! place is refused.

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

/// A page reads the parent spread's facts until it overrides them, and
/// then reads its own.
#[test]
fn a_page_reads_the_parent_spreads_facts_until_it_overrides_them() {
    let mut session = session();
    let document = a_document(&mut session);
    let parent = a_spread(&mut session, document, "the parent spread");
    let parent_page = a_page(&mut session, parent, "the parent page");
    session
        .execute(
            "layout.page.margin",
            &json!({ "page": parent_page, "top": 20.0, "bottom": 20.0, "left": 15.0, "right": 15.0 }),
        )
        .expect("the parent page has margins");
    session
        .execute("layout.page.columns", &json!({ "page": parent_page, "count": 2, "gutter": 10.0 }))
        .expect("the parent page has columns");
    let child = a_spread(&mut session, document, "the child spread");
    let child_page = a_page(&mut session, child, "the child page");
    let outcome = session
        .execute("layout.parent.set", &json!({ "spread": child, "parent": parent }))
        .expect("the spread follows the parent spread");
    assert_eq!(outcome.data["parent"], json!(parent));
    assert_eq!(facts_of(&session, child)["parent"], json!(parent), "the spread says what it follows");
    let facts = facts_of(&session, child_page);
    assert_eq!(
        facts["margin"],
        json!({ "top": 20.0, "bottom": 20.0, "left": 15.0, "right": 15.0 }),
        "the page reads its parent's margins"
    );
    assert_eq!(
        facts["columns"],
        json!({ "count": 2, "gutter": 10.0 }),
        "the page reads its parent's columns"
    );
    assert_eq!(
        facts["column_boxes"].as_array().map(|boxes| boxes.len()),
        Some(2),
        "the derived column boxes follow the parent's columns"
    );
    let outcome = session
        .execute("layout.parent.override.set", &json!({ "page": child_page, "top": 5.0 }))
        .expect("the page overrides the top margin");
    assert_eq!(outcome.data["margin"], json!({ "top": 5.0, "bottom": 20.0, "left": 15.0, "right": 15.0 }));
    let facts = facts_of(&session, child_page);
    assert_eq!(
        facts["margin"],
        json!({ "top": 5.0, "bottom": 20.0, "left": 15.0, "right": 15.0 }),
        "the page reads its own margin on the side it overrode, and the parent's on the rest"
    );
    assert_eq!(
        facts["columns"],
        json!({ "count": 2, "gutter": 10.0 }),
        "an override of the margin leaves the columns as the parent has them"
    );
    session
        .execute("layout.parent.override.set", &json!({ "page": child_page, "columns": 3, "gutter": 4.0 }))
        .expect("the page overrides the columns");
    let facts = facts_of(&session, child_page);
    assert_eq!(facts["columns"], json!({ "count": 3, "gutter": 4.0 }), "the page reads its own columns");
    assert_eq!(
        facts["margin"],
        json!({ "top": 5.0, "bottom": 20.0, "left": 15.0, "right": 15.0 }),
        "an override of the columns leaves the margin as it was"
    );
    let parent_facts = facts_of(&session, parent_page);
    assert_eq!(
        parent_facts["margin"],
        json!({ "top": 20.0, "bottom": 20.0, "left": 15.0, "right": 15.0 }),
        "the parent page's own margins are not changed by the override"
    );
    assert_eq!(
        parent_facts["columns"],
        json!({ "count": 2, "gutter": 10.0 }),
        "the parent page's own columns are not changed by the override"
    );
}

/// An override on a page whose spread follows no parent spread, or whose
/// parent spread has no page at its place, is refused.
#[test]
fn an_override_on_a_page_that_is_not_in_the_parent_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let parent = a_spread(&mut session, document, "the parent spread");
    a_page(&mut session, parent, "the parent page");
    let loose = a_spread(&mut session, document, "the loose spread");
    let loose_page = a_page(&mut session, loose, "the loose page");
    let error = session
        .execute("layout.parent.override.set", &json!({ "page": loose_page, "top": 5.0 }))
        .expect_err("a page in a spread with no parent has no facts to override");
    assert!(error.to_string().contains("follows no parent spread"), "the refusal says why: {error}");
    let child = a_spread(&mut session, document, "the child spread");
    a_page(&mut session, child, "the first child page");
    let second = a_page(&mut session, child, "the second child page");
    session
        .execute("layout.parent.set", &json!({ "spread": child, "parent": parent }))
        .expect("the spread follows the parent spread");
    let error = session
        .execute("layout.parent.override.set", &json!({ "page": second, "top": 5.0 }))
        .expect_err("the parent spread has no second page");
    assert!(error.to_string().contains("has no page at the place"), "the refusal says why: {error}");
    let facts = facts_of(&session, second);
    assert_eq!(
        facts["margin"],
        json!({ "top": 0.0, "bottom": 0.0, "left": 0.0, "right": 0.0 }),
        "a refused override writes nothing"
    );
}

/// A parent spread that is not a spread, that is the spread itself, or
/// that makes a loop is refused; and a parent may be taken away.
#[test]
fn a_parent_spread_that_is_not_one_or_makes_a_loop_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let one = a_spread(&mut session, document, "one");
    let two = a_spread(&mut session, document, "two");
    let page = a_page(&mut session, one, "a page");
    let error = session
        .execute("layout.parent.set", &json!({ "spread": one, "parent": page }))
        .expect_err("a page is not a spread");
    assert!(error.to_string().contains("not a spread"), "the refusal says why: {error}");
    let error = session
        .execute("layout.parent.set", &json!({ "spread": one, "parent": 999_999 }))
        .expect_err("a parent that is not there is refused");
    assert!(error.to_string().contains("there is no node"), "the refusal says why: {error}");
    let error = session
        .execute("layout.parent.set", &json!({ "spread": one, "parent": one }))
        .expect_err("a spread may not be its own parent");
    assert!(error.to_string().contains("its own parent"), "the refusal says why: {error}");
    session.execute("layout.parent.set", &json!({ "spread": one, "parent": two })).expect("one follows two");
    let error = session
        .execute("layout.parent.set", &json!({ "spread": two, "parent": one }))
        .expect_err("that would be a loop");
    assert!(error.to_string().contains("is a loop"), "the refusal says why: {error}");
    assert_eq!(facts_of(&session, two)["parent"], json!(null), "a refused parent writes nothing");
    session.execute("layout.parent.set", &json!({ "spread": one })).expect("the parent is taken away");
    assert_eq!(facts_of(&session, one)["parent"], json!(null), "the spread follows no spread now");
    let error = session
        .execute("layout.parent.set", &json!({ "spread": one }))
        .expect_err("there is no parent to take away");
    assert!(error.to_string().contains("follows no spread"), "the refusal says why: {error}");
}

/// An override whose facts do not fit the page is refused, and nothing is
/// written.
#[test]
fn an_override_that_does_not_fit_the_page_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let parent = a_spread(&mut session, document, "the parent spread");
    let parent_page = a_page(&mut session, parent, "the parent page");
    session
        .execute("layout.page.margin", &json!({ "page": parent_page, "top": 20.0, "left": 15.0 }))
        .expect("the parent page has margins");
    let child = a_spread(&mut session, document, "the child spread");
    let child_page = a_page(&mut session, child, "the child page");
    session
        .execute("layout.parent.set", &json!({ "spread": child, "parent": parent }))
        .expect("the spread follows the parent spread");
    let error = session
        .execute("layout.parent.override.set", &json!({ "page": child_page }))
        .expect_err("the command says nothing to change");
    assert!(error.to_string().contains("nothing to change"), "the refusal says why: {error}");
    for top in [-1.0, -10.0] {
        let error = session
            .execute("layout.parent.override.set", &json!({ "page": child_page, "top": top }))
            .expect_err("a negative margin is refused");
        assert!(error.to_string().contains("not the room of a margin"), "the refusal says why: {error}");
    }
    let error = session
        .execute("layout.parent.override.set", &json!({ "page": child_page, "left": 120.0, "right": 120.0 }))
        .expect_err("margins that leave no room are refused");
    assert!(error.to_string().contains("leave no room"), "the refusal says why: {error}");
    for count in [0.0, 1.5, 217.0] {
        let error = session
            .execute("layout.parent.override.set", &json!({ "page": child_page, "columns": count }))
            .expect_err("a number of columns that is not one is refused");
        assert!(
            error.to_string().contains("not a number of columns") || error.to_string().contains("at most"),
            "the refusal says why: {error}"
        );
    }
    let error = session
        .execute("layout.parent.override.set", &json!({ "page": child_page, "gutter": -2.0 }))
        .expect_err("a negative gutter is refused");
    assert!(error.to_string().contains("not a gutter"), "the refusal says why: {error}");
    let error = session
        .execute("layout.parent.override.set", &json!({ "page": child_page, "columns": 2, "gutter": 500.0 }))
        .expect_err("columns that do not fit are refused");
    assert!(error.to_string().contains("do not fit"), "the refusal says why: {error}");
    let facts = facts_of(&session, child_page);
    assert_eq!(
        facts["margin"],
        json!({ "top": 20.0, "bottom": 0.0, "left": 15.0, "right": 0.0 }),
        "a refused override writes no margin, so the parent's stands"
    );
    assert_eq!(
        facts["columns"],
        json!({ "count": 1, "gutter": 0.0 }),
        "a refused override writes no columns"
    );
}
