//! The **facts that change the width** of a run: the spacing, the scale,
//! and the width they give.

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

/// The **runs** of a block, as the answer holds them.
fn runs_of(session: &mut Session, block: u64) -> Vec<Json> {
    let outcome =
        session.execute("prose.block.runs.read", &json!({ "block": block })).expect("the runs are read");
    outcome.data["runs"].as_array().expect("the runs are a list").clone()
}

/// The **width** of the first run of a block.
fn run_width_of(session: &mut Session, block: u64) -> f64 {
    let runs = runs_of(session, block);
    runs.first()
        .and_then(|run| run.get("width"))
        .and_then(|width| width.as_f64())
        .expect("the run has a width")
}

/// The **width** of the text of a block.
fn width_of(session: &mut Session, block: u64) -> f64 {
    let outcome =
        session.execute("prose.block.runs.read", &json!({ "block": block })).expect("the runs are read");
    outcome.data["width"].as_f64().expect("the block has a width")
}

/// A paragraph with a **run** over its whole text.
fn a_run_over(session: &mut Session, document: u64, text: &str) -> u64 {
    let paragraph = a_paragraph(session, document, text);
    session
        .execute(
            "prose.run.format",
            &json!({ "block": paragraph, "start": 0, "length": text.chars().count(), "bold": true }),
        )
        .expect("the run is set");
    paragraph
}

/// The **spacing** of a run makes it wider by that much per character.
#[test]
fn a_run_with_spacing_reports_the_width_that_spacing_gives() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_run_over(&mut session, document, "abcd");

    let plain = run_width_of(&mut session, paragraph);

    session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 0, "length": 4, "spacing": 2.0 }))
        .expect("the spacing is set");
    let spaced = run_width_of(&mut session, paragraph);

    assert!(
        (spaced - plain - 8.0).abs() < 1e-9,
        "the spacing is two points after each of four characters, and it says {} against {}",
        spaced,
        plain
    );
}

/// The **scale** of a run is a percentage of the width the words have.
#[test]
fn a_run_with_scale_reports_the_width_that_scale_gives() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_run_over(&mut session, document, "abcd");

    let plain = run_width_of(&mut session, paragraph);

    session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 0, "length": 4, "scale": 200.0 }))
        .expect("the scale is set");
    let scaled = run_width_of(&mut session, paragraph);

    assert!(
        (scaled - plain * 2.0).abs() < 1e-9,
        "the scale is two hundred, and it says {} against {}",
        scaled,
        plain
    );
}

/// A run with **neither** fact reports the width it had before.
#[test]
fn a_run_with_neither_reports_the_width_it_had_before() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_run_over(&mut session, document, "abcd");

    let before = width_of(&mut session, paragraph);
    assert!(before > 0.0, "the run has a width, and it says {}", before);

    session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 0, "length": 4, "italic": true }))
        .expect("the italic is set");
    let after = width_of(&mut session, paragraph);

    assert!(
        (before - after).abs() < 1e-9,
        "the bold does not change the width, and it says {} against {}",
        after,
        before
    );
}

/// The facts are read back as they were set.
#[test]
fn the_facts_are_read_back_as_they_were_set() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_run_over(&mut session, document, "abcd");

    session
        .execute(
            "prose.run.format",
            &json!({
                "block": paragraph,
                "start": 0,
                "length": 4,
                "spacing": 1.5,
                "scale": 90.0,
            }),
        )
        .expect("the facts are set");

    let runs = runs_of(&mut session, paragraph);
    assert_eq!(runs[0]["spacing"], Json::from(1.5), "the spacing is there");
    assert_eq!(runs[0]["scale"], Json::from(90.0), "and the scale is there");
}

/// A fact set to a value the run **does not take** is refused.
#[test]
fn a_fact_set_to_a_value_the_run_does_not_take_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "abcd");

    // A scale of nothing is not a scale.
    let value = session
        .execute("prose.run.format", &json!({ "block": paragraph, "start": 0, "length": 4, "scale": 0.0 }))
        .expect_err("a scale of zero is refused");
    assert!(value.to_string().contains("scale"), "the refusal says why, and it says {}", value);

    // A spacing that is not a number is refused.
    let value = session
        .execute(
            "prose.run.format",
            &json!({ "block": paragraph, "start": 0, "length": 4, "spacing": 1.0e300 }),
        )
        .expect_err("a spacing that is too large is refused");
    assert!(value.to_string().contains("spacing"), "the refusal says why, and it says {}", value);
}
