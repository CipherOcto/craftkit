//! The **catalogue** of effects.
//!
//! An effect is a catalogue entry: an id, a name, a category and its
//! parameters — and every parameter has a kind and a default. The
//! catalogue is read out by `fx.effect.catalog`, and it is the **gate**
//! on what may be written into an effect.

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

/// A **composition** with a **layer** in it, and the layer's id.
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

/// A layer with an **effect** on it, and the layer's id.
fn a_layer_with(session: &mut Session, effect: &str) -> u64 {
    let (_comp, layer) = a_layer(session);
    session
        .execute("fx.effect.add", &json!({ "layer": layer, "effect": effect }))
        .expect("the effect is added");
    layer
}

/// Every entry of the catalogue carries its **parameters**, their
/// **kinds** and their **defaults**.
#[test]
fn every_entry_carries_its_parameters_kinds_and_defaults() {
    let mut session = session();
    let outcome = session.execute("fx.effect.catalog", &json!({})).expect("the catalogue is read");
    let effects = outcome.data["effects"].as_array().expect("the effects are a list");
    assert!(effects.len() >= 6, "the catalogue is a table and not a few rows");
    for effect in effects {
        let id = effect["id"].as_str().expect("the effect has an id");
        assert!(!effect["name"].as_str().expect("the effect has a name").is_empty(), "{id} has a name");
        assert!(
            !effect["category"].as_str().expect("the effect has a category").is_empty(),
            "{id} has a category"
        );
        let params = effect["params"].as_array().expect("the parameters are a list");
        assert!(!params.is_empty(), "{id} takes at least one parameter");
        for param in params {
            let name = param["id"].as_str().expect("the parameter has an id");
            assert!(
                !param["name"].as_str().expect("the parameter has a name").is_empty(),
                "{id}.{name} has a name"
            );
            let kind = param["kind"].as_str().expect("the parameter has a kind");
            assert!(
                matches!(kind, "number" | "boolean" | "popup"),
                "{id}.{name} is one of the tree's kinds, and it is `{kind}`"
            );
            assert!(param.get("default").is_some(), "{id}.{name} has a default");
            if kind == "number" {
                assert!(param.get("min").is_some(), "{id}.{name} has a bound below");
                assert!(param.get("max").is_some(), "{id}.{name} has a bound above");
                let min = param["min"].as_f64().expect("the bound is a number");
                let max = param["max"].as_f64().expect("the bound is a number");
                let default = param["default"].as_f64().expect("the default is a number");
                assert!(min <= max, "{id}.{name} has its bounds the right way round");
                assert!(
                    default >= min && default <= max,
                    "{id}.{name} is at its default, and the default is in the bounds"
                );
            }
            if kind == "popup" {
                let options = param["options"].as_array().expect("the options are a list");
                assert!(!options.is_empty(), "{id}.{name} has options");
                let default = param["default"].as_f64().expect("the default is a number");
                assert!(
                    options.iter().any(|option| option["value"].as_f64() == Some(default)),
                    "{id}.{name} is at its default, and the default is one of the options"
                );
            }
        }
    }
}

/// One **effect** is read out of the catalogue.
#[test]
fn one_effect_is_read_out_of_the_catalogue() {
    let mut session = session();
    let outcome =
        session.execute("fx.effect.catalog", &json!({ "effect": "blur" })).expect("the effect is read");
    let effect = outcome.data["effect"].as_object().expect("the effect is there");
    assert_eq!(effect["id"], "blur", "it is the blur");
    let params = effect["params"].as_array().expect("the parameters are a list");
    assert_eq!(params.len(), 1, "the blur takes one parameter");
    assert_eq!(params[0]["id"], "radius", "and it is the radius");
}

/// An effect that is **not** in the catalogue is refused, and the
/// refusal says what there is.
#[test]
fn an_effect_that_is_not_there_is_refused() {
    let mut session = session();
    let error = session
        .execute("fx.effect.catalog", &json!({ "effect": "sharpen" }))
        .expect_err("the effect is refused");
    assert!(error.to_string().contains("there is no effect `sharpen`"), "the error says so: {error}");
    assert!(error.to_string().contains("blur"), "and it says what there is");
}

/// A **parameter** the effect does not take is refused, and the refusal
/// says what it does take.
#[test]
fn a_parameter_the_effect_does_not_take_is_refused() {
    let mut session = session();
    let error = session
        .execute("fx.effect.catalog", &json!({ "effect": "blur", "parameter": "radiuss" }))
        .expect_err("the parameter is refused");
    assert!(error.to_string().contains("has no parameter `radiuss`"), "the error says so: {error}");
    assert!(error.to_string().contains("radius"), "and it says what it takes");
}

/// And a parameter without an effect is refused: a parameter is a
/// parameter of an effect.
#[test]
fn a_parameter_without_an_effect_is_refused() {
    let mut session = session();
    let error = session
        .execute("fx.effect.catalog", &json!({ "parameter": "radius" }))
        .expect_err("the parameter is refused");
    assert!(error.to_string().contains("name the effect too"), "the error says so: {error}");
}

/// The catalogue may be **filtered**: the entries whose id, name or
/// category hold the filter.
#[test]
fn the_catalogue_may_be_filtered() {
    let mut session = session();
    let outcome =
        session.execute("fx.effect.catalog", &json!({ "filter": "color" })).expect("the catalogue is read");
    let effects = outcome.data["effects"].as_array().expect("the effects are a list");
    assert!(!effects.is_empty(), "the filter found some");
    for effect in effects {
        assert_eq!(effect["category"], "color", "and they are the colour ones");
    }
}

/// A **filter** that holds nothing gives an empty table and not an
/// error.
#[test]
fn a_filter_that_holds_nothing_gives_an_empty_table() {
    let mut session = session();
    let outcome = session
        .execute("fx.effect.catalog", &json!({ "filter": "nothing at all" }))
        .expect("the catalogue is read");
    let effects = outcome.data["effects"].as_array().expect("the effects are a list");
    assert!(effects.is_empty(), "there are none");
}

/// The catalogue is the **gate**: a parameter the catalogue does not
/// have may not be written.
#[test]
fn a_parameter_the_catalogue_does_not_have_is_refused() {
    let mut session = session();
    let layer = a_layer_with(&mut session, "blur");
    let error = session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/radiuss", "value": 5 }))
        .expect_err("the parameter is refused");
    assert!(error.to_string().contains("has no parameter `radiuss`"), "the error says so: {error}");
    assert!(error.to_string().contains("radius"), "and it says what it takes");
    assert_eq!(at(&mut session, layer, "effects/#1/radiuss"), None, "and nothing was written");
}

/// A value that is **not of the parameter's kind** is refused.
#[test]
fn a_value_of_the_wrong_kind_is_refused() {
    let mut session = session();
    let layer = a_layer_with(&mut session, "blur");
    let error = session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/radius", "value": "wide" }))
        .expect_err("the value is refused");
    assert!(error.to_string().contains("a number"), "the error says so: {error}");
    assert_eq!(at(&mut session, layer, "effects/#1/radius"), Some(json!(0.0)), "and the radius is as it was");
}

/// A **boolean** parameter takes a yes or a no and nothing else.
#[test]
fn a_boolean_parameter_takes_a_yes_or_a_no() {
    let mut session = session();
    let layer = a_layer_with(&mut session, "noise");
    let error = session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/monochrome", "value": 3 }))
        .expect_err("the value is refused");
    assert!(error.to_string().contains("a yes or a no"), "the error says so: {error}");
    session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/monochrome", "value": true }))
        .expect("the monochrome is set");
    assert_eq!(at(&mut session, layer, "effects/#1/monochrome"), Some(json!(true)), "and it is on");
}

/// A **popup** parameter takes one of its options and nothing else.
#[test]
fn a_popup_parameter_takes_one_of_its_options() {
    let mut session = session();
    let layer = a_layer_with(&mut session, "posterize");
    let error = session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/steps", "value": 3 }))
        .expect_err("the value is refused");
    assert!(error.to_string().contains("one of 2, 4, 8, 16"), "the error says so: {error}");
    session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/steps", "value": 8 }))
        .expect("the steps are set");
    assert_eq!(at(&mut session, layer, "effects/#1/steps"), Some(json!(8)), "and they are eight");
}

/// A number **outside** its bounds is refused, and it is not clamped.
#[test]
fn a_number_outside_its_bounds_is_refused() {
    let mut session = session();
    let layer = a_layer_with(&mut session, "blur");
    let error = session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/radius", "value": 150 }))
        .expect_err("the value is refused");
    assert!(error.to_string().contains("between 0 and 100"), "the error says so: {error}");
    assert_eq!(at(&mut session, layer, "effects/#1/radius"), Some(json!(0.0)), "and it was not clamped");
}

/// A bound that is **below zero** is a bound: a negative value is in it
/// and a value under it is not.
#[test]
fn a_bound_below_zero_is_a_bound() {
    let mut session = session();
    let layer = a_layer_with(&mut session, "rotate");
    session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/angle", "value": -90 }))
        .expect("the angle is set");
    assert_eq!(at(&mut session, layer, "effects/#1/angle"), Some(json!(-90)), "and it is ninety degrees");
    let error = session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "effects/#1/angle", "value": -400 }))
        .expect_err("the value is refused");
    assert!(error.to_string().contains("between -360 and 360"), "the error says so: {error}");
}

/// A **keyframe** of a parameter holds what the parameter holds.
#[test]
fn a_keyframe_holds_what_the_parameter_holds() {
    let mut session = session();
    let layer = a_layer_with(&mut session, "blur");
    session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "effects/#1/radius", "value": { "value": 4, "keys": [] } }),
        )
        .expect("the radius is animated");
    let error = session
        .execute(
            "fx.keyframe.set",
            &json!({ "layer": layer, "path": "effects/#1/radius", "frame": 2, "value": "wide" }),
        )
        .expect_err("the keyframe is refused");
    assert!(error.to_string().contains("a number"), "the error says so: {error}");
    session
        .execute(
            "fx.keyframe.set",
            &json!({ "layer": layer, "path": "effects/#1/radius", "frame": 2, "value": 8 }),
        )
        .expect("the keyframe is set");
}

/// A property that is **not** about an effect is not gated: the
/// catalogue is the gate on the catalogue.
#[test]
fn a_property_that_is_not_about_an_effect_is_not_gated() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "transform/position", "value": [1, 2] }))
        .expect("the position is set");
    session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "opacity", "value": 42 }))
        .expect("the opacity is set");
    assert_eq!(at(&mut session, layer, "opacity"), Some(json!(42)), "and it is forty-two");
}
