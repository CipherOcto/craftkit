//! **Masks** on an element: the shape that says where an element shows.
//!
//! A mask is a shape over the element's box: **points** of a freeform path,
//! whether the mask is **inverted**, how far its edge is **feathered**,
//! and its **size** — a width and a height as fractions of the element's
//! own box. The masks live in the element's payload under `masks`.
//!
//! # What the port found
//!
//! - **Which elements may carry a mask is the upstream's predicate**: a
//!   video, an image and a graphic do; text, audio, sticker and effect
//!   elements do not, and asking one for a mask is refused by name.
//! - **A mask's numbers are fractions of the element's own box.** A point
//!   is a position from zero to one, and a size is a fraction above zero;
//!   a point outside the box is refused by name, not clamped to its edge.
//! - **A mask is created by its first point.** The upstream's masks come
//!   from presets and a freeform path; here a mask comes into being when
//!   its first point is put on it, and a mask that is not there is refused
//!   by name by the commands that change it.
//! - **Inversion flips when it is not told which way**, as the track
//!   flags of this battery do.
//!
//! # What it does not do
//!
//! - **The built-in mask shapes are not here.** The upstream has a
//!   rectangle, an ellipse, a heart, a diamond, a star and bars; the
//!   plan's mask has points, an inversion, a feather and a size, and a
//!   preset is a shape a later arc may fill the points from.
//! - **The stroke of a mask is not here**: the colour, the width and the
//!   alignment of the mask's outline are what a front end draws.
//! - **The mask is not rendered.** It says what would be shown; the
//!   rasteriser does not draw the art battery's elements yet.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::{Value, json};
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Session};

/// The kinds of element that may carry a mask: the upstream's predicate.
const MASKABLE_KINDS: &[&str] = &["art.element.video", "art.element.image", "art.element.graphic"];

/// A maskable element, and a refusal when the node is not one.
fn maskable<'a>(session: &'a Session, id: u64, command: &str) -> Result<&'a craftkit_sdk::Node, EngineError> {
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
    if !MASKABLE_KINDS.contains(&node.kind.as_str()) {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("an element of kind `{}` has no mask", node.kind),
        });
    }
    Ok(node)
}

/// The masks of an element, as they are stored in its payload.
fn masks_of(node: &craftkit_sdk::Node) -> Vec<Value> {
    node.data.get("masks").and_then(|masks| masks.as_array()).cloned().unwrap_or_default()
}

/// The index of a mask, and a refusal when it is not there.
fn index_of(masks: &[Value], mask: u64, command: &str) -> Result<usize, EngineError> {
    masks.iter().position(|entry| entry.get("id").and_then(|id| id.as_u64()) == Some(mask)).ok_or_else(|| {
        EngineError::Failed {
            id: command.to_string(),
            message: format!("the element has no mask numbered {mask}"),
        }
    })
}

/// The number the next mask takes: one more than the largest, so that a
/// number is never used twice.
fn next_id(masks: &[Value]) -> u64 {
    masks.iter().filter_map(|entry| entry.get("id").and_then(|id| id.as_u64())).max().unwrap_or(0) + 1
}

/// A number from zero to one: a position or a fraction of the box.
fn fraction(value: Number, what: &str, command: &str) -> Result<f64, EngineError> {
    let number = value.0;
    if !number.is_finite() || number < 0.0 || number > 1.0 {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!(
                "{what} is a fraction of the element's box, from zero to one, and this is {number}"
            ),
        });
    }
    Ok(number)
}

/// A fraction above zero: a size of the box.
fn above_zero(value: Number, what: &str, command: &str) -> Result<f64, EngineError> {
    let number = value.0;
    if !number.is_finite() || number <= 0.0 {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("{what} is a fraction of the element's box above zero, and this is {number}"),
        });
    }
    Ok(number)
}

/// Write the masks back into the element's payload.
fn set_masks(session: &mut Session, id: u64, masks: Vec<Value>, command: &str) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(id) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no element `{id}`"),
        });
    };
    node.data["masks"] = json!(masks);
    Ok(())
}

/// **Put a point** on a mask, creating the mask when its number is next.
#[derive(Command)]
#[command(
    id = "art.mask.point",
    label = "Mask point",
    area = "art",
    layer = "art",
    icon = "plus",
    mutates,
    undoable
)]
pub struct MaskPoint {
    /// The element.
    pub element: NodeRef,
    /// The mask, by its number.
    pub mask: Number,
    /// Where the point is across the element's box, from zero to one.
    pub x: Number,
    /// Where the point is down the element's box, from zero to one.
    pub y: Number,
}

impl MaskPoint {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.mask.point";
        let id = self.element.0;
        let node = maskable(session, id, ID)?;
        let x = fraction(self.x, "a point's x", ID)?;
        let y = fraction(self.y, "a point's y", ID)?;
        let number = super::whole(self.mask, ID, "a mask's number")?;
        if number == 0 {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: "masks are numbered from one".to_string(),
            });
        }
        let mut masks = masks_of(node);
        let index =
            match masks.iter().position(|entry| entry.get("id").and_then(|id| id.as_u64()) == Some(number)) {
                Some(index) => index,
                None if number == next_id(&masks) => {
                    masks.push(json!({
                        "id": number,
                        "points": [],
                        "inverted": false,
                        "feather": 0.0,
                        "width": 1.0,
                        "height": 1.0,
                    }));
                    masks.len() - 1
                }
                None => {
                    return Err(EngineError::Failed {
                        id: ID.to_string(),
                        message: format!("the element has no mask numbered {number}"),
                    });
                }
            };
        let point = json!({ "x": x, "y": y });
        if let Some(points) = masks[index].get_mut("points").and_then(|points| points.as_array_mut()) {
            points.push(point.clone());
        }
        set_masks(session, id, masks.clone(), ID)?;
        Ok(Outcome::changed(format!("the mask {number} has a point at ({x}, {y})"))
            .with_data(json!({ "element": id, "mask": number, "point": point, "masks": masks })))
    }
}

/// **Invert** a mask, or say whether it is inverted.
#[derive(Command)]
#[command(
    id = "art.mask.invert",
    label = "Invert mask",
    area = "art",
    layer = "art",
    icon = "invert",
    mutates,
    undoable
)]
pub struct MaskInvert {
    /// The element.
    pub element: NodeRef,
    /// The mask, by its number.
    pub mask: Number,
    /// Whether the mask is inverted. When it is not given, it flips.
    pub inverted: Option<Bool>,
}

impl MaskInvert {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.mask.invert";
        let id = self.element.0;
        let node = maskable(session, id, ID)?;
        let number = super::whole(self.mask, ID, "a mask's number")?;
        let mut masks = masks_of(node);
        let index = index_of(&masks, number, ID)?;
        let was = masks[index].get("inverted").and_then(|inverted| inverted.as_bool()).unwrap_or(false);
        let inverted = self.inverted.map(|inverted| inverted.0).unwrap_or(!was);
        if let Some(entry) = masks[index].as_object_mut() {
            entry.insert("inverted".to_string(), json!(inverted));
        }
        set_masks(session, id, masks.clone(), ID)?;
        Ok(Outcome::changed(format!(
            "the mask {number} is {}",
            if inverted { "inverted" } else { "not inverted" }
        ))
        .with_data(json!({
            "element": id,
            "mask": number,
            "inverted": inverted,
            "masks": masks,
        })))
    }
}

/// **Feather** a mask's edge.
#[derive(Command)]
#[command(
    id = "art.mask.feather",
    label = "Mask feather",
    area = "art",
    layer = "art",
    icon = "feather",
    mutates,
    undoable
)]
pub struct MaskFeather {
    /// The element.
    pub element: NodeRef,
    /// The mask, by its number.
    pub mask: Number,
    /// How soft the edge is, from zero up.
    pub feather: Number,
}

impl MaskFeather {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.mask.feather";
        let id = self.element.0;
        let node = maskable(session, id, ID)?;
        let number = super::whole(self.mask, ID, "a mask's number")?;
        let feather = self.feather.0;
        if !feather.is_finite() || feather < 0.0 {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("a feather is a number from zero up, and this is {feather}"),
            });
        }
        let mut masks = masks_of(node);
        let index = index_of(&masks, number, ID)?;
        if let Some(entry) = masks[index].as_object_mut() {
            entry.insert("feather".to_string(), json!(feather));
        }
        set_masks(session, id, masks.clone(), ID)?;
        Ok(Outcome::changed(format!("the mask {number} is feathered by {feather}"))
            .with_data(json!({ "element": id, "mask": number, "feather": feather, "masks": masks })))
    }
}

/// **Size** a mask: its width and its height, as fractions of the box.
#[derive(Command)]
#[command(
    id = "art.mask.size",
    label = "Mask size",
    area = "art",
    layer = "art",
    icon = "resize",
    mutates,
    undoable
)]
pub struct MaskSize {
    /// The element.
    pub element: NodeRef,
    /// The mask, by its number.
    pub mask: Number,
    /// How wide the mask is, as a fraction of the element's box.
    pub width: Number,
    /// How tall the mask is, as a fraction of the element's box.
    pub height: Number,
}

impl MaskSize {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.mask.size";
        let id = self.element.0;
        let node = maskable(session, id, ID)?;
        let number = super::whole(self.mask, ID, "a mask's number")?;
        let width = above_zero(self.width, "a width", ID)?;
        let height = above_zero(self.height, "a height", ID)?;
        let mut masks = masks_of(node);
        let index = index_of(&masks, number, ID)?;
        if let Some(entry) = masks[index].as_object_mut() {
            entry.insert("width".to_string(), json!(width));
            entry.insert("height".to_string(), json!(height));
        }
        set_masks(session, id, masks.clone(), ID)?;
        Ok(Outcome::changed(format!("the mask {number} is {width} by {height}")).with_data(
            json!({ "element": id, "mask": number, "width": width, "height": height, "masks": masks }),
        ))
    }
}
