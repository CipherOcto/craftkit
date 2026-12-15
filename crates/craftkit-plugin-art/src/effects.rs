//! The **effect stack** of an element.
//!
//! An element may carry a stack of **effects**: each entry is a type, a
//! set of parameters, and an **enabled** flag. The entries are applied in
//! order, so the order of the stack is part of what the element means.
//!
//! # What the port found
//!
//! - **An effect is a type and a table of parameters.** The upstream's
//!   built-in effects are definitions: a type, a name and a list of
//!   parameters, each with a default and a range. This crate carries the
//!   one built-in definition the upstream has — `blur`, with the one
//!   parameter `intensity` — and a type it does not know is refused by
//!   name.
//! - **Only a visual element has a stack.** The upstream's predicate names
//!   video, image, text, sticker and graphic; an audio element and an
//!   effect element have no effect stack, and asking one for one is
//!   refused by name.
//! - **The stack is in the element's payload**, in order, and each entry
//!   has an id of its own within the stack. Nothing about the stack is
//!   derived: the order is the order it was put in.
//! - **A parameter is checked against its definition**, not clamped: a
//!   name the effect does not have is refused, and a value outside the
//!   range the definition gives is refused too.
//!
//! # What it does not do
//!
//! - **The rendering of an effect is not here.** An effect is a rule on
//!   the pixels of an element, and the tree's rasteriser does not draw
//!   the art battery's elements yet; the stack says what would be applied.
//! - **The upstream's update of a whole map of parameters is one
//!   parameter at a time here**: `art.effect.set` sets one named
//!   parameter to one value.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::{self, json};
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Session, Text};

/// One **parameter** of an effect: its name, its default, and the range
/// it is allowed in.
struct ParamDef {
    key: &'static str,
    default: f64,
    min: f64,
    max: f64,
}

/// One **effect** this crate knows: its type and its parameters.
struct EffectDef {
    kind: &'static str,
    params: &'static [ParamDef],
}

/// The **blur** effect: one parameter, `intensity`, from 0 to 100.
const BLUR_PARAMS: &[ParamDef] = &[ParamDef { key: "intensity", default: 15.0, min: 0.0, max: 100.0 }];

/// The effects this crate knows. A type that is not here is refused by
/// name.
const EFFECTS: &[EffectDef] = &[EffectDef { kind: "blur", params: BLUR_PARAMS }];

/// The kinds of element that may carry an effect stack: the visual ones.
const VISUAL_KINDS: &[&str] = &[
    "art.element.video",
    "art.element.image",
    "art.element.text",
    "art.element.sticker",
    "art.element.graphic",
];

/// The effect a known type names.
fn definition(kind: &str, command: &str) -> Result<&'static EffectDef, EngineError> {
    EFFECTS.iter().find(|effect| effect.kind == kind).ok_or_else(|| EngineError::Failed {
        id: command.to_string(),
        message: format!("there is no effect of type `{kind}`"),
    })
}

/// The stack of an element, as it is stored in the payload.
fn stack_of(node: &craftkit_sdk::Node) -> Vec<serde_json::Value> {
    node.data.get("effects").and_then(|effects| effects.as_array()).cloned().unwrap_or_default()
}

/// Write the stack back into the element's payload.
fn set_stack(node: &mut craftkit_sdk::Node, stack: Vec<serde_json::Value>) {
    node.data["effects"] = json!(stack);
}

/// The node of an element that may carry a stack, and a refusal when it
/// is not one.
fn visual_element<'a>(
    session: &'a Session,
    id: u64,
    command: &str,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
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
    if !VISUAL_KINDS.contains(&node.kind.as_str()) {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("an element of kind `{}` has no effect stack", node.kind),
        });
    }
    Ok(node)
}

/// The index of an effect in a stack, and a refusal when it is not there.
fn index_of(stack: &[serde_json::Value], effect: u64, command: &str) -> Result<usize, EngineError> {
    stack.iter().position(|entry| entry.get("id").and_then(|id| id.as_u64()) == Some(effect)).ok_or_else(
        || EngineError::Failed {
            id: command.to_string(),
            message: format!("the element has no effect number {effect}"),
        },
    )
}

/// The id the next entry of a stack takes: one more than the largest id
/// in it, so that an id is never used twice.
fn next_id(stack: &[serde_json::Value]) -> u64 {
    stack.iter().filter_map(|entry| entry.get("id").and_then(|id| id.as_u64())).max().unwrap_or(0) + 1
}

/// **Add** an effect to an element's stack, at the end of it.
#[derive(Command)]
#[command(
    id = "art.effect.add",
    label = "Add effect",
    area = "art",
    layer = "art",
    icon = "plus",
    mutates,
    undoable
)]
pub struct AddEffect {
    /// The element.
    pub element: NodeRef,
    /// The type of the effect, such as `blur`.
    pub effect_type: Text,
}

impl AddEffect {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.effect.add";
        let id = self.element.0;
        let mut stack = stack_of(visual_element(session, id, ID)?);
        let def = definition(self.effect_type.0.trim(), ID)?;
        let params: serde_json::Map<String, serde_json::Value> =
            def.params.iter().map(|param| (param.key.to_string(), json!(param.default))).collect();
        let effect = next_id(&stack);
        stack.push(json!({
            "id": effect,
            "type": def.kind,
            "enabled": true,
            "params": serde_json::Value::Object(params),
        }));
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        set_stack(node, stack.clone());
        Ok(Outcome::changed(format!("added the effect {effect} of type `{}` to the element {id}", def.kind))
            .with_data(json!({ "element": id, "effect": effect, "type": def.kind, "effects": stack })))
    }
}

/// **Remove** an effect from an element's stack.
#[derive(Command)]
#[command(
    id = "art.effect.remove",
    label = "Remove effect",
    area = "art",
    layer = "art",
    icon = "minus",
    mutates,
    undoable
)]
pub struct RemoveEffect {
    /// The element.
    pub element: NodeRef,
    /// The effect, by its number in the stack.
    pub effect: Number,
}

impl RemoveEffect {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.effect.remove";
        let id = self.element.0;
        let effect = whole(self.effect, ID)?;
        let mut stack = stack_of(visual_element(session, id, ID)?);
        let index = index_of(&stack, effect, ID)?;
        stack.remove(index);
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        set_stack(node, stack.clone());
        Ok(Outcome::changed(format!("removed the effect {effect} from the element {id}"))
            .with_data(json!({ "element": id, "effect": effect, "effects": stack })))
    }
}

/// **Reorder** an element's effect stack: move the entry at `from` to
/// `to`.
#[derive(Command)]
#[command(
    id = "art.effect.reorder",
    label = "Reorder effects",
    area = "art",
    layer = "art",
    icon = "reorder",
    mutates,
    undoable
)]
pub struct ReorderEffects {
    /// The element.
    pub element: NodeRef,
    /// The place the effect is at now, counted from zero.
    pub from: Number,
    /// The place the effect goes to, counted from zero.
    pub to: Number,
}

impl ReorderEffects {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.effect.reorder";
        let id = self.element.0;
        let from = usize::try_from(whole(self.from, ID)?).unwrap_or(usize::MAX);
        let to = usize::try_from(whole(self.to, ID)?).unwrap_or(usize::MAX);
        let mut stack = stack_of(visual_element(session, id, ID)?);
        if from >= stack.len() || to >= stack.len() {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!(
                    "the stack has {} effect(s) and {from} and {to} are counted from zero",
                    stack.len()
                ),
            });
        }
        let moved = stack.remove(from);
        stack.insert(to, moved);
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        set_stack(node, stack.clone());
        Ok(Outcome::changed(format!("moved the effect at {from} to {to}"))
            .with_data(json!({ "element": id, "from": from, "to": to, "effects": stack })))
    }
}

/// **Toggle** an effect on or off, or say whether it is on.
#[derive(Command)]
#[command(
    id = "art.effect.toggle",
    label = "Toggle effect",
    area = "art",
    layer = "art",
    icon = "check",
    mutates,
    undoable
)]
pub struct ToggleEffect {
    /// The element.
    pub element: NodeRef,
    /// The effect, by its number in the stack.
    pub effect: Number,
    /// Whether the effect is enabled. When it is not given, the flag
    /// flips.
    pub enabled: Option<Bool>,
}

impl ToggleEffect {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.effect.toggle";
        let id = self.element.0;
        let effect = whole(self.effect, ID)?;
        let mut stack = stack_of(visual_element(session, id, ID)?);
        let index = index_of(&stack, effect, ID)?;
        let was = stack[index].get("enabled").and_then(|enabled| enabled.as_bool()).unwrap_or(false);
        let enabled = self.enabled.map(|enabled| enabled.0).unwrap_or(!was);
        stack[index]["enabled"] = json!(enabled);
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        set_stack(node, stack.clone());
        Ok(Outcome::changed(format!("the effect {effect} is {}", if enabled { "on" } else { "off" }))
            .with_data(json!({ "element": id, "effect": effect, "enabled": enabled, "effects": stack })))
    }
}

/// **Set** one parameter of an effect.
#[derive(Command)]
#[command(
    id = "art.effect.set",
    label = "Set effect parameter",
    area = "art",
    layer = "art",
    icon = "sliders",
    mutates,
    undoable
)]
pub struct SetEffectParam {
    /// The element.
    pub element: NodeRef,
    /// The effect, by its number in the stack.
    pub effect: Number,
    /// The parameter's name.
    pub param: Text,
    /// The value to set it to.
    pub value: Number,
}

impl SetEffectParam {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.effect.set";
        let id = self.element.0;
        let effect = whole(self.effect, ID)?;
        let key = self.param.0.trim().to_string();
        let value = self.value.0;
        let mut stack = stack_of(visual_element(session, id, ID)?);
        let index = index_of(&stack, effect, ID)?;
        let kind = stack[index].get("type").and_then(|kind| kind.as_str()).unwrap_or("").to_string();
        let def = definition(&kind, ID)?;
        let Some(param) = def.params.iter().find(|param| param.key == key) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("the effect `{kind}` has no parameter `{key}`"),
            });
        };
        if !value.is_finite() || value < param.min || value > param.max {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!(
                    "the parameter `{key}` of `{kind}` is from {} to {} and the value is {value}",
                    param.min, param.max
                ),
            });
        }
        stack[index]["params"][key.as_str()] = json!(value);
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        set_stack(node, stack.clone());
        Ok(Outcome::changed(format!("set the parameter `{key}` of the effect {effect} to {value}"))
            .with_data(
                json!({ "element": id, "effect": effect, "param": key, "value": value, "effects": stack }),
            ))
    }
}

/// A whole number, and not a fraction and not a NaN.
fn whole(value: Number, id: &str) -> Result<u64, EngineError> {
    if !value.0.is_finite() || value.0 < 0.0 || value.0.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a number here is a whole number and not a fraction".to_string(),
        });
    }
    Ok(value.0 as u64)
}
