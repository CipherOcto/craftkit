//! The **state a plug-in keeps for itself**.
//!
//! A plug-in's own state is kept in the composition, keyed by the
//! plug-in, and a plug-in that is not linked in is refused by name.

use craftkit_sdk::serde_json::{self, json};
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
///
/// It is a session over the **ecosystem**, and not a session made by
/// hand, because a session made by hand knows the core layer and
/// nothing else — and a plug-in that is not linked in is refused.
fn session() -> Session {
    ecosystem().session()
}

/// A **composition**, and its id.
fn comp(session: &mut Session) -> u64 {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 1920, "height": 1080, "duration": 60 }))
        .expect("the composition is added");
    outcome.data["id"].as_u64().expect("the composition has an id")
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: serde_json::Value) -> String {
    let failure = session.execute(command, &params).expect_err("the command is refused");
    failure.to_string()
}

/// A plug-in's state is **kept** in a composition, and it is read back.
#[test]
fn a_plug_in_state_is_kept_and_read_back() {
    let mut session = session();
    let comp = comp(&mut session);
    session
        .execute(
            "fx.plugin.state",
            &json!({ "comp": comp, "plugin": "fx", "state": { "last": 3, "mode": "fast" } }),
        )
        .expect("the state is kept");
    let outcome = session
        .execute("fx.plugin.state.get", &json!({ "comp": comp, "plugin": "fx" }))
        .expect("the state is read");
    assert_eq!(outcome.data["state"]["plugin"], json!("fx"), "the plug-in is named");
    assert_eq!(outcome.data["state"]["state"]["last"], json!(3), "the state comes back as it went in");
    assert_eq!(outcome.data["state"]["state"]["mode"], json!("fast"), "and all of it");
    assert_eq!(outcome.data["plugins"], json!(["fx"]), "the plug-in has a state");
}

/// The state is kept in **one** composition and not in another.
#[test]
fn the_state_is_kept_in_one_composition_and_not_in_another() {
    let mut session = session();
    let one = comp(&mut session);
    let two = comp(&mut session);
    session
        .execute("fx.plugin.state", &json!({ "comp": one, "plugin": "fx", "state": { "a": 1 } }))
        .expect("the state is kept");
    let outcome = session
        .execute("fx.plugin.state.get", &json!({ "comp": two, "plugin": "fx" }))
        .expect("the state is read");
    assert_eq!(outcome.data["state"]["state"], json!(null), "the other composition has none");
    assert_eq!(outcome.data["plugins"], json!([]), "and no plug-in has a state in it");
}

/// A plug-in that is **not linked in** is refused by name.
#[test]
fn a_plug_in_that_is_not_linked_in_is_refused() {
    let mut session = session();
    let comp = comp(&mut session);
    let message = error(
        &mut session,
        "fx.plugin.state",
        json!({ "comp": comp, "plugin": "nosuchplug", "state": { "a": 1 } }),
    );
    assert!(message.contains("not linked in"), "the error says why: {message}");
    assert!(message.contains("nosuchplug"), "and names the plug-in: {message}");
}

/// The state of a plug-in is a **group** of facts.
#[test]
fn a_state_that_is_not_a_group_is_refused() {
    let mut session = session();
    let comp = comp(&mut session);
    let message = error(&mut session, "fx.plugin.state", json!({ "comp": comp, "plugin": "fx", "state": 5 }));
    assert!(message.contains("group of facts"), "the error says what a state is: {message}");
}

/// A state with **too many facts** is refused.
#[test]
fn a_state_with_too_many_facts_is_refused() {
    let mut session = session();
    let comp = comp(&mut session);
    let mut state = serde_json::Map::new();
    for index in 0..1_025 {
        state.insert(format!("fact{index}"), json!(index));
    }
    let message = error(
        &mut session,
        "fx.plugin.state",
        json!({ "comp": comp, "plugin": "fx", "state": serde_json::Value::Object(state) }),
    );
    assert!(message.contains("at most 1024 facts"), "the error names the bound: {message}");
}

/// A **new** state replaces the old one.
#[test]
fn a_new_state_replaces_the_old_one() {
    let mut session = session();
    let comp = comp(&mut session);
    session
        .execute("fx.plugin.state", &json!({ "comp": comp, "plugin": "fx", "state": { "a": 1 } }))
        .expect("the state is kept");
    session
        .execute("fx.plugin.state", &json!({ "comp": comp, "plugin": "fx", "state": { "b": 2 } }))
        .expect("the state is kept again");
    let outcome = session
        .execute("fx.plugin.state.get", &json!({ "comp": comp, "plugin": "fx" }))
        .expect("the state is read");
    assert_eq!(outcome.data["state"]["state"], json!({ "b": 2 }), "the new state is the state");
    assert_eq!(outcome.data["plugins"], json!(["fx"]), "and the plug-in has one state");
}

/// A state may be **taken away**, and where it was there is nothing.
#[test]
fn a_state_may_be_taken_away() {
    let mut session = session();
    let comp = comp(&mut session);
    session
        .execute("fx.plugin.state", &json!({ "comp": comp, "plugin": "fx", "state": { "a": 1 } }))
        .expect("the state is kept");
    session
        .execute("fx.plugin.state.clear", &json!({ "comp": comp, "plugin": "fx" }))
        .expect("the state is taken away");
    let outcome = session
        .execute("fx.plugin.state.get", &json!({ "comp": comp, "plugin": "fx" }))
        .expect("the state is read");
    assert_eq!(outcome.data["state"]["state"], json!(null), "the state is gone");
    assert_eq!(outcome.data["plugins"], json!([]), "and no plug-in has a state");
}

/// A plug-in with **no state** has none, and not an empty group.
#[test]
fn a_plug_in_with_no_state_has_none() {
    let mut session = session();
    let comp = comp(&mut session);
    let outcome = session
        .execute("fx.plugin.state.get", &json!({ "comp": comp, "plugin": "fx" }))
        .expect("the state is read");
    assert_eq!(outcome.data["state"]["state"], json!(null), "there is no state");
    let state = outcome.data["state"]["state"].as_object();
    assert!(state.is_none(), "and it is not an empty group");
}

/// A state kept in a node that is **not a composition** is refused.
#[test]
fn a_state_in_something_that_is_not_a_composition_is_refused() {
    let mut session = session();
    let comp = comp(&mut session);
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the layer" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    let message =
        error(&mut session, "fx.plugin.state", json!({ "comp": layer, "plugin": "fx", "state": { "a": 1 } }));
    assert!(message.contains("not a composition"), "the error says what it is: {message}");
}
