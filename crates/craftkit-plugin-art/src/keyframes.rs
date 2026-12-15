//! **Keyframes** on an element's animatable parameters.
//!
//! An element's parameter may be animated: the parameter's **channel** is
//! a list of keyframes, each a time and a value, kept in order of time.
//! The channel lives in the element's payload under `animations`, the way
//! the effects and the masks do.
//!
//! # What the port found
//!
//! - **A keyframe's time is a point inside the element**, relative to the
//!   element's start, in ticks. A time before the start or past the end
//!   of the element is refused by name, not clamped to the end.
//! - **A parameter is a name the crate knows.** The upstream's animatable
//!   paths are transform, opacity, volume, colour and the background
//!   padding, offset and corner radius; a path the crate does not know is
//!   refused by name.
//! - **A numeric parameter takes a number, and a colour parameter takes a
//!   colour.** The value is checked against the parameter's kind, and a
//!   value of the wrong kind is refused by name.
//! - **An upsert is one keyframe per time.** Putting a keyframe at a time
//!   that already has one replaces that one; the keys are kept in order
//!   of time.
//! - **A retime does not collide.** Moving a keyframe onto the time of
//!   another keyframe of the same channel is refused by name, so a
//!   channel never holds two keys at one time.
//! - **The upstream's easing curves are not carried here.** An
//!   interpolation is `linear` or `hold`; the tangent modes and the
//!   bezier handles of the upstream are a later arc.
//!
//! # What it does not do
//!
//! - **The value of a parameter at a time of the timeline is not
//!   evaluated here**: the channel says what the parameter was set to at
//!   its keyframes, and the evaluator that reads a channel at a time is
//!   not this battery's yet.
//! - **The effect-parameter channels of the upstream are not here**: a
//!   keyframe animates a parameter of the element, not one of its
//!   effects' parameters.
//! - **Removing the last keyframe of a channel leaves the parameter as it
//!   was**: the upstream keeps the value the playhead showed. Here the
//!   channel goes and nothing is written to the element's own fields.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::{Map, Value, json};
use craftkit_sdk::{Colour, EngineError, NodeRef, Number, Outcome, Session, Text};

/// The parameters whose value is a **number**.
const NUMERIC_PATHS: &[&str] = &[
    "transform.positionX",
    "transform.positionY",
    "transform.scaleX",
    "transform.scaleY",
    "transform.rotate",
    "opacity",
    "volume",
    "background.paddingX",
    "background.paddingY",
    "background.offsetX",
    "background.offsetY",
    "background.cornerRadius",
];

/// The parameters whose value is a **colour**, written `#rrggbb`.
const COLOUR_PATHS: &[&str] = &["color", "background.color"];

/// The interpolations a keyframe may have.
const INTERPOLATIONS: &[&str] = &["linear", "hold"];

/// What kind of value a parameter takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Number,
    Colour,
}

/// The kind of value a path takes, and a refusal when the crate does not
/// know the path.
fn kind_of(path: &str, command: &str) -> Result<Kind, EngineError> {
    if NUMERIC_PATHS.contains(&path) {
        return Ok(Kind::Number);
    }
    if COLOUR_PATHS.contains(&path) {
        return Ok(Kind::Colour);
    }
    Err(EngineError::Failed {
        id: command.to_string(),
        message: format!(
            "there is no animatable parameter `{path}`: a keyframe animates a transform, opacity, \
             volume, a colour or a background measure"
        ),
    })
}

/// An interpolation, and a refusal when the crate does not know it.
fn interpolation_of(text: &str, command: &str) -> Result<String, EngineError> {
    let name = text.trim();
    if !INTERPOLATIONS.contains(&name) {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no interpolation `{name}`: interpolation is linear or hold"),
        });
    }
    Ok(name.to_string())
}

/// A value checked against the kind of the parameter it is for.
fn checked_value(path: &str, kind: Kind, value: &Value, command: &str) -> Result<Value, EngineError> {
    match kind {
        Kind::Number => match value.as_f64() {
            Some(number) if value.is_number() && number.is_finite() => Ok(json!(number)),
            _ => Err(EngineError::Failed {
                id: command.to_string(),
                message: format!("the parameter `{path}` takes a number, and this is not one"),
            }),
        },
        Kind::Colour => {
            let text =
                value.as_str().map(|text| text.trim().to_lowercase()).ok_or_else(|| EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the parameter `{path}` takes a colour written `#rrggbb`"),
                })?;
            Colour::from_hex(&text).map_err(|message| EngineError::Failed {
                id: command.to_string(),
                message: format!("the parameter `{path}` takes a colour, and {message}"),
            })?;
            Ok(json!(text))
        }
    }
}

/// The element a keyframe command is about, and a refusal when the node
/// is not one.
fn element<'a>(session: &'a Session, id: u64, command: &str) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(node) = session.document().node(id) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no element `{id}`"),
        });
    };
    if !node.kind.starts_with("art.element.") {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("`{id}` is not an element"),
        });
    }
    Ok(node)
}

/// The channels in an element's payload.
fn animations_of(node: &craftkit_sdk::Node) -> Map<String, Value> {
    node.data.get("animations").and_then(|animations| animations.as_object()).cloned().unwrap_or_default()
}

/// The keys of one channel, in order of time.
fn keys_of(animations: &Map<String, Value>, path: &str) -> Vec<Value> {
    animations
        .get(path)
        .and_then(|channel| channel.get("keys"))
        .and_then(|keys| keys.as_array())
        .cloned()
        .unwrap_or_default()
}

/// Write a channel back into the animations, and remove it when it has
/// no keys left.
fn set_keys(animations: &mut Map<String, Value>, path: &str, keys: Vec<Value>) {
    if keys.is_empty() {
        animations.remove(path);
    } else {
        animations.insert(path.to_string(), json!({ "keys": keys }));
    }
}

/// The id the next key of a channel takes: one more than the largest id
/// in it, so that an id is never used twice.
fn next_id(keys: &[Value]) -> u64 {
    keys.iter().filter_map(|key| key.get("id").and_then(|id| id.as_u64())).max().unwrap_or(0) + 1
}

/// The index of a key in a channel, and a refusal when it is not there.
fn index_of(keys: &[Value], keyframe: u64, command: &str) -> Result<usize, EngineError> {
    keys.iter().position(|key| key.get("id").and_then(|id| id.as_u64()) == Some(keyframe)).ok_or_else(|| {
        EngineError::Failed {
            id: command.to_string(),
            message: format!("the channel has no keyframe numbered {keyframe}"),
        }
    })
}

/// A time inside the element, in ticks from its start, and a refusal when
/// it is not one.
fn inside(element: &craftkit_sdk::Node, time: Number, command: &str) -> Result<u64, EngineError> {
    let at = super::whole(time, command, "a keyframe's time")?;
    let duration = super::timeline_duration(element);
    if at > duration {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("a keyframe's time is inside the element, which is {duration} ticks long"),
        });
    }
    Ok(at)
}

/// **Put** a keyframe on a parameter of an element, at a time.
///
/// A keyframe that is already at the time is replaced; the keys are kept
/// in order of time.
#[derive(Command)]
#[command(
    id = "art.keyframe.upsert",
    label = "Set keyframe",
    area = "art",
    layer = "art",
    icon = "key",
    mutates,
    undoable
)]
pub struct UpsertKeyframe {
    /// The element.
    pub element: NodeRef,
    /// The parameter: `opacity`, `volume`, `transform.scaleX`, `color`, …
    pub path: Text,
    /// When, in ticks from the element's start.
    pub time: Number,
    /// The value at that time: a number, or a colour written `#rrggbb`.
    pub value: Value,
    /// How the value moves on from this keyframe: `linear` or `hold`.
    pub interpolation: Option<Text>,
}

impl UpsertKeyframe {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.keyframe.upsert";
        let id = self.element.0;
        let node = element(session, id, ID)?;
        let path = self.path.0.trim().to_string();
        let kind = kind_of(&path, ID)?;
        let value = checked_value(&path, kind, &self.value, ID)?;
        let interpolation = match &self.interpolation {
            Some(interpolation) => interpolation_of(&interpolation.0, ID)?,
            None => "linear".to_string(),
        };
        let at = inside(node, self.time, ID)?;
        let mut animations = animations_of(node);
        let mut keys = keys_of(&animations, &path);
        let (number, key) =
            match keys.iter().position(|key| key.get("time").and_then(|t| t.as_u64()) == Some(at)) {
                Some(index) => {
                    let number =
                        keys[index].get("id").and_then(|id| id.as_u64()).unwrap_or_else(|| next_id(&keys));
                    let key = json!({
                        "id": number,
                        "time": at,
                        "value": value,
                        "interpolation": interpolation,
                    });
                    keys[index] = key.clone();
                    (number, key)
                }
                None => {
                    let number = next_id(&keys);
                    let key = json!({
                        "id": number,
                        "time": at,
                        "value": value,
                        "interpolation": interpolation,
                    });
                    keys.push(key.clone());
                    (number, key)
                }
            };
        keys.sort_by_key(|key| key.get("time").and_then(|t| t.as_u64()).unwrap_or(0));
        set_keys(&mut animations, &path, keys.clone());
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        node.data["animations"] = Value::Object(animations);
        Ok(Outcome::changed(format!("the keyframe {number} on `{path}` is at {at}")).with_data(json!({
            "element": id,
            "path": path,
            "keyframe": key,
            "keys": keys,
        })))
    }
}

/// **Move** a keyframe to another time.
#[derive(Command)]
#[command(
    id = "art.keyframe.retime",
    label = "Move keyframe",
    area = "art",
    layer = "art",
    icon = "move",
    mutates,
    undoable
)]
pub struct RetimeKeyframe {
    /// The element.
    pub element: NodeRef,
    /// The parameter.
    pub path: Text,
    /// The keyframe, by its number in the channel.
    pub keyframe: Number,
    /// The new time, in ticks from the element's start.
    pub time: Number,
}

impl RetimeKeyframe {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.keyframe.retime";
        let id = self.element.0;
        let node = element(session, id, ID)?;
        let path = self.path.0.trim().to_string();
        kind_of(&path, ID)?;
        let keyframe = super::whole(self.keyframe, ID, "a keyframe's number")?;
        let at = inside(node, self.time, ID)?;
        let mut animations = animations_of(node);
        let mut keys = keys_of(&animations, &path);
        let index = index_of(&keys, keyframe, ID)?;
        if keys
            .iter()
            .enumerate()
            .any(|(other, key)| other != index && key.get("time").and_then(|time| time.as_u64()) == Some(at))
        {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("the channel already has a keyframe at {at}"),
            });
        }
        if let Some(key) = keys[index].as_object_mut() {
            key.insert("time".to_string(), json!(at));
        }
        keys.sort_by_key(|key| key.get("time").and_then(|t| t.as_u64()).unwrap_or(0));
        let moved =
            keys.iter().find(|key| key.get("id").and_then(|id| id.as_u64()) == Some(keyframe)).cloned();
        set_keys(&mut animations, &path, keys.clone());
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        node.data["animations"] = Value::Object(animations);
        Ok(Outcome::changed(format!("the keyframe {keyframe} on `{path}` is at {at}")).with_data(json!({
            "element": id,
            "path": path,
            "keyframe": moved,
            "keys": keys,
        })))
    }
}

/// **Remove** a keyframe from a parameter of an element.
#[derive(Command)]
#[command(
    id = "art.keyframe.remove",
    label = "Remove keyframe",
    area = "art",
    layer = "art",
    icon = "minus",
    mutates,
    undoable
)]
pub struct RemoveKeyframe {
    /// The element.
    pub element: NodeRef,
    /// The parameter.
    pub path: Text,
    /// The keyframe, by its number in the channel.
    pub keyframe: Number,
}

impl RemoveKeyframe {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.keyframe.remove";
        let id = self.element.0;
        let node = element(session, id, ID)?;
        let path = self.path.0.trim().to_string();
        kind_of(&path, ID)?;
        let keyframe = super::whole(self.keyframe, ID, "a keyframe's number")?;
        let mut animations = animations_of(node);
        let mut keys = keys_of(&animations, &path);
        let index = index_of(&keys, keyframe, ID)?;
        let removed = keys.remove(index);
        set_keys(&mut animations, &path, keys.clone());
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        node.data["animations"] = Value::Object(animations);
        Ok(Outcome::changed(format!("removed the keyframe {keyframe} from `{path}`")).with_data(json!({
            "element": id,
            "path": path,
            "keyframe": removed,
            "keys": keys,
        })))
    }
}
