//! The **styles** of a layer, and the **light** that answers for it.
//!
//! A style is a named group of parameters on a layer, and the light a
//! layer uses is derived: its own light if it has one, and the
//! composition's global light if it has not.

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

/// The styles of a layer, and the light that answers for it.
fn styles_of(
    session: &mut Session,
    layer: u64,
) -> (Vec<craftkit_sdk::serde_json::Value>, craftkit_sdk::serde_json::Value) {
    let outcome =
        session.execute("fx.layer.style.get", &json!({ "layer": layer })).expect("the styles are read");
    let styles = outcome.data["styles"].as_array().expect("the styles are a list").clone();
    (styles, outcome.data["light"].clone())
}

/// A style group **round-trips** on its layer.
#[test]
fn a_style_group_round_trips_on_its_layer() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.style", &json!({ "layer": layer, "style": "drop_shadow" }))
        .expect("the style is put on the layer");
    let (styles, _light) = styles_of(&mut session, layer);
    assert_eq!(styles.len(), 1, "the layer has one style");
    assert_eq!(styles[0]["id"], "drop_shadow", "and it is the drop shadow");
    assert_eq!(styles[0]["name"], "Drop Shadow", "with its name");
    assert_eq!(styles[0]["enabled"], true, "and it runs");
    // Its parameters are at their defaults, and they are addressable.
    assert_eq!(
        at(&mut session, layer, "layerStyles/drop_shadow/opacity"),
        Some(json!(75.0)),
        "the opacity is its default"
    );
    assert_eq!(
        at(&mut session, layer, "layerStyles/drop_shadow/distance"),
        Some(json!(5.0)),
        "and so is the distance"
    );
}

/// A parameter of a style is an ordinary **property**: it may be set.
#[test]
fn a_parameter_of_a_style_is_a_property() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.style", &json!({ "layer": layer, "style": "drop_shadow" }))
        .expect("the style is put on the layer");
    session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "layerStyles/drop_shadow/opacity", "value": 40 }),
        )
        .expect("the opacity is set");
    assert_eq!(
        at(&mut session, layer, "layerStyles/drop_shadow/opacity"),
        Some(json!(40)),
        "the opacity is forty"
    );
}

/// A style that is **not** in the table is refused, and the refusal
/// says what there is.
#[test]
fn a_style_that_is_not_there_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    let error = session
        .execute("fx.layer.style", &json!({ "layer": layer, "style": "chamfer" }))
        .expect_err("the style is refused");
    assert!(error.to_string().contains("there is no style `chamfer`"), "the error says so: {error}");
    assert!(error.to_string().contains("drop_shadow"), "and it says what there is");
}

/// A style that is **already** on the layer is refused: the tree does
/// not change a thing the caller did not ask about.
#[test]
fn a_style_that_is_already_there_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.style", &json!({ "layer": layer, "style": "stroke" }))
        .expect("the style is put on the layer");
    let error = session
        .execute("fx.layer.style", &json!({ "layer": layer, "style": "stroke" }))
        .expect_err("the style is refused");
    assert!(error.to_string().contains("already has the style `stroke`"), "the error says so: {error}");
}

/// A style may be **taken away**, and a style that is not there may
/// not.
#[test]
fn a_style_may_be_taken_away() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.style", &json!({ "layer": layer, "style": "stroke" }))
        .expect("the style is put on the layer");
    session
        .execute("fx.layer.style.remove", &json!({ "layer": layer, "style": "stroke" }))
        .expect("the style is taken away");
    let (styles, _light) = styles_of(&mut session, layer);
    assert!(styles.is_empty(), "the layer has no styles now");
    let error = session
        .execute("fx.layer.style.remove", &json!({ "layer": layer, "style": "stroke" }))
        .expect_err("the style is refused");
    assert!(error.to_string().contains("has no style `stroke`"), "the error says so: {error}");
}

/// The **table** is the gate: a parameter the style does not take is
/// refused.
#[test]
fn a_parameter_the_style_does_not_take_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.style", &json!({ "layer": layer, "style": "drop_shadow" }))
        .expect("the style is put on the layer");
    let error = session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "layerStyles/drop_shadow/opacities", "value": 40 }),
        )
        .expect_err("the parameter is refused");
    assert!(error.to_string().contains("has no parameter `opacities`"), "the error says so: {error}");
    assert!(error.to_string().contains("opacity"), "and it says what it takes");
}

/// And a value that is **not of the parameter's kind** is refused.
#[test]
fn a_value_of_the_wrong_kind_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.style", &json!({ "layer": layer, "style": "drop_shadow" }))
        .expect("the style is put on the layer");
    let error = session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "layerStyles/drop_shadow/opacity", "value": 150 }),
        )
        .expect_err("the value is refused");
    assert!(error.to_string().contains("between 0 and 100"), "the error says so: {error}");
    assert_eq!(
        at(&mut session, layer, "layerStyles/drop_shadow/opacity"),
        Some(json!(75.0)),
        "and it was not clamped"
    );
}

/// A style that is **not on the layer** may not be written into: a
/// property is not a way to make a style.
#[test]
fn a_property_may_not_make_a_style() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    let error = session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "layerStyles/drop_shadow/opacity", "value": 40 }),
        )
        .expect_err("the property is refused");
    assert!(error.to_string().contains("has no style `drop_shadow`"), "the error says so: {error}");
}

/// The **global light** is the composition's, and it is read back as it
/// was written.
#[test]
fn the_global_light_is_the_compositions() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    session
        .execute("fx.style.light", &json!({ "comp": comp, "angle": 45, "altitude": 60 }))
        .expect("the light is set");
    let outcome = session.execute("fx.style.light", &json!({ "comp": comp })).expect("the light is read");
    assert_eq!(outcome.data["angle"], 45.0, "the angle is forty-five");
    assert_eq!(outcome.data["altitude"], 60.0, "and the altitude is sixty");
}

/// The light that answers for a layer that has **no light of its own**
/// is the composition's.
#[test]
fn one_light_answers_for_every_layer() {
    let mut session = session();
    let (comp, layer) = a_layer(&mut session);
    session
        .execute("fx.style.light", &json!({ "comp": comp, "angle": 45, "altitude": 60 }))
        .expect("the light is set");
    let (_styles, light) = styles_of(&mut session, layer);
    assert_eq!(light["angle"], 45.0, "the layer answers with the composition's light");
    assert_eq!(light["altitude"], 60.0, "the whole of it");
    assert_eq!(light["own"], false, "and it is not the layer's own");
}

/// A layer may have a **light of its own**, and then that is the light
/// that answers for it.
#[test]
fn a_layer_may_have_a_light_of_its_own() {
    let mut session = session();
    let (comp, layer) = a_layer(&mut session);
    session
        .execute("fx.style.light", &json!({ "comp": comp, "angle": 45, "altitude": 60 }))
        .expect("the light is set");
    session
        .execute("fx.style.light", &json!({ "layer": layer, "angle": 10, "altitude": 20 }))
        .expect("the layer is given a light of its own");
    let (_styles, light) = styles_of(&mut session, layer);
    assert_eq!(light["angle"], 10.0, "the layer answers with its own light");
    assert_eq!(light["altitude"], 20.0, "the whole of it");
    assert_eq!(light["own"], true, "and it is the layer's own");
}

/// The layer's own light may be **taken away**, and the composition's
/// light answers again.
#[test]
fn the_own_light_may_be_taken_away() {
    let mut session = session();
    let (comp, layer) = a_layer(&mut session);
    session
        .execute("fx.style.light", &json!({ "comp": comp, "angle": 45, "altitude": 60 }))
        .expect("the light is set");
    session
        .execute("fx.style.light", &json!({ "layer": layer, "angle": 10, "altitude": 20 }))
        .expect("the layer is given a light of its own");
    session.execute("fx.style.light", &json!({ "layer": layer })).expect("the own light is taken away");
    let (_styles, light) = styles_of(&mut session, layer);
    assert_eq!(light["angle"], 45.0, "the layer answers with the composition's light again");
    assert_eq!(light["own"], false, "and the light is not its own");
}

/// An altitude outside its range is **refused**, and not clamped: the
/// tree refuses and it does not clamp.
#[test]
fn an_altitude_outside_its_range_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute("fx.style.light", &json!({ "comp": comp, "altitude": 120 }))
        .expect_err("the light is refused");
    assert!(error.to_string().contains("between 0 and 90"), "the error says so: {error}");
    let outcome = session.execute("fx.style.light", &json!({ "comp": comp })).expect("the light is read");
    assert_eq!(outcome.data["altitude"], 30.0, "and the light is as it was");
}

/// An angle outside its range is refused too.
#[test]
fn an_angle_outside_its_range_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute("fx.style.light", &json!({ "comp": comp, "angle": 400 }))
        .expect_err("the light is refused");
    assert!(error.to_string().contains("between -180 and 180"), "the error says so: {error}");
}

/// A light is the composition's **or** a layer's, and not both.
#[test]
fn a_light_is_one_thing_or_the_other() {
    let mut session = session();
    let (comp, layer) = a_layer(&mut session);
    let error = session
        .execute("fx.style.light", &json!({ "comp": comp, "layer": layer, "angle": 10 }))
        .expect_err("the light is refused");
    assert!(error.to_string().contains("not both"), "the error says so: {error}");
    let error = session.execute("fx.style.light", &json!({ "angle": 10 })).expect_err("the light is refused");
    assert!(error.to_string().contains("name one of them"), "the error says so: {error}");
}
