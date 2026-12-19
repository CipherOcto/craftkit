//! The **guides of a spread** are readable, and a column guide is a guide
//! on a page: moving it is a guide move with a page.
//!
//! The guides of a spread are listed as the spread holds them; a column
//! guide moved on a page is at the position it was moved to; and a move on
//! a page that has no such guide is refused.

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

/// A document with a spread and two pages, each a hundred by two hundred.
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

/// The **position** of a guide, as the guide says it.
fn position_of(session: &Session, guide: u64) -> f64 {
    session.document().node(guide).expect("the guide is there").data["position"]
        .as_f64()
        .expect("the guide has a position")
}

/// The **guides of a spread** are listed as the spread holds them.
#[test]
fn the_guides_of_a_spread_are_listed_as_the_spread_holds_them() {
    let mut session = session();
    let (_document, spread, pages) = a_spread(&mut session);
    let outcome = session
        .execute("layout.guide.add", &json!({ "page": pages[0], "orientation": "vertical", "position": 20 }))
        .expect("the vertical guide is added");
    let vertical = outcome.data["guides"][0]["id"].as_u64().expect("the guide has an id");
    let outcome = session
        .execute(
            "layout.guide.add",
            &json!({ "page": pages[0], "orientation": "horizontal", "position": 30 }),
        )
        .expect("the horizontal guide is added");
    let horizontal = outcome.data["guides"][0]["id"].as_u64().expect("the guide has an id");
    session
        .execute("layout.guide.add", &json!({ "page": pages[1], "orientation": "vertical", "position": 120 }))
        .expect("the page's guide is added");
    let outcome =
        session.execute("layout.guide.list", &json!({ "spread": spread })).expect("the guides are listed");
    assert_eq!(outcome.data["count"], json!(3), "the spread holds three guides");
    let guides = outcome.data["guides"].as_array().expect("the answer lists the guides");
    assert_eq!(guides.len(), 3, "one entry per guide");
    assert_eq!(guides[0]["page"], json!(pages[0]), "the first is on the first page");
    assert_eq!(guides[0]["id"], json!(vertical));
    assert_eq!(guides[0]["index"], json!(0), "it is the page's first guide");
    assert_eq!(guides[0]["orientation"], json!("vertical"));
    assert_eq!(guides[0]["position"], json!(20.0));
    assert_eq!(guides[1]["id"], json!(horizontal));
    assert_eq!(guides[1]["index"], json!(1), "the second is the page's second guide");
    assert_eq!(guides[1]["orientation"], json!("horizontal"));
    assert_eq!(guides[1]["position"], json!(30.0));
    assert_eq!(guides[2]["page"], json!(pages[1]), "the third is on the second page");
    assert_eq!(guides[2]["index"], json!(0));
    assert_eq!(guides[2]["position"], json!(120.0));
}

/// A **column guide** moved on a page is at the position it was moved to.
#[test]
fn a_column_guide_moved_on_a_page_is_at_the_position_it_was_moved_to() {
    let mut session = session();
    let (_document, spread, pages) = a_spread(&mut session);
    session
        .execute(
            "layout.guide.create",
            &json!({ "spread": spread, "page": pages[0], "columns": 2, "column_gutter": 0, "fit_to": "page" }),
        )
        .expect("the column guides are created");
    let outcome =
        session.execute("layout.guide.list", &json!({ "spread": spread })).expect("the guides are listed");
    let guide = outcome.data["guides"][0]["id"].as_u64().expect("the guide has an id");
    assert_eq!(outcome.data["guides"][0]["orientation"], json!("vertical"), "a column guide is vertical");
    let outcome = session
        .execute("layout.page.guide.move", &json!({ "page": pages[0], "index": 0, "position": 70 }))
        .expect("the column guide is moved");
    assert_eq!(outcome.data["guide"], json!(guide));
    assert_eq!(outcome.data["index"], json!(0));
    assert_eq!(outcome.data["orientation"], json!("vertical"), "a column guide stays vertical");
    assert_eq!(outcome.data["position"], json!(70.0));
    assert_eq!(position_of(&session, guide), 70.0, "the guide is at the position it was moved to");
    // The listing says the same thing.
    let outcome =
        session.execute("layout.guide.list", &json!({ "spread": spread })).expect("the guides are listed");
    assert_eq!(outcome.data["guides"][0]["position"], json!(70.0), "the listing agrees");
}

/// A move on a page that has **no such guide** is refused.
#[test]
fn a_move_on_a_page_that_has_no_such_guide_is_refused() {
    let mut session = session();
    let (_document, spread, pages) = a_spread(&mut session);
    session
        .execute("layout.guide.add", &json!({ "page": pages[0], "orientation": "vertical", "position": 20 }))
        .expect("the guide is added");
    // A place past the last guide of the page is refused, and so is a
    // place before the first and a fractional place.
    for index in [1.0, -1.0, 0.5] {
        let error = session
            .execute("layout.page.guide.move", &json!({ "page": pages[0], "index": index, "position": 30 }))
            .expect_err("the page has no guide there");
        assert!(error.to_string().contains("no guide at"), "the refusal says why: {error}");
    }
    // The page that has no guides at all refuses the first place.
    let error = session
        .execute("layout.page.guide.move", &json!({ "page": pages[1], "index": 0, "position": 30 }))
        .expect_err("the page has no guide there");
    assert!(error.to_string().contains("no guide at"), "the refusal says why: {error}");
    // The guide that was there did not move.
    let node = session.document().node(pages[0]).expect("the page is there");
    let guide = node.children.iter().find(|child| child.kind == "layout.guide").expect("the guide is there");
    assert_eq!(guide.data["position"], json!(20.0), "the guide did not move");
    // A spread id is not a page.
    let error = session
        .execute("layout.page.guide.move", &json!({ "page": spread, "index": 0, "position": 30 }))
        .expect_err("a spread is not a page");
    assert!(error.to_string().contains("not a page"), "the refusal says why: {error}");
}
