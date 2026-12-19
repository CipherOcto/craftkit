//! The **swatches** and the **composite fonts**: resources the document refers
//! to by name.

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

/// A **document**.
fn a_document(session: &mut Session) -> u64 {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// The **facts** of a document, as the plan reports them.
fn facts_of(session: &Session, document: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == document).expect("the document is in the plan").value.clone()
}

/// A swatch and a composite font are read back as they were added, and the
/// document refers to them by name.
#[test]
fn a_swatch_and_a_composite_font_are_read_back_as_they_were_added() {
    let mut session = session();
    let document = a_document(&mut session);
    let before = facts_of(&session, document);
    assert_eq!(before["swatches"], json!([]), "a document holds no swatch to begin with");
    assert_eq!(before["fonts"], json!([]), "and no composite font");
    let outcome = session
        .execute("layout.swatch.add", &json!({ "document": document, "name": "red", "colour": "#FF0000" }))
        .expect("the swatch is added");
    let swatch = outcome.data["id"].as_u64().expect("the swatch has an id");
    assert_eq!(outcome.data["name"], json!("red"), "the answer names the swatch");
    assert_eq!(outcome.data["colour"], json!("#ff0000"), "and gives its colour lower-cased");
    let outcome = session
        .execute(
            "layout.font.composite.add",
            &json!({
                "document": document,
                "name": "cjk",
                "entries": [
                    { "characters": "", "family": "Serif" },
                    { "characters": "あいう", "family": "Gothic" },
                ],
            }),
        )
        .expect("the composite font is added");
    let font = outcome.data["id"].as_u64().expect("the composite font has an id");
    let facts = facts_of(&session, document);
    assert_eq!(
        facts["swatches"],
        json!([{ "id": swatch, "name": "red", "colour": "#ff0000" }]),
        "the swatch is read back as it was added"
    );
    assert_eq!(
        facts["fonts"],
        json!([{
            "id": font,
            "name": "cjk",
            "entries": [
                { "characters": "", "family": "Serif" },
                { "characters": "あいう", "family": "Gothic" },
            ],
        }]),
        "the composite font is read back as it was added"
    );
}

/// A second resource of the **same name** is refused, and two resources of
/// different names stand in the order they were added.
#[test]
fn a_second_resource_of_the_same_name_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    session
        .execute("layout.swatch.add", &json!({ "document": document, "name": "red", "colour": "#ff0000" }))
        .expect("the first swatch is added");
    session
        .execute("layout.swatch.add", &json!({ "document": document, "name": "blue", "colour": "#0000ff" }))
        .expect("the second swatch is added");
    let refused = session
        .execute("layout.swatch.add", &json!({ "document": document, "name": "red", "colour": "#00ff00" }))
        .expect_err("the swatch is refused");
    assert!(refused.to_string().contains("already has a swatch"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("red"), "and names the swatch: {refused}");
    session
        .execute(
            "layout.font.composite.add",
            &json!({ "document": document, "name": "cjk", "entries": [{ "family": "Serif" }] }),
        )
        .expect("the first composite font is added");
    let refused = session
        .execute(
            "layout.font.composite.add",
            &json!({ "document": document, "name": "cjk", "entries": [{ "family": "Gothic" }] }),
        )
        .expect_err("the composite font is refused");
    assert!(refused.to_string().contains("already has a composite font"), "the refusal says: {refused}");
    let facts = facts_of(&session, document);
    let swatches = facts["swatches"].as_array().expect("the swatches are a list");
    assert_eq!(swatches.len(), 2, "the two swatches are there and no third");
    assert_eq!(swatches[0]["name"], json!("red"), "the first swatch is first");
    assert_eq!(swatches[1]["name"], json!("blue"), "the second swatch is second");
    let fonts = facts["fonts"].as_array().expect("the fonts are a list");
    assert_eq!(fonts.len(), 1, "the refused composite font is not there");
    assert_eq!(
        fonts[0]["entries"],
        json!([{ "characters": "", "family": "Serif" }]),
        "the entry keeps its empty characters"
    );
}

/// A colour that is not a colour, an empty name, entries that are not a list
/// or that have no family, and a node that is not a document are refused.
#[test]
fn a_value_out_of_range_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let refused = session
        .execute("layout.swatch.add", &json!({ "document": document, "name": "red", "colour": "red" }))
        .expect_err("the colour is refused");
    assert!(refused.to_string().contains("is not a colour"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.swatch.add", &json!({ "document": document, "name": "", "colour": "#ff0000" }))
        .expect_err("the empty name is refused");
    assert!(refused.to_string().contains("a swatch has a name"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.font.composite.add",
            &json!({ "document": document, "name": "", "entries": [{ "family": "Serif" }] }),
        )
        .expect_err("the empty name is refused");
    assert!(refused.to_string().contains("a composite font has a name"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.font.composite.add",
            &json!({ "document": document, "name": "cjk", "entries": "Serif" }),
        )
        .expect_err("the entries are refused");
    assert!(refused.to_string().contains("is not a list of entries"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.font.composite.add", &json!({ "document": document, "name": "cjk", "entries": [] }))
        .expect_err("the empty entries are refused");
    assert!(refused.to_string().contains("has entries"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.font.composite.add",
            &json!({ "document": document, "name": "cjk", "entries": [{ "characters": "abc" }] }),
        )
        .expect_err("the entry with no family is refused");
    assert!(refused.to_string().contains("names the family"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.font.composite.add",
            &json!({ "document": document, "name": "cjk", "entries": [{ "characters": 7, "family": "Serif" }] }),
        )
        .expect_err("the characters that are not text are refused");
    assert!(refused.to_string().contains("is not text"), "the refusal says: {refused}");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    let refused = session
        .execute("layout.swatch.add", &json!({ "document": spread, "name": "red", "colour": "#ff0000" }))
        .expect_err("the document is refused");
    assert!(refused.to_string().contains("not a document"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.swatch.add", &json!({ "document": 999999, "name": "red", "colour": "#ff0000" }))
        .expect_err("the missing document is refused");
    assert!(refused.to_string().contains("there is no document"), "the refusal says: {refused}");
    let facts = facts_of(&session, document);
    assert_eq!(facts["swatches"], json!([]), "nothing is written by a refused command");
    assert_eq!(facts["fonts"], json!([]), "and no font is written");
}
