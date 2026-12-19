//! The **separations** the ink divides into.
//!
//! An ink drawing has one colour, and the ink of a drawing divides into the
//! **separations** of the colours it is drawn in: one separation for each
//! colour, holding the drawings of that colour and covering the box they
//! fill. Ink of one colour divides into one separation and no more.
//!
//! Each separation is a node of its own — a picture of one colour — and its
//! facts report the colour, the ink drawings it holds and how many there
//! are. An ink drawing whose place is not set and no ink at all are refused.

use craftkit_derive::{Command, NodeKind};

use craftkit_sdk::document::{Canvas, Colour, Document};
use craftkit_sdk::format::FormatValue;
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, Outcome, Rect, Session};

use crate::ink::InkNode;

/// A **separation**: one colour of the ink, and the drawings of it.
#[derive(NodeKind)]
#[node_kind(kind = "image.separation", label = "Separation", layer = "image", evaluates)]
pub struct SeparationKind;

impl SeparationKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a separation **means**: the colour, the ink drawings it holds
    /// and how many there are.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let inks = node.data.get("inks").cloned().unwrap_or_else(|| json!([]));
        let count = inks.as_array().map(|inks| inks.len()).unwrap_or(0);
        Some(json!({
            "colour": node.data.get("colour").cloned().unwrap_or(Json::Null),
            "inks": inks,
            "count": count,
        }))
    }
}

/// A **channel** of a colour, as a byte from zero to two hundred and
/// fifty-five.
fn channel(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A colour as `#rrggbb`.
fn hex_of(colour: Colour) -> String {
    format!("#{:02x}{:02x}{:02x}", channel(colour.0[0]), channel(colour.0[1]), channel(colour.0[2]))
}

/// **Separate** the ink into the separations of its colours.
///
/// The ink drawings of the document are grouped by their colour, in the
/// order they are found, and each colour becomes a separation node of its
/// own holding the drawings of that colour and the box they fill.
#[derive(Command)]
#[command(id = "image.ink.separate", area = "image", layer = "image", icon = "brush", mutates, undoable)]
pub struct InkSeparate {
    /// The ink drawings to separate, as a list of ids; none separates every
    /// ink drawing of the document.
    pub inks: Option<Json>,
}

impl InkSeparate {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "image.ink.separate".to_string();
        // The **ink** to separate: the drawings that were named, or every
        // ink drawing of the document.
        let targets: Vec<u64> = match &self.inks {
            Some(value) => {
                let Some(list) = value.as_array() else {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("{value} is not a list of ink drawings: a separation takes a list"),
                    });
                };
                if list.is_empty() {
                    return Err(EngineError::Failed {
                        id,
                        message: "there is no ink to separate".to_string(),
                    });
                }
                let mut targets: Vec<u64> = Vec::with_capacity(list.len());
                for entry in list {
                    let Some(ink_id) = entry.as_u64() else {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "{entry} is not an ink drawing: an ink drawing is named by its id"
                            ),
                        });
                    };
                    let Some(node) = session.document().node(ink_id) else {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("there is no ink drawing `{ink_id}`"),
                        });
                    };
                    if node.kind != "image.ink" {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "the node `{ink_id}` is a `{}` and not an ink drawing",
                                node.kind
                            ),
                        });
                    }
                    targets.push(ink_id);
                }
                targets
            }
            None => session
                .document()
                .walk()
                .filter(|node| node.kind == "image.ink")
                .map(|node| node.id)
                .collect(),
        };
        if targets.is_empty() {
            return Err(EngineError::Failed { id, message: "there is no ink to separate".to_string() });
        }
        // The **ink** of the document: each drawing's colour and the box it
        // fills.
        let mut groups: Vec<(String, Vec<u64>, [f64; 4])> = Vec::new();
        for ink_id in targets {
            let Some(node) = session.document().node(ink_id).cloned() else { continue };
            let Ok(ink) = InkNode::from_json(&node.data) else { continue };
            let Some(rect) = node.rect else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the ink drawing `{}` has no place to separate", node.name),
                });
            };
            let colour = hex_of(ink.colour);
            let bounds = [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h];
            if let Some(group) = groups.iter_mut().find(|group| group.0 == colour) {
                group.1.push(node.id);
                group.2[0] = group.2[0].min(bounds[0]);
                group.2[1] = group.2[1].min(bounds[1]);
                group.2[2] = group.2[2].max(bounds[2]);
                group.2[3] = group.2[3].max(bounds[3]);
            } else {
                groups.push((colour, vec![node.id], bounds));
            }
        }
        if groups.is_empty() {
            return Err(EngineError::Failed { id, message: "there is no ink to separate".to_string() });
        }
        let mut separations: Vec<Json> = Vec::with_capacity(groups.len());
        for (colour, inks, bounds) in &groups {
            let name = format!("separation {colour}");
            let rect = Rect::new(
                bounds[0],
                bounds[1],
                (bounds[2] - bounds[0]).max(1.0),
                (bounds[3] - bounds[1]).max(1.0),
            );
            let separation = session.document_mut()?.add_node_with(
                name.clone(),
                "image.separation",
                Some(rect),
                json!({ "colour": colour, "inks": inks }),
            );
            separations.push(json!({
                "id": separation,
                "name": name,
                "colour": colour,
                "inks": inks,
            }));
        }
        Ok(Outcome::changed(format!("separated the ink into {} separation(s)", separations.len())).with_data(
            json!({
                "separations": separations,
                "count": separations.len(),
            }),
        ))
    }
}
