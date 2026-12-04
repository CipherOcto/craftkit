//! The **styles** of a layer.
//!
//! A style is a named group of **parameters** on a layer: a drop
//! shadow, an inner shadow, a glow, a bevel and emboss, a satin, a
//! stroke, an overlay. The tree's **style table** is the kit's own and
//! it is small: what it holds is the **shape** of a style — its
//! parameters, their kinds, their bounds and their defaults — and
//! every row of it is a row the battery obeys.
//!
//! And the **light** is the composition's: the composition carries a
//! **global light**, and every layer that has no light of its own
//! answers with it. A layer may have a light of its own, and then the
//! light of that layer is its own. The light a layer uses is
//! **derived** — it is never a copy written down into the layer, and
//! the upstream's copy is not here.
//!
//! # What the port found
//!
//! - **The upstream copies the global light into every layer.** It
//!   writes the angle and the altitude into each layer's blending
//!   options, so that a layer holds a light of its own that is really
//!   the composition's. Here the light is **derived**: the layer's own
//!   light if it has one, and the composition's if it has not.
//! - **The upstream's global light is animatable**, and so it is a
//!   property with keyframes and a value at a time. Here the light is
//!   a **fact** of the composition, and it is read and written as one.
//! - **The upstream clamps the altitude into 0..90** and writes the
//!   clamped value down. Here an altitude outside 0..90 is **refused**:
//!   the tree refuses and it does not clamp.
//! - **The upstream's styles carry colours, gradients and blend modes.**
//!   Here a style's parameters are a number, a yes or a no, or one of
//!   a list, and there is no fourth kind — the tree draws nothing, and
//!   a colour that nothing draws is a fact of no use.
//!
//! # What it does not do
//!
//! - **The styles of the upstream are nine and there are more of them
//!   in the wild.** Here the table holds the nine the upstream names.
//! - **The upstream's styles change the pixels of the layer**, and so
//!   it asks whether the layer is one that can take them at all. Here
//!   every layer takes them: a layer here is not drawn.
//! - **The upstream shows only the controls a popup selects.** Here
//!   every parameter of a style is there, and every one of them is
//!   addressable.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Session, Text};

use crate::Seg;
use crate::catalog::{ParamKind, ParamSpec, held_value};

/// The **group** the styles of a layer are in.
///
/// The name is the application's own — like `transform` and `contents`
/// — and the styles in it are the tree's own names.
const GROUP: &str = "layerStyles";

/// The **key** the layer's own light is under.
const LIGHT: &str = "light";

/// The **angle** a light has when it is not told otherwise.
const DEFAULT_ANGLE: f64 = 120.0;

/// The **altitude** a light has when it is not told otherwise.
const DEFAULT_ALTITUDE: f64 = 30.0;

/// The **angle** a light may have: it turns all the way round.
const MAX_ANGLE: f64 = 180.0;

/// The **altitude** a light may have: 0 is the horizon and 90 is
/// straight above.
const MAX_ALTITUDE: f64 = 90.0;

/// A **style**: what it is and what it takes.
pub struct StyleSpec {
    /// What it is called, in a path.
    pub id: &'static str,
    /// What it is called, for a person.
    pub name: &'static str,
    /// The parameters it takes.
    pub params: &'static [ParamSpec],
}

/// The **style table**: the styles there are.
///
/// The table is the kit's own and it is deliberately small: a tree
/// that draws its styles has hundreds of them, and this tree draws
/// nothing. What the table holds is the shape of a style, and every
/// row of it is a row the battery obeys: a parameter that is not in a
/// row is refused, and a value that is not of the parameter's kind is
/// refused.
const STYLES: &[StyleSpec] = &[
    StyleSpec {
        id: "bevel_emboss",
        name: "Bevel and Emboss",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "depth",
                name: "Depth",
                kind: ParamKind::Number { min: 1.0, max: 1000.0, default: 100.0 },
            },
            ParamSpec {
                id: "size",
                name: "Size",
                kind: ParamKind::Number { min: 0.0, max: 250.0, default: 5.0 },
            },
            ParamSpec {
                id: "soften",
                name: "Soften",
                kind: ParamKind::Number { min: 0.0, max: 16.0, default: 0.0 },
            },
            ParamSpec {
                id: "highlight_opacity",
                name: "Highlight Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 75.0 },
            },
            ParamSpec {
                id: "shadow_opacity",
                name: "Shadow Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 75.0 },
            },
        ],
    },
    StyleSpec {
        id: "color_overlay",
        name: "Color Overlay",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "opacity",
                name: "Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 100.0 },
            },
        ],
    },
    StyleSpec {
        id: "drop_shadow",
        name: "Drop Shadow",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "opacity",
                name: "Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 75.0 },
            },
            ParamSpec {
                id: "distance",
                name: "Distance",
                kind: ParamKind::Number { min: 0.0, max: 30000.0, default: 5.0 },
            },
            ParamSpec {
                id: "spread",
                name: "Spread",
                kind: ParamKind::Number { min: -100.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "size",
                name: "Size",
                kind: ParamKind::Number { min: 0.0, max: 250.0, default: 5.0 },
            },
            ParamSpec {
                id: "noise",
                name: "Noise",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
        ],
    },
    StyleSpec {
        id: "gradient_overlay",
        name: "Gradient Overlay",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "opacity",
                name: "Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 100.0 },
            },
            ParamSpec {
                id: "smoothness",
                name: "Smoothness",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 100.0 },
            },
            ParamSpec {
                id: "scale",
                name: "Scale",
                kind: ParamKind::Number { min: 10.0, max: 150.0, default: 100.0 },
            },
            ParamSpec { id: "reverse", name: "Reverse", kind: ParamKind::Boolean { default: false } },
            ParamSpec {
                id: "align_with_layer",
                name: "Align with Layer",
                kind: ParamKind::Boolean { default: true },
            },
        ],
    },
    StyleSpec {
        id: "inner_glow",
        name: "Inner Glow",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "opacity",
                name: "Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 75.0 },
            },
            ParamSpec {
                id: "size",
                name: "Size",
                kind: ParamKind::Number { min: 0.0, max: 250.0, default: 5.0 },
            },
            ParamSpec {
                id: "choke",
                name: "Choke",
                kind: ParamKind::Number { min: -100.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "range",
                name: "Range",
                kind: ParamKind::Number { min: 1.0, max: 100.0, default: 50.0 },
            },
            ParamSpec {
                id: "jitter",
                name: "Jitter",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "noise",
                name: "Noise",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
        ],
    },
    StyleSpec {
        id: "inner_shadow",
        name: "Inner Shadow",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "opacity",
                name: "Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 75.0 },
            },
            ParamSpec {
                id: "distance",
                name: "Distance",
                kind: ParamKind::Number { min: 0.0, max: 30000.0, default: 5.0 },
            },
            ParamSpec {
                id: "choke",
                name: "Choke",
                kind: ParamKind::Number { min: -100.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "size",
                name: "Size",
                kind: ParamKind::Number { min: 0.0, max: 250.0, default: 5.0 },
            },
            ParamSpec {
                id: "noise",
                name: "Noise",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
        ],
    },
    StyleSpec {
        id: "outer_glow",
        name: "Outer Glow",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "opacity",
                name: "Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 75.0 },
            },
            ParamSpec {
                id: "size",
                name: "Size",
                kind: ParamKind::Number { min: 0.0, max: 250.0, default: 5.0 },
            },
            ParamSpec {
                id: "spread",
                name: "Spread",
                kind: ParamKind::Number { min: -100.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "range",
                name: "Range",
                kind: ParamKind::Number { min: 1.0, max: 100.0, default: 50.0 },
            },
            ParamSpec {
                id: "jitter",
                name: "Jitter",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "noise",
                name: "Noise",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
        ],
    },
    StyleSpec {
        id: "satin",
        name: "Satin",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "opacity",
                name: "Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 50.0 },
            },
            ParamSpec {
                id: "distance",
                name: "Distance",
                kind: ParamKind::Number { min: 0.0, max: 250.0, default: 11.0 },
            },
            ParamSpec {
                id: "size",
                name: "Size",
                kind: ParamKind::Number { min: 0.0, max: 250.0, default: 14.0 },
            },
            ParamSpec { id: "invert", name: "Invert", kind: ParamKind::Boolean { default: true } },
        ],
    },
    StyleSpec {
        id: "stroke",
        name: "Stroke",
        params: &[
            ParamSpec { id: "enabled", name: "Enabled", kind: ParamKind::Boolean { default: true } },
            ParamSpec {
                id: "size",
                name: "Size",
                kind: ParamKind::Number { min: 1.0, max: 250.0, default: 3.0 },
            },
            ParamSpec {
                id: "opacity",
                name: "Opacity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 100.0 },
            },
            ParamSpec {
                id: "position",
                name: "Position",
                kind: ParamKind::Popup {
                    options: &[("inside", 0.0), ("center", 1.0), ("outside", 2.0)],
                    default: 0,
                },
            },
        ],
    },
];

/// The **style** an id says, if there is one.
///
/// The name is the kit's own, and the case does not matter.
pub fn spec_of(id: &str) -> Option<&'static StyleSpec> {
    let wanted = id.trim();
    STYLES.iter().find(|spec| spec.id.eq_ignore_ascii_case(wanted))
}

/// The **names** of the styles there are.
pub fn names() -> String {
    STYLES.iter().map(|spec| spec.id).collect::<Vec<_>>().join(", ")
}

/// The **parameters** of a style, by name.
pub fn param_names(spec: &StyleSpec) -> String {
    spec.params.iter().map(|param| param.id).collect::<Vec<_>>().join(", ")
}

/// The **style** as it is read out.
pub fn style_of(spec: &StyleSpec, group: &serde_json::Value) -> serde_json::Value {
    let mut params = serde_json::json!({});
    for param in spec.params {
        let value = group.get(param.id).cloned().unwrap_or_else(|| param.kind.default_value());
        params[param.id] = value;
    }
    serde_json::json!({
        "id": spec.id,
        "name": spec.name,
        "enabled": params["enabled"].clone(),
        "params": params,
    })
}

/// The **layer** a node is, if it is one.
fn the_layer<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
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

/// The **composition** a layer is in, if it is in one.
///
/// The layer is under the composition, and so the composition is the
/// one whose children hold the layer.
pub(crate) fn comp_of(session: &Session, layer: u64) -> Option<u64> {
    session
        .document()
        .nodes()
        .find(|node| node.kind == "fx.comp" && node.children.iter().any(|child| child.id == layer))
        .map(|node| node.id)
}

/// The **global light** of a composition: its angle and its altitude.
///
/// A composition that has never been told otherwise has the tree's
/// own light.
fn global_light(node: &craftkit_sdk::Node) -> (f64, f64) {
    let light = node.data.get("globalLight");
    let angle =
        light.and_then(|light| light.get("angle")).and_then(|angle| angle.as_f64()).unwrap_or(DEFAULT_ANGLE);
    let altitude = light
        .and_then(|light| light.get("altitude"))
        .and_then(|altitude| altitude.as_f64())
        .unwrap_or(DEFAULT_ALTITUDE);
    (angle, altitude)
}

/// The **light of its own** a layer has, if it has one.
///
/// A layer's own light is optional: a layer without one answers with
/// the composition's global light.
fn own_light(props: &serde_json::Value) -> Option<(f64, f64)> {
    let light = props.get(GROUP)?.get(LIGHT)?;
    let angle = light.get("angle")?.as_f64()?;
    let altitude = light.get("altitude")?.as_f64()?;
    Some((angle, altitude))
}

/// Check a **write** into the styles of a layer.
///
/// The group of styles is made by `fx.layer.style` and taken away by
/// `fx.layer.style.remove`, and a path may only write a **parameter**
/// of a style that is there. A style the table does not have is
/// refused, and so is a parameter the style does not take, and so is a
/// value that is not of the parameter's kind.
///
/// The **light** is not gated here: it is the light command's own
/// business, and the light a layer uses is derived.
pub fn check_style_path(
    props: &serde_json::Value,
    segments: &[Seg],
    path: &str,
    value: &serde_json::Value,
) -> Result<(), String> {
    let Some((first, rest)) = segments.split_first() else { return Ok(()) };
    if !matches!(first, Seg::Match(name, 1) if name == GROUP) {
        return Ok(());
    }
    if rest.is_empty() {
        return Err(format!(
            "the styles of a layer are made by `fx.layer.style` and taken away by `fx.layer.style.remove`, and `{path}` is the group"
        ));
    }
    let Seg::Match(style, occurrence) = &rest[0] else {
        return Err(format!("a style is named by its name: `{path}` is not one"));
    };
    if *occurrence != 1 {
        return Err(format!("a style is named by itself, and `{path}` is not"));
    }
    // The light of the layer is the light command's own business.
    if style == LIGHT {
        return Ok(());
    }
    let Some(spec) = spec_of(style) else {
        return Err(format!("there is no style `{style}`: the styles are {}", names()));
    };
    // The style is made by `fx.layer.style`, and a property is not a
    // way to make one.
    let there = props.get(GROUP).and_then(|group| group.get(style)).is_some();
    if !there {
        return Err(format!("the layer has no style `{style}`"));
    }
    if rest.len() < 2 {
        return Err(format!("a style is a group of parameters: `{path}` is the style itself"));
    }
    if rest.len() > 2 {
        return Err(format!("a parameter of a style holds a value, and `{path}` is a group"));
    }
    let Seg::Match(param, occurrence) = &rest[1] else {
        return Err(format!("a parameter is named by its name: `{path}` is not one"));
    };
    if *occurrence != 1 {
        return Err(format!("a parameter is named by itself, and `{path}` is not"));
    }
    let Some(parameter) = spec.params.iter().find(|parameter| parameter.id.eq_ignore_ascii_case(param))
    else {
        return Err(format!(
            "the style `{}` has no parameter `{param}`: it takes {}",
            spec.id,
            param_names(spec)
        ));
    };
    if let Some(held) = held_value(value) {
        parameter
            .kind
            .accepts(held)
            .map_err(|why| format!("`{param}` of the style `{}` is {why}", spec.id))?;
    }
    Ok(())
}

/// The **angle** a light may have, if the number is one.
fn an_angle(value: f64, command: &str) -> Result<f64, EngineError> {
    if !value.is_finite() || value < -MAX_ANGLE || value > MAX_ANGLE {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!(
                "the angle of a light is between -{MAX_ANGLE} and {MAX_ANGLE}, and {value} is not in it"
            ),
        });
    }
    Ok(value)
}

/// The **altitude** a light may have, if the number is one.
fn an_altitude(value: f64, command: &str) -> Result<f64, EngineError> {
    if !value.is_finite() || value < 0.0 || value > MAX_ALTITUDE {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!(
                "the altitude of a light is between 0 and {MAX_ALTITUDE}, and {value} is not in it"
            ),
        });
    }
    Ok(value)
}

commands! {
    /// Put a **style** on a layer.
    ///
    /// The style's parameters are at their **defaults**, and the style
    /// is a group in the layer's property tree, so that every
    /// parameter of it is addressable like any other property.
    ///
    /// A style that is **already** on the layer is refused: the tree
    /// does not change a thing the caller did not ask about, and the
    /// switch of a style is a parameter like any other.
    fx.layer.style {
        area: "fx",
        layer: "fx",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The layer the style goes on.
            layer: NodeRef,
            /// Which style it is: `bevel_emboss`, `color_overlay`,
            /// `drop_shadow`, `gradient_overlay`, `inner_glow`,
            /// `inner_shadow`, `outer_glow`, `satin` or `stroke`.
            style: Text,
            /// Whether it runs. Without it the style runs.
            on: Option<Bool>,
        },
        run: {
            let id = "fx.layer.style".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let wanted = self.style.0.clone();
            let Some(spec) = spec_of(&wanted) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no style `{}`: the styles are {}", wanted.trim(), names()),
                });
            };
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut group = props.get(GROUP).cloned().unwrap_or(serde_json::json!({}));
            if !group.is_object() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the styles of the layer `{layer}` are not a group"),
                });
            }
            if group.get(spec.id).is_some() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the layer `{layer}` already has the style `{}`", spec.id),
                });
            }
            // The **instance**: the style's parameters at their defaults.
            let mut instance = serde_json::json!({});
            for param in spec.params {
                instance[param.id] = param.kind.default_value();
            }
            if let Some(on) = self.on {
                instance["enabled"] = serde_json::json!(on.0);
            }
            group[spec.id] = instance.clone();
            props[GROUP] = group;
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the style `{}` is put on the layer `{layer}`", spec.id))
                .with_data(serde_json::json!({
                    "layer": layer,
                    "style": spec.id,
                    "instance": instance,
                })))

        }
    }

    /// Take a **style** away from a layer.
    ///
    /// A style that is not there is refused, and the last style gone
    /// takes the group with it: an empty group is not a group.
    fx.layer.style.remove {
        area: "fx",
        layer: "fx",
        icon: "trash",
        mutates,
        undoable,
        params: {
            /// The layer the style is on.
            layer: NodeRef,
            /// Which style it is.
            style: Text,
        },
        run: {
            let id = "fx.layer.style.remove".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let wanted = self.style.0.clone();
            let Some(spec) = spec_of(&wanted) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no style `{}`: the styles are {}", wanted.trim(), names()),
                });
            };
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut group = props.get(GROUP).cloned().unwrap_or(serde_json::json!({}));
            if !group.is_object() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the styles of the layer `{layer}` are not a group"),
                });
            }
            if group.get(spec.id).is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the layer `{layer}` has no style `{}`", spec.id),
                });
            }
            let removed = group.as_object_mut().and_then(|object| object.remove(spec.id));
            // The **light** of the layer is not a style, and it stays.
            let empty = group.as_object().map(|object| object.is_empty()).unwrap_or(false);
            if empty {
                props.as_object_mut().and_then(|object| object.remove(GROUP));
            } else {
                props[GROUP] = group;
            }
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the style `{}` is taken away from the layer `{layer}`", spec.id))
                .with_data(serde_json::json!({
                    "layer": layer,
                    "style": spec.id,
                    "removed": removed,
                })))

        }
    }

    /// Read the **styles** of a layer, and the **light** that answers
    /// for it.
    ///
    /// The light is **derived**: the layer's own light if it has one,
    /// and the composition's global light if it has not. The answer
    /// says which of the two it is.
    fx.layer.style.get {
        area: "fx",
        layer: "fx",
        icon: "list",
        params: {
            /// The layer the styles are on.
            layer: NodeRef,
        },
        run: {
            let id = "fx.layer.style.get".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let group = props.get(GROUP).cloned().unwrap_or(serde_json::json!({}));
            let mut styles: Vec<serde_json::Value> = Vec::new();
            if group.is_object() {
                for spec in STYLES {
                    if let Some(style) = group.get(spec.id) {
                        styles.push(style_of(spec, style));
                    }
                }
            }
            // The **light**: the layer's own, or the composition's.
            let own = own_light(&props);
            let comp = comp_of(session, layer);
            let global = comp
                .and_then(|comp| session.document().node(comp))
                .map(global_light)
                .unwrap_or((DEFAULT_ANGLE, DEFAULT_ALTITUDE));
            let (angle, altitude) = own.unwrap_or(global);
            let light = serde_json::json!({
                "angle": angle,
                "altitude": altitude,
                "own": own.is_some(),
            });
            Ok(Outcome::new(format!("the layer `{layer}` has {} style(s)", styles.len()))
                .with_data(serde_json::json!({
                    "layer": layer,
                    "comp": comp,
                    "styles": styles,
                    "light": light,
                })))

        }
    }

    /// The **light**: the composition's global light, or a layer's own
    /// light of its own.
    ///
    /// The composition's global light is the light of every layer that
    /// has no light of its own. A layer's own light is **optional**:
    /// with neither an angle nor an altitude named, the layer's own
    /// light is **taken away** and the composition's light answers for
    /// the layer again.
    ///
    /// The altitude is between 0 and 90 — 0 is the horizon and 90 is
    /// straight above — and the angle turns all the way round. A value
    /// outside them is **refused**, and not clamped.
    fx.style.light {
        area: "fx",
        layer: "fx",
        icon: "sun",
        mutates,
        undoable,
        params: {
            /// The composition whose global light this is.
            comp: Option<NodeRef>,
            /// The layer whose own light this is.
            layer: Option<NodeRef>,
            /// The angle of the light, in degrees.
            angle: Option<Number>,
            /// The altitude of the light, in degrees.
            altitude: Option<Number>,
        },
        run: {
            let id = "fx.style.light".to_string();
            let comp = self.comp.map(|comp| comp.0);
            let layer = self.layer.map(|layer| layer.0);
            match (comp, layer) {
                (Some(_), Some(_)) => {
                    return Err(EngineError::Failed {
                        id,
                        message: "a light is the composition's or a layer's, and not both".to_string(),
                    });
                }
                (None, None) => {
                    return Err(EngineError::Failed {
                        id,
                        message: "a light is the composition's or a layer's: name one of them".to_string(),
                    });
                }
                _ => {}
            }
            let angle = match self.angle {
                Some(angle) => Some(an_angle(angle.0, &id)?),
                None => None,
            };
            let altitude = match self.altitude {
                Some(altitude) => Some(an_altitude(altitude.0, &id)?),
                None => None,
            };
            // The **composition's** global light.
            if let Some(comp) = comp {
                let Some(node) = session.document().node(comp) else {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("there is no composition `{comp}`"),
                    });
                };
                if node.kind != "fx.comp" {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("the node `{comp}` is a `{}` and not a composition", node.kind),
                    });
                }
                let (was_angle, was_altitude) = global_light(node);
                if angle.is_none() && altitude.is_none() {
                    return Ok(Outcome::new(format!("the global light of the composition `{comp}`"))
                        .with_data(serde_json::json!({
                            "comp": comp,
                            "angle": was_angle,
                            "altitude": was_altitude,
                        })));
                }
                let angle = angle.unwrap_or(was_angle);
                let altitude = altitude.unwrap_or(was_altitude);
                if let Some(node) = session.document_mut()?.node_mut(comp) {
                    node.data["globalLight"] = serde_json::json!({ "angle": angle, "altitude": altitude });
                }
                return Ok(Outcome::changed(format!("the global light of the composition `{comp}` is set"))
                    .with_data(serde_json::json!({
                        "comp": comp,
                        "angle": angle,
                        "altitude": altitude,
                    })));
            }
            // The **layer's own** light.
            let layer = layer.unwrap_or_default();
            let node = the_layer(session, &id, layer)?;
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut group = props.get(GROUP).cloned().unwrap_or(serde_json::json!({}));
            if !group.is_object() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the styles of the layer `{layer}` are not a group"),
                });
            }
            let own = own_light(&props);
            if angle.is_none() && altitude.is_none() {
                // The layer's own light is **taken away**.
                if own.is_none() {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("the layer `{layer}` has no light of its own"),
                    });
                }
                group.as_object_mut().and_then(|object| object.remove(LIGHT));
                if group.as_object().map(|object| object.is_empty()).unwrap_or(false) {
                    props.as_object_mut().and_then(|object| object.remove(GROUP));
                } else {
                    props[GROUP] = group;
                }
                if let Some(node) = session.document_mut()?.node_mut(layer) {
                    node.data["props"] = props;
                }
                return Ok(Outcome::changed(format!(
                    "the light of its own is taken away from the layer `{layer}`"
                ))
                .with_data(serde_json::json!({ "layer": layer, "light": serde_json::Value::Null })));
            }
            // A light is an angle and an altitude: a layer that has no
            // light of its own is given both.
            let (was_angle, was_altitude) = own.unwrap_or((DEFAULT_ANGLE, DEFAULT_ALTITUDE));
            let angle = angle.unwrap_or(was_angle);
            let altitude = altitude.unwrap_or(was_altitude);
            group[LIGHT] = serde_json::json!({ "angle": angle, "altitude": altitude });
            props[GROUP] = group;
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the layer `{layer}` has a light of its own"))
                .with_data(serde_json::json!({
                    "layer": layer,
                    "angle": angle,
                    "altitude": altitude,
                })))

        }
    }
}
