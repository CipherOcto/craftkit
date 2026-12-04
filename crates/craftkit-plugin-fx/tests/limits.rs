//! The **limits of the fx battery**: the numbers it will not go past.
//!
//! A limit is a number the battery keeps. The numbers that come in are
//! from outside — a command line, a script, an agent — so they are
//! checked before they are used, and a limit that no test names is a
//! limit nothing proves holds.

use craftkit_plugin_fx::{
    MAX_CHARS, MAX_MASK_EXPANSION, MAX_MASK_FEATHER, MAX_MASK_OPACITY, MAX_TANGENT, MAX_TIME_STRETCH,
};
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_fx::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the battery.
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

/// A comp with a layer in it, and the layer's id.
fn a_layer(session: &mut Session) -> u64 {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 1920, "height": 1080, "duration": 100 }))
        .expect("the comp is added");
    let comp = outcome.data["id"].as_u64().expect("the comp has an id");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the layer" }))
        .expect("the layer is added");
    outcome.data["id"].as_u64().expect("the layer has an id")
}

/// An **expression** over `MAX_CHARS` long is refused.
///
/// The expression is parsed before anything is written, and a length is
/// checked before the expression is looked at: an expression of a
/// thousand characters and more is not an expression anybody meant.
#[test]
fn an_expression_over_the_limit_is_refused() {
    let mut session = session();
    let layer = a_layer(&mut session);
    let expression = "1".repeat(MAX_CHARS + 1);
    let error = session
        .execute(
            "fx.prop.expression",
            &json!({ "layer": layer, "path": "position", "expression": expression }),
        )
        .expect_err("that expression is too long");
    let message = error.to_string();
    assert!(message.contains("at most"), "{message}");
    assert!(message.contains(&MAX_CHARS.to_string()), "the refusal names the bound: {message}");
}

/// A **stretch** over `MAX_TIME_STRETCH` is refused.
#[test]
fn a_stretch_over_the_limit_is_refused() {
    let mut session = session();
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 1920, "height": 1080, "duration": 100 }))
        .expect("the comp is added");
    let comp = outcome.data["id"].as_u64().expect("the comp has an id");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the layer" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer, "in_point": 0, "out_point": 10 }))
        .expect("the points are set");
    let error = session
        .execute(
            "fx.layer.time.stretch",
            &json!({ "comp": comp, "layer": layer, "stretch": MAX_TIME_STRETCH + 1.0 }),
        )
        .expect_err("that stretch is too big");
    let message = error.to_string();
    assert!(message.contains("stretch"), "{message}");
    assert!(message.contains(&MAX_TIME_STRETCH.to_string()), "the refusal names the bound: {message}");
}

// A **feather** over `MAX_MASK_FEATHER` is refused.
#[test]
fn a_feather_over_the_limit_is_refused() {
    let mut session = session();
    let layer = a_layer(&mut session);
    let outcome = session
        .execute("fx.mask.add", &json!({ "layer": layer, "vertices": [[0.0, 0.0], [10.0, 10.0]] }))
        .expect("the mask is made");
    let mask = outcome.data["id"].as_u64().expect("the mask has an id");
    let error = session
        .execute(
            "fx.mask.feather",
            &json!({ "layer": layer, "mask": mask, "feather": MAX_MASK_FEATHER + 1.0 }),
        )
        .expect_err("that feather is too wide");
    let message = error.to_string();
    assert!(message.contains("feather"), "{message}");
    assert!(message.contains(&MAX_MASK_FEATHER.to_string()), "the refusal names the bound: {message}");
}

/// An **expansion** over `MAX_MASK_EXPANSION` is refused, either way.
#[test]
fn an_expansion_over_the_limit_is_refused() {
    let mut session = session();
    let layer = a_layer(&mut session);
    let outcome = session
        .execute("fx.mask.add", &json!({ "layer": layer, "vertices": [[0.0, 0.0], [10.0, 10.0]] }))
        .expect("the mask is made");
    let mask = outcome.data["id"].as_u64().expect("the mask has an id");
    let error = session
        .execute(
            "fx.mask.expansion",
            &json!({ "layer": layer, "mask": mask, "expansion": -(MAX_MASK_EXPANSION + 1.0) }),
        )
        .expect_err("that expansion is too big");
    let message = error.to_string();
    assert!(message.contains("expansion"), "{message}");
    assert!(message.contains(&MAX_MASK_EXPANSION.to_string()), "the refusal names the bound: {message}");
}

/// An **opacity** over `MAX_MASK_OPACITY` is refused.
#[test]
fn an_opacity_over_the_limit_is_refused() {
    let mut session = session();
    let layer = a_layer(&mut session);
    let outcome = session
        .execute("fx.mask.add", &json!({ "layer": layer, "vertices": [[0.0, 0.0], [10.0, 10.0]] }))
        .expect("the mask is made");
    let mask = outcome.data["id"].as_u64().expect("the mask has an id");
    let error = session
        .execute(
            "fx.mask.opacity",
            &json!({ "layer": layer, "mask": mask, "opacity": MAX_MASK_OPACITY + 1.0 }),
        )
        .expect_err("that opacity is too big");
    let message = error.to_string();
    assert!(message.contains("opacity"), "{message}");
    assert!(message.contains(&MAX_MASK_OPACITY.to_string()), "the refusal names the bound: {message}");
}

/// A **tangent** over `MAX_TANGENT` is refused.
#[test]
fn a_tangent_over_the_limit_is_refused() {
    let mut session = session();
    let layer = a_layer(&mut session);
    session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "position", "value": { "keys": [] } }))
        .expect("the property is animated");
    session
        .execute(
            "fx.keyframe.set",
            &json!({ "layer": layer, "path": "position", "frame": 0, "value": [0.0, 0.0] }),
        )
        .expect("the keyframe is set");
    let error = session
        .execute(
            "fx.keyframe.tangent",
            &json!({
                "layer": layer,
                "path": "position",
                "frame": 0,
                "out_tangent": [MAX_TANGENT + 1.0, 0.0],
            }),
        )
        .expect_err("that tangent is too long");
    let message = error.to_string();
    assert!(message.contains("tangent"), "{message}");
    assert!(message.contains(&MAX_TANGENT.to_string()), "the refusal names the bound: {message}");
}
