//! The **page's own facts**: the place it stands at in its spread and its
//! size.
//!
//! A page is inserted at a place among the pages of its spread, and the
//! pages after it move along; a place outside the spread is refused, not
//! clamped. A page's width and height may be set after the page exists,
//! and a size of zero or less is refused.

use craftkit_sdk::serde_json::json;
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

/// A document with a spread and two pages, `first` and `second`.
fn a_spread(session: &mut Session) -> (u64, u64, Vec<u64>) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    let mut pages = Vec::new();
    for name in ["first", "second"] {
        let outcome = session
            .execute(
                "layout.page.add",
                &json!({ "spread": spread, "name": name, "width": 100, "height": 200 }),
            )
            .expect("the page is added");
        pages.push(outcome.data["id"].as_u64().expect("the page has an id"));
    }
    (document, spread, pages)
}

/// The **pages** of a spread, in the order they stand in.
fn pages_of(session: &Session, spread: u64) -> Vec<u64> {
    session
        .document()
        .node(spread)
        .expect("the spread is there")
        .children
        .iter()
        .filter(|child| child.kind == "layout.page")
        .map(|child| child.id)
        .collect()
}

/// The **name** of a node.
fn name_of(session: &Session, node: u64) -> String {
    session.document().node(node).expect("the node is there").name.clone()
}

/// The **width** and **height** a page reports.
fn size_of(session: &Session, page: u64) -> (f64, f64) {
    let node = session.document().node(page).expect("the page is there");
    (
        node.data["width"].as_f64().expect("the page has a width"),
        node.data["height"].as_f64().expect("the page has a height"),
    )
}

/// The **plan's** word about a page: what the kind evaluates it to.
fn reported_size(session: &Session, page: u64) -> (f64, f64) {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == page).expect("the page is evaluated");
    (
        item.value["width"].as_f64().expect("the page reports a width"),
        item.value["height"].as_f64().expect("the page reports a height"),
    )
}

/// A page inserted at an index sits at that index, and the pages after it
/// move along.
#[test]
fn a_page_inserted_at_an_index_sits_at_that_index() {
    let mut session = session();
    let (_document, spread, pages) = a_spread(&mut session);
    let outcome = session
        .execute("layout.page.insert", &json!({ "spread": spread, "name": "middle", "index": 1 }))
        .expect("the page is inserted");
    let middle = outcome.data["id"].as_u64().expect("the answer names the page");
    assert_eq!(pages_of(&session, spread), vec![pages[0], middle, pages[1]], "the page sits at index one");
    assert_eq!(outcome.data["index"], json!(1), "the answer says the index");
    // The page inserted at the very end is after the last page.
    let outcome = session
        .execute("layout.page.insert", &json!({ "spread": spread, "name": "last", "index": 3 }))
        .expect("the page is inserted at the end");
    let last = outcome.data["id"].as_u64().expect("the answer names the page");
    assert_eq!(pages_of(&session, spread), vec![pages[0], middle, pages[1], last], "the page sits last");
    // Without an index the page is added after the last page.
    let outcome = session
        .execute("layout.page.insert", &json!({ "spread": spread, "name": "more" }))
        .expect("the page is added");
    let more = outcome.data["id"].as_u64().expect("the answer names the page");
    assert_eq!(
        pages_of(&session, spread),
        vec![pages[0], middle, pages[1], last, more],
        "the page is added after the last one"
    );
    assert_eq!(name_of(&session, middle), "middle");
}

/// An index outside the spread is **refused**, not clamped.
#[test]
fn an_index_outside_the_spread_is_refused() {
    let mut session = session();
    let (_document, spread, pages) = a_spread(&mut session);
    for index in [-1.0, 3.0, 1.5] {
        let error = session
            .execute("layout.page.insert", &json!({ "spread": spread, "name": "outside", "index": index }))
            .expect_err("the index is outside the spread");
        let text = error.to_string();
        assert!(text.contains("from 0 to 2"), "the refusal says the range: {text}");
        assert_eq!(pages_of(&session, spread), pages, "the spread is untouched");
    }
}

/// A width or a height of zero or less is **refused**.
#[test]
fn a_width_or_a_height_of_zero_or_less_is_refused() {
    let mut session = session();
    let (_document, _spread, pages) = a_spread(&mut session);
    for (width, height) in [(Some(0.0), None), (None, Some(-1.0)), (Some(-5.0), Some(10.0))] {
        let mut params = json!({ "page": pages[0] });
        if let Some(width) = width {
            params["width"] = json!(width);
        }
        if let Some(height) = height {
            params["height"] = json!(height);
        }
        let error = session.execute("layout.page.set", &params).expect_err("the size is not above zero");
        assert!(error.to_string().contains("above zero"), "the refusal says why: {error}");
        assert_eq!(size_of(&session, pages[0]), (100.0, 200.0), "the page keeps its size");
    }
    let error = session
        .execute("layout.page.insert", &json!({ "spread": pages[0], "name": "x" }))
        .expect_err("a page is not a spread");
    assert!(error.to_string().contains("not a spread"), "the refusal says why: {error}");
}

/// A size set on a page is the size the page reports.
#[test]
fn a_size_set_on_a_page_is_the_size_the_page_reports() {
    let mut session = session();
    let (_document, _spread, pages) = a_spread(&mut session);
    let outcome = session
        .execute("layout.page.set", &json!({ "page": pages[0], "width": 300.0 }))
        .expect("the width is set");
    assert_eq!(outcome.data["width"], json!(300.0));
    assert_eq!(outcome.data["height"], json!(200.0), "the height is kept");
    assert_eq!(size_of(&session, pages[0]), (300.0, 200.0), "the page has the width that was set");
    assert_eq!(reported_size(&session, pages[0]), (300.0, 200.0), "and reports it");
    session
        .execute("layout.page.set", &json!({ "page": pages[0], "height": 400.0 }))
        .expect("the height is set");
    assert_eq!(size_of(&session, pages[0]), (300.0, 400.0), "the height came with it");
    assert_eq!(reported_size(&session, pages[0]), (300.0, 400.0), "and the page reports both");
    let error = session
        .execute("layout.page.set", &json!({ "page": pages[0] }))
        .expect_err("a page is set to a width or a height");
    assert!(error.to_string().contains("width or a height"), "the refusal says why: {error}");
}
