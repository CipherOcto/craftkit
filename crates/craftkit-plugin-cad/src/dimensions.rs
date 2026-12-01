//! The **dimension** of a drawing.
//!
//! A dimension **measures** an entity: it says how long the entity
//! is, and it says it where the reader can see it.
//!
//! The **measurement** is derived: it is worked out from the geometry
//! of the entity every time, so a dimension cannot be out of date. And
//! the **text** is derived from the measurement, unless the dimension
//! carries a **text of its own** — the tree's own: a dimension may
//! say something other than what it measures, and when it says
//! nothing of its own it says the measurement.
//!
//! The reference to the measured entity is an **edge** — a dimension
//! and the entity it measures are two things, and the edge between
//! them says which — the same bargain as the insert and the block it
//! inserts.
//!
//! The rules:
//!
//! - a dimension measures the **length** of an entity, and an entity
//!   that has no length — a text, an insert — is refused;
//! - the **text** a dimension carries of its own is said with a
//!   command, and an **empty** text takes it away: the measurement
//!   shows again.

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Relation, Text};

/// The **edge** that says a dimension measures an entity.
const MEASURES: &str = "cad.measures";

/// The **decimals** a measurement is written with: the tree's own.
const DECIMALS: usize = 3;

/// A **dimension**: an entity that measures another one.
/// The **kind** of a dimension: what it measures.
///
/// The kinds are the tree's own, and they are the facts a dimension can
/// hold: a **length**, an **aligned** distance, an **angle**, a
/// **radius** and a **diameter**. A kind that is not one of them is
/// refused by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The length of an entity.
    Length,
    /// The distance between two points, along the line that joins them.
    Aligned,
    /// The angle at a vertex, in degrees.
    Angular,
    /// The distance from a centre to a point.
    Radius,
    /// Twice the distance from a centre to a point.
    Diameter,
}

impl Kind {
    /// The **name** of the kind.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Length => "length",
            Kind::Aligned => "aligned",
            Kind::Angular => "angular",
            Kind::Radius => "radius",
            Kind::Diameter => "diameter",
        }
    }

    /// The kind of a name, if it is one the battery knows.
    pub fn of(name: &str) -> Option<Kind> {
        match name {
            "length" => Some(Kind::Length),
            "aligned" => Some(Kind::Aligned),
            "angular" => Some(Kind::Angular),
            "radius" => Some(Kind::Radius),
            "diameter" => Some(Kind::Diameter),
            _ => None,
        }
    }

    /// What the kind **measures**, given the facts it holds.
    pub fn measure(self, geometry: Option<&Json>) -> Option<f64> {
        let geometry = geometry?;
        match self {
            Kind::Length => None,
            Kind::Aligned | Kind::Radius => {
                let (x, y) = point_in(geometry, "p1")?;
                let (u, v) = point_in(geometry, "p2")?;
                Some(((u - x).powi(2) + (v - y).powi(2)).sqrt())
            }
            Kind::Diameter => {
                let (x, y) = point_in(geometry, "p1")?;
                let (u, v) = point_in(geometry, "p2")?;
                Some(2.0 * ((u - x).powi(2) + (v - y).powi(2)).sqrt())
            }
            Kind::Angular => {
                let (x, y) = point_in(geometry, "vertex")?;
                let (u, v) = point_in(geometry, "p1")?;
                let (s, t) = point_in(geometry, "p2")?;
                let first = (u - x, v - y);
                let second = (s - x, t - y);
                let lengths = first.0.hypot(first.1) * second.0.hypot(second.1);
                if lengths == 0.0 || !lengths.is_finite() {
                    return None;
                }
                let cosine = (first.0 * second.0 + first.1 * second.1) / lengths;
                // The cosine is clamped: a rounding of a half turn may
                // take it a hair past one, and an angle of more than a
                // half turn is the angle the other way round.
                Some(cosine.clamp(-1.0, 1.0).acos().to_degrees())
            }
        }
    }
}

/// The **kind** a geometry holds, and the one the battery knows.
fn kind_of(geometry: Option<&Json>) -> Kind {
    geometry
        .and_then(|geometry| geometry.get("kind"))
        .and_then(|kind| kind.as_str())
        .and_then(Kind::of)
        .unwrap_or(Kind::Length)
}

/// The **point** of a geometry, if it has one there.
fn point_in(geometry: &Json, key: &str) -> Option<(f64, f64)> {
    let value = geometry.get(key)?;
    let x = value.get("x").and_then(|x| x.as_f64())?;
    let y = value.get("y").and_then(|y| y.as_f64())?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

#[derive(NodeKind)]
#[node_kind(kind = "cad.entity.dimension", label = "Dimension", layer = "cad", evaluates)]
pub struct DimensionKind;

impl DimensionKind {
    /// Not drawn: a dimension is a fact here, and the drawing of a
    /// dimension needs a witness line and an arrowhead.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a dimension **means**: what it measures, how much, and
    /// what it says.
    fn evaluate(node: &Node, document: &Document) -> Option<Json> {
        let measured = measured_entity(document, node);
        let geometry = node.data.get("geometry");
        let kind = kind_of(geometry);
        let value = match kind {
            Kind::Length => measured.and_then(length_of),
            other => other.measure(geometry),
        };
        Some(json!({
            "geometry": node.data.get("geometry").cloned().unwrap_or(Json::Null),
            "kind": kind.name(),
            "measures": measured.map(|entity| Json::String(entity.name.clone())).unwrap_or(Json::Null),
            "value": value.map(|value| json!(value)).unwrap_or(Json::Null),
            "text": Json::String(text_of(document, node, value, kind)),
        }))
    }
}

/// The **entity** a dimension measures, if it is there.
pub fn measured_entity<'a>(document: &'a Document, dimension: &Node) -> Option<&'a Node> {
    let relations = document.relations_from(dimension.id, Some(MEASURES));
    let relation = relations.first()?;
    document.node(relation.to)
}

/// The **length** of an entity, if it has one.
fn length_of(entity: &Node) -> Option<f64> {
    let geometry = entity.data.get("geometry")?;
    crate::measurements::length_of(&entity.kind, geometry)
}

/// The **text** of a dimension: its own if it has one, and the
/// measurement if it has not.
///
/// The **style** of the dimension says how the number is written: how
/// many decimals it has, and what stands after it. The facts of the
/// style are worked out from the style and are not stored in the
/// dimension.
pub fn text_of(document: &Document, dimension: &Node, value: Option<f64>, kind: Kind) -> String {
    if let Some(text) = dimension.data.get("text").and_then(|text| text.as_str()) {
        return text.to_string();
    }
    let style = crate::dimensionstyles::style_of(document, dimension);
    let decimals = style.and_then(crate::dimensionstyles::decimals_of).unwrap_or(DECIMALS);
    let suffix = style.and_then(crate::dimensionstyles::suffix_of).unwrap_or_default();
    match value {
        Some(value) => {
            let number = format!("{value:.precision$}", precision = decimals);
            // An **angle** is in degrees, and it says so.
            if kind == Kind::Angular { format!("{number}\u{b0}") } else { format!("{number}{suffix}") }
        }
        None => String::new(),
    }
}

commands! {
    /// **Add** a dimension to a block.
    ///
    /// The dimension measures the **length** of an entity, and an entity
    /// that has no length is refused.
    cad.dimension.add {
        area: "cad",
        layer: "cad",
        icon: "ruler",
        mutates,
        undoable,
        params: {
            /// The block it goes in.
            block: NodeRef,
            /// What to call it.
            name: Text,
            /// The entity it **measures**. Only the **length** kind
            /// measures an entity; the other kinds measure the facts
            /// below.
            entity: Option<NodeRef>,
            /// What kind of dimension it is: **length**, **aligned**,
            /// **angular**, **radius** or **diameter**.
            kind: Option<Text>,
            /// The first point of what it measures: the other end of an
            /// aligned dimension, the centre of a radius or a diameter,
            /// or the first arm of an angle.
            p1: Option<Json>,
            /// The second point of what it measures: the far end of an
            /// aligned dimension, the point on the circle of a radius
            /// or a diameter, or the second arm of an angle.
            p2: Option<Json>,
            /// The **vertex** of an angle: the point the angle is at.
            vertex: Option<Json>,
            /// Where it is written.
            at: Json,
            /// The **style** it is written with: the name of a style in
            /// the drawing's library.
            style: Option<Text>,
        },
        run: {
            let id = "cad.dimension.add".to_string();
            // The **kind**, and a kind the battery does not know is
            // refused by name.
            let kind = match self.kind.as_ref().map(|kind| kind.0.trim().to_string()) {
                None => Kind::Length,
                Some(name) if name.is_empty() => Kind::Length,
                Some(name) => match Kind::of(&name) {
                    Some(kind) => kind,
                    None => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("`{name}` is not a kind of dimension"),
                        });
                    }
                },
            };
            let (x, y) = crate::point(&self.at, &id, "the insertion point")?;
            let mut geometry = json!({ "at": { "x": x, "y": y }, "kind": kind.name() });
            // The **facts** the kind measures.
            let facts: Vec<(&str, &Option<Json>)> = vec![
                ("p1", &self.p1),
                ("p2", &self.p2),
                ("vertex", &self.vertex),
            ];
            for (key, value) in facts {
                let Some(value) = value else { continue };
                let (x, y) = crate::point(value, &id, &format!("the {key} of a dimension"))?;
                geometry[key] = json!({ "x": x, "y": y });
            }
            // The **length** kind measures an entity, and the other kinds
            // measure the facts they were given.
            let mut measured = None;
            let value;
            match kind {
                Kind::Length => {
                    let entity_id = self.entity.map(|entity| entity.0).ok_or_else(|| EngineError::Failed {
                        id: id.clone(),
                        message: "a length dimension measures an entity".to_string(),
                    })?;
                    let Some(entity) = session.document().node(entity_id).cloned() else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("there is no entity `{entity_id}`"),
                        });
                    };
                    if !entity.kind.starts_with("cad.entity.") {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the node `{entity_id}` is a `{}` and not an entity", entity.kind),
                        });
                    }
                    if length_of(&entity).is_none() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "a dimension measures the length of an entity, and a `{}` has no length",
                                entity.kind
                            ),
                        });
                    }
                    measured = Some((entity_id, entity.name.clone()));
                    value = length_of(&entity);
                }
                other => {
                    let measured_value = other.measure(Some(&geometry));
                    if measured_value.is_none() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "a {} dimension measures the facts it was given, and it was not given enough of them",
                                other.name()
                            ),
                        });
                    }
                    value = measured_value;
                }
            }
            let name = self.name.0.trim().to_string();
            let dimension =
                crate::add_entity(session, self.block.0, &name, "cad.entity.dimension", geometry, &id)?;
            if let Some((entity_id, entity_name)) = measured.clone() {
                session.document_mut()?.add_relation(Relation::with_payload(
                    dimension,
                    entity_id,
                    MEASURES,
                    json!({ "measures": entity_name }),
                ));
            }
            // The **style**: it is an entry in the drawing's library, and
            // a name that is not in it is refused by name. The
            // dimension holds the name and the edge, and the facts of
            // the style are worked out from the entry.
            let style_name = self.style.as_ref().map(|style| style.0.trim().to_string());
            if let Some(style_name) = style_name.as_ref().filter(|name| !name.is_empty()) {
                let drawing = session
                    .document()
                    .roots()
                    .iter()
                    .find_map(|root| crate::parent_in(root, self.block.0))
                    .ok_or_else(|| EngineError::Failed {
                        id: id.clone(),
                        message: format!("the block `{}` is in no drawing", self.block.0),
                    })?;
                let Some(style) =
                    crate::dimensionstyles::style_named(session.document(), drawing, style_name)
                else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the library has no style called `{style_name}`"),
                    });
                };
                if let Some(node) = session.document_mut()?.node_mut(dimension) {
                    node.data["style"] = json!(style_name);
                }
                session.document_mut()?.add_relation(Relation::with_payload(
                    dimension,
                    style.id,
                    crate::dimensionstyles::STYLE,
                    json!({ "style": style_name }),
                ));
            }
            Ok(Outcome::changed(format!("added the dimension `{name}`")).with_data(json!({
                "id": dimension,
                "name": name,
                "kind": kind.name(),
                "measures": measured.map(|(entity, _)| json!(entity)).unwrap_or(Json::Null),
                "value": value,
            })))

        }
    }

    /// **Say** what a dimension says of its own.
    ///
    /// A text that is **empty** takes the text away, and the measurement
    /// shows again.
    cad.dimension.text {
        area: "cad",
        layer: "cad",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The dimension.
            dimension: NodeRef,
            /// What it says. Without it the measurement shows.
            text: Text,
        },
        run: {
            let id = "cad.dimension.text".to_string();
            let dimension = self.dimension.0;
            let Some(node) = session.document().node(dimension).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no dimension `{dimension}`"),
                });
            };
            if node.kind != "cad.entity.dimension" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{dimension}` is a `{}` and not a dimension", node.kind),
                });
            }
            let text = self.text.0.clone();
            if let Some(node) = session.document_mut()?.node_mut(dimension) {
                if text.is_empty() {
                    node.data.as_object_mut().map(|data| data.remove("text"));
                } else {
                    node.data["text"] = json!(text.clone());
                }
            }
            Ok(Outcome::changed(format!("the dimension `{dimension}` says `{text}`"))
                .with_data(json!({ "dimension": dimension, "text": text })))

        }
    }
}
