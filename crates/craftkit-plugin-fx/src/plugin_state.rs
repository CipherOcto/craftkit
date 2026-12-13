//! The **state a plug-in keeps for itself**.
//!
//! A plug-in may keep facts of its own — the last thing it was doing,
//! the settings it was given, the cache it built — and those facts
//! belong to the **composition** the plug-in was working in, and to
//! nothing else. Two compositions are two places for them to be, and a
//! plug-in that is not linked in has no state anywhere.
//!
//! # Who a plug-in is
//!
//! The tree has no other name for a plug-in: a plug-in is **the layer
//! it contributes**, and the session knows the layers of the plug-ins
//! that are linked in. So the state of a plug-in is keyed by that
//! layer's id — `fx`, `film`, `cad` — and a plug-in that the session
//! does not know is **refused by name**.
//!
//! # What the state is
//!
//! The state is a **group** of facts: an object, and not a number and
//! not a string. The tree does not read it — the plug-in's own shape is
//! the plug-in's own business — and the tree **keeps** it: the group
//! that goes in is the group that comes out.
//!
//! And a plug-in has **one** state in a composition: a new state
//! **replaces** the old one, and a state that is taken away is taken
//! away and not left as an empty group.
//!
//! # The bounds
//!
//! - The state may hold at most **a thousand and twenty-four** facts:
//!   the upstream's own bound on the parameters of a plug-in.
//! - The state, written out, may be at most **sixteen mebibytes**: the
//!   tree's own bound for a state, and it is **refused** above it and
//!   not cut down to it.
//!
//! # What the port found
//!
//! - **The upstream has no store of plug-in state.** What a plug-in
//!   keeps is the **properties of its own effect instance** on a layer,
//!   and there is no namespace of its own. Here the state is a group
//!   of the plug-in's own, keyed by the plug-in, and it is kept in the
//!   composition.
//! - **The upstream keeps the state of a plug-in that is not loaded** —
//!   the effect and its properties stay in the project and the renderer
//!   skips them — and the tree **refuses** it at the door: a plug-in
//!   that is not linked in has no state to keep.
//! - **The upstream's plug-in is named by a reverse-domain id** and the
//!   tree's is named by its **layer**, because the layer is the only
//!   name the tree has for a plug-in.
//! - **The upstream's hidden text is at most sixty-four mebibytes**;
//!   the tree's state is at most the tree's own sixteen, and is
//!   **refused** above it.
//!
//! # What it does not do
//!
//! - **The state is not read.** The tree keeps it and hands it back.
//! - **There is no state between two frames**: the upstream's plug-in
//!   pools a native instance by a key, and the tree has no plug-in to
//!   pool.
//! - **There is no plug-in library and no loading**: the tree's
//!   plug-ins are linked in when the program is built.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Session, Text};

/// The **most** facts a plug-in's state may hold.
const MAX_PLUGIN_KEYS: usize = 1_024;

/// The **most** a plug-in's state may be, in bytes.
const MAX_PLUGIN_STATE_BYTES: usize = 16 * 1024 * 1024;

/// The **composition** a node is, if it is one.
fn the_comp<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no composition `{node}`"),
        });
    };
    if found.kind != "fx.comp" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a composition", found.kind),
        });
    }
    Ok(found)
}

/// The **plug-in** a name says, if it is linked in.
///
/// A plug-in is **the layer it contributes**, and the session knows
/// the layers of the plug-ins that are linked in. A name that is not
/// one of them is a plug-in that is not linked in, and it is refused
/// by name.
fn the_plugin(session: &Session, command: &str, name: &str) -> Result<String, EngineError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: "a plug-in has a name".to_string(),
        });
    }
    if session.layers().get(trimmed).is_none() {
        let linked = session.layers().ids().join(", ");
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the plug-in `{trimmed}` is not linked in: the plug-ins that are are {linked}"),
        });
    }
    Ok(trimmed.to_string())
}

/// The **size** of a value in bytes: the length of it, counted
/// without writing it out.
///
/// The size is bounded by the size of the value that is already in
/// memory, so the count cannot run away.
fn size_of(value: &Json) -> usize {
    match value {
        Json::Null => 4,
        Json::Bool(_) => 5,
        Json::Number(number) => number.to_string().len(),
        Json::String(text) => text.len() + 2,
        Json::Array(items) => items.iter().map(size_of).sum::<usize>() + 2,
        Json::Object(entries) => {
            entries.iter().map(|(key, value)| key.len() + size_of(value) + 4).sum::<usize>() + 2
        }
    }
}

/// The **state** a composition keeps, and the plug-ins that have one.
fn states_of(node: &craftkit_sdk::Node) -> Vec<(String, Json)> {
    let Some(states) = node.data.get("plugin_state").and_then(|states| states.as_object()) else {
        return Vec::new();
    };
    let mut found: Vec<(String, Json)> =
        states.iter().map(|(plugin, state)| (plugin.clone(), state.clone())).collect();
    found.sort_by(|one, other| one.0.cmp(&other.0));
    found
}

commands! {
    /// **Keep** a plug-in's own state in a composition.
    ///
    /// The **plug-in** is named by the layer it contributes — `fx`,
    /// `film`, `cad` — and a plug-in that is not linked in is
    /// **refused by name**.
    ///
    /// The **state** is a **group** of facts, and the tree keeps it as
    /// it is given: the group that goes in is the group that comes
    /// out. A plug-in has **one** state in a composition, and a new
    /// one replaces it.
    ///
    /// The state may hold at most a thousand and twenty-four facts,
    /// and it may be at most sixteen mebibytes: above either bound it
    /// is **refused**.
    fx.plugin.state {
        area: "fx",
        layer: "fx",
        icon: "save",
        mutates,
        undoable,
        params: {
            /// The composition that keeps the state.
            comp: NodeRef,
            /// The plug-in the state belongs to.
            plugin: Text,
            /// The state: a group of facts.
            state: Json,
        },
        run: {
            let id = "fx.plugin.state".to_string();
            let comp = self.comp.0;
            the_comp(session, &id, comp)?;
            let plugin = the_plugin(session, &id, &self.plugin.0)?;
            let state = self.state.clone();
            // The **state** is a group of facts.
            let Some(entries) = state.as_object() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the state of a plug-in is a group of facts".to_string(),
                });
            };
            if entries.len() > MAX_PLUGIN_KEYS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the state of a plug-in holds at most {MAX_PLUGIN_KEYS} facts, and this one holds {}",
                        entries.len()
                    ),
                });
            }
            let size = size_of(&state);
            if size > MAX_PLUGIN_STATE_BYTES {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the state of a plug-in is at most {MAX_PLUGIN_STATE_BYTES} bytes, and this one is {size}"
                    ),
                });
            }
            // The **state** goes into the composition, beside the states
            // that are already there.
            let mut states = session
                .document()
                .node(comp)
                .and_then(|node| node.data.get("plugin_state").cloned())
                .unwrap_or_else(|| json!({}));
            if !states.is_object() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the states of the composition `{comp}` are not a group"),
                });
            }
            states[&plugin] = state.clone();
            let Some(node) = session.document_mut()?.node_mut(comp) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no composition `{comp}`"),
                });
            };
            node.data["plugin_state"] = states;
            Ok(Outcome::changed(format!("the state of the plug-in `{plugin}` is kept in `{comp}`"))
                .with_data(json!({ "comp": comp, "plugin": plugin, "state": state })))

        }
    }

    /// **Read** the state a plug-in keeps in a composition.
    ///
    /// The answer holds the state of the plug-in that is named, and
    /// the **plug-ins** that have a state in the composition. A plug-in
    /// that has no state has **none**: the answer says so and does not
    /// say an empty group, because an absent value and a value of
    /// nothing are different things.
    fx.plugin.state.get {
        area: "fx",
        layer: "fx",
        icon: "list",
        params: {
            /// The composition the state is read from.
            comp: NodeRef,
            /// The plug-in whose state is read.
            plugin: Option<Text>,
        },
        run: {
            let id = "fx.plugin.state.get".to_string();
            let comp = self.comp.0;
            let node = the_comp(session, &id, comp)?;
            let states = states_of(node);
            let plugins: Vec<String> = states.iter().map(|(plugin, _)| plugin.clone()).collect();
            let one = match &self.plugin {
                Some(plugin) => {
                    let plugin = the_plugin(session, &id, &plugin.0)?;
                    let state = states
                        .iter()
                        .find(|(other, _)| *other == plugin)
                        .map(|(_, state)| state.clone())
                        .unwrap_or(Json::Null);
                    Some(json!({ "plugin": plugin, "state": state }))
                }
                None => None,
            };
            Ok(Outcome::new(format!("{} plug-in state(s) in `{comp}`", states.len())).with_data(json!({
                "comp": comp,
                "plugins": plugins,
                "state": one,
            })))

        }
    }

    /// **Take** a plug-in's state away from a composition.
    ///
    /// The state goes, and where it was there is **nothing** — and not
    /// an empty group.
    fx.plugin.state.clear {
        area: "fx",
        layer: "fx",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The composition the state is taken away from.
            comp: NodeRef,
            /// The plug-in whose state is taken away.
            plugin: Text,
        },
        run: {
            let id = "fx.plugin.state.clear".to_string();
            let comp = self.comp.0;
            the_comp(session, &id, comp)?;
            let plugin = the_plugin(session, &id, &self.plugin.0)?;
            let mut states = session
                .document()
                .node(comp)
                .and_then(|node| node.data.get("plugin_state").cloned())
                .unwrap_or_else(|| json!({}));
            let had = states.get(&plugin).is_some();
            if let Json::Object(entries) = &mut states {
                entries.remove(&plugin);
            }
            let Some(node) = session.document_mut()?.node_mut(comp) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no composition `{comp}`"),
                });
            };
            if let Json::Object(entries) = &mut states {
                if entries.is_empty() {
                    node.data["plugin_state"] = Json::Null;
                } else {
                    node.data["plugin_state"] = states.clone();
                }
            }
            Ok(Outcome::changed(format!("the state of the plug-in `{plugin}` is taken away from `{comp}`"))
                .with_data(json!({ "comp": comp, "plugin": plugin, "was": had })))

        }
    }
}
