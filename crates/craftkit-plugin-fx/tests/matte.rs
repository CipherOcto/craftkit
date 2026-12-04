//! The **matte** of a layer.
//!
//! One layer may be the matte of another, and the matte is named both
//! ways: the layer that uses it and the layer that is it.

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

/// A **composition** with **three** layers in it, and their ids.
fn three_layers(session: &mut Session) -> (u64, u64, u64, u64) {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 100, "height": 100, "duration": 10 }))
        .expect("the composition is added");
    let comp = outcome.data["id"].as_u64().expect("the composition has an id");
    let mut layers = Vec::new();
    for name in ["the front", "the middle", "the back"] {
        let outcome = session
            .execute("fx.layer.add", &json!({ "comp": comp, "name": name }))
            .expect("the layer is added");
        layers.push(outcome.data["id"].as_u64().expect("the layer has an id"));
    }
    (comp, layers[0], layers[1], layers[2])
}

/// The matte of a layer, as the reader says it.
fn matte(session: &mut Session, layer: u64) -> craftkit_sdk::serde_json::Value {
    let outcome =
        session.execute("fx.layer.matte.get", &json!({ "layer": layer })).expect("the matte is read");
    outcome.data.clone()
}

/// The matte relation **round-trips**: the layer that uses it says which
/// layer it is and in what mode.
#[test]
fn the_matte_relation_round_trips() {
    let mut session = session();
    let (_comp, front, middle, _back) = three_layers(&mut session);
    session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": middle }))
        .expect("the matte is put on the layer");
    let read = matte(&mut session, front);
    assert_eq!(read["matte"], middle, "the matte is the layer it was given");
    assert_eq!(read["mode"], "Alpha", "and the mode is the one it was given");
}

/// The matte is named **both ways**: the layer that uses it, and the
/// layer that is it.
#[test]
fn the_matte_is_named_both_ways() {
    let mut session = session();
    let (_comp, front, middle, _back) = three_layers(&mut session);
    session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": middle }))
        .expect("the matte is put on the layer");
    let from_the_user = matte(&mut session, front);
    assert_eq!(from_the_user["matte"], middle, "the layer that uses it says which layer it is");
    let from_the_matte = matte(&mut session, middle);
    assert_eq!(
        from_the_matte["used_by"],
        json!([front]),
        "and the layer that is the matte says which layers use it"
    );
}

/// One layer may be the matte of **several** layers.
#[test]
fn one_layer_may_be_the_matte_of_several_layers() {
    let mut session = session();
    let (_comp, front, middle, back) = three_layers(&mut session);
    session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": back }))
        .expect("the matte is put on the layer");
    session
        .execute("fx.layer.matte", &json!({ "layer": middle, "matte": back }))
        .expect("the matte is put on the layer");
    let read = matte(&mut session, back);
    assert_eq!(read["used_by"], json!([front, middle]), "both layers use it");
}

/// A layer may not be its own matte.
#[test]
fn a_layer_may_not_be_its_own_matte() {
    let mut session = session();
    let (_comp, front, _middle, _back) = three_layers(&mut session);
    let error = session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": front }))
        .expect_err("the matte is refused");
    assert!(error.to_string().contains("own matte"), "the error says so: {error}");
}

/// A matte that would make a **circle** is refused: the chain above
/// the matte reaches the layer, and making the matte the layer's own
/// would close it.
#[test]
fn a_matte_that_would_make_a_circle_is_refused() {
    let mut session = session();
    let (_comp, front, middle, back) = three_layers(&mut session);
    session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": middle }))
        .expect("the matte is put on the layer");
    session
        .execute("fx.layer.matte", &json!({ "layer": middle, "matte": back }))
        .expect("the matte is put on the layer");
    let error = session
        .execute("fx.layer.matte", &json!({ "layer": back, "matte": front }))
        .expect_err("the matte is refused");
    assert!(error.to_string().contains("circle"), "the error says so: {error}");
    // And nothing was changed: the chain is as it was.
    let read = matte(&mut session, back);
    assert!(read["matte"].is_null(), "the layer has no matte: {read}");
}

/// A matte from **another composition** is refused.
#[test]
fn a_matte_from_another_composition_is_refused() {
    let mut session = session();
    let (_comp, front, _middle, _back) = three_layers(&mut session);
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 100, "height": 100, "duration": 10 }))
        .expect("the other composition is added");
    let other = outcome.data["id"].as_u64().expect("the composition has an id");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": other, "name": "the other" }))
        .expect("the layer is added");
    let elsewhere = outcome.data["id"].as_u64().expect("the layer has an id");
    let error = session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": elsewhere }))
        .expect_err("the matte is refused");
    assert!(error.to_string().contains("not in the composition"), "the error says so: {error}");
}

/// A mode that is **not one of the four** is refused, and the refusal
/// names the modes there are.
#[test]
fn a_mode_that_is_not_one_of_the_four_is_refused() {
    let mut session = session();
    let (_comp, front, middle, _back) = three_layers(&mut session);
    let error = session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": middle, "mode": "Sparkle" }))
        .expect_err("the matte is refused");
    let message = error.to_string();
    assert!(message.contains("Sparkle"), "the error names the mode: {message}");
    assert!(message.contains("Luma"), "and the modes there are: {message}");
}

/// The mode is found by its name with everything that is not a letter
/// or a digit taken out: the tree's own rule.
#[test]
fn the_mode_is_found_by_its_own_name() {
    let mut session = session();
    let (_comp, front, middle, _back) = three_layers(&mut session);
    session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": middle, "mode": "alpha inverted" }))
        .expect("the matte is put on the layer");
    let read = matte(&mut session, front);
    assert_eq!(read["mode"], "Alpha Inverted", "and the mode is the tree's own name");
}

/// A matte can be **taken away**, and a layer with no matte has **no**
/// matte: that is not a mode, and it is not a zero.
#[test]
fn a_matte_can_be_taken_away() {
    let mut session = session();
    let (_comp, front, middle, _back) = three_layers(&mut session);
    session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": middle }))
        .expect("the matte is put on the layer");
    session.execute("fx.layer.matte.delete", &json!({ "layer": front })).expect("the matte is taken away");
    let read = matte(&mut session, front);
    assert!(read["matte"].is_null(), "the layer has no matte: {read}");
    assert!(read["mode"].is_null(), "and no mode either: {read}");
    assert_eq!(read["used_by"], json!([]), "and nothing uses it: {read}");
}

/// The matte is a fact of the **document**: it is saved with the layer
/// and read back with it.
#[test]
fn the_matte_is_saved_with_the_document() {
    let mut session = session();
    let (_comp, front, middle, _back) = three_layers(&mut session);
    session
        .execute("fx.layer.matte", &json!({ "layer": front, "matte": middle, "mode": "Luma" }))
        .expect("the matte is put on the layer");
    let value = session.document().to_json();
    let saved = craftkit_sdk::Document::from_json(&value).expect("the document is read back");
    let node = saved.node(front).expect("the layer is in the document");
    assert_eq!(node.data["matte"]["layer"], middle, "the matte is in the document");
    assert_eq!(node.data["matte"]["mode"], "Luma", "and its mode is with it");
}
