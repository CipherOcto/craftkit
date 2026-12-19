//! The **effects** of an item: its inner shadow, its glow, its bevel, its
//! satin and its feathering.
//!
//! An item may carry five kinds of effect, each its own set of facts:
//!
//! - an **inner shadow** — the distance, the angle, the opacity, the size,
//!   the choke, the colour and whether the light is global;
//! - a **glow** — whether it is an inner glow, the opacity, the size, the
//!   spread, the choke, whether it glows from the centre and the colour;
//! - a **bevel** — the size, the depth, the angle, whether the light is
//!   global, the highlight and shadow colours and their opacities;
//! - a **satin** — the opacity, the angle, the distance, the size, whether
//!   it is inverted and the colour;
//! - a **feathering** — the width it is feathered by, zero meaning none.
//!
//! An item with no effect of a kind reports **none** (null), not an empty
//! object: the absence of an effect is not an effect whose fields are all
//! empty.
//!
//! The rules:
//!
//! - an **opacity** outside zero to one, a **percentage** outside zero to a
//!   hundred, a **length** that is negative and an **angle** that is not a
//!   number are refused rather than clamped;
//! - a **colour** that is not `#rrggbb` is refused;
//! - a command that says **nothing to change** is refused;
//! - an item that is **locked** and a node that is not an item are refused;
//! - nothing is written before every check.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome, Text};

use crate::items::{item_of, may_edit};

/// An **opacity** that is checked: a number from zero to one.
fn opacity(value: f64, id: &str) -> Result<f64, EngineError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{value} is not an opacity: an opacity is between zero and one"),
        });
    }
    Ok(value)
}

/// A **percentage** that is checked: a number from zero to a hundred.
fn percentage(value: f64, id: &str) -> Result<f64, EngineError> {
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{value} is not a percentage: a percentage is between zero and a hundred"),
        });
    }
    Ok(value)
}

/// A **length** that is checked: a finite number and not a negative one.
fn length(value: f64, id: &str, what: &str) -> Result<f64, EngineError> {
    if !value.is_finite() || value < 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{value} is not a {what}: a {what} is a number and not a negative one"),
        });
    }
    Ok(value)
}

/// An **angle** that is checked: a finite number of degrees.
fn angle(value: f64, id: &str) -> Result<f64, EngineError> {
    if !value.is_finite() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{value} is not an angle: an angle is a number of degrees"),
        });
    }
    Ok(value)
}

/// A **colour** that is checked: `#rrggbb`, lower-cased.
fn colour(value: &str, id: &str) -> Result<String, EngineError> {
    match craftkit_sdk::Colour::from_hex(value.trim()) {
        Ok(_) => Ok(value.trim().to_ascii_lowercase()),
        Err(why) => Err(EngineError::Failed { id: id.to_string(), message: why }),
    }
}

/// The stored facts of an effect of an item, if the item has it.
fn stored<'a>(item: &'a Node, key: &str) -> Option<&'a Map<String, Json>> {
    item.data.get(key).and_then(|value| value.as_object())
}

/// One fact of a stored effect, as a number, or the default.
fn number_of(stored: Option<&Map<String, Json>>, key: &str, default: f64) -> f64 {
    stored
        .and_then(|stored| stored.get(key))
        .and_then(|value| value.as_f64())
        .filter(|value| value.is_finite())
        .unwrap_or(default)
}

/// One fact of a stored effect, as a flag, or the default.
fn bool_of(stored: Option<&Map<String, Json>>, key: &str, default: bool) -> bool {
    stored.and_then(|stored| stored.get(key)).and_then(|value| value.as_bool()).unwrap_or(default)
}

/// One fact of a stored effect, as text, or the default.
fn text_of(stored: Option<&Map<String, Json>>, key: &str, default: &str) -> String {
    stored.and_then(|stored| stored.get(key)).and_then(|value| value.as_str()).unwrap_or(default).to_string()
}

/// An effect of an item, as it is reported: the stored object, or none.
fn effect_of(item: &Node, key: &str) -> Json {
    match item.data.get(key) {
        Some(value) if value.is_object() => value.clone(),
        _ => Json::Null,
    }
}

/// The **inner shadow** of an item, or none.
pub fn inner_shadow_of(item: &Node) -> Json {
    effect_of(item, "inner_shadow")
}

/// The **glow** of an item, or none.
pub fn glow_of(item: &Node) -> Json {
    effect_of(item, "glow")
}

/// The **bevel** of an item, or none.
pub fn bevel_of(item: &Node) -> Json {
    effect_of(item, "bevel")
}

/// The **satin** of an item, or none.
pub fn satin_of(item: &Node) -> Json {
    effect_of(item, "satin")
}

/// The **feathering** of an item, or none.
pub fn feather_of(item: &Node) -> Json {
    effect_of(item, "feather")
}

/// Whether any of the optional facts of a command were given.
macro_rules! says_something {
    ($($field:expr),+) => {
        (false $(|| $field.is_some())+)
    };
}

commands! {
    /// **Set** an item's inner shadow.
    ///
    /// The facts that are not said keep the value they had, or the default
    /// when the item has no inner shadow yet.
    layout.item.inner.shadow.set {
        area: "layout",
        layer: "layout",
        icon: "paint",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// How far the shadow is moved, in points.
            distance: Option<Number>,
            /// The angle the light comes from, in degrees.
            angle: Option<Number>,
            /// How solid the shadow is, from zero to one.
            opacity: Option<Number>,
            /// How much the shadow is softened by, in points.
            size: Option<Number>,
            /// How much of the shadow is choked, as a percentage.
            choke: Option<Number>,
            /// The colour of the shadow, as `#rrggbb`.
            colour: Option<Text>,
            /// Whether the shadow follows the document's global light.
            global_light: Option<Bool>,
        },
        run: {
            let id = "layout.item.inner.shadow.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            if !says_something!(
                self.distance, self.angle, self.opacity, self.size, self.choke, self.colour,
                self.global_light
            ) {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            let stored = stored(&node, "inner_shadow");
            let distance = match &self.distance {
                Some(value) => length(value.0, &id, "distance")?,
                None => number_of(stored, "distance", 5.0),
            };
            let angle = match &self.angle {
                Some(value) => angle(value.0, &id)?,
                None => number_of(stored, "angle", 120.0),
            };
            let opacity = match &self.opacity {
                Some(value) => opacity(value.0, &id)?,
                None => number_of(stored, "opacity", 0.75),
            };
            let size = match &self.size {
                Some(value) => length(value.0, &id, "size")?,
                None => number_of(stored, "size", 5.0),
            };
            let choke = match &self.choke {
                Some(value) => percentage(value.0, &id)?,
                None => number_of(stored, "choke", 0.0),
            };
            let colour = match &self.colour {
                Some(value) => colour(&value.0, &id)?,
                None => text_of(stored, "colour", "#000000"),
            };
            let global_light = self.global_light.map(|value| value.0).unwrap_or(bool_of(stored, "global_light", false));
            let effect = json!({
                "distance": distance,
                "angle": angle,
                "opacity": opacity,
                "size": size,
                "choke": choke,
                "colour": colour,
                "global_light": global_light,
            });
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["inner_shadow"] = effect.clone();
            }
            Ok(Outcome::changed(format!("the item `{item}` has an inner shadow"))
                .with_data(json!({ "item": item, "inner_shadow": effect })))

        }
    }

    /// **Set** an item's glow.
    ///
    /// A glow is an outer glow or an inner glow; the facts that are not said
    /// keep the value they had, or the default when the item has no glow yet.
    layout.item.glow.set {
        area: "layout",
        layer: "layout",
        icon: "paint",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// Whether it is an inner glow.
            inner: Option<Bool>,
            /// How solid the glow is, from zero to one.
            opacity: Option<Number>,
            /// How much the glow is softened by, in points.
            size: Option<Number>,
            /// How much of the glow is spread, as a percentage.
            spread: Option<Number>,
            /// How much of an inner glow is choked, as a percentage.
            choke: Option<Number>,
            /// Whether an inner glow glows from the centre.
            centre: Option<Bool>,
            /// The colour of the glow, as `#rrggbb`.
            colour: Option<Text>,
        },
        run: {
            let id = "layout.item.glow.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            if !says_something!(
                self.inner, self.opacity, self.size, self.spread, self.choke, self.centre,
                self.colour
            ) {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            let stored = stored(&node, "glow");
            let inner = self.inner.map(|value| value.0).unwrap_or(bool_of(stored, "inner", false));
            let opacity = match &self.opacity {
                Some(value) => opacity(value.0, &id)?,
                None => number_of(stored, "opacity", 0.75),
            };
            let size = match &self.size {
                Some(value) => length(value.0, &id, "size")?,
                None => number_of(stored, "size", 5.0),
            };
            let spread = match &self.spread {
                Some(value) => percentage(value.0, &id)?,
                None => number_of(stored, "spread", 0.0),
            };
            let choke = match &self.choke {
                Some(value) => percentage(value.0, &id)?,
                None => number_of(stored, "choke", 0.0),
            };
            let centre = self.centre.map(|value| value.0).unwrap_or(bool_of(stored, "centre", false));
            let colour = match &self.colour {
                Some(value) => colour(&value.0, &id)?,
                None => text_of(stored, "colour", "#ffffff"),
            };
            let effect = json!({
                "inner": inner,
                "opacity": opacity,
                "size": size,
                "spread": spread,
                "choke": choke,
                "centre": centre,
                "colour": colour,
            });
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["glow"] = effect.clone();
            }
            Ok(Outcome::changed(format!("the item `{item}` has a glow"))
                .with_data(json!({ "item": item, "glow": effect })))

        }
    }

    /// **Set** an item's bevel.
    ///
    /// The facts that are not said keep the value they had, or the default
    /// when the item has no bevel yet.
    layout.item.bevel.set {
        area: "layout",
        layer: "layout",
        icon: "paint",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// How wide the bevel is, in points.
            size: Option<Number>,
            /// How deep the bevel is, as a percentage.
            depth: Option<Number>,
            /// The angle the light comes from, in degrees.
            angle: Option<Number>,
            /// Whether the bevel follows the document's global light.
            global_light: Option<Bool>,
            /// The colour of the highlight, as `#rrggbb`.
            highlight: Option<Text>,
            /// How solid the highlight is, from zero to one.
            highlight_opacity: Option<Number>,
            /// The colour of the shadow, as `#rrggbb`.
            shadow: Option<Text>,
            /// How solid the shadow is, from zero to one.
            shadow_opacity: Option<Number>,
        },
        run: {
            let id = "layout.item.bevel.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            if !says_something!(
                self.size, self.depth, self.angle, self.global_light, self.highlight,
                self.highlight_opacity, self.shadow, self.shadow_opacity
            ) {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            let stored = stored(&node, "bevel");
            let size = match &self.size {
                Some(value) => length(value.0, &id, "size")?,
                None => number_of(stored, "size", 5.0),
            };
            let depth = match &self.depth {
                Some(value) => percentage(value.0, &id)?,
                None => number_of(stored, "depth", 100.0),
            };
            let angle = match &self.angle {
                Some(value) => angle(value.0, &id)?,
                None => number_of(stored, "angle", 120.0),
            };
            let global_light = self.global_light.map(|value| value.0).unwrap_or(bool_of(stored, "global_light", false));
            let highlight = match &self.highlight {
                Some(value) => colour(&value.0, &id)?,
                None => text_of(stored, "highlight", "#ffffff"),
            };
            let highlight_opacity = match &self.highlight_opacity {
                Some(value) => opacity(value.0, &id)?,
                None => number_of(stored, "highlight_opacity", 0.75),
            };
            let shadow = match &self.shadow {
                Some(value) => colour(&value.0, &id)?,
                None => text_of(stored, "shadow", "#000000"),
            };
            let shadow_opacity = match &self.shadow_opacity {
                Some(value) => opacity(value.0, &id)?,
                None => number_of(stored, "shadow_opacity", 0.75),
            };
            let effect = json!({
                "size": size,
                "depth": depth,
                "angle": angle,
                "global_light": global_light,
                "highlight": highlight,
                "highlight_opacity": highlight_opacity,
                "shadow": shadow,
                "shadow_opacity": shadow_opacity,
            });
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["bevel"] = effect.clone();
            }
            Ok(Outcome::changed(format!("the item `{item}` has a bevel"))
                .with_data(json!({ "item": item, "bevel": effect })))

        }
    }

    /// **Set** an item's satin.
    ///
    /// The facts that are not said keep the value they had, or the default
    /// when the item has no satin yet.
    layout.item.satin.set {
        area: "layout",
        layer: "layout",
        icon: "paint",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// How solid the satin is, from zero to one.
            opacity: Option<Number>,
            /// The angle the light comes from, in degrees.
            angle: Option<Number>,
            /// How far the satin is moved, in points.
            distance: Option<Number>,
            /// How much the satin is softened by, in points.
            size: Option<Number>,
            /// Whether the satin is inverted.
            invert: Option<Bool>,
            /// The colour of the satin, as `#rrggbb`.
            colour: Option<Text>,
        },
        run: {
            let id = "layout.item.satin.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            if !says_something!(
                self.opacity, self.angle, self.distance, self.size, self.invert, self.colour
            ) {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            let stored = stored(&node, "satin");
            let opacity = match &self.opacity {
                Some(value) => opacity(value.0, &id)?,
                None => number_of(stored, "opacity", 0.5),
            };
            let angle = match &self.angle {
                Some(value) => angle(value.0, &id)?,
                None => number_of(stored, "angle", 19.0),
            };
            let distance = match &self.distance {
                Some(value) => length(value.0, &id, "distance")?,
                None => number_of(stored, "distance", 11.0),
            };
            let size = match &self.size {
                Some(value) => length(value.0, &id, "size")?,
                None => number_of(stored, "size", 14.0),
            };
            let invert = self.invert.map(|value| value.0).unwrap_or(bool_of(stored, "invert", false));
            let colour = match &self.colour {
                Some(value) => colour(&value.0, &id)?,
                None => text_of(stored, "colour", "#000000"),
            };
            let effect = json!({
                "opacity": opacity,
                "angle": angle,
                "distance": distance,
                "size": size,
                "invert": invert,
                "colour": colour,
            });
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["satin"] = effect.clone();
            }
            Ok(Outcome::changed(format!("the item `{item}` has a satin"))
                .with_data(json!({ "item": item, "satin": effect })))

        }
    }

    /// **Feather** an item, or take the feathering away.
    ///
    /// A feathering width of zero is no feathering at all: the effect is
    /// taken away and the item reports none.
    layout.item.feather.set {
        area: "layout",
        layer: "layout",
        icon: "paint",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// How wide the feathering is, in points; zero is none.
            width: Number,
        },
        run: {
            let id = "layout.item.feather.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let width = length(self.width.0, &id, "width")?;
            let effect = if width == 0.0 { Json::Null } else { json!({ "width": width }) };
            if let Some(node) = session.document_mut()?.node_mut(item) {
                if width == 0.0 {
                    if let Some(map) = node.data.as_object_mut() {
                        map.remove("feather");
                    }
                } else {
                    node.data["feather"] = effect.clone();
                }
            }
            let said = if width == 0.0 {
                format!("the item `{item}` is not feathered")
            } else {
                format!("the item `{item}` is feathered {width} points")
            };
            Ok(Outcome::changed(said).with_data(json!({ "item": item, "feather": effect })))

        }
    }
}
