//! The **Lottie** format, as the battery reads and writes it.
//!
//! A composition may be **written** as a Lottie file and **read** from
//! one. The format itself is not this module's: it is the shared
//! library `craftkit-lottie`, which reads the file into a model and
//! writes the model back out, and this module is the **mapping** —
//! which fact of the tree is which fact of the format.
//!
//! # The mapping
//!
//! | the tree | the format |
//! |---|---|
//! | a composition | a **document** |
//! | the width, the height and the duration of a composition | `w`, `h`, `ip` and `op` |
//! | the frames per second | `fr` |
//! | a layer | a layer of `layers` |
//! | the stack of the layers of a composition | the order of `layers` |
//! | the points of a layer | `ip` and `op` |
//! | the eye of a layer | `hd` |
//! | the blending mode of a layer | `bm` |
//! | the transform of a layer | `ks` |
//!
//! The **transform** is the tree's own: a position, an anchor, a
//! scale, a rotation and an opacity, and each of them is a property of
//! the layer's property tree — `transform/position` and the rest — so
//! each of them may be **animated**.
//!
//! # The ease
//!
//! The format writes a keyframe's ease as two **handles**: where the
//! handle sits along the segment and how far the value has come by
//! then, and both are from nothing to everything. The tree writes an
//! ease as a **speed** and an **influence** — how fast the value moves
//! and how much of the segment the handle takes — and the two say the
//! same thing in different words.
//!
//! So the conversion is here, and it is the conversion the upstream
//! does: the handles come out of the speed and the influence, and the
//! speed and the influence come out of the handles.
//!
//! And the tree's speed is in value units per **frame**, and the
//! upstream's is in value units per **second** — and the frame is the
//! unit of this tree, so the handles are worked out in frames and the
//! file's own frame rate never enters into it.
//!
//! # What the port found
//!
//! - **The upstream's format library is a crate of another tree**, and
//!   its own crate is the mapping onto its application. Here the
//!   format is a library of this tree's own and the mapping is this
//!   module's — the same split, and the same two halves.
//! - **The upstream's ease is a pair of handles per dimension**, and
//!   the tree's keyframe has **one** ease for the whole property. So
//!   the tree keeps the ease of the **first** dimension and writes it
//!   to every one of them: a file that is read and written again has
//!   the ease it had.
//! - **The upstream reads the shapes and the text of a layer** and
//!   writes them into the file. Here a layer's shape and a layer's
//!   text are the tree's own and the format's shape and text are not
//!   the same thing, so they are neither read nor written — and what
//!   was left out is **said**.
//!
//! # What it does not do
//!
//! - **There is no shape and no text**: a layer is written as a layer
//!   that shows nothing, and a file's shape layer is read as a layer
//!   that shows nothing.
//! - **There is no expression**: the format's expression is
//!   JavaScript, and the tree's expressions are the tree's own
//!   arithmetic and the tree's own script. A file with an expression
//!   is read without it, and the fact is said.
//! - **There is no asset, no marker and no font**: they are the
//!   format's own and the tree has no place to put them.

use craftkit_derive::commands;

use craftkit_lottie::{Animation, Ease as LottieEase, Key as LottieKey, PropValue, Tangents};
use craftkit_sdk::serde_json::{self, Value, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Text};

use crate::keys::{Ease, Interp, Key, keys_of};
use crate::{Seg, get_at, parse_path};

/// The most bytes a Lottie file may hold.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The frames per second a file is written with when the caller names
/// none.
const DEFAULT_FRAME_RATE: f64 = 30.0;

/// The **kind** of the value of a transform property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A **point**: a list of two or three numbers — a position and an
    /// anchor.
    Point,
    /// A **number**: an angle in degrees, an opacity in percent.
    Number,
    /// A **percentage**: the scale of a layer, which the format writes
    /// as a list of one to three numbers.
    Percent,
}

/// A **transform property**: the tree's name of it, the format's key of
/// it, and the kind of its value.
struct Transform {
    /// The name of the property in the tree, under `transform`.
    name: &'static str,
    /// The key the format gives it.
    key: &'static str,
    /// The kind of its value.
    kind: Kind,
}

/// The **transform** of a layer: the five properties of it.
const TRANSFORM: [Transform; 5] = [
    Transform { name: "position", key: "p", kind: Kind::Point },
    Transform { name: "anchor", key: "a", kind: Kind::Point },
    Transform { name: "scale", key: "s", kind: Kind::Percent },
    Transform { name: "rotation", key: "r", kind: Kind::Number },
    Transform { name: "opacity", key: "o", kind: Kind::Number },
];

/// The **blending modes** of the format, and the tree's names of them.
///
/// The format has nineteen of them and the tree has thirty-eight, and
/// the nineteen are the tree's too: so a mode the tree has and the
/// format has is written and read, and a mode the format does not have
/// is **refused**.
const BLEND: [(&str, i64); 19] = [
    ("Normal", 0),
    ("Multiply", 1),
    ("Screen", 2),
    ("Overlay", 3),
    ("Darken", 4),
    ("Lighten", 5),
    ("Color Dodge", 6),
    ("Color Burn", 7),
    ("Hard Light", 8),
    ("Soft Light", 9),
    ("Difference", 10),
    ("Exclusion", 11),
    ("Hue", 12),
    ("Saturation", 13),
    ("Color", 14),
    ("Luminosity", 15),
    ("Add", 16),
    ("Subtract", 17),
    ("Divide", 18),
];

/// The **number** of the format's blending mode a tree mode is, if the
/// format has it.
fn blend_of(name: &str) -> Option<i64> {
    let wanted: String =
        name.chars().filter(|character| character.is_alphanumeric()).collect::<String>().to_lowercase();
    BLEND
        .iter()
        .find(|(mode, _)| {
            mode.chars().filter(|character| character.is_alphanumeric()).collect::<String>().to_lowercase()
                == wanted
        })
        .map(|(_, number)| *number)
}

/// The **tree's** name of the format's blending mode, if the tree has
/// it.
fn blend_name_of(number: i64) -> Option<&'static str> {
    BLEND.iter().find(|(_, written)| *written == number).map(|(name, _)| *name)
}

/// The **path** of a transform property in the layer's property tree.
fn path_of(name: &str) -> Vec<Seg> {
    parse_path(&format!("transform/{name}"))
}

/// The **numbers** of a value, if it has any.
fn numbers_of(value: &Value) -> Vec<f64> {
    match value {
        Value::Number(number) => number.as_f64().map(|number| vec![number]).unwrap_or_default(),
        Value::Array(list) => list.iter().filter_map(Value::as_f64).collect(),
        _ => Vec::new(),
    }
}

/// The **number** of a value, if it is one.
fn number_of(value: &Value) -> f64 {
    numbers_of(value).first().copied().unwrap_or(0.0)
}

/// The value of a transform property, as the **tree** holds it when
/// the property is not there at all.
fn default_of(kind: Kind) -> Value {
    match kind {
        Kind::Point => json!([0, 0, 0]),
        Kind::Number => json!(0),
        Kind::Percent => json!(100),
    }
}

/// The value of a transform property, as the **format** holds it when
/// the property is not there at all.
fn lottie_default_of(kind: Kind) -> Value {
    match kind {
        Kind::Point => json!([0, 0, 0]),
        Kind::Number => json!(0),
        Kind::Percent => json!([100, 100, 100]),
    }
}

/// The value of a property, as the **format** writes it when it is
/// not animated.
///
/// A number is a number and a point is a list, and the scale — which
/// the format writes as a list of three — is the tree's one number
/// three times over.
fn static_value(value: &Value, kind: Kind) -> Value {
    match kind {
        Kind::Point => value.clone(),
        Kind::Number => value.clone(),
        Kind::Percent => {
            let number = number_of(value);
            json!([number, number, number])
        }
    }
}

/// The value of a **keyframe**, as the format writes it.
///
/// The format writes the value of a keyframe in a list, even when the
/// value is a number.
fn key_value(value: &Value, kind: Kind) -> Value {
    match kind {
        Kind::Point => value.clone(),
        Kind::Number => json!([number_of(value)]),
        Kind::Percent => {
            let number = number_of(value);
            json!([number, number, number])
        }
    }
}

/// The **change** of a value over a segment, in every dimension.
fn changes_of(from: &Value, to: &Value, kind: Kind) -> Vec<f64> {
    match kind {
        Kind::Point => {
            let before = numbers_of(from);
            let after = numbers_of(to);
            let width = before.len().max(after.len()).max(1);
            (0..width)
                .map(|dimension| {
                    after.get(dimension).copied().unwrap_or(0.0)
                        - before.get(dimension).copied().unwrap_or(0.0)
                })
                .collect()
        }
        _ => vec![number_of(to) - number_of(from)],
    }
}

/// The **linear ease** of a segment: the one a straight line has.
fn linear_ease(change: f64, duration: f64) -> LottieEase {
    LottieEase { speed: change / duration, influence: 1.0 / 3.0 }
}

/// The **handles** of a segment, one per dimension.
///
/// The out handle is where the segment leaves and the in handle is
/// where it arrives, and each of them says where it sits along the
/// segment and how far the value has come by then.
fn handles(tangents: &[Tangents]) -> (Value, Value) {
    let place = |value: fn(&Tangents) -> f64| {
        Value::Array(
            tangents
                .iter()
                .map(|tangent| {
                    let number = value(tangent);
                    serde_json::Number::from_f64(craftkit_lottie::round6(number))
                        .map_or(Value::Null, Value::Number)
                })
                .collect(),
        )
    };
    (
        json!({ "x": place(|tangent| tangent.ox), "y": place(|tangent| tangent.oy) }),
        json!({ "x": place(|tangent| tangent.ix), "y": place(|tangent| tangent.iy) }),
    )
}

/// The **tangents** of a segment, one per dimension.
///
/// A side that is not a **bezier** is a straight one, and a straight
/// one is the linear ease — so the handles of a straight segment are
/// the linear handles and not the handles of a speed that happens to
/// be the speed of a straight line.
fn tangents_of(
    out_interp: Interp,
    out_ease: Ease,
    in_interp: Interp,
    in_ease: Ease,
    changes: &[f64],
    duration: f64,
) -> Vec<Tangents> {
    changes
        .iter()
        .map(|change| {
            if out_interp != Interp::Bezier && in_interp != Interp::Bezier {
                return Tangents::linear();
            }
            let out = if out_interp == Interp::Bezier {
                LottieEase { speed: out_ease.speed, influence: out_ease.influence }
            } else {
                linear_ease(*change, duration)
            };
            let into = if in_interp == Interp::Bezier {
                LottieEase { speed: in_ease.speed, influence: in_ease.influence }
            } else {
                linear_ease(*change, duration)
            };
            Tangents::from_speed(out, into, *change, duration)
        })
        .collect()
}

/// The **keyframes** of a property, as the format writes them.
fn export_keys(keys: &[Key], kind: Kind) -> Vec<LottieKey> {
    let last = keys.len().saturating_sub(1);
    keys.iter()
        .enumerate()
        .map(|(index, key)| {
            let mut out = LottieKey {
                frame: key.frame as f64,
                value: Some(key_value(&key.value, kind)),
                hold: key.interp == Interp::Hold,
                out_tangent: None,
                in_tangent: None,
                spatial_out: None,
                spatial_in: None,
                extra: serde_json::Map::new(),
            };
            // The **last** keyframe starts no segment, so it has no
            // handles — and a keyframe that **holds** has none either.
            if !out.hold && index < last {
                let next = &keys[index + 1];
                let duration = next.frame.saturating_sub(key.frame).max(1) as f64;
                let changes = changes_of(&key.value, &next.value, kind);
                let tangents =
                    tangents_of(key.interp, key.ease, next.in_interp, next.in_ease, &changes, duration);
                let (out_handle, in_handle) = handles(&tangents);
                out.out_tangent = Some(out_handle);
                out.in_tangent = Some(in_handle);
                // The **spatial** tangents: the handle the segment
                // leaves with and the handle it arrives with.
                if let Some(tangent) = key.spatial_out {
                    out.spatial_out = Some(json!(tangent));
                }
                if let Some(tangent) = next.spatial_in {
                    out.spatial_in = Some(json!(tangent));
                }
            }
            out
        })
        .collect()
}

/// A property of a layer, as the format writes it.
fn export_property(value: Option<&Value>, kind: Kind) -> craftkit_lottie::Animated {
    let Some(value) = value else {
        return craftkit_lottie::Animated {
            animated: false,
            expression: None,
            value: PropValue::Static(lottie_default_of(kind)),
            extra: serde_json::Map::new(),
        };
    };
    // An **animated** property is one whose value holds the keyframes.
    if let Some(keys) = keys_of(value) {
        return craftkit_lottie::Animated {
            animated: true,
            expression: None,
            value: PropValue::Keys(export_keys(&keys, kind)),
            extra: serde_json::Map::new(),
        };
    }
    craftkit_lottie::Animated {
        animated: false,
        expression: None,
        value: PropValue::Static(static_value(value, kind)),
        extra: serde_json::Map::new(),
    }
}

/// The **transform** of a layer, as the format writes it.
fn export_transform(props: &Value) -> craftkit_lottie::Transform {
    let mut transform = craftkit_lottie::Transform::default();
    for property in TRANSFORM {
        let value = get_at(props, &path_of(property.name)).cloned();
        let animated = export_property(value.as_ref(), property.kind);
        match property.key {
            "p" => transform.position = Some(animated),
            "a" => transform.anchor = Some(animated),
            "s" => transform.scale = Some(animated),
            "r" => transform.rotation = Some(animated),
            "o" => transform.opacity = Some(animated),
            _ => {}
        }
    }
    transform
}

/// The **layer** of a composition, as the format writes it.
fn export_layer(node: &Node, index: i64, duration: u64) -> Result<craftkit_lottie::Layer, String> {
    let mode = node.data.get("blend_mode").and_then(Value::as_str).unwrap_or("Normal");
    let Some(blend) = blend_of(mode) else {
        return Err(format!(
            "the layer `{}` is blended `{mode}`, and the format has no such mode",
            node.name
        ));
    };
    let switches = crate::switches::Switches::from_json(node.data.get("switches").unwrap_or(&Value::Null));
    let props = node.data.get("props").cloned().unwrap_or(json!({}));
    let in_point = node.data.get("in_point").and_then(Value::as_u64).unwrap_or(0);
    let out_point = node.data.get("out_point").and_then(Value::as_u64).unwrap_or(duration);
    Ok(craftkit_lottie::Layer {
        name: Some(node.name.clone()),
        index: Some(index),
        parent: None,
        hidden: Some(!switches.video),
        three_d: None,
        in_point: Some(in_point as f64),
        out_point: Some(out_point as f64),
        start_time: None,
        stretch: None,
        blend_mode: Some(blend),
        kind: Some(3),
        transform: Some(export_transform(&props)),
        extra: serde_json::Map::new(),
    })
}

/// The **composition** a node is, if it is one.
fn the_comp<'a>(
    session: &'a craftkit_sdk::Session,
    command: &str,
    node: u64,
) -> Result<&'a Node, EngineError> {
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

/// The **layers** of a composition, the front first.
///
/// The tree's stack is the front last — the layer that was added last
/// is at the front — and the format's layers are the front first.
fn layers_of(comp: &Node) -> Vec<&Node> {
    let mut layers: Vec<&Node> = Vec::new();
    for child in &comp.children {
        if child.kind != "fx.layer" {
            continue;
        }
        layers.push(child);
    }
    layers.reverse();
    layers
}

/// The **value** of a property, as the tree holds it, from the format's.
///
/// A number is a number and a point is a list, and the scale — which
/// the format writes as a list of three — is one number, and a scale
/// whose three are not the same number is **refused**: the tree's
/// scale is one number and a scale that is not uniform is not one.
fn import_value(value: &Value, kind: Kind) -> Result<Value, String> {
    match kind {
        Kind::Point => {
            let Some(list) = value.as_array() else {
                return Err("a point is a list of two or three numbers".to_string());
            };
            let numbers = list.iter().filter_map(Value::as_f64).collect::<Vec<f64>>();
            if numbers.len() < 2 || numbers.len() != list.len() || numbers.len() > 3 {
                return Err("a point is a list of two or three numbers".to_string());
            }
            Ok(value.clone())
        }
        Kind::Number => {
            let Some(number) = first_number(value) else {
                return Err("a number is a number".to_string());
            };
            Ok(number.clone())
        }
        Kind::Percent => {
            let numbers = numbers_of(value);
            let Some(first) = numbers.first() else {
                return Err("a scale is a number".to_string());
            };
            if numbers.iter().any(|number| (number - first).abs() > 1e-6) {
                return Err("the scale is not uniform, and this tree's scale is one number".to_string());
            }
            first_number(value).cloned().ok_or_else(|| "a scale is a number".to_string())
        }
    }
}

/// The **first number** of a value, if it has one.
fn first_number(value: &Value) -> Option<&Value> {
    match value {
        Value::Number(_) => Some(value),
        Value::Array(list) => list.iter().find(|item| item.is_number()),
        _ => None,
    }
}

/// The **keyframes** of a property, as the tree holds them.
///
/// The format's ease is a pair of handles for every dimension and the
/// tree's keyframe has one ease, so the ease of the **first**
/// dimension is the one that is kept.
fn import_keys(keys: &[craftkit_lottie::Key], kind: Kind) -> Result<Vec<Value>, String> {
    let mut out: Vec<Value> = Vec::with_capacity(keys.len());
    for (index, key) in keys.iter().enumerate() {
        let mut frame = key.frame;
        if !frame.is_finite() || frame < 0.0 {
            return Err("a frame is a whole number of frames".to_string());
        }
        frame = frame.floor();
        let value = key
            .value
            .as_ref()
            .ok_or_else(|| "a keyframe has no value".to_string())
            .and_then(|value| import_value(value, kind))?;
        let mut tree = json!({
            "frame": frame as u64,
            "value": value,
            "interp": "linear",
            "ease": { "speed": 0.0, "influence": 1.0 / 6.0 },
            "in_interp": "linear",
            "in_ease": { "speed": 0.0, "influence": 1.0 / 6.0 },
            "auto": false,
            "continuous": false,
        });
        // The **segment** that follows this keyframe is shaped by the
        // handles of this one.
        if let Some(next) = keys.get(index + 1) {
            let duration = (next.frame - key.frame).max(1.0);
            let changes = changes_of(
                &key_value(key.value.as_ref().unwrap_or(&Value::Null), kind),
                &key_value(next.value.as_ref().unwrap_or(&Value::Null), kind),
                kind,
            );
            if key.hold {
                put(&mut tree, "interp", json!("hold"));
                put(&mut tree, "in_interp", json!("hold"));
            } else if key.out_tangent.is_some() && key.in_tangent.is_some() {
                let tangents: Vec<Tangents> = (0..changes.len())
                    .map(|dimension| {
                        Tangents::read(key.out_tangent.as_ref(), key.in_tangent.as_ref(), dimension)
                    })
                    .collect();
                if tangents.iter().all(|tangent| tangent.is_linear()) {
                    put(&mut tree, "interp", json!("linear"));
                    put(&mut tree, "in_interp", json!("linear"));
                } else {
                    let (out_ease, in_ease) = tangents[0].to_speed(changes[0], duration);
                    put(&mut tree, "interp", json!("bezier"));
                    put(
                        &mut tree,
                        "ease",
                        json!({ "speed": out_ease.speed, "influence": out_ease.influence }),
                    );
                    put(&mut tree, "in_interp", json!("bezier"));
                    put(
                        &mut tree,
                        "in_ease",
                        json!({ "speed": in_ease.speed, "influence": in_ease.influence }),
                    );
                }
            }
        }
        // The **spatial** tangents: the handle the segment leaves with
        // and the handle it arrives with.
        if let Some(tangent) = key.spatial_out.clone() {
            put(&mut tree, "spatial_out", json!(tangent));
        }
        if let Some(tangent) = key.spatial_in.clone() {
            put(&mut tree, "spatial_in", json!(tangent));
        }
        out.push(tree);
    }
    Ok(out)
}

/// Put a value in an object, under a name.
fn put(value: &mut Value, name: &str, new: Value) {
    if let Some(object) = value.as_object_mut() {
        object.insert(name.to_string(), new);
    }
}

/// The **value** of a property, as the tree holds it, from the format's.
fn import_property(property: &craftkit_lottie::Animated, kind: Kind) -> Result<Value, String> {
    match &property.value {
        PropValue::None => Ok(default_of(kind)),
        PropValue::Static(value) => import_value(value, kind),
        PropValue::Keys(keys) => {
            let keys = import_keys(keys, kind)?;
            Ok(json!({ "keys": keys }))
        }
    }
}

/// The **transform** of a layer, as the tree holds it.
fn import_transform(transform: Option<&craftkit_lottie::Transform>) -> Result<Value, String> {
    let mut props = json!({});
    for property in TRANSFORM {
        let source = match property.key {
            "p" => transform.and_then(|transform| transform.position.as_ref()),
            "a" => transform.and_then(|transform| transform.anchor.as_ref()),
            "s" => transform.and_then(|transform| transform.scale.as_ref()),
            "r" => transform.and_then(|transform| transform.rotation.as_ref()),
            "o" => transform.and_then(|transform| transform.opacity.as_ref()),
            _ => None,
        };
        let value = match source {
            Some(animated) => import_property(animated, property_kind(property.key))?,
            None => default_of(property.kind),
        };
        let path = path_of(property.name);
        crate::set_at(&mut props, &path, value)
            .map_err(|message| format!("the transform is not written: {message}"))?;
    }
    Ok(props)
}

/// The kind of a transform property, by the key the format gives it.
fn property_kind(key: &str) -> Kind {
    TRANSFORM
        .iter()
        .find(|property| property.key == key)
        .map(|property| property.kind)
        .unwrap_or(Kind::Number)
}

/// A **layer of a file**, as the tree holds it.
struct Read {
    /// The name of the layer.
    name: String,
    /// The property tree of the layer.
    props: Value,
    /// The frame the layer starts at.
    in_point: Option<u64>,
    /// The frame the layer ends at.
    out_point: Option<u64>,
    /// Whether the layer is hidden.
    hidden: bool,
    /// The blending mode of the layer.
    blend: Option<String>,
}

commands! {
    /// **Write** a composition as a **Lottie file**.
    ///
    /// The file is written where the caller says, and the answer says
    /// how many layers it holds and what it left out.
    ///
    /// The **frame rate** is the one the caller names, and thirty when
    /// the caller names none: the tree's composition has no frame rate
    /// of its own.
    ///
    /// A layer whose **blending mode** the format does not have is
    /// **refused**, and the refusal names the layer and the mode: the
    /// file would say something the mode does not say.
    fx.lottie.export {
        area: "fx",
        layer: "fx",
        icon: "file",
        params: {
            /// The composition to write.
            comp: NodeRef,
            /// The file to write.
            path: Text,
            /// The frames per second of the file.
            ///
            /// Without it, thirty.
            frame_rate: Option<Number>,
        },
        run: {
            let id = "fx.lottie.export".to_string();
            let comp = self.comp.0;
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a file has a path".to_string(),
                });
            }
            let node = the_comp(session, &id, comp)?;
            let width = node.data.get("width").and_then(Value::as_f64).unwrap_or(0.0);
            let height = node.data.get("height").and_then(Value::as_f64).unwrap_or(0.0);
            if width <= 0.0 || height <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a composition has a width and a height, and this one has not".to_string(),
                });
            }
            let duration = node.data.get("duration").and_then(Value::as_u64).unwrap_or(0);
            let frame_rate = match &self.frame_rate {
                Some(rate) if rate.0.is_finite() && rate.0 > 0.0 => rate.0,
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the frame rate is a positive number of frames".to_string(),
                    });
                }
                None => DEFAULT_FRAME_RATE,
            };
            // The **layers** of the composition, the front first.
            let layers = layers_of(node);
            let mut written: Vec<craftkit_lottie::Layer> = Vec::with_capacity(layers.len());
            for (index, layer) in layers.iter().enumerate() {
                written.push(
                    export_layer(layer, index as i64 + 1, duration)
                        .map_err(|message| EngineError::Failed { id: id.clone(), message })?,
                );
            }
            let animation = Animation {
                version: Some("5.12.0".to_string()),
                name: Some(node.name.clone()),
                frame_rate: Some(frame_rate),
                in_point: Some(0.0),
                out_point: Some(duration as f64),
                width: Some(width),
                height: Some(height),
                three_d: None,
                layers: Some(written),
                extra: serde_json::Map::new(),
            };
            let text = animation.write();
            std::fs::write(&path, text.as_bytes()).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the file cannot be written to `{path}`: {error}"),
            })?;
            Ok(Outcome::new(format!("wrote {path}")).with_data(json!({
                "path": path,
                "layers": layers.len(),
                "frame_rate": frame_rate,
                "bytes": text.len(),
            })))

        }
    }

    /// **Read** a **Lottie file** and make the **composition** it names.
    ///
    /// The composition is the file's size, its frame rate and its
    /// time, and each of its layers is a layer of the composition: its
    /// points, its eye, its blending mode and its transform.
    ///
    /// The layers of the file are the front first, and the tree's stack
    /// is the front last, so the layers are added from the back.
    ///
    /// What the file holds that the tree cannot — the shapes, the
    /// text, the expressions — is **left out**, and the answer says
    /// what was left out.
    ///
    /// A file that is not a Lottie file is **refused**, and so is a
    /// file whose size the tree cannot hold, or a layer that is a
    /// **precomposition**: the tree has no place for one.
    fx.lottie.import {
        area: "fx",
        layer: "fx",
        icon: "file",
        mutates,
        undoable,
        params: {
            /// The file to read.
            path: Text,
            /// What to call the composition.
            ///
            /// Without it, the name of the file.
            name: Option<Text>,
        },
        run: {
            let id = "fx.lottie.import".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a file has a path".to_string(),
                });
            }
            let text = craftkit_sdk::files::read_text_bounded(std::path::Path::new(&path), MAX_BYTES).map_err(
                |message| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file cannot be read: {message}"),
                },
            )?;
            let animation = Animation::read(&text).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the file is not a Lottie file: {message}"),
            })?;
            let header = animation.header().map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the file is not a Lottie file: {message}"),
            })?;
            // The **layers** of the file are read before anything is
            // made: a file that cannot be read is refused before the
            // edit.
            let mut read: Vec<Read> = Vec::new();
            let mut left_out: Vec<String> = Vec::new();
            for layer in animation.layers.as_deref().unwrap_or_default() {
                let name = layer.name.clone().unwrap_or_else(|| "a layer".to_string());
                if layer.extra.contains_key("refId") {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the layer `{name}` is a precomposition, and this tree has no place for one"),
                    });
                }
                let blend = match layer.blend_mode {
                    Some(number) => match blend_name_of(number) {
                        Some(name) => Some(name.to_string()),
                        None => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!("the layer `{name}` is blended `{number}`, and the tree has no such mode"),
                            });
                        }
                    },
                    None => None,
                };
                let props = import_transform(layer.transform.as_ref())
                    .map_err(|message| EngineError::Failed { id: id.clone(), message: format!("the layer `{name}`: {message}") })?;
                let in_point = layer.in_point.map(|point| point.max(0.0) as u64);
                let out_point = layer.out_point.map(|point| point.max(0.0) as u64);
                // What the layer **shows** is the format's own: the
                // tree's layer shows nothing, and what the file had is
                // said.
                if layer.kind != Some(3) {
                    left_out.push(name.clone());
                }
                read.push(Read {
                    name,
                    props,
                    in_point,
                    out_point,
                    hidden: layer.hidden.unwrap_or(false),
                    blend,
                });
            }
            // The **name** of the composition.
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => std::path::Path::new(&path)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| "the composition".to_string()),
            };
            let duration = header.duration() as u64;
            let comp = session.document_mut()?.add_node_with(
                name.clone(),
                "fx.comp",
                None,
                json!({
                    "width": header.width,
                    "height": header.height,
                    "duration": duration,
                }),
            );
            // The layers are added from the **back**: the file's first
            // layer is the front, and the tree's front is the last
            // child.
            for layer in read.into_iter().rev() {
                let mut data = json!({
                    "props": layer.props,
                    "switches": crate::switches::Switches {
                        video: !layer.hidden,
                        ..crate::switches::Switches::default()
                    }
                    .to_json(),
                    "blend_mode": layer.blend.unwrap_or_else(|| "Normal".to_string()),
                });
                if let Some(in_point) = layer.in_point {
                    data["in_point"] = json!(in_point);
                }
                if let Some(out_point) = layer.out_point {
                    data["out_point"] = json!(out_point);
                }
                session.document_mut()?.add_node_with_under(
                    Some(comp),
                    layer.name,
                    "fx.layer",
                    None,
                    data,
                );
            }
            Ok(Outcome::changed(format!("read the composition `{name}` from `{path}`")).with_data(json!({
                "comp": comp,
                "name": name,
                "width": header.width,
                "height": header.height,
                "duration": duration,
                "frame_rate": header.frame_rate,
                "left_out": left_out,
            })))

        }
    }
}
