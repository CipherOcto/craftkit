//! The **matte** of a layer.
//!
//! One layer may be the **matte** of another: the matte layer's own
//! content masks the layer that uses it. The matte is a fact of the
//! layer that uses it — the layer holds the matte it has and the mode
//! it is used in — and the layer that is the matte is found from the
//! other side.
//!
//! The **mode** says which part of the matte masks the layer: its
//! alpha, or its luma, or the other way round. There are four, and the
//! mode is found by its name with everything that is not a letter or a
//! digit taken out — the tree's own rule, the one the blending modes
//! use.
//!
//! # What the port found
//!
//! - **The upstream keeps the matte in the layer's own settings** — a
//!   track matte with a layer and a kind — and the kind is one of
//!   four: `Alpha`, `Alpha Inverted`, `Luma`, `Luma Inverted`. Here the
//!   same four, and the tree's own names.
//! - **The upstream falls back on `Alpha` when the mode is not one it
//!   knows.** Here a mode that is not one of the four is **refused**,
//!   and the refusal names the modes there are.
//! - **The upstream has no circle to refuse**: a matte is used as its
//!   **content** and never as a composited layer, so a matte's own
//!   matte is inert and a circle cannot bite. Here the matte is a
//!   chain, and a circle in it is **refused** — before anything is
//!   changed.
//! - **The upstream switches the matte layer's own video off**, so that
//!   the matte is not drawn on its own. The tree draws no layer, so
//!   there is nothing to switch off.
//! - **The upstream's matte is of a layer of the same composition** —
//!   its model cannot say otherwise — and here a matte from another
//!   composition is **refused** by name.
//!
//! # What it does not do
//!
//! - **Nothing is masked**: the tree draws no layer, and the mode says
//!   how a matte is applied, which the tree has no use for yet.
//! - **One layer may be the matte of several layers**, and the tree
//!   says so: the layers that use a matte are **derived**, and nobody
//!   writes them down.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Text};

use crate::blend::key;
use crate::styles::comp_of;

/// The **modes** a matte may be used in.
///
/// The tree's own list, and the tree's own names: the mode says which
/// part of the matte masks the layer.
const MODES: [&str; 4] = ["Alpha", "Alpha Inverted", "Luma", "Luma Inverted"];

/// The **modes** there are, for the refusal that names them.
fn modes() -> String {
    MODES.join(", ")
}

/// The **layer** a node is, if it is one.
fn the_layer<'a>(
    session: &'a craftkit_sdk::Session,
    command: &str,
    node: u64,
) -> Result<&'a Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no node `{node}`"),
        });
    };
    if found.kind != "fx.layer" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a layer", found.kind),
        });
    }
    Ok(found)
}

/// The **matte** of a layer, as the layer holds it: the matte layer
/// and the mode it is used in.
fn matte_of(node: &Node) -> Option<(u64, String)> {
    let matte = node.data.get("matte")?;
    let layer = matte.get("layer")?.as_u64()?;
    let mode = matte.get("mode").and_then(|mode| mode.as_str()).unwrap_or(MODES[0]).to_string();
    Some((layer, mode))
}

/// The **users** of a matte: the layers that use it.
///
/// They are **derived**: they change when a layer's matte changes, and
/// nobody writes them down.
fn users_of(document: &Document, matte: u64) -> Vec<u64> {
    document
        .walk()
        .filter(|node| node.kind == "fx.layer")
        .filter(|node| matte_of(node).map(|(layer, _)| layer) == Some(matte))
        .map(|node| node.id)
        .collect()
}

/// The **chain** of mattes above a layer, nearest first.
///
/// The chain is **derived** too: it changes when a layer's matte
/// changes. A chain that holds a circle does not end, and the walk
/// stops at the layer it has already seen.
fn chain_of(document: &Document, layer: u64) -> Vec<u64> {
    let mut chain = Vec::new();
    let mut current = layer;
    while let Some(node) = document.node(current) {
        let Some((matte, _)) = matte_of(node) else { break };
        if chain.contains(&matte) {
            break;
        }
        chain.push(matte);
        current = matte;
    }
    chain
}

/// Whether using a matte would make a **circle**.
///
/// A circle is made when the layer is already **under** the matte: the
/// chain above the matte reaches the layer, and making the matte the
/// layer's own would close it.
fn would_cycle(document: &Document, layer: u64, matte: u64) -> bool {
    if layer == matte {
        return true;
    }
    chain_of(document, matte).contains(&layer)
}

commands! {
    /// Put a **matte** on a layer.
    ///
    /// The matte is a layer of the **same composition**, and a layer
    /// may not be its own matte.
    ///
    /// The mode is one of four — `Alpha`, `Alpha Inverted`, `Luma` or
    /// `Luma Inverted` — and without it the matte is an `Alpha`. A mode
    /// that is not one of them is **refused** by name.
    ///
    /// A matte that would make a **circle** is refused, and nothing is
    /// changed.
    fx.layer.matte {
        area: "fx",
        layer: "fx",
        icon: "mask",
        mutates,
        undoable,
        params: {
            /// The layer the matte goes on.
            layer: NodeRef,
            /// The layer that is the matte.
            matte: NodeRef,
            /// The mode the matte is used in. Without it, `Alpha`.
            mode: Option<Text>,
        },
        run: {
            let id = "fx.layer.matte".to_string();
            let layer = self.layer.0;
            let matte = self.matte.0;
            the_layer(session, &id, layer)?;
            the_layer(session, &id, matte)?;
            if layer == matte {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the layer `{layer}` cannot be its own matte"),
                });
            }
            // The matte is of a layer of the **same composition**: the
            // stack of a composition is the stack of its layers.
            let Some(comp) = comp_of(session, layer) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the layer `{layer}` is in no composition"),
                });
            };
            if comp_of(session, matte) != Some(comp) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the matte `{matte}` is not in the composition `{comp}`"),
                });
            }
            let mode = match self.mode.clone() {
                Some(mode) => {
                    let wanted = mode.0.trim().to_string();
                    match MODES.iter().find(|known| key(known) == key(&wanted)).copied() {
                        Some(mode) => mode.to_string(),
                        None => {
                            return Err(EngineError::Failed {
                                id,
                                message: format!(
                                    "there is no mode `{wanted}`: the modes are {}",
                                    modes()
                                ),
                            });
                        }
                    }
                }
                None => MODES[0].to_string(),
            };
            if would_cycle(session.document(), layer, matte) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "making the layer `{matte}` the matte of the layer `{layer}` would make a circle"
                    ),
                });
            }
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no layer `{layer}`"),
                });
            };
            node.data["matte"] = serde_json::json!({ "layer": matte, "mode": mode });
            Ok(Outcome::changed(format!("the layer `{matte}` is the matte of the layer `{layer}`"))
                .with_data(serde_json::json!({ "layer": layer, "matte": matte, "mode": mode })))

        }
    }

    /// Read the **matte** of a layer.
    ///
    /// The matte is named **both ways**: the layer that uses it says
    /// which layer it is and in what mode, and the layer that **is** the
    /// matte says which layers use it. The layers that use a matte are
    /// **derived**, and nobody writes them down.
    ///
    /// A layer with no matte has **no** matte: that is not a mode, and
    /// it is not a zero.
    fx.layer.matte.get {
        area: "fx",
        layer: "fx",
        icon: "list",
        params: {
            /// The layer the matte is read from.
            layer: NodeRef,
        },
        run: {
            let id = "fx.layer.matte.get".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let matte = matte_of(node);
            let used_by = users_of(session.document(), layer);
            Ok(Outcome::new(format!("the matte of the layer `{layer}`"))
                .with_data(serde_json::json!({
                    "layer": layer,
                    "matte": matte.as_ref().map(|(layer, _)| *layer),
                    "mode": matte.as_ref().map(|(_, mode)| mode.clone()),
                    "used_by": used_by,
                })))

        }
    }

    /// Take the **matte** away from a layer.
    ///
    /// A layer with no matte is a layer with no matte, and that is the
    /// tree's own: the absence is the absence, and not a mode named
    /// `None`.
    fx.layer.matte.delete {
        area: "fx",
        layer: "fx",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The layer the matte is taken away from.
            layer: NodeRef,
        },
        run: {
            let id = "fx.layer.matte.delete".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let had = matte_of(node).map(|(layer, mode)| serde_json::json!({ "layer": layer, "mode": mode }));
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no layer `{layer}`"),
                });
            };
            node.data["matte"] = serde_json::Value::Null;
            Ok(Outcome::changed(format!("the layer `{layer}` has no matte"))
                .with_data(serde_json::json!({ "layer": layer, "matte": had })))

        }
    }
}
