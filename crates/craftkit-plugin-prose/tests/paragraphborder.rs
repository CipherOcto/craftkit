//! The **borders** of a paragraph.
//!
//! The style, the width and the colour of the border of each side of
//! a paragraph: the tree's paragraph borders.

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

/// The **borders** of a paragraph, as the command reads them.
fn borders_of(session: &mut Session, block: u64) -> Json {
    let outcome = session
        .execute("prose.block.paragraph.borders.read", &json!({ "block": block }))
        .expect("the borders are read");
    outcome.data["borders"].clone()
}

/// A border on **every side** of the paragraph, and the tree's own:
/// single, a point wide, and no colour of its own.
#[test]
fn a_border_is_put_on_every_side() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.borders", &json!({ "block": paragraph, "kind": "box" }))
        .expect("the borders are set");

    let borders = borders_of(&mut session, paragraph);
    assert_eq!(borders["top"]["style"], Json::String("single".to_string()), "the border is single");
    assert_eq!(borders["top"]["width"], Json::from(1.0), "and it is a point wide");
    assert!(borders["left"].get("colour").is_none(), "and it has no colour of its own");
    assert_eq!(borders["bottom"]["style"], Json::String("single".to_string()), "and every side has one");
}

/// A border is set **part by part**: the style, the width and the
/// colour.
#[test]
fn a_border_is_set_part_by_part() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute(
            "prose.block.paragraph.borders",
            &json!({
                "block": paragraph,
                "kind": "box",
                "style": "double",
                "width": 2.5,
                "colour": "#112233",
            }),
        )
        .expect("the borders are set");

    let borders = borders_of(&mut session, paragraph);
    assert_eq!(borders["top"]["style"], Json::String("double".to_string()), "the border is double");
    assert_eq!(borders["top"]["width"], Json::from(2.5), "and it is two and a half points wide");
    assert_eq!(borders["top"]["colour"], Json::String("#112233".to_string()), "and it is grey-blue");
}

/// The borders are read back **as they were written**.
#[test]
fn the_borders_are_read_back_as_they_were_written() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute(
            "prose.block.paragraph.borders",
            &json!({
                "block": paragraph,
                "sides": {
                    "top": { "style": "dotted", "width": 1.5, "colour": "#aabbcc" },
                    "bottom": { "style": "dashed" }
                },
            }),
        )
        .expect("the borders are set");

    let borders = borders_of(&mut session, paragraph);
    assert_eq!(borders["top"]["style"], Json::String("dotted".to_string()), "the top is dotted");
    assert_eq!(borders["top"]["width"], Json::from(1.5), "and it is a point and a half wide");
    assert_eq!(borders["top"]["colour"], Json::String("#aabbcc".to_string()), "and it is pale blue");
    assert_eq!(borders["bottom"]["style"], Json::String("dashed".to_string()), "the bottom is dashed");
    assert_eq!(borders["bottom"]["width"], Json::from(1.0), "and it is the tree's own width");
    assert!(borders.get("left").is_none(), "and the left has no border at all");
}

/// A side that is given **nothing** takes no border at all.
#[test]
fn a_side_given_nothing_takes_no_border() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.block.paragraph.borders", &json!({ "block": paragraph, "kind": "box" }))
        .expect("the borders are set");
    session
        .execute("prose.block.paragraph.borders", &json!({ "block": paragraph, "sides": { "top": null } }))
        .expect("the top is taken away");

    let borders = borders_of(&mut session, paragraph);
    assert!(borders.get("top").is_none(), "the top has no border: {borders:?}");
    assert_eq!(borders["bottom"]["style"], Json::String("single".to_string()), "and the others have one");
}

/// A paragraph with **no border** says so.
#[test]
fn a_paragraph_with_no_border_says_so() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let borders = borders_of(&mut session, paragraph);
    assert_eq!(borders, Json::Object(Default::default()), "there are no borders at all");
}

/// A **style** that is not one of the tree's is refused, and so is a
/// width that is out of range and a colour that is not a colour.
#[test]
fn a_border_that_is_not_the_tree_s_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    let error = session
        .execute(
            "prose.block.paragraph.borders",
            &json!({ "block": paragraph, "kind": "box", "style": "squiggly" }),
        )
        .expect_err("that style is not one of the tree's");
    assert!(error.to_string().contains("style"), "the refusal says why, and it says {error}");

    let error = session
        .execute(
            "prose.block.paragraph.borders",
            &json!({ "block": paragraph, "kind": "box", "width": 40.0 }),
        )
        .expect_err("that width is out of range");
    assert!(error.to_string().contains("points"), "the refusal says why, and it says {error}");

    let error = session
        .execute(
            "prose.block.paragraph.borders",
            &json!({ "block": paragraph, "kind": "box", "colour": "not a colour" }),
        )
        .expect_err("that colour is not a colour");
    assert!(error.to_string().contains("colour"), "the refusal says why, and it says {error}");
}

/// The borders of a **paragraph** are not the borders of the **page**:
/// they are two facts, and one does not follow from the other.
#[test]
fn the_borders_of_a_paragraph_are_not_the_borders_of_the_page() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the words of the paragraph");

    session
        .execute("prose.page.borders", &json!({ "document": document, "kind": "box" }))
        .expect("the page has its borders");

    let borders = borders_of(&mut session, paragraph);
    assert_eq!(borders, Json::Object(Default::default()), "the paragraph has none of its own");

    session
        .execute("prose.block.paragraph.borders", &json!({ "block": paragraph, "kind": "box" }))
        .expect("the paragraph has its borders");

    let outcome =
        session.execute("prose.page.get", &json!({ "document": document })).expect("the page is read");
    assert_eq!(
        outcome.data["borders"]["top"]["style"],
        Json::String("single".to_string()),
        "the page still has its own"
    );
}
