//! The **typography** of a story's runs: kerning, OpenType features, vertical
//! writing and the story's direction.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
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

/// A **document** and a **spread** in it.
fn a_spread(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    (document, spread)
}

/// A **story** with text.
fn a_story(session: &mut Session, document: u64, text: &str) -> u64 {
    let outcome = session
        .execute("layout.story.add", &json!({ "document": document, "name": "the story", "text": text }))
        .expect("the story is added");
    outcome.data["id"].as_u64().expect("the story has an id")
}

/// The **facts** of a node, as the plan reports them.
fn facts_of(session: &mut Session, node: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == node).expect("the node is in the plan");
    entry.value.clone()
}

/// The **kerning**, the **features**, the **vertical writing** and the
/// **direction** are read back as they were set.
#[test]
fn the_typography_is_read_back_as_it_was_set() {
    let mut session = session();
    let (document, _spread) = a_spread(&mut session);
    let story = a_story(&mut session, document, "abcdefghij");
    let before = facts_of(&mut session, story);
    assert_eq!(
        before["runs"],
        json!([{ "len": 10 }]),
        "a story with no runs written is one run of its whole text"
    );
    assert_eq!(before["direction"], Json::Null, "a story has no direction fact to begin with");
    session
        .execute(
            "layout.text.kerning.set",
            &json!({ "story": story, "start": 0, "length": 5, "kerning": 0.5 }),
        )
        .expect("the text is kerned");
    session
        .execute(
            "layout.text.feature.set",
            &json!({ "story": story, "start": 0, "length": 5, "feature": "liga" }),
        )
        .expect("the feature is set");
    session
        .execute(
            "layout.text.feature.set",
            &json!({ "story": story, "start": 5, "length": 5, "feature": "dlig" }),
        )
        .expect("the second feature is set");
    session
        .execute(
            "layout.text.vertical.set",
            &json!({ "story": story, "start": 0, "length": 5, "vertical": true }),
        )
        .expect("the text is written vertically");
    session
        .execute("layout.text.direction.set", &json!({ "story": story, "direction": "right_to_left" }))
        .expect("the story's direction is set");
    let facts = facts_of(&mut session, story);
    let runs = facts["runs"].as_array().expect("the runs are a list");
    assert_eq!(runs.len(), 2, "the text is in two runs");
    assert_eq!(runs[0]["len"], json!(5), "the first run is five characters");
    assert_eq!(runs[0]["kerning"], json!(0.5), "the kerning is there");
    assert_eq!(runs[0]["features"], json!(["liga"]), "the feature is there");
    assert_eq!(runs[0]["vertical"], json!(true), "the text is written vertically");
    assert_eq!(runs[1]["len"], json!(5), "the second run is five characters");
    assert_eq!(runs[1]["features"], json!(["dlig"]), "the other feature is on the other run");
    assert!(runs[1].get("kerning").is_none(), "the second run is not kerned");
    assert!(runs[1].get("vertical").is_none(), "the second run is not vertical");
    assert_eq!(facts["direction"], json!("right_to_left"), "the story's direction is there");
}

/// A **range** is split into whole runs.
#[test]
fn a_range_is_split_into_whole_runs() {
    let mut session = session();
    let (document, _spread) = a_spread(&mut session);
    let story = a_story(&mut session, document, "abcdefghij");
    session
        .execute(
            "layout.text.kerning.set",
            &json!({ "story": story, "start": 2, "length": 3, "kerning": 1.0 }),
        )
        .expect("the text is kerned");
    let facts = facts_of(&mut session, story);
    assert_eq!(
        facts["runs"],
        json!([{ "len": 2 }, { "len": 3, "kerning": 1.0 }, { "len": 5 }]),
        "the range is a run of its own and the text around it is kept"
    );
    session
        .execute(
            "layout.text.feature.set",
            &json!({ "story": story, "start": 4, "length": 1, "feature": "tnum" }),
        )
        .expect("a feature is set inside the kerned run");
    let facts = facts_of(&mut session, story);
    assert_eq!(
        facts["runs"],
        json!([
            { "len": 2 },
            { "len": 2, "kerning": 1.0 },
            { "len": 1, "kerning": 1.0, "features": ["tnum"] },
            { "len": 5 },
        ]),
        "the kerned run is split and keeps its kerning on both sides"
    );
}

/// Turning a fact **off** takes it away rather than writing it down as
/// false.
#[test]
fn taking_a_fact_away_writes_none() {
    let mut session = session();
    let (document, _spread) = a_spread(&mut session);
    let story = a_story(&mut session, document, "abcdefghij");
    session
        .execute(
            "layout.text.kerning.set",
            &json!({ "story": story, "start": 0, "length": 10, "kerning": 2.0 }),
        )
        .expect("the text is kerned");
    session
        .execute("layout.text.kerning.set", &json!({ "story": story, "start": 0, "length": 10 }))
        .expect("the kerning is taken away");
    let facts = facts_of(&mut session, story);
    assert!(facts["runs"][0].get("kerning").is_none(), "no kerning is written down");
    session
        .execute(
            "layout.text.vertical.set",
            &json!({ "story": story, "start": 0, "length": 10, "vertical": true }),
        )
        .expect("the text is written vertically");
    session
        .execute(
            "layout.text.vertical.set",
            &json!({ "story": story, "start": 0, "length": 10, "vertical": false }),
        )
        .expect("the vertical writing is taken away");
    let facts = facts_of(&mut session, story);
    assert!(facts["runs"][0].get("vertical").is_none(), "no vertical fact is written down");
    session
        .execute(
            "layout.text.feature.set",
            &json!({ "story": story, "start": 0, "length": 10, "feature": "frac" }),
        )
        .expect("the feature is set");
    session
        .execute(
            "layout.text.feature.set",
            &json!({ "story": story, "start": 0, "length": 10, "feature": "frac", "on": false }),
        )
        .expect("the feature is turned off");
    let facts = facts_of(&mut session, story);
    assert!(facts["runs"][0].get("features").is_none(), "an empty list of features is not written");
}

/// A **feature the font does not have**, a range not in the text, an empty
/// range, an unknown direction and a node that is not a story are refused.
#[test]
fn a_feature_the_font_does_not_have_is_refused_by_name() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let story = a_story(&mut session, document, "abcdefghij");
    let refused = session
        .execute(
            "layout.text.feature.set",
            &json!({ "story": story, "start": 0, "length": 5, "feature": "zzzz" }),
        )
        .expect_err("the feature is refused");
    assert!(refused.to_string().contains("zzzz"), "the refusal names the feature: {refused}");
    assert!(refused.to_string().contains("not a feature the font has"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.text.kerning.set",
            &json!({ "story": story, "start": 8, "length": 5, "kerning": 1.0 }),
        )
        .expect_err("the range is refused");
    assert!(refused.to_string().contains("the text has 10 characters"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.text.kerning.set",
            &json!({ "story": story, "start": 0, "length": 0, "kerning": 1.0 }),
        )
        .expect_err("the empty range is refused");
    assert!(refused.to_string().contains("empty"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.text.kerning.set",
            &json!({ "story": story, "start": 0.5, "length": 2, "kerning": 1.0 }),
        )
        .expect_err("the fractional place is refused");
    assert!(refused.to_string().contains("whole number"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.text.kerning.set",
            &json!({ "story": story, "start": 0, "length": 5, "kerning": 2000.0 }),
        )
        .expect_err("the kerning is refused");
    assert!(refused.to_string().contains("is not a kerning"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.text.direction.set", &json!({ "story": story, "direction": "sideways" }))
        .expect_err("the direction is refused");
    assert!(refused.to_string().contains("is not a direction"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.text.direction.set", &json!({ "story": spread, "direction": "right_to_left" }))
        .expect_err("the node is refused");
    assert!(refused.to_string().contains("not a story"), "the refusal says: {refused}");
    let facts = facts_of(&mut session, story);
    assert_eq!(facts["runs"], json!([{ "len": 10 }]), "nothing is written by a refused command");
    assert_eq!(facts["direction"], Json::Null, "and no direction is written");
}
