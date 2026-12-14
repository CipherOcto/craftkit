//! The **command** of the maths engine: the source of an equation, laid
//! out through the registry.
//!
//! The battery's own test binary sees **no commands**: the plugin's items
//! are behind its anchor, and the anchor keeps them for a program that
//! links the plugin. So the test names the anchor, and the registry is
//! read from the inventory.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_maths::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the maths battery.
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

/// **The command is there, and it lays the source out.**
#[test]
fn the_command_lays_the_source_out() {
    let mut session = session();
    let outcome = session
        .execute("maths.equation.layout", &json!({ "source": "x^2" }))
        .expect("the source is laid out");
    let layout = outcome.data.as_object().expect("the layout is there");
    assert!(layout["width"].as_f64().unwrap_or(0.0) > 0.0, "the equation is wide: {layout:?}");
    assert_eq!(layout["items"].as_array().map(Vec::len), Some(2), "the source is two boxes");
}

/// **A source the engine does not know is refused, and the refusal says
/// where it is.**
#[test]
fn a_source_the_engine_does_not_know_is_refused() {
    let mut session = session();
    let failure = session
        .execute("maths.equation.layout", &json!({ "source": "\\foo{x}" }))
        .expect_err("the command is refused");
    let message = failure.to_string();
    assert!(message.contains("character"), "the refusal says where it is: {message}");
    assert!(message.contains("maths.equation.layout"), "the refusal names the command: {message}");
}

/// **The size is the tree's own default when the caller does not say.**
#[test]
fn the_size_is_the_default_when_the_caller_does_not_say() {
    let mut session = session();
    let outcome =
        session.execute("maths.equation.layout", &json!({ "source": "x" })).expect("the source is laid out");
    assert_eq!(
        outcome.data["size"],
        json!(craftkit_plugin_maths::DEFAULT_SIZE),
        "the size is the engine's own"
    );
}
