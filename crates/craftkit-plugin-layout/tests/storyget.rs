//! The **story**, read: its text and how long that text is.
//!
//! The text and the length are derived from the story node the same way
//! the story's kind derives them, and the same story read twice gives the
//! same answer.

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

/// A **document** with a **spread** in it.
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

/// A **story** in a document, with the text it holds.
fn a_story(session: &mut Session, document: u64, text: &str) -> u64 {
    let outcome = session
        .execute("layout.story.add", &json!({ "document": document, "name": "the story", "text": text }))
        .expect("the story is added");
    outcome.data["id"].as_u64().expect("the story has an id")
}

/// The **facts** of a story, as the plan reports them.
fn facts_of(session: &Session, story: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == story).expect("the story is in the plan");
    entry.value.clone()
}

/// The story's text and length are the ones the node derives.
#[test]
fn the_text_and_length_are_the_ones_the_node_derives() {
    let mut session = session();
    let (document, _spread) = a_spread(&mut session);
    let story = a_story(&mut session, document, "Hello world\n");
    let outcome = session.execute("layout.story.get", &json!({ "story": story })).expect("the story is read");
    assert_eq!(outcome.data["story"], json!(story));
    assert_eq!(outcome.data["name"], json!("the story"));
    assert_eq!(outcome.data["text"], json!("Hello world\n"), "the text is the story's own");
    assert_eq!(outcome.data["characters"], json!(12), "the length is counted in characters");
    let facts = facts_of(&session, story);
    assert_eq!(facts["text"], outcome.data["text"], "the command and the kind say the same text");
    assert_eq!(facts["characters"], outcome.data["characters"], "and the same length");
}

/// The same story read twice gives the same answer, and the read writes
/// nothing into the document.
#[test]
fn the_same_story_read_twice_gives_the_same_answer() {
    let mut session = session();
    let (document, _spread) = a_spread(&mut session);
    let story = a_story(&mut session, document, "The quick brown fox");
    let first = session.execute("layout.story.get", &json!({ "story": story })).expect("the story is read");
    let second =
        session.execute("layout.story.get", &json!({ "story": story })).expect("the story is read again");
    assert_eq!(first.data, second.data, "the same story gives the same answer");
    let node = session.document().node(story).expect("the story is there");
    assert_eq!(node.data["text"], json!("The quick brown fox"), "the text is still the story's own");
    assert!(node.data.get("characters").is_none(), "the length is derived, not stored");
}

/// A story with no text reads as empty, with no characters.
#[test]
fn an_empty_story_reads_as_empty() {
    let mut session = session();
    let (document, _spread) = a_spread(&mut session);
    let story = a_story(&mut session, document, "");
    let outcome = session.execute("layout.story.get", &json!({ "story": story })).expect("the story is read");
    assert_eq!(outcome.data["text"], json!(""), "an empty story has an empty text");
    assert_eq!(outcome.data["characters"], json!(0));
    assert_eq!(facts_of(&session, story)["characters"], json!(0));
}

/// A node that is not a story is refused, and so is a story that is not
/// there.
#[test]
fn a_node_that_is_not_a_story_is_refused() {
    let mut session = session();
    let (document, _spread) = a_spread(&mut session);
    let error = session
        .execute("layout.story.get", &json!({ "story": document }))
        .expect_err("a document is not a story");
    assert!(error.to_string().contains("not a story"), "the refusal says why: {error}");
    let error = session
        .execute("layout.story.get", &json!({ "story": 999_999 }))
        .expect_err("a story that is not there is refused");
    assert!(error.to_string().contains("no story"), "the refusal says why: {error}");
}
