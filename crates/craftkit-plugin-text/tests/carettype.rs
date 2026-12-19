//! **Typing at the caret**: the text that was typed goes into the paragraph
//! at the caret, and the caret stands after what was typed.
//!
//! The plan's own proof: the typed text is the text that was typed, the
//! caret is where it was typed at, and typing at a caret that is not in the
//! document is refused.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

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

/// A **monospaced** paragraph of that text, measured at that width.
///
/// The metric is two millimetres for every character and two for the
/// space, so a character is two millimetres.
fn a_paragraph(session: &mut Session, text: &str, measure_mm: f64) -> u64 {
    if session.document().walk().all(|node| node.kind != "text.metric") {
        session
            .execute("text.metric.add", &json!({ "name": "mono", "default_mm": 2.0, "space_mm": 2.0 }))
            .expect("the metric is added");
    }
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
        .execute("text.paragraph.measure", &json!({ "paragraph": paragraph, "measure_mm": measure_mm }))
        .expect("the paragraph is measured");
    paragraph
}

/// The paragraph's **text**: its words with a space between them.
fn text_of(session: &Session, paragraph: u64) -> String {
    session
        .document()
        .node(paragraph)
        .and_then(|node| node.data.get("words"))
        .and_then(|words| words.as_array())
        .map(|words| {
            words.iter().filter_map(|word| word.as_str().map(|word| word.to_string())).collect::<Vec<_>>()
        })
        .expect("the paragraph has words")
        .join(" ")
}

/// The caret of **that** paragraph: its id and the character it stands
/// before.
fn the_caret(session: &Session, paragraph: u64) -> Option<(u64, usize)> {
    let node = session.document().node(paragraph)?;
    let caret = node.children.iter().find(|child| child.kind == "text.caret")?;
    let character = caret.data.get("character")?.as_u64()?;
    Some((caret.id, character as usize))
}

/// The character the caret stands before.
fn character(session: &Session, paragraph: u64) -> usize {
    the_caret(session, paragraph).expect("there is a caret").1
}

/// The **typed text** is the text that was typed, and the caret is where it
/// was typed at.
#[test]
fn the_typed_text_is_the_text_that_was_typed_and_the_caret_is_where_it_was_typed_at() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two", 14.0);
    session
        .execute("text.caret.set", &json!({ "paragraph": paragraph, "character": 3 }))
        .expect("the caret is put");
    let outcome = session
        .execute("text.caret.type", &json!({ "paragraph": paragraph, "text": " big" }))
        .expect("the text is typed");
    assert_eq!(text_of(&session, paragraph), "one big two", "the text is the text that was typed");
    assert_eq!(character(&session, paragraph), 7, "the caret stands after what was typed");
    assert_eq!(outcome.data["character"], json!(7), "and the answer says where the caret stands");
    // The caret is a node of the document, and the answer names it.
    let (caret, at) = the_caret(&session, paragraph).expect("there is a caret");
    assert_eq!(outcome.data["caret"], json!(caret), "the answer names the caret");
    assert_eq!(at, 7, "and the caret is where it was typed at");

    // Typing in the middle of a word types the letters there and leaves the
    // caret after them.
    session
        .execute("text.caret.set", &json!({ "paragraph": paragraph, "character": 1 }))
        .expect("the caret is put");
    session
        .execute("text.caret.type", &json!({ "paragraph": paragraph, "text": "X" }))
        .expect("the text is typed");
    assert_eq!(text_of(&session, paragraph), "oXne big two", "the letters are typed where the caret was");
    assert_eq!(character(&session, paragraph), 2, "and the caret follows them");
}

/// **Typing at a caret that is not in the document is refused**: a
/// paragraph without a caret, a paragraph that is not there, and a caret
/// that belongs to another paragraph are all refused, and nothing is
/// written.
#[test]
fn typing_at_a_caret_that_is_not_in_the_document_is_refused() {
    let mut session = session();
    let paragraph = a_paragraph(&mut session, "one two", 14.0);
    let refused = session
        .execute("text.caret.type", &json!({ "paragraph": paragraph, "text": "X" }))
        .expect_err("a paragraph with no caret has no caret to type at");
    assert!(refused.to_string().contains("has no caret to type at"), "the refusal says: {refused}");
    assert_eq!(text_of(&session, paragraph), "one two", "and the text is unchanged");

    // The caret is a node under its own paragraph: a caret under another
    // paragraph is not this paragraph's caret.
    let other = a_paragraph(&mut session, "three four", 14.0);
    session
        .execute("text.caret.set", &json!({ "paragraph": other, "character": 2 }))
        .expect("the caret is put in the other paragraph");
    let refused = session
        .execute("text.caret.type", &json!({ "paragraph": paragraph, "text": "X" }))
        .expect_err("the other paragraph's caret is not this paragraph's caret");
    assert!(refused.to_string().contains("has no caret to type at"), "the refusal says: {refused}");
    assert_eq!(text_of(&session, paragraph), "one two", "and the text is unchanged");
    assert_eq!(text_of(&session, other), "three four", "and so is the other paragraph's");

    // A paragraph that is not in the document is refused, with nothing to
    // find the caret in.
    let refused = session
        .execute("text.caret.type", &json!({ "paragraph": 999, "text": "X" }))
        .expect_err("there is no such paragraph");
    assert!(refused.to_string().contains("there is no node"), "the refusal says: {refused}");

    // Something to type is required: an empty text is refused.
    session
        .execute("text.caret.set", &json!({ "paragraph": paragraph, "character": 0 }))
        .expect("the caret is put");
    let refused = session
        .execute("text.caret.type", &json!({ "paragraph": paragraph, "text": "" }))
        .expect_err("there is nothing to type");
    assert!(refused.to_string().contains("nothing to type"), "the refusal says: {refused}");
    assert_eq!(text_of(&session, paragraph), "one two", "and the text is unchanged");
}
