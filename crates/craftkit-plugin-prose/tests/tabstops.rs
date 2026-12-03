//! The **tab stops** of a paragraph, and the **leaders** they carry.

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

/// The **stops** of a paragraph, as the answer holds them.
fn stops_of(session: &mut Session, block: u64) -> Vec<Json> {
    let outcome =
        session.execute("prose.block.tabs.read", &json!({ "block": block })).expect("the stops are read");
    outcome.data["stops"].as_array().expect("the stops are a list").clone()
}

/// A stop with a **leader** reports the leader it carries.
#[test]
fn a_stop_with_a_leader_reports_the_leader() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": 144.0, "leader": "dots" }))
        .expect("the stop is set");

    let stops = stops_of(&mut session, paragraph);
    assert_eq!(stops.len(), 1, "there is one stop");
    assert_eq!(stops[0]["leader"], Json::String("dots".to_string()), "it carries the leader");
    assert_eq!(stops[0]["position"], Json::from(144.0), "and it stands where it was asked to");
    assert_eq!(stops[0]["align"], Json::String("left".to_string()), "and it stands to the left");
}

/// A stop **without** a leader reports that it has none.
#[test]
fn a_stop_without_a_leader_reports_none() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": 72.0 }))
        .expect("the stop is set");

    let stops = stops_of(&mut session, paragraph);
    assert_eq!(stops.len(), 1, "there is one stop");
    assert_eq!(stops[0]["leader"], Json::String("none".to_string()), "it has no leader");
}

/// A stop **past the measure** of the paragraph is refused.
#[test]
fn a_stop_past_the_measure_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    // The page is US Letter with an inch of margin: 612 less 144 is
    // 468 points of measure.
    let error = session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": 500.0 }))
        .expect_err("a stop past the measure is refused");
    let message = error.to_string();
    assert!(message.contains("measure"), "the refusal says why, and it says {message}");

    let stops = stops_of(&mut session, paragraph);
    assert!(stops.is_empty(), "and the stop was not kept: {stops:?}");
}

/// The measure is the page's text **less the indents** of the
/// paragraph.
#[test]
fn the_measure_is_the_text_less_the_indents() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.indent", &json!({ "block": paragraph, "left": 36.0 }))
        .expect("the paragraph is indented");

    let outcome =
        session.execute("prose.block.tabs.read", &json!({ "block": paragraph })).expect("the stops are read");
    assert_eq!(outcome.data["measure"], Json::from(432.0), "the measure is the text less the indent");

    let error = session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": 440.0 }))
        .expect_err("a stop past the measure is refused");
    assert!(error.to_string().contains("measure"), "the refusal says why");
}

/// A stop **before** the paragraph's own edge is refused.
#[test]
fn a_stop_before_the_edge_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let error = session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": -10.0 }))
        .expect_err("a stop before the edge is refused");
    assert!(error.to_string().contains("points from zero"), "the refusal says why, and it says {error}");
}

/// An **alignment** that is not one of the tree's is refused, and so is
/// a **leader** that is not one of the tree's.
#[test]
fn an_unknown_alignment_or_leader_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let error = session
        .execute(
            "prose.block.tabs.set",
            &json!({ "block": paragraph, "position": 72.0, "align": "sideways" }),
        )
        .expect_err("an unknown alignment is refused");
    assert!(error.to_string().contains("alignment"), "the refusal says why, and it says {error}");

    let error = session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": 72.0, "leader": "zigzag" }))
        .expect_err("an unknown leader is refused");
    assert!(error.to_string().contains("leader"), "the refusal says why, and it says {error}");
}

/// A stop set **again** at the same place is the same stop: there is
/// one stop, and it is the one that was asked for last.
#[test]
fn a_stop_set_again_at_the_same_place_is_the_same_stop() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": 72.0, "leader": "dots" }))
        .expect("the stop is set");
    session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": 72.2, "leader": "dashes" }))
        .expect("the stop is set again");

    let stops = stops_of(&mut session, paragraph);
    assert_eq!(stops.len(), 1, "there is one stop");
    assert_eq!(stops[0]["leader"], Json::String("dashes".to_string()), "and it is the last one asked for");
}

/// The stops are read back **in the order they stand in**.
#[test]
fn the_stops_are_read_in_the_order_they_stand_in() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    for position in [300.0, 72.0, 180.0] {
        session
            .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": position }))
            .expect("the stop is set");
    }

    let stops = stops_of(&mut session, paragraph);
    let positions: Vec<f64> = stops.iter().map(|stop| stop["position"].as_f64().unwrap_or(0.0)).collect();
    assert_eq!(positions, vec![72.0, 180.0, 300.0], "the stops stand in the order they were asked for");
}

/// A stop may be **taken away**, and a stop that is not there is
/// refused.
#[test]
fn a_stop_may_be_taken_away() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.tabs.set", &json!({ "block": paragraph, "position": 72.0 }))
        .expect("the stop is set");
    session
        .execute("prose.block.tabs.clear", &json!({ "block": paragraph, "position": 72.0 }))
        .expect("the stop is taken away");

    let stops = stops_of(&mut session, paragraph);
    assert!(stops.is_empty(), "the stop is gone: {stops:?}");

    let error = session
        .execute("prose.block.tabs.clear", &json!({ "block": paragraph, "position": 72.0 }))
        .expect_err("a stop that is not there is refused");
    assert!(error.to_string().contains("no tab stop"), "the refusal says why, and it says {error}");
}
