//! The **effects** of a layer.
//!
//! An effect is a named set of **parameters** that a layer may carry:
//! a blur with a radius, a glow with a radius and an intensity. The
//! tree's effect is a `EffectSpec` — an id, a name, a category and its
//! typed parameters — and an **instance** of one on a layer is a
//! property group, so that every parameter is animatable and
//! addressable like any other property.
//!
//! Here the **catalogue** is the kit's own and it is small: this tree
//! has no renderer, and a catalogue of effects that nothing draws
//! would be a list of names. What the catalogue holds is what an
//! effect **is** — the parameters it takes, their kinds, their bounds
//! and their defaults — and it lives in the module `catalog`, which
//! holds it and the gate that reads it.
//!
//! And an instance is made by **a command**: `fx.effect.add` puts one
//! on a layer, `fx.effect.remove` takes one away, and
//! `fx.effect.catalog` says what there is to put on. A group under
//! `effects` that no command made is not an effect, and `fx.prop.set`
//! refuses to make one.
//!
//! # What the port found
//!
//! - **The tree's instance has a uid and v2's has its order.** The
//!   tree's instance is a property group with a uid of its own, so
//!   moving it in the stack does not move anything that addresses it.
//!   Here the instance is addressed by its **number** in the stack —
//!   `effects/#2/radius` — because that is the way the property paths
//!   address it, and so a move in the stack is a move of what the
//!   paths say. The tree's reorder of the stack is not here yet, and
//!   when it comes it will say what it does to the paths.
//! - **The tree's catalogue is hundreds of effects and v2's is a
//!   dozen.** The tree renders them, and this tree does not render
//!   anything: the `fx.layer` kind says so in its own words ("a layer
//!   is not drawn"). So what is ported is the **shape** of an effect —
//!   an id, a name, a category, typed parameters with defaults — and a
//!   small catalogue that shows the shape and is obeyed by the writes
//!   into it (the module `catalog`).
//!
//! # What it does not do
//!
//! - **The tree's bypass of one instance is not here.** The tree may
//!   switch one effect off and leave its values in place. Here the
//!   layer's own `effects` switch says whether the effects run at all
//!   (the module `switches`), and one instance has no switch of its
//!   own.
//! - **The tree's reorder, duplicate and reset are not here.** They
//!   are commands on an instance, and they come when the instance is
//!   worth having.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome, Text};

use crate::catalog::{names, spec_of};

commands! {
    /// **Switch** one effect of a layer off or on.
    ///
    /// The tree's `effect.toggle`: the values of the effect stay where they
    /// are, and only the switch changes. When no value is given the
    /// switch is **toggled** — the tree's own rule.
    fx.effect.toggle {
        area: "fx",
        layer: "fx",
        icon: "power",
        mutates,
        undoable,
        params: {
            /// The layer the effect is on.
            layer: NodeRef,
            /// Which effect it is, counting from one.
            effect: Number,
            /// Whether it runs. Without it the switch is toggled.
            on: Option<Bool>,
        },
        run: {
            let id = "fx.effect.toggle".to_string();
            let layer = self.layer.0;
            let Some(node) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{layer}`"),
                });
            };
            if node.kind != "fx.layer" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{layer}` is a `{}` and not a layer", node.kind),
                });
            }
            let index = self.effect.0;
            if !index.is_finite() || index < 1.0 || index.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("an effect is counted from one: {index} is not one"),
                });
            }
            let index = index as usize;
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut effects = match props.get("effects") {
                Some(effects) if effects.is_array() => effects.as_array().cloned().unwrap_or_default(),
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the effects of the layer `{layer}` are not a list"),
                    });
                }
                None => Vec::new(),
            };
            if index > effects.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no effect number {index} on the layer `{layer}`"),
                });
            }
            let was = effects[index - 1].get("enabled").and_then(|enabled| enabled.as_bool()).unwrap_or(true);
            let now = self.on.map(|on| on.0).unwrap_or(!was);
            effects[index - 1]["enabled"] = serde_json::json!(now);
            props["effects"] = serde_json::json!(effects);
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!(
                "the effect number {index} of the layer `{layer}` is now {}",
                if now { "on" } else { "off" }
            ))
            .with_data(serde_json::json!({
                "layer": layer,
                "effect": index,
                "enabled": now,
            })))

        }
    }

    /// Put the parameters of an effect back to their **defaults**.
    ///
    /// The tree's `effect.reset`. An effect whose parameters carry
    /// **keyframes** may not be reset: the tree keys the value at the
    /// current time and keeps the keys, and this tree has no current time
    /// in a command — so a reset here would lose them, and a reset that
    /// loses something is refused.
    fx.effect.reset {
        area: "fx",
        layer: "fx",
        icon: "undo",
        mutates,
        undoable,
        params: {
            /// The layer the effect is on.
            layer: NodeRef,
            /// Which effect it is, counting from one.
            effect: Number,
        },
        run: {
            let id = "fx.effect.reset".to_string();
            let layer = self.layer.0;
            let Some(node) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{layer}`"),
                });
            };
            if node.kind != "fx.layer" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{layer}` is a `{}` and not a layer", node.kind),
                });
            }
            let index = self.effect.0;
            if !index.is_finite() || index < 1.0 || index.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("an effect is counted from one: {index} is not one"),
                });
            }
            let index = index as usize;
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut effects = match props.get("effects") {
                Some(effects) if effects.is_array() => effects.as_array().cloned().unwrap_or_default(),
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the effects of the layer `{layer}` are not a list"),
                    });
                }
                None => Vec::new(),
            };
            if index > effects.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no effect number {index} on the layer `{layer}`"),
                });
            }
            let Some(spec) =
                spec_of(effects[index - 1].get("effect").and_then(|effect| effect.as_str()).unwrap_or(""))
            else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the effect number {index} is not one this tree has"),
                });
            };
            for (name, value) in parameters_of(&effects[index - 1]) {
                if value.get("keys").is_some() {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the parameter `{name}` of the effect number {index} has keyframes, and a reset would lose them"
                        ),
                    });
                }
            }
            for param in spec.params {
                effects[index - 1][param.id] = param.kind.default_value();
            }
            props["effects"] = serde_json::json!(effects);
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the effect number {index} of the layer `{layer}` is reset"))
                .with_data(serde_json::json!({ "layer": layer, "effect": index, "effect_id": spec.id })))

        }
    }

    /// **Copy** an effect of a layer.
    ///
    /// The copy goes **right after** the one it is a copy of, and it holds
    /// the same values: the tree's `effect.duplicate`.
    fx.effect.duplicate {
        area: "fx",
        layer: "fx",
        icon: "copy",
        mutates,
        undoable,
        params: {
            /// The layer the effect is on.
            layer: NodeRef,
            /// Which effect it is, counting from one.
            effect: Number,
        },
        run: {
            let id = "fx.effect.duplicate".to_string();
            let layer = self.layer.0;
            let Some(node) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{layer}`"),
                });
            };
            if node.kind != "fx.layer" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{layer}` is a `{}` and not a layer", node.kind),
                });
            }
            let index = self.effect.0;
            if !index.is_finite() || index < 1.0 || index.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("an effect is counted from one: {index} is not one"),
                });
            }
            let index = index as usize;
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut effects = match props.get("effects") {
                Some(effects) if effects.is_array() => effects.as_array().cloned().unwrap_or_default(),
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the effects of the layer `{layer}` are not a list"),
                    });
                }
                None => Vec::new(),
            };
            if index > effects.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no effect number {index} on the layer `{layer}`"),
                });
            }
            let copy = effects[index - 1].clone();
            effects.insert(index, copy);
            let now = index + 1;
            props["effects"] = serde_json::json!(effects);
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the effect number {index} of the layer `{layer}` is copied"))
                .with_data(serde_json::json!({ "layer": layer, "effect": index, "copy": now })))

        }
    }

    /// **Move** an effect to another place in the stack of a layer.
    ///
    /// The tree's `effect.reorder`. The effect is addressed by its
    /// **number**, so a move changes what a path says — and the answer
    /// says which number the effect is now, so a caller knows.
    fx.effect.reorder {
        area: "fx",
        layer: "fx",
        icon: "arrow",
        mutates,
        undoable,
        params: {
            /// The layer the effect is on.
            layer: NodeRef,
            /// Which effect it is, counting from one.
            effect: Number,
            /// Which place it goes to, counting from one.
            to: Number,
        },
        run: {
            let id = "fx.effect.reorder".to_string();
            let layer = self.layer.0;
            let Some(node) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{layer}`"),
                });
            };
            if node.kind != "fx.layer" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{layer}` is a `{}` and not a layer", node.kind),
                });
            }
            let index = self.effect.0;
            if !index.is_finite() || index < 1.0 || index.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("an effect is counted from one: {index} is not one"),
                });
            }
            let index = index as usize;
            let to = self.to.0;
            if !to.is_finite() || to < 1.0 || to.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a place is counted from one: {to} is not one"),
                });
            }
            let to = to as usize;
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut effects = match props.get("effects") {
                Some(effects) if effects.is_array() => effects.as_array().cloned().unwrap_or_default(),
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the effects of the layer `{layer}` are not a list"),
                    });
                }
                None => Vec::new(),
            };
            if index > effects.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no effect number {index} on the layer `{layer}`"),
                });
            }
            if to > effects.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "there are {} effects on the layer `{layer}` and the {to} is not one of them",
                        effects.len()
                    ),
                });
            }
            if to == index {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the effect number {index} is already the {to}"),
                });
            }
            let moved = effects.remove(index - 1);
            let name = moved.get("effect").and_then(|effect| effect.as_str()).unwrap_or("").to_string();
            effects.insert(to - 1, moved);
            props["effects"] = serde_json::json!(effects);
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the effect number {index} of the layer `{layer}` is now the {to}"))
                .with_data(serde_json::json!({
                    "layer": layer,
                    "effect": index,
                    "to": to,
                    "name": name,
                })))

        }
    }

    /// Put an **effect** on a layer.
    ///
    /// The instance holds the parameters of the effect at their defaults,
    /// and it is a group in the layer's property tree, so that every
    /// parameter is addressable like any other property.
    fx.effect.add {
        area: "fx",
        layer: "fx",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The layer the effect goes on.
            layer: NodeRef,
            /// Which effect it is: `blur`, `chroma_key`, `contrast`, `glow`,
            /// `hue_sat`, `levels`, `noise`, `pixelate`, `posterize`, `rotate`,
            /// `sepia` or `wave`.
            effect: Text,
        },
        run: {
            let id = "fx.effect.add".to_string();
            let layer = self.layer.0;
            let wanted = self.effect.0.clone();
            let Some(node) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{layer}`"),
                });
            };
            if node.kind != "fx.layer" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{layer}` is a `{}` and not a layer", node.kind),
                });
            }
            let Some(spec) = spec_of(&wanted) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no effect `{}`: the effects are {}", wanted.trim(), names()),
                });
            };
            // The **instance**: the effect's own name, its own switch and
            // its parameters at their defaults.
            let mut instance = serde_json::json!({ "effect": spec.id, "enabled": true });
            for param in spec.params {
                instance[param.id] = param.kind.default_value();
            }
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            if !props.is_object() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the properties of the layer `{layer}` are not a group"),
                });
            }
            let mut effects = match props.get("effects") {
                Some(effects) if effects.is_array() => effects.as_array().cloned().unwrap_or_default(),
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the effects of the layer `{layer}` are not a list"),
                    });
                }
                None => Vec::new(),
            };
            effects.push(instance.clone());
            let index = effects.len();
            props["effects"] = serde_json::json!(effects);
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the effect `{}` is added to the layer `{layer}`", spec.id)).with_data(
                serde_json::json!({
                    "layer": layer,
                    "effect": spec.id,
                    "index": index,
                    "instance": instance,
                }),
            ))

        }
    }

    /// Take an **effect** away from a layer.
    ///
    /// The effect is named by its **number** in the stack, counting from
    /// one, because that is how the property paths address it.
    fx.effect.remove {
        area: "fx",
        layer: "fx",
        icon: "trash",
        mutates,
        undoable,
        params: {
            /// The layer the effect is on.
            layer: NodeRef,
            /// Which effect it is, counting from one.
            index: Number,
        },
        run: {
            let id = "fx.effect.remove".to_string();
            let layer = self.layer.0;
            let Some(node) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{layer}`"),
                });
            };
            if node.kind != "fx.layer" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{layer}` is a `{}` and not a layer", node.kind),
                });
            }
            let index = self.index.0;
            if !index.is_finite() || index < 1.0 || index.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("an effect is counted from one: {index} is not one"),
                });
            }
            let index = index as usize;
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut effects = match props.get("effects") {
                Some(effects) if effects.is_array() => effects.as_array().cloned().unwrap_or_default(),
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the effects of the layer `{layer}` are not a list"),
                    });
                }
                None => Vec::new(),
            };
            if index > effects.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no effect number {index} on the layer `{layer}`"),
                });
            }
            let removed = effects.remove(index - 1);
            props["effects"] = serde_json::json!(effects);
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the effect number {index} is taken away from the layer `{layer}`"))
                .with_data(serde_json::json!({
                    "layer": layer,
                    "index": index,
                    "removed": removed,
                })))

        }
    }
}

/// The **parameters** of an instance, with their values.
fn parameters_of(instance: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    let Some(fields) = instance.as_object() else { return Vec::new() };
    fields
        .iter()
        .filter(|(name, _)| name.as_str() != "effect" && name.as_str() != "enabled")
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// The **effects** of a layer that **run**.
///
/// An effect runs when it is **enabled** and the layer's own effects
/// switch is **on**: the switch of the layer says whether its effects
/// run at all, and the switch of the effect says whether this one
/// does.
pub fn running_effects(node: &Node, effects_switch: bool) -> usize {
    if !effects_switch {
        return 0;
    }
    let Some(effects) = node.data.get("props").and_then(|props| props.get("effects")) else {
        return 0;
    };
    let Some(effects) = effects.as_array() else {
        return 0;
    };
    effects
        .iter()
        .filter(|effect| effect.get("enabled").and_then(|enabled| enabled.as_bool()).unwrap_or(true))
        .count()
}
