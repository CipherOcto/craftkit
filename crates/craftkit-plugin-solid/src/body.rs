//! The **body**: a list of features, rebuilt from the list and never stored as
//! a shape.
//!
//! The port of the solid modeller's model is the feature list, and the body
//! is what the list **rebuilds**: the same list rebuilds the same body, a
//! changed feature changes the body, and a list that cannot be built is
//! refused rather than half-built.
//!
//! # The rules
//!
//! - a **feature** is a node under the document, of a kind from the closed
//!   table `box` or `cylinder`, holding its values;
//! - a **box** has a `length`, a `width` and a `height`;
//! - a **cylinder** has a `radius` and a `height`;
//! - a feature may be **placed** at an `x`, a `y` and a `z`; a feature that
//!   says nothing sits at the origin;
//! - a **length** is a finite number above zero, and a **place** is a finite
//!   number — a value that is neither is refused;
//! - an **unknown kind**, an unknown value, a missing value and a value that
//!   is not a number are refused **by name**;
//! - a **body** is rebuilt from the feature list every time it is asked for:
//!   its solids, its volume, its surface area and its bounds are **derived**,
//!   and the body is never stored as a shape;
//! - a feature list that **cannot be built** — empty, too long, or holding a
//!   feature that does not build — is refused, and nothing is half-built;
//! - the body is a **compound body**: the solids of its features, with volume
//!   and surface area summed and bounds the union of the bounds of the solids.

use std::f64::consts::PI;

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Session, Text};

/// The kind of a **solid document**: the node that holds the feature list.
pub const DOCUMENT_KIND: &str = "solid.document";

/// The kind of a **feature**: a node under the document.
pub const FEATURE_KIND: &str = "solid.feature";

/// The **kinds** a feature may have: the tree's own closed table.
pub const KINDS: [&str; 2] = ["box", "cylinder"];

/// The most **features** one body may hold.
///
/// The bound is this battery's: a feature list of a million features is a
/// document nobody can open, and a caller that wants one is refused by name.
pub(super) const MAX_FEATURES: usize = 10_000;

/// A **feature's kind**, by name.
fn kind_of(text: &str, id: &str) -> Result<&'static str, EngineError> {
    let wanted = text.trim().to_ascii_lowercase();
    KINDS.iter().find(|kind| **kind == wanted).copied().ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!("`{}` is not a kind of feature: it is one of {}", text.trim(), KINDS.join(", ")),
    })
}

/// The **values** a feature of a kind carries: what it must have, and what it
/// may have.
///
/// `None` when the kind is not one of the table's.
fn keys_of(kind: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    match kind {
        "box" => Some((&["length", "width", "height"], &["x", "y", "z"])),
        "cylinder" => Some((&["radius", "height"], &["x", "y", "z"])),
        _ => None,
    }
}

/// A feature's **values**, checked against its kind.
///
/// An unknown value is refused **by name**, a missing value is refused by
/// name, a value that is not a number is refused, and a length that is not
/// finite and above zero is refused rather than clamped. The values that come
/// back are the ones given, in the table's own order.
pub(super) fn checked_values(kind: &str, values: &Json, id: &str) -> Result<Json, EngineError> {
    let Some((required, optional)) = keys_of(kind) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("`{kind}` is not a kind of feature: it is one of {}", KINDS.join(", ")),
        });
    };
    let Some(map) = values.as_object() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the values of a {kind} are not an object"),
        });
    };
    for key in map.keys() {
        if !required.iter().chain(optional.iter()).any(|held| held == key) {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!(
                    "`{key}` is not one of the values of a {kind}: they are {}",
                    required.iter().chain(optional.iter()).copied().collect::<Vec<_>>().join(", ")
                ),
            });
        }
    }
    let mut checked = Map::new();
    for key in required.iter() {
        let Some(value) = map.get(*key) else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("a {kind} needs `{key}`"),
            });
        };
        let Some(number) = value.as_f64() else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("`{key}` is not a number"),
            });
        };
        if !number.is_finite() || number <= 0.0 {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!(
                    "`{key}` is not a length: a length is a finite number above zero, and this one is {number}"
                ),
            });
        }
        checked.insert((*key).to_string(), json!(number));
    }
    for key in optional.iter() {
        let Some(value) = map.get(*key) else {
            continue;
        };
        let Some(number) = value.as_f64() else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("`{key}` is not a number"),
            });
        };
        if !number.is_finite() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!(
                    "`{key}` is not a place: a place is a finite number, and this one is {number}"
                ),
            });
        }
        checked.insert((*key).to_string(), json!(number));
    }
    Ok(Json::Object(checked))
}

/// A **solid**: what a feature rebuilds — its volume, its surface area and the
/// box it fills.
struct Solid {
    /// The feature it was rebuilt from.
    id: u64,
    /// The feature's name.
    name: String,
    /// The feature's kind.
    kind: &'static str,
    /// The volume, in cubic millimetres.
    volume: f64,
    /// The surface area, in square millimetres.
    area: f64,
    /// The lowest corner of its box.
    min: [f64; 3],
    /// The highest corner of its box.
    max: [f64; 3],
}

impl Solid {
    /// The solid as the facts report it.
    fn to_json(&self) -> Json {
        json!({
            "id": self.id,
            "name": self.name,
            "kind": self.kind,
            "volume": self.volume,
            "area": self.area,
            "bounds": { "min": self.min, "max": self.max },
        })
    }
}

/// The **values** of a box, or the refusal.
fn box_values(values: &Json) -> Result<(f64, f64, f64, [f64; 3]), String> {
    let number = |key: &str| values.get(key).and_then(|value| value.as_f64());
    let (Some(length), Some(width), Some(height)) = (number("length"), number("width"), number("height"))
    else {
        return Err("a box needs `length`, `width` and `height`".to_string());
    };
    let origin = [number("x").unwrap_or(0.0), number("y").unwrap_or(0.0), number("z").unwrap_or(0.0)];
    Ok((length, width, height, origin))
}

/// The **values** of a cylinder, or the refusal.
fn cylinder_values(values: &Json) -> Result<(f64, f64, [f64; 3]), String> {
    let number = |key: &str| values.get(key).and_then(|value| value.as_f64());
    let (Some(radius), Some(height)) = (number("radius"), number("height")) else {
        return Err("a cylinder needs `radius` and `height`".to_string());
    };
    let origin = [number("x").unwrap_or(0.0), number("y").unwrap_or(0.0), number("z").unwrap_or(0.0)];
    Ok((radius, height, origin))
}

/// The **solid** a checked feature makes: its volume, its surface area and its
/// bounds.
fn solid_of(kind: &str, values: &Json) -> Result<(f64, f64, [f64; 3], [f64; 3]), String> {
    match kind {
        "box" => {
            let (length, width, height, origin) = box_values(values)?;
            let [x, y, z] = origin;
            let volume = length * width * height;
            let area = 2.0 * (length * width + length * height + width * height);
            Ok((volume, area, [x, y, z], [x + length, y + width, z + height]))
        }
        "cylinder" => {
            let (radius, height, origin) = cylinder_values(values)?;
            let [x, y, z] = origin;
            let volume = PI * radius * radius * height;
            let area = 2.0 * PI * radius * radius + 2.0 * PI * radius * height;
            Ok((volume, area, [x - radius, y - radius, z], [x + radius, y + radius, z + height]))
        }
        _ => Err(format!("`{kind}` is not a kind of feature: it is one of {}", KINDS.join(", "))),
    }
}

/// The **solid** a feature node rebuilds.
fn feature_solid(node: &Node) -> Result<Solid, String> {
    let Some(kind_text) = node.data.get("kind").and_then(|kind| kind.as_str()) else {
        return Err("the feature has no kind".to_string());
    };
    let Some(kind) = KINDS.iter().find(|kind| **kind == kind_text).copied() else {
        return Err(format!("`{kind_text}` is not a kind of feature: it is one of {}", KINDS.join(", ")));
    };
    let Some(values) = node.data.get("values") else {
        return Err("the feature has no values".to_string());
    };
    let checked = checked_values(kind, values, "solid.body.rebuild").map_err(|error| error.to_string())?;
    let (volume, area, min, max) = solid_of(kind, &checked)?;
    Ok(Solid { id: node.id, name: node.name.clone(), kind, volume, area, min, max })
}

/// The **body** the document's feature list rebuilds.
///
/// Every feature is rebuilt before anything is answered: a feature list that
/// cannot be built is refused **whole**, and no part of it is answered as a
/// body.
pub(super) fn body_of(document: &Node) -> Result<Json, String> {
    let features: Vec<&Node> =
        document.children.iter().filter(|child| child.kind == FEATURE_KIND).map(|child| &**child).collect();
    if features.is_empty() {
        return Err("a body needs at least one feature".to_string());
    }
    if features.len() > MAX_FEATURES {
        return Err(format!("a body may have at most {MAX_FEATURES} features"));
    }
    let mut solids: Vec<Solid> = Vec::with_capacity(features.len());
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut volume = 0.0;
    let mut area = 0.0;
    for feature in features {
        let solid =
            feature_solid(feature).map_err(|error| format!("the feature `{}`: {error}", feature.name))?;
        volume += solid.volume;
        area += solid.area;
        min[0] = min[0].min(solid.min[0]);
        min[1] = min[1].min(solid.min[1]);
        min[2] = min[2].min(solid.min[2]);
        max[0] = max[0].max(solid.max[0]);
        max[1] = max[1].max(solid.max[1]);
        max[2] = max[2].max(solid.max[2]);
        solids.push(solid);
    }
    Ok(json!({
        "document": document.id,
        "features": solids.len(),
        "solids": solids.iter().map(Solid::to_json).collect::<Vec<_>>(),
        "volume": volume,
        "area": area,
        "bounds": { "min": min, "max": max },
    }))
}

/// The **features** of a document, as the facts report them: each one's id,
/// name, kind and values, in the order they were added.
fn features_of(document: &Node) -> Json {
    let features: Vec<Json> = document
        .children
        .iter()
        .filter(|child| child.kind == FEATURE_KIND)
        .map(|child| {
            json!({
                "id": child.id,
                "name": child.name,
                "kind": child.data.get("kind").cloned().unwrap_or(Json::Null),
                "values": child.data.get("values").cloned().unwrap_or(Json::Null),
            })
        })
        .collect();
    json!(features)
}

/// The **document** a command is about: a node that is a solid document.
pub(super) fn document_of(session: &Session, command: &str, document: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(document) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no document `{document}`"),
        });
    };
    if node.kind != DOCUMENT_KIND {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{document}` is a `{}` and not a document", node.kind),
        });
    }
    Ok(node.clone())
}

/// A **solid document**: the node that holds the feature list.
#[derive(NodeKind)]
#[node_kind(kind = "solid.document", label = "Solid", layer = "solid", evaluates)]
pub struct SolidDocumentKind;

impl SolidDocumentKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a solid document **means**: its features, and the body they
    /// rebuild — or the reason they do not.
    ///
    /// The body is **derived** every time it is read, and it is never stored
    /// as a shape.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let body = body_of(node);
        let (held, error) = match body {
            Ok(body) => (body, Json::Null),
            Err(error) => (Json::Null, json!(error)),
        };
        Some(json!({
            "features": features_of(node),
            "sketches": crate::sketch::sketches_of(node),
            "configs": crate::params::configs_of(node),
            "body": held,
            "error": error,
        }))
    }
}

/// A **feature** of a solid document: a kind and its values.
#[derive(NodeKind)]
#[node_kind(kind = "solid.feature", label = "Feature", layer = "solid", evaluates)]
pub struct SolidFeatureKind;

impl SolidFeatureKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a feature **means**: its kind and values, and the solid it
    /// rebuilds — or the reason it does not.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let kind = node.data.get("kind").cloned().unwrap_or(Json::Null);
        let values = node.data.get("values").cloned().unwrap_or(Json::Null);
        match feature_solid(node) {
            Ok(solid) => Some(json!({
                "kind": kind,
                "values": values,
                "volume": solid.volume,
                "area": solid.area,
                "bounds": { "min": solid.min, "max": solid.max },
            })),
            Err(error) => Some(json!({
                "kind": kind,
                "values": values,
                "volume": Json::Null,
                "area": Json::Null,
                "bounds": Json::Null,
                "error": error,
            })),
        }
    }
}

commands! {
    /// Put a **solid document** in the document: the root of a feature list.
    solid.document.add {
        area: "solid",
        layer: "solid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// What to call it.
            name: Text,
        },
        run: {
            let id = "solid.document.add".to_string();
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a document has a name".to_string() });
            }
            let node = session
                .document_mut()?
                .add_node_with_under(None, name.clone(), DOCUMENT_KIND, None, json!({}));
            Ok(Outcome::changed(format!("added the solid document `{name}`"))
                .with_data(json!({ "id": node, "name": name })))

        }
    }

    /// **Add** a feature to a solid document's list.
    ///
    /// A feature is a kind from the closed table and its values, checked
    /// against the kind; an unknown kind, an unknown value, a missing value
    /// and a value out of range are refused by name, and nothing is written.
    solid.feature.add {
        area: "solid",
        layer: "solid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The document the feature goes in.
            document: NodeRef,
            /// The kind of feature: `box` or `cylinder`.
            kind: Text,
            /// What to call it.
            name: Text,
            /// The values of the feature, as an object.
            values: Json,
        },
        run: {
            let id = "solid.feature.add".to_string();
            let document = self.document.0;
            let node = document_of(session, &id, document)?;
            let kind = kind_of(&self.kind.0, &id)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a feature has a name".to_string() });
            }
            if node.children.iter().any(|child| child.kind == FEATURE_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a feature named `{name}`"),
                });
            }
            let values = checked_values(kind, &self.values, &id)?;
            let feature = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                FEATURE_KIND,
                None,
                json!({ "kind": kind, "values": values }),
            );
            Ok(Outcome::changed(format!("added the feature `{name}`")).with_data(json!({
                "document": document,
                "id": feature,
                "name": name,
                "kind": kind,
                "values": values,
            })))

        }
    }

    /// **Set** the values of a feature that is already in a document.
    ///
    /// The values are checked against the feature's own kind, and a value
    /// that is refused leaves the feature as it was.
    solid.feature.set {
        area: "solid",
        layer: "solid",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The feature.
            feature: NodeRef,
            /// The new values of the feature, as an object.
            values: Json,
        },
        run: {
            let id = "solid.feature.set".to_string();
            let feature = self.feature.0;
            let Some(node) = session.document().node(feature) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no feature `{feature}`"),
                });
            };
            if node.kind != FEATURE_KIND {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{feature}` is a `{}` and not a feature", node.kind),
                });
            }
            let Some(kind_text) = node.data.get("kind").and_then(|kind| kind.as_str()) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the feature `{feature}` has no kind"),
                });
            };
            let kind = kind_of(kind_text, &id)?;
            let values = checked_values(kind, &self.values, &id)?;
            let Some(node) = session.document_mut()?.node_mut(feature) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no feature `{feature}`"),
                });
            };
            node.data["values"] = values.clone();
            Ok(Outcome::changed(format!("the values of the feature `{feature}` are set"))
                .with_data(json!({ "feature": feature, "kind": kind, "values": values })))

        }
    }

    /// **Rebuild** the body of a solid document from its feature list.
    ///
    /// The body is the result of the list and not a shape: it is worked out
    /// every time it is asked for, and it is never stored. A feature list
    /// that cannot be built — empty, too long, or holding a feature that does
    /// not build — is refused whole, and nothing is half-built.
    solid.body.rebuild {
        area: "solid",
        layer: "solid",
        icon: "refresh",
        params: {
            /// The document whose body is rebuilt.
            document: NodeRef,
        },
        run: {
            let id = "solid.body.rebuild".to_string();
            let document = self.document.0;
            let node = document_of(session, &id, document)?;
            let name = node.name.clone();
            let body = body_of(&node).map_err(|message| EngineError::Failed { id, message })?;
            Ok(Outcome::new(format!("the body of `{name}` is rebuilt")).with_data(body))

        }
    }
}
