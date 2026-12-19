//! The **placement** of items among one another: aligning a set on one edge
//! or centre line of its common box, and distributing a set evenly between
//! the first and the last.
//!
//! A set of one item is refused rather than padded, and a locked item
//! refuses the whole command.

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

/// A **document** with a **spread** and one **page** of five hundred by five
/// hundred.
fn a_spread_with_page(session: &mut Session) -> (u64, u64, u64) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    let outcome = session
        .execute(
            "layout.page.add",
            &json!({ "spread": spread, "name": "the page", "width": 500, "height": 500 }),
        )
        .expect("the page is added");
    let page = outcome.data["id"].as_u64().expect("the page has an id");
    (document, spread, page)
}

/// An **item** on a spread, with a rectangle.
fn an_item(session: &mut Session, spread: u64, name: &str, x: f64, y: f64, width: f64, height: f64) -> u64 {
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({
                "spread": spread,
                "name": name,
                "kind": "layout.item.graphic",
                "shape": "rectangle",
                "rect": { "x": x, "y": y, "width": width, "height": height },
            }),
        )
        .expect("the item is added");
    outcome.data["id"].as_u64().expect("the item has an id")
}

/// The **rectangle** of an item: x, y, width and height.
fn rect_of(session: &Session, item: u64) -> (f64, f64, f64, f64) {
    let node = session.document().node(item).expect("the item is there");
    let rect = node.data["rect"].as_object().expect("the item has a rectangle");
    let number =
        |name: &str| rect.get(name).and_then(|value| value.as_f64()).expect("the rectangle has the number");
    (number("x"), number("y"), number("width"), number("height"))
}

/// The aligned items share one edge or one centre line of their common box.
#[test]
fn the_aligned_items_share_one_edge_or_one_centre_line() {
    for edge in ["left", "hcenter", "right", "top", "vcenter", "bottom"] {
        let mut session = session();
        let (_document, spread, _page) = a_spread_with_page(&mut session);
        let a = an_item(&mut session, spread, "a", 10.0, 20.0, 40.0, 20.0);
        let b = an_item(&mut session, spread, "b", 100.0, 60.0, 60.0, 30.0);
        let c = an_item(&mut session, spread, "c", 50.0, 10.0, 20.0, 50.0);
        let outcome = session
            .execute("layout.item.align", &json!({ "items": [a, b, c], "edge": edge }))
            .expect("the items are aligned");
        assert_eq!(outcome.data["edge"], json!(edge));
        let rects = [rect_of(&session, a), rect_of(&session, b), rect_of(&session, c)];
        // The common box is x 10..160 and y 10..90: centre (85, 50).
        match edge {
            "left" => assert!(rects.iter().all(|r| r.0 == 10.0), "the left edges share x 10: {rects:?}"),
            "hcenter" => assert!(
                rects.iter().all(|r| r.0 + r.2 / 2.0 == 85.0),
                "the centre lines share x 85: {rects:?}"
            ),
            "right" => {
                assert!(rects.iter().all(|r| r.0 + r.2 == 160.0), "the right edges share x 160: {rects:?}")
            }
            "top" => assert!(rects.iter().all(|r| r.1 == 10.0), "the top edges share y 10: {rects:?}"),
            "vcenter" => assert!(
                rects.iter().all(|r| r.1 + r.3 / 2.0 == 50.0),
                "the centre lines share y 50: {rects:?}"
            ),
            _ => assert!(rects.iter().all(|r| r.1 + r.3 == 90.0), "the bottom edges share y 90: {rects:?}"),
        }
        assert_eq!(rects[0].2, 40.0, "the size of the item does not change");
        assert_eq!(rects[0].3, 20.0);
        assert_eq!(rects[1].2, 60.0);
        assert_eq!(rects[1].3, 30.0);
        assert_eq!(rects[2].2, 20.0);
        assert_eq!(rects[2].3, 50.0);
    }
}

/// The distributed items are evenly spaced between the first and the last.
#[test]
fn the_distributed_items_are_evenly_spaced() {
    let mut horizontal = session();
    let (_document, spread, _page) = a_spread_with_page(&mut horizontal);
    let a = an_item(&mut horizontal, spread, "a", 20.0, 10.0, 30.0, 20.0);
    let b = an_item(&mut horizontal, spread, "b", 80.0, 20.0, 50.0, 20.0);
    let c = an_item(&mut horizontal, spread, "c", 260.0, 30.0, 40.0, 20.0);
    let outcome = horizontal
        .execute("layout.item.distribute", &json!({ "items": [c, a, b], "axis": "horizontal" }))
        .expect("the items are distributed");
    assert_eq!(outcome.data["axis"], json!("horizontal"));
    let ra = rect_of(&horizontal, a);
    let rb = rect_of(&horizontal, b);
    let rc = rect_of(&horizontal, c);
    assert_eq!((ra.0, rb.0, rc.0), (20.0, 130.0, 260.0), "the first and the last stay, the middle is even");
    assert_eq!((ra.1, rb.1, rc.1), (10.0, 20.0, 30.0), "the other axis does not move");
    let first_gap = rb.0 - (ra.0 + ra.2);
    let second_gap = rc.0 - (rb.0 + rb.2);
    assert_eq!(first_gap, 80.0, "the gaps are even");
    assert_eq!(first_gap, second_gap, "the gaps are even");
    assert_eq!(outcome.data["gap"], json!(80.0));

    let mut vertical = session();
    let (_document, spread, _page) = a_spread_with_page(&mut vertical);
    let d = an_item(&mut vertical, spread, "d", 5.0, 30.0, 20.0, 20.0);
    let e = an_item(&mut vertical, spread, "e", 10.0, 90.0, 20.0, 60.0);
    let f = an_item(&mut vertical, spread, "f", 15.0, 220.0, 20.0, 30.0);
    vertical
        .execute("layout.item.distribute", &json!({ "items": [d, e, f], "axis": "vertical" }))
        .expect("the items are distributed along the vertical");
    let rd = rect_of(&vertical, d);
    let re = rect_of(&vertical, e);
    let rf = rect_of(&vertical, f);
    assert_eq!((rd.1, re.1, rf.1), (30.0, 105.0, 220.0), "the first and the last stay, the middle is even");
    assert_eq!((rd.0, re.0, rf.0), (5.0, 10.0, 15.0), "the other axis does not move");
    let first_gap = re.1 - (rd.1 + rd.3);
    let second_gap = rf.1 - (re.1 + re.3);
    assert_eq!(first_gap, 55.0, "the gaps are even");
    assert_eq!(first_gap, second_gap, "the gaps are even");
}

/// A set of one item is refused rather than padded.
#[test]
fn a_set_of_one_item_is_refused() {
    let mut session = session();
    let (_document, spread, _page) = a_spread_with_page(&mut session);
    let a = an_item(&mut session, spread, "a", 10.0, 20.0, 40.0, 20.0);
    let b = an_item(&mut session, spread, "b", 100.0, 60.0, 60.0, 30.0);
    let c = an_item(&mut session, spread, "c", 50.0, 10.0, 20.0, 50.0);
    let error = session
        .execute("layout.item.align", &json!({ "items": [a], "edge": "left" }))
        .expect_err("one item is not aligned");
    assert!(error.to_string().contains("at least two"), "the refusal says why: {error}");
    assert_eq!(rect_of(&session, a), (10.0, 20.0, 40.0, 20.0), "the item did not move");
    let error = session
        .execute("layout.item.distribute", &json!({ "items": [a], "axis": "horizontal" }))
        .expect_err("one item is not distributed");
    assert!(error.to_string().contains("at least three"), "the refusal says why: {error}");
    let error = session
        .execute("layout.item.distribute", &json!({ "items": [a, b], "axis": "horizontal" }))
        .expect_err("two items are not distributed");
    assert!(error.to_string().contains("at least three"), "the refusal says why: {error}");
    assert_eq!(rect_of(&session, a), (10.0, 20.0, 40.0, 20.0), "the item did not move");
    let error = session
        .execute("layout.item.align", &json!({ "items": [a, b], "edge": "sideways" }))
        .expect_err("an edge that is not an edge is refused");
    assert!(error.to_string().contains("not an edge"), "the refusal says why: {error}");
    let error = session
        .execute("layout.item.distribute", &json!({ "items": [a, b, c], "axis": "diagonal" }))
        .expect_err("an axis that is not an axis is refused");
    assert!(error.to_string().contains("not an axis"), "the refusal says why: {error}");
}

/// A locked item refuses the whole command.
#[test]
fn a_locked_item_refuses_aligning_and_distributing() {
    let mut session = session();
    let (_document, spread, _page) = a_spread_with_page(&mut session);
    let a = an_item(&mut session, spread, "a", 10.0, 20.0, 40.0, 20.0);
    let b = an_item(&mut session, spread, "b", 100.0, 60.0, 60.0, 30.0);
    let c = an_item(&mut session, spread, "c", 50.0, 10.0, 20.0, 50.0);
    session.execute("layout.item.lock", &json!({ "item": b })).expect("the item is locked");
    for (command, params) in [
        ("layout.item.align", json!({ "items": [a, b, c], "edge": "left" })),
        ("layout.item.distribute", json!({ "items": [a, b, c], "axis": "horizontal" })),
    ] {
        let error = session.execute(command, &params).expect_err("the edit is refused");
        assert!(
            error.to_string().contains("a locked item may not be edited"),
            "the refusal says why: {error}"
        );
    }
    assert_eq!(rect_of(&session, a), (10.0, 20.0, 40.0, 20.0), "the items did not move");
    assert_eq!(rect_of(&session, c), (50.0, 10.0, 20.0, 50.0), "the items did not move");
}
