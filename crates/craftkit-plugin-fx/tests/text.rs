//! The **content** of a text layer, and the **animators** that drive it.
//!
//! A text layer is a layer whose content is text: the words of it.
//! And it may carry animators, and an animator carries the property it
//! drives, the value it drives it to, and the range of characters it
//! applies to.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_fx::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the fx battery.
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

/// A **composition** with a **layer** in it, and the two ids.
fn a_layer(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 100, "height": 100, "duration": 10 }))
        .expect("the composition is added");
    let comp = outcome.data["id"].as_u64().expect("the composition has an id");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the layer" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    (comp, layer)
}

/// The value at a path on a layer.
fn at(session: &mut Session, layer: u64, path: &str) -> Option<craftkit_sdk::serde_json::Value> {
    let outcome = session
        .execute("fx.prop.get", &json!({ "layer": layer, "path": path }))
        .expect("the property is read");
    let value = outcome.data["value"].clone();
    if value.is_null() { None } else { Some(value) }
}

/// The text layer **holds the text it was given**.
#[test]
fn the_text_layer_holds_the_text_it_was_given() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    assert_eq!(
        at(&mut session, layer, "contents/text/words"),
        Some(json!(["one", "two"])),
        "the words are the ones it was given"
    );
}

/// The text is a group in the layer's property tree, so every word of
/// it is addressable.
#[test]
fn a_word_of_the_text_is_addressable() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    assert_eq!(at(&mut session, layer, "contents/text/words/#2"), Some(json!("two")), "the second word");
    session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "contents/text/words/#2", "value": "three" }),
        )
        .expect("the word is changed");
    assert_eq!(at(&mut session, layer, "contents/text/words/#2"), Some(json!("three")), "and it changed");
}

/// A text of **no** words is refused: a text layer is made of words.
#[test]
fn a_text_of_no_words_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    let error = session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "   " }))
        .expect_err("the text is refused");
    assert!(error.to_string().contains("made of none"), "the error says so: {error}");
}

/// A node that is **not a layer** may not carry a text.
#[test]
fn a_node_that_is_not_a_layer_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute("fx.layer.text", &json!({ "layer": comp, "text": "one" }))
        .expect_err("the text is refused");
    assert!(error.to_string().contains("not a layer"), "the error says so: {error}");
}

/// The animator carries the property it drives, the value it drives it
/// to, and its **selector**: the range of characters it applies to.
#[test]
fn the_animator_carries_its_property_its_value_and_its_selector() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "the head",
                "property": "opacity",
                "value": 50,
                "from": 0,
                "to": 3,
            }),
        )
        .expect("the animator is put on the layer");
    assert_eq!(
        at(&mut session, layer, "contents/text/animators/#1/name"),
        Some(json!("the head")),
        "its name"
    );
    assert_eq!(
        at(&mut session, layer, "contents/text/animators/#1/property"),
        Some(json!("opacity")),
        "the property it drives"
    );
    assert_eq!(
        at(&mut session, layer, "contents/text/animators/#1/value"),
        Some(json!(50)),
        "the value it drives it to"
    );
    assert_eq!(
        at(&mut session, layer, "contents/text/animators/#1/selector/from"),
        Some(json!(0)),
        "and the range it applies to"
    );
    assert_eq!(
        at(&mut session, layer, "contents/text/animators/#1/selector/to"),
        Some(json!(3)),
        "and both of its ends"
    );
}

/// The animator's **range** is in characters: the text's words with a
/// space between them, and the spaces are characters too.
#[test]
fn the_range_is_in_the_characters_of_the_text() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    // "one two" is seven characters, so a range that ends at eight is
    // past the end of the text.
    let error = session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "too far",
                "property": "opacity",
                "value": 50,
                "from": 0,
                "to": 8,
            }),
        )
        .expect_err("the animator is refused");
    assert!(error.to_string().contains("7 characters long"), "the error says so: {error}");
}

/// A range that is not there is refused: a range that ends before it
/// begins, and a range of half a character.
#[test]
fn a_range_that_is_not_there_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    let error = session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "backwards",
                "property": "opacity",
                "value": 50,
                "from": 5,
                "to": 2,
            }),
        )
        .expect_err("the animator is refused");
    assert!(error.to_string().contains("begins at 5"), "the error says so: {error}");
    let error = session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "half",
                "property": "opacity",
                "value": 50,
                "from": 0,
                "to": 2.5,
            }),
        )
        .expect_err("the animator is refused");
    assert!(error.to_string().contains("whole number"), "the error says so: {error}");
}

/// A property that is not one of the five is refused **by name**, and
/// the refusal names the properties there are.
#[test]
fn a_property_that_is_not_one_of_the_five_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    let error = session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "the head",
                "property": "fill_colour",
                "value": 50,
                "from": 0,
                "to": 3,
            }),
        )
        .expect_err("the animator is refused");
    let message = error.to_string();
    assert!(message.contains("fill_colour"), "the error names the property: {message}");
    assert!(message.contains("opacity"), "and the properties there are: {message}");
}

/// A value of the wrong kind is refused: an opacity outside its range,
/// and a position that is not a point of two numbers.
#[test]
fn a_value_of_the_wrong_kind_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    let error = session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "too much",
                "property": "opacity",
                "value": 150,
                "from": 0,
                "to": 3,
            }),
        )
        .expect_err("the animator is refused");
    assert!(error.to_string().contains("percentage"), "the error says so: {error}");
    let error = session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "not a point",
                "property": "position",
                "value": [1, 2, 3],
                "from": 0,
                "to": 3,
            }),
        )
        .expect_err("the animator is refused");
    assert!(error.to_string().contains("two numbers"), "the error says so: {error}");
}

/// A layer with **no text** may not carry an animator: an animator is
/// of a text.
#[test]
fn a_layer_with_no_text_may_not_carry_an_animator() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    let error = session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "the head",
                "property": "opacity",
                "value": 50,
                "from": 0,
                "to": 3,
            }),
        )
        .expect_err("the animator is refused");
    assert!(error.to_string().contains("no text"), "the error says so: {error}");
}

/// Two animators may not share a **name**: the name is what addresses
/// one.
#[test]
fn two_animators_may_not_share_a_name() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    let animator = json!({
        "layer": layer,
        "name": "the head",
        "property": "opacity",
        "value": 50,
        "from": 0,
        "to": 3,
    });
    session.execute("fx.layer.text.animator", &animator).expect("the animator is put on the layer");
    let error = session.execute("fx.layer.text.animator", &animator).expect_err("the animator is refused");
    assert!(error.to_string().contains("already has an animator"), "the error says so: {error}");
}

/// The animators are the layer's own, and a text that is **shorter**
/// than an animator's range is refused: the animator would reach past
/// the end of the text, and the tree refuses and it does not cut.
#[test]
fn a_text_shorter_than_the_range_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "the head",
                "property": "opacity",
                "value": 50,
                "from": 0,
                "to": 7,
            }),
        )
        .expect("the animator is put on the layer");
    let error = session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one" }))
        .expect_err("the text is refused");
    let message = error.to_string();
    assert!(message.contains("the head"), "the error names the animator: {message}");
    assert!(message.contains("3 characters long"), "and says how long the text is: {message}");
}

/// The text and its animators are facts of the **document**: they are
/// saved with the layer and read back with it.
#[test]
fn the_text_and_its_animators_are_saved_with_the_layer() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.text", &json!({ "layer": layer, "text": "one two" }))
        .expect("the text is put on the layer");
    session
        .execute(
            "fx.layer.text.animator",
            &json!({
                "layer": layer,
                "name": "the head",
                "property": "opacity",
                "value": 50,
                "from": 0,
                "to": 3,
            }),
        )
        .expect("the animator is put on the layer");
    let value = session.document().to_json();
    let saved = craftkit_sdk::Document::from_json(&value).expect("the document is read back");
    let node = saved.node(layer).expect("the layer is in the document");
    assert_eq!(
        node.data["props"]["contents"]["text"]["words"],
        json!(["one", "two"]),
        "the text is in the document"
    );
    assert_eq!(
        node.data["props"]["contents"]["text"]["animators"][0]["selector"]["to"], 3.0,
        "and the animator's range is with it"
    );
}
