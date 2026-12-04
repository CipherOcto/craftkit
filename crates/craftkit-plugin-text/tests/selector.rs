//! The **range selector**: a named range of a paragraph's text.
//!
//! A paragraph's text is its words with a space between them, and a
//! range of that text is counted in its characters. A range selector
//! is a name for such a range, and the document keeps it.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, RecordingCanvas, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_text::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the text battery.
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

/// A **monospaced** paragraph of that text, and its id.
///
/// The paragraph is **measured**: a paragraph with no measure has no
/// lines, and a range in a paragraph with no lines has no place.
fn a_paragraph(session: &mut Session, text: &str) -> u64 {
    session
        .execute("text.metric.add", &json!({ "name": "mono", "default_mm": 2.0, "space_mm": 2.0 }))
        .expect("the metric is added");
    session
        .execute("text.paragraph.add", &json!({ "text": text, "metric": 1 }))
        .expect("the paragraph is added");
    let paragraph = session
        .document()
        .walk()
        .filter(|node| node.kind == "text.paragraph")
        .last()
        .map(|node| node.id)
        .expect("the paragraph is there");
    session
        .execute("text.paragraph.measure", &json!({ "paragraph": paragraph, "measure_mm": 40.0 }))
        .expect("the paragraph is measured");
    paragraph
}

/// The **range selector** of a paragraph with that name, if it has one.
fn selector(session: &Session, paragraph: u64, name: &str) -> Option<u64> {
    let node = session.document().node(paragraph).expect("the paragraph is there");
    node.children
        .iter()
        .find(|child| child.kind == "text.selector" && child.name == name)
        .map(|child| child.id)
}

/// A range selector **names** a range of the text, and reads back as it
/// was written.
#[test]
fn a_range_selector_names_a_range_of_the_text() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the head", "from": 0, "to": 3 }),
        )
        .expect("the range is put in the paragraph");
    let outcome = session
        .execute("text.range.selector.get", &json!({ "paragraph": paragraph, "name": "the head" }))
        .expect("the range is read back");
    assert_eq!(outcome.data["from"], 0, "the range begins at the first character");
    assert_eq!(outcome.data["to"], 3, "and ends at the fourth");
    assert_eq!(outcome.data["characters"], 3, "so it holds three characters");
    assert_eq!(outcome.data["name"], "the head", "and it is called that");
}

/// The range selector is a **node** of its own kind, under the
/// paragraph: the range is in the text, and the text is in the
/// paragraph.
#[test]
fn the_range_selector_is_a_node_under_the_paragraph() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the head", "from": 0, "to": 3 }),
        )
        .expect("the range is put in the paragraph");
    let Some(selector) = selector(&session, paragraph, "the head") else {
        panic!("the range is a node of the paragraph");
    };
    let node = session.document().node(selector).expect("the range is there");
    assert_eq!(node.kind, "text.selector", "the range is a selector");
    assert_eq!(node.data["from"], 0, "it holds where it begins");
    assert_eq!(node.data["to"], 3, "and where it ends");
}

/// The characters are the paragraph's **text**: its words with a space
/// between them, and the spaces are characters too.
#[test]
fn the_characters_are_the_text_and_the_spaces_are_characters_too() {
    let mut session = session();
    // "one two" is seven characters: three, a space and three.
    let paragraph = a_paragraph(&mut session, "one two");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the tail", "from": 4, "to": 7 }),
        )
        .expect("the range is put in the paragraph");
    let outcome = session
        .execute("text.range.selector.get", &json!({ "paragraph": paragraph, "name": "the tail" }))
        .expect("the range is read back");
    assert_eq!(outcome.data["characters"], 3, "the tail is three characters long");
    // The range that reaches past the end of the text is refused, and
    // the text is seven characters long.
    let error = session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "too far", "from": 0, "to": 8 }),
        )
        .expect_err("the range is refused");
    assert!(error.to_string().contains("7 characters long"), "the error says so: {error}");
}

/// A range that is **not there** is refused: a range past the end of
/// the text, and a range that ends before it begins.
#[test]
fn a_range_that_is_not_there_is_refused() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    let error = session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "backwards", "from": 5, "to": 2 }),
        )
        .expect_err("the range is refused");
    assert!(error.to_string().contains("begins at 5"), "the error says so: {error}");
}

/// A range that is not a **whole number** of characters is refused.
#[test]
fn a_range_of_half_a_character_is_refused() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    let error = session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "half", "from": 0, "to": 3.5 }),
        )
        .expect_err("the range is refused");
    assert!(error.to_string().contains("whole number"), "the error says so: {error}");
}

/// A range that is put again **moves**: it is the same name and the
/// same range.
#[test]
fn a_range_that_is_put_again_moves() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the head", "from": 0, "to": 3 }),
        )
        .expect("the range is put in the paragraph");
    let before = selector(&session, paragraph, "the head").expect("the range is there");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the head", "from": 1, "to": 4 }),
        )
        .expect("the range is moved");
    let after = selector(&session, paragraph, "the head").expect("the range is there");
    assert_eq!(before, after, "it is the same range, moved");
    let outcome = session
        .execute("text.range.selector.get", &json!({ "paragraph": paragraph, "name": "the head" }))
        .expect("the range is read back");
    assert_eq!(outcome.data["from"], 1, "and it begins where it was told to");
    assert_eq!(outcome.data["to"], 4, "and ends there");
}

/// A range that is **not there** is refused by name, and the refusal
/// names the ranges there are.
#[test]
fn a_range_that_is_not_there_is_refused_by_name() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the head", "from": 0, "to": 3 }),
        )
        .expect("the range is put in the paragraph");
    let error = session
        .execute("text.range.selector.get", &json!({ "paragraph": paragraph, "name": "the tail" }))
        .expect_err("the range is refused");
    let message = error.to_string();
    assert!(message.contains("the tail"), "the error names the range: {message}");
    assert!(message.contains("the head"), "and the ranges there are: {message}");
}

/// A node that is **not a paragraph** may not carry a range.
#[test]
fn a_node_that_is_not_a_paragraph_is_refused() {
    let mut session = session();
    a_paragraph(&mut session, "one two");
    // The metric is a node, and it is not a paragraph.
    let metric = session
        .document()
        .walk()
        .find(|node| node.kind == "text.metric")
        .map(|node| node.id)
        .expect("the metric is there");
    let error = session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": metric, "name": "the head", "from": 0, "to": 3 }),
        )
        .expect_err("the range is refused");
    assert!(error.to_string().contains("not a paragraph"), "the error says so: {error}");
}

/// The range is a fact of the **document**: it is saved with the
/// paragraph and read back with it.
#[test]
fn the_range_is_saved_with_the_document() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the head", "from": 0, "to": 3 }),
        )
        .expect("the range is put in the paragraph");
    let value = session.document().to_json();
    let saved = craftkit_sdk::Document::from_json(&value).expect("the document is read back");
    let node = saved.node(paragraph).expect("the paragraph is in the document");
    let range = node
        .children
        .iter()
        .find(|child| child.kind == "text.selector")
        .expect("the range is in the document");
    assert_eq!(range.data["from"], 0, "the range is saved");
    assert_eq!(range.data["to"], 3, "and both of its ends");
}

/// The range is **where it is**: the paragraph is broken into lines
/// every time somebody asks, and the range is where its characters
/// landed.
#[test]
fn the_range_is_where_its_characters_landed() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the head", "from": 0, "to": 3 }),
        )
        .expect("the range is put in the paragraph");
    let Some(selector) = selector(&session, paragraph, "the head") else {
        panic!("the range is a node of the paragraph");
    };
    let node = session.document().node(selector).expect("the range is there");
    let place = session.place_of(node);
    assert!(place.is_some(), "the range is somewhere: {place:?}");
}

/// The range selector is not drawn: the paragraph draws the text.
#[test]
fn the_range_selector_is_not_drawn() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two");
    session
        .execute(
            "text.range.selector",
            &json!({ "paragraph": paragraph, "name": "the head", "from": 0, "to": 3 }),
        )
        .expect("the range is put in the paragraph");
    let mut canvas = RecordingCanvas::default();
    session.paint(&mut canvas);
    assert!(
        !canvas.drawn.iter().any(|drawn| drawn.starts_with("rect(")),
        "the range draws no frame of its own: {:?}",
        canvas.drawn
    );
}
