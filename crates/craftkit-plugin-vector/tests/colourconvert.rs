//! The **colour of a path** converted between colour spaces: the converted
//! colour is the colour of the source under the target space, and a space
//! the tree does not know is refused by name.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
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

/// The **channel** of a colour, from an answer.
fn channel(colour: &craftkit_sdk::serde_json::Value, at: usize) -> f64 {
    colour
        .as_array()
        .and_then(|channels| channels.get(at))
        .and_then(|channel| channel.as_f64())
        .expect("the colour has three channels")
}

/// The **converted colour** is the colour of the source under the target
/// space.
#[test]
fn the_converted_colour_is_the_colour_of_the_source_under_the_target_space() {
    let mut session = session();
    let outcome = session
        .execute(
            "vector.colour.convert",
            &json!({ "colour": "#808080", "from": "srgb", "to": "linear-srgb" }),
        )
        .expect("the colour is converted");
    assert_eq!(outcome.data["from"], json!("srgb"), "the source space is reported");
    assert_eq!(outcome.data["space"], json!("linear-srgb"), "the target space is reported");
    let colour = &outcome.data["colour"];
    // The sRGB transfer function of 128/255 is about 0.21586.
    for at in 0..3 {
        let value = channel(colour, at);
        assert!((value - 0.2158605).abs() < 1e-3, "channel {at} is the linear sRGB value: {value}");
    }
    let outcome = session
        .execute(
            "vector.colour.convert",
            &json!({ "colour": "#373737", "from": "linear-srgb", "to": "srgb" }),
        )
        .expect("the colour is converted back");
    let colour = &outcome.data["colour"];
    for at in 0..3 {
        let value = channel(colour, at);
        assert!((value - 0.5019608).abs() < 2e-3, "channel {at} is the sRGB value: {value}");
    }
    let outcome = session
        .execute("vector.colour.convert", &json!({ "colour": "#ffffff", "from": "srgb", "to": "display-p3" }))
        .expect("white is converted");
    let colour = &outcome.data["colour"];
    for at in 0..3 {
        assert!((channel(colour, at) - 1.0).abs() < 1e-6, "white is white in the target space");
    }
    let outcome = session
        .execute(
            "vector.colour.convert",
            &json!({ "colour": "#000000", "from": "srgb", "to": "linear-srgb" }),
        )
        .expect("black is converted");
    let colour = &outcome.data["colour"];
    for at in 0..3 {
        assert!(channel(colour, at).abs() < 1e-9, "black is black in the target space");
    }
}

/// A **space the tree does not know** is refused by name, and so is a colour
/// that is not a colour and one outside the space it is put into.
#[test]
fn a_space_the_tree_does_not_know_is_refused_by_name() {
    let mut session = session();
    let refused = session
        .execute("vector.colour.convert", &json!({ "colour": "#ff0000", "from": "srgb", "to": "cmyk" }))
        .expect_err("a target space the tree does not know is refused");
    assert!(refused.to_string().contains("is not a space of colour"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("cmyk"), "the refusal names the space: {refused}");
    let refused = session
        .execute("vector.colour.convert", &json!({ "colour": "#ff0000", "from": "lab", "to": "srgb" }))
        .expect_err("a source space the tree does not know is refused");
    assert!(refused.to_string().contains("is not a space of colour"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("lab"), "the refusal names the space: {refused}");
    let refused = session
        .execute("vector.colour.convert", &json!({ "colour": "red", "from": "srgb", "to": "linear-srgb" }))
        .expect_err("a colour that is not a colour is refused");
    assert!(refused.to_string().contains("is not a colour"), "the refusal says: {refused}");
    let refused = session
        .execute("vector.colour.convert", &json!({ "colour": "#ff0000", "from": "display-p3", "to": "srgb" }))
        .expect_err("a colour outside the target space is refused");
    assert!(refused.to_string().contains("outside the space"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("srgb"), "and names the space: {refused}");
}
