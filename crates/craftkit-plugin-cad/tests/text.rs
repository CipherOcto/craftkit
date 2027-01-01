//! The **text** of a drawing: what it says, and the paragraphs it
//! says it in.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_cad::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the cad battery.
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

/// A **block** to put things in.
fn a_block(session: &mut Session) -> u64 {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    outcome.data["id"].as_u64().expect("the block has an id")
}

/// The **geometry** of an entity, read from the plan.
fn geometry_of(session: &mut Session, entity: u64) -> Json {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the entity is in the plan");
    item.value["geometry"].clone()
}

/// A text carries **paragraphs**, and not one line.
#[test]
fn a_text_carries_paragraphs() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "paragraphs": ["the first", "the second"],
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the text is added");
    let text = outcome.data["id"].as_u64().expect("the text has an id");
    assert_eq!(outcome.data["paragraphs"], json!(2), "and it says how many paragraphs it has");
    let geometry = geometry_of(&mut session, text);
    let paragraphs = geometry["paragraphs"].as_array().expect("the text holds its paragraphs");
    assert_eq!(paragraphs.len(), 2, "and there are two of them");
    assert_eq!(paragraphs[0], json!("the first"), "and they are what was said");
    assert_eq!(paragraphs[1], json!("the second"), "and the other one too");
}

/// A text that says one thing is a text with **one paragraph**.
#[test]
fn a_text_that_says_one_thing_is_one_paragraph() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "text": "the only line",
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect("the text is added");
    let text = outcome.data["id"].as_u64().expect("the text has an id");
    assert_eq!(outcome.data["paragraphs"], json!(1), "and it has one paragraph");
    let geometry = geometry_of(&mut session, text);
    assert_eq!(geometry["paragraphs"][0], json!("the only line"), "and it is what it says");
}

/// A text that says its paragraphs **and** its text is refused.
#[test]
fn a_text_that_says_both_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "text": "the only line",
                "paragraphs": ["the first"],
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect_err("a text says one thing");
    assert!(error.to_string().contains("not both"), "and the error says why: {error}");
}

/// A text that says **nothing** is refused.
#[test]
fn a_text_that_says_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "text": "   ",
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect_err("a text that says nothing is not a text");
    assert!(error.to_string().contains("says nothing"), "and the error says why: {error}");
}

/// A **paragraph that says nothing** is not a paragraph.
#[test]
fn a_paragraph_that_says_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "paragraphs": ["the first", "  "],
                "at": { "x": 0.0, "y": 0.0 },
            }),
        )
        .expect_err("a paragraph that says nothing is not a paragraph");
    assert!(error.to_string().contains("not a paragraph"), "and the error says why: {error}");
}

/// The text is **drawn** as its lines: one under the other.
#[test]
fn a_text_is_drawn_as_its_lines() {
    let mut session = session();
    let block = a_block(&mut session);
    session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": "the note",
                "paragraphs": ["one\ntwo", "three"],
                "at": { "x": 0.0, "y": 0.0 },
                "height": 2.0,
            }),
        )
        .expect("the text is added");
    // The drawing is painted into a **recorder**: a paragraph of two
    // lines and a paragraph of one are three lines and a blank one.
    let mut canvas = craftkit_sdk::RecordingCanvas::default();
    session.paint(&mut canvas);
    let drawn: Vec<&String> = canvas.drawn.iter().filter(|line| line.starts_with("text(")).collect();
    assert_eq!(drawn.len(), 3, "the text is drawn as its three lines: {drawn:?}");
    assert!(drawn[0].contains("one"), "the first line is the first");
    assert!(drawn[1].contains("two"), "the second is the second");
    assert!(drawn[2].contains("three"), "and the third is the other paragraph");
}

/// A **text** entity in a block, at a point.
fn a_text(session: &mut Session, block: u64, name: &str, text: &str, at: (f64, f64)) -> u64 {
    let outcome = session
        .execute(
            "cad.entity.text.add",
            &json!({
                "block": block,
                "name": name,
                "text": text,
                "at": { "x": at.0, "y": at.1 },
            }),
        )
        .expect("the text is added");
    outcome.data["id"].as_u64().expect("the text has an id")
}

/// The **paragraphs** of a text entity.
fn paragraphs_of(session: &mut Session, entity: u64) -> Vec<String> {
    let geometry = geometry_of(session, entity);
    geometry["paragraphs"]
        .as_array()
        .expect("the text holds its paragraphs")
        .iter()
        .map(|text| text.as_str().expect("a paragraph is text").to_string())
        .collect()
}

/// A text is **re-cased** in every case, and an unknown case is refused
/// by name.
#[test]
fn a_text_is_recased_in_the_case_asked_for() {
    let mut session = session();
    let block = a_block(&mut session);
    let note = a_text(&mut session, block, "the note", "the first. the second ONE", (0.0, 0.0));
    for (case, expected) in [
        ("upper", "THE FIRST. THE SECOND ONE"),
        ("lower", "the first. the second one"),
        ("sentence", "The first. The second one"),
        ("title", "The First. The Second One"),
    ] {
        session
            .execute("cad.text.case", &json!({ "block": block, "case": case }))
            .unwrap_or_else(|error| panic!("the text is re-cased as {case}: {error}"));
        assert_eq!(paragraphs_of(&mut session, note), vec![expected], "case {case}");
    }
    session.execute("cad.text.case", &json!({ "block": block, "case": "toggle" })).expect("toggled");
    assert_eq!(paragraphs_of(&mut session, note), vec!["tHE fIRST. tHE sECOND oNE"], "toggle");
    let error = session
        .execute("cad.text.case", &json!({ "block": block, "case": "shouting" }))
        .expect_err("shouting is not a case");
    assert!(error.to_string().contains("not a case"), "the refusal says why: {error}");
    assert!(error.to_string().contains("shouting"), "and names the case");
}

/// The texts of a block are **numbered** in the order and place asked
/// for, with the start and increment they are given.
#[test]
fn the_texts_of_a_block_are_numbered_in_the_order_asked_for() {
    let mut session = session();
    let block = a_block(&mut session);
    let c = a_text(&mut session, block, "c", "gamma", (20.0, 0.0));
    let a = a_text(&mut session, block, "a", "alpha", (0.0, 0.0));
    let b = a_text(&mut session, block, "b", "beta", (10.0, 0.0));
    let outcome = session
        .execute(
            "cad.text.number",
            &json!({ "block": block, "sort": "x", "start": "01", "increment": 1, "separator": ". " }),
        )
        .expect("the texts are numbered");
    assert_eq!(outcome.data["changed"], json!(3), "all three changed");
    let numbers = outcome.data["numbers"].as_array().expect("the numbers are a list");
    assert_eq!(numbers.len(), 3);
    assert_eq!(paragraphs_of(&mut session, a), vec!["01. alpha"]);
    assert_eq!(paragraphs_of(&mut session, b), vec!["02. beta"]);
    assert_eq!(paragraphs_of(&mut session, c), vec!["03. gamma"]);
}

/// A **suffix** puts the number after the text, and `y` sorts from the
/// top down.
#[test]
fn a_suffix_number_is_written_after_the_text_in_y_order() {
    let mut session = session();
    let block = a_block(&mut session);
    let low = a_text(&mut session, block, "low", "low", (0.0, 0.0));
    let high = a_text(&mut session, block, "high", "high", (0.0, 10.0));
    session
        .execute(
            "cad.text.number",
            &json!({ "block": block, "sort": "y", "place": "suffix", "separator": ": ", "start": 5 }),
        )
        .expect("the texts are numbered");
    assert_eq!(paragraphs_of(&mut session, high), vec!["high: 5"]);
    assert_eq!(paragraphs_of(&mut session, low), vec!["low: 6"]);
}

/// A text without the text to **find** is passed over and takes no
/// number; the following text takes its number.
#[test]
fn a_text_without_the_find_text_takes_no_number() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_text(&mut session, block, "first", "##", (0.0, 0.0));
    let skipped = a_text(&mut session, block, "skipped", "nothing here", (1.0, 0.0));
    let second = a_text(&mut session, block, "second", "see ## here", (2.0, 0.0));
    let outcome = session
        .execute("cad.text.number", &json!({ "block": block, "place": "find", "find": "##", "start": 1 }))
        .expect("the texts are numbered");
    assert_eq!(paragraphs_of(&mut session, first), vec!["1"]);
    assert_eq!(paragraphs_of(&mut session, skipped), vec!["nothing here"], "passed over");
    assert_eq!(paragraphs_of(&mut session, second), vec!["see 2 here"]);
    assert_eq!(outcome.data["skipped"], json!([skipped]), "and the answer says what it skipped");
}

/// **Overwrite** replaces the text with the number, and an unknown sort
/// or place, or a block with no text, is refused by name.
#[test]
fn overwrite_numbers_and_unknown_options_are_refused_by_name() {
    let mut session = session();
    let block = a_block(&mut session);
    let note = a_text(&mut session, block, "the note", "anything", (0.0, 0.0));
    session
        .execute("cad.text.number", &json!({ "block": block, "place": "overwrite" }))
        .expect("the text is numbered");
    assert_eq!(paragraphs_of(&mut session, note), vec!["1"]);
    let error = session
        .execute("cad.text.number", &json!({ "block": block, "place": "before" }))
        .expect_err("before is not a place");
    assert!(error.to_string().contains("not a place"), "the refusal says why: {error}");
    assert!(error.to_string().contains("before"), "and names the place");
    let error = session
        .execute("cad.text.number", &json!({ "block": block, "sort": "diagonal" }))
        .expect_err("diagonal is not a sort");
    assert!(error.to_string().contains("not a sort"), "the refusal says why: {error}");
    let empty = a_block(&mut session);
    let error = session
        .execute("cad.text.number", &json!({ "block": empty }))
        .expect_err("an empty block has no text to number");
    assert!(error.to_string().contains("no text"), "the refusal says why: {error}");
}

/// A text on a **locked** layer is not re-cased, and nothing of the
/// block is written.
#[test]
fn a_locked_text_layer_is_refused_and_nothing_is_written() {
    let mut session = session();
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    let block = outcome.data["id"].as_u64().expect("the block has an id");
    let outcome = session
        .execute("cad.layer.add", &json!({ "drawing": drawing, "name": "locked" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    let first = a_text(&mut session, block, "first", "one", (0.0, 0.0));
    let second = a_text(&mut session, block, "second", "two", (1.0, 0.0));
    session.execute("cad.layer.lock", &json!({ "layer": layer, "on": true })).expect("the layer is locked");
    session
        .execute("cad.entity.layer", &json!({ "entity": second, "layer": layer }))
        .expect("the text is on the locked layer");
    let error = session
        .execute("cad.text.case", &json!({ "block": block, "case": "upper" }))
        .expect_err("a locked layer refuses the change");
    assert!(error.to_string().contains("locked"), "the refusal says why: {error}");
    assert_eq!(paragraphs_of(&mut session, first), vec!["one"], "nothing was written before the check");
}
