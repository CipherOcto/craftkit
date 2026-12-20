//! The **drawing taken from a body**: a solid body projected onto a sheet.
//!
//! # What this is
//!
//! A **projection** reads a solid document's derived body — its solids, each
//! with its kind and its bounds — and writes a **drawing** in the cad battery:
//! one block per view the drawing names, and in each block the outline the
//! body shows from that view. The geometry is the drawing's own: lines and
//! circles the cad battery already knows, so a dimension measures the body
//! through them and not a copy of the projection.
//!
//! The **views** are the six principal views, in the world's own axes:
//!
//! | view | paper x | paper y |
//! |---|---|---|
//! | `front` | `x` | `z` |
//! | `back` | `-x` | `z` |
//! | `top` | `x` | `y` |
//! | `bottom` | `x` | `-y` |
//! | `left` | `-y` | `z` |
//! | `right` | `y` | `z` |
//!
//! # The rules
//!
//! - a **body** is a solid document whose derived body rebuilds, and a node
//!   that is not one, a body that cannot be built and a body with no solid
//!   are refused by name;
//! - a **box** projects to the rectangle its bounds cover in every view, and
//!   a **cylinder** along `z` projects to a rectangle in the four side views
//!   and to its circle in the top and bottom views;
//! - a **faceted** solid has no analytic silhouette in the derived facts
//!   and is refused by name rather than projected as its bounding box;
//! - a drawing **names its views**: a list of view names from the closed
//!   table, each named once and at least one, and an unknown or repeated
//!   view is refused by name;
//! - a drawing has a **name** that is not empty and no second drawing of the
//!   same name is put beside it.
//!
//! Nothing derived is stored: the drawing holds only its blocks and its
//! outline entities, and the body is read from the evaluator's facts every
//! time it is projected.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// The **views** a drawing may name: the tree's own closed table.
const VIEWS: [&str; 6] = ["front", "back", "top", "bottom", "left", "right"];

/// The **kind** of a drawing the projection writes.
const DRAWING_KIND: &str = "cad.drawing";

/// The **kind** of a block a view is written in.
const BLOCK_KIND: &str = "cad.block";

/// The **kind** of a line entity.
const LINE_KIND: &str = "cad.entity.line";

/// The **kind** of a circle entity.
const CIRCLE_KIND: &str = "cad.entity.circle";

/// The **tolerance** with which a cylinder's two cross-section extents must
/// agree.
const EXTENT_TOLERANCE: f64 = 1e-6;

/// One **shape** a solid shows in a view: a rectangle or a circle.
enum Shape {
    /// Four corners in paper coordinates: `(u0, v0)` to `(u1, v1)` with
    /// `u1 > u0` and `v1 > v0`.
    Rectangle { u0: f64, v0: f64, u1: f64, v1: f64 },
    /// A circle with its centre and radius in paper coordinates.
    Circle { at: (f64, f64), radius: f64 },
}

/// One **solid** of the body: its kind, its name and its bounds.
struct Solid {
    kind: String,
    name: String,
    min: [f64; 3],
    max: [f64; 3],
}

/// The **axes** of a view: which world axis is paper x, its sign, which is
/// paper y and its sign.
fn axes_of(view: &str) -> Option<(usize, f64, usize, f64)> {
    match view {
        "front" => Some((0, 1.0, 2, 1.0)),
        "back" => Some((0, -1.0, 2, 1.0)),
        "top" => Some((0, 1.0, 1, 1.0)),
        "bottom" => Some((0, 1.0, 1, -1.0)),
        "left" => Some((1, -1.0, 2, 1.0)),
        "right" => Some((1, 1.0, 2, 1.0)),
        _ => None,
    }
}

/// The **range** of a bound along an axis, seen from the axis's sign.
fn range_of(solid: &Solid, axis: usize, sign: f64) -> (f64, f64) {
    if sign >= 0.0 { (solid.min[axis], solid.max[axis]) } else { (-solid.max[axis], -solid.min[axis]) }
}

/// The **shapes** one solid shows in one view.
fn shapes_of(solid: &Solid, view: &str) -> Result<Vec<Shape>, String> {
    let Some((u_axis, u_sign, v_axis, v_sign)) = axes_of(view) else {
        return Err(format!("`{view}` is not a view: it is one of {}", VIEWS.join(", ")));
    };
    match solid.kind.as_str() {
        "box" => {
            let (u0, u1) = range_of(solid, u_axis, u_sign);
            let (v0, v1) = range_of(solid, v_axis, v_sign);
            if u1 <= u0 || v1 <= v0 {
                return Err(format!("the solid `{}` has no extent in the {view} view", solid.name));
            }
            Ok(vec![Shape::Rectangle { u0, v0, u1, v1 }])
        }
        "cylinder" => {
            let across_x = solid.max[0] - solid.min[0];
            let across_y = solid.max[1] - solid.min[1];
            if !across_x.is_finite() || across_x <= 0.0 || (across_x - across_y).abs() > EXTENT_TOLERANCE {
                return Err(format!(
                    "the solid `{}` is a cylinder whose cross-section is not a circle",
                    solid.name
                ));
            }
            let radius = across_x / 2.0;
            if u_axis == 0 && v_axis == 1 {
                let centre_x = (solid.min[0] + solid.max[0]) / 2.0;
                let centre_y = (solid.min[1] + solid.max[1]) / 2.0;
                Ok(vec![Shape::Circle { at: (centre_x * u_sign, centre_y * v_sign), radius }])
            } else {
                let (u0, u1) = range_of(solid, u_axis, u_sign);
                let (v0, v1) = range_of(solid, v_axis, v_sign);
                if u1 <= u0 || v1 <= v0 {
                    return Err(format!("the solid `{}` has no extent in the {view} view", solid.name));
                }
                Ok(vec![Shape::Rectangle { u0, v0, u1, v1 }])
            }
        }
        other => Err(format!(
            "the solid `{}` is a `{other}` solid and its bounds are not its silhouette",
            solid.name
        )),
    }
}

/// An **extent** of a bound from the facts: three finite numbers.
fn triple(value: &Json, what: &str) -> Result<[f64; 3], String> {
    let Some(items) = value.as_array() else {
        return Err(format!("{what} is not a list of three numbers"));
    };
    if items.len() != 3 {
        return Err(format!("{what} is not a list of three numbers"));
    }
    let mut out = [0.0f64; 3];
    for (slot, item) in items.iter().enumerate() {
        let Some(number) = item.as_f64() else {
            return Err(format!("{what} is not a list of three numbers"));
        };
        if !number.is_finite() {
            return Err(format!("{what} is not a finite number: it is {number}"));
        }
        out[slot] = number;
    }
    Ok(out)
}

/// The **solids** the body facts hold, checked.
fn solids_of(body: &Json) -> Result<Vec<Solid>, String> {
    let Some(items) = body.get("solids").and_then(|value| value.as_array()) else {
        return Err("the body names no solids".to_string());
    };
    if items.is_empty() {
        return Err("the body has no solid to project".to_string());
    }
    let mut solids: Vec<Solid> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(map) = item.as_object() else {
            return Err(format!("the solid {} of the body is not an object", index + 1));
        };
        let Some(kind) = map.get("kind").and_then(|value| value.as_str()) else {
            return Err(format!("the solid {} of the body has no kind", index + 1));
        };
        let name = map.get("name").and_then(|value| value.as_str()).unwrap_or("").to_string();
        let Some(bounds) = map.get("bounds") else {
            return Err(format!("the solid `{name}` has no bounds"));
        };
        let min = triple(
            bounds.get("min").unwrap_or(&Json::Null),
            &format!("the lowest corner of the solid `{name}`"),
        )?;
        let max = triple(
            bounds.get("max").unwrap_or(&Json::Null),
            &format!("the highest corner of the solid `{name}`"),
        )?;
        for slot in 0..3 {
            if max[slot] < min[slot] {
                return Err(format!("the solid `{name}` has bounds that run backwards"));
            }
        }
        solids.push(Solid { kind: kind.to_string(), name, min, max });
    }
    Ok(solids)
}

/// The **views** a drawing names, checked: a list of names from the table,
/// each named once, and at least one.
fn views_of(value: &Json) -> Result<Vec<String>, String> {
    let Some(items) = value.as_array() else {
        return Err("the views of a drawing are a list".to_string());
    };
    if items.is_empty() {
        return Err("a drawing names at least one view".to_string());
    }
    if items.len() > VIEWS.len() {
        return Err(format!("a drawing names at most {} views", VIEWS.len()));
    }
    let mut views: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        let Some(raw) = item.as_str() else {
            return Err("a view is named as text".to_string());
        };
        let name = raw.trim();
        if !VIEWS.contains(&name) {
            return Err(format!("`{name}` is not a view: it is one of {}", VIEWS.join(", ")));
        }
        if views.iter().any(|view| view == name) {
            return Err(format!("the drawing names `{name}` twice"));
        }
        views.push(name.to_string());
    }
    Ok(views)
}

/// One **point** of a line, for the geometry.
fn point(x: f64, y: f64) -> Json {
    json!({ "x": x, "y": y })
}

/// The **geometry** of a line from one point to another.
fn line_geometry(from: (f64, f64), to: (f64, f64)) -> Json {
    json!({ "from": point(from.0, from.1), "to": point(to.0, to.1) })
}

/// The **geometry** of a circle.
fn circle_geometry(at: (f64, f64), radius: f64) -> Json {
    json!({ "center": point(at.0, at.1), "radius": radius })
}

/// The **edges** of a rectangle, in order: bottom, right, top, left.
fn rectangle_edges(shape: &Shape) -> Vec<((f64, f64), (f64, f64))> {
    match shape {
        Shape::Rectangle { u0, v0, u1, v1 } => vec![
            ((*u0, *v0), (*u1, *v0)),
            ((*u1, *v0), (*u1, *v1)),
            ((*u1, *v1), (*u0, *v1)),
            ((*u0, *v1), (*u0, *v0)),
        ],
        Shape::Circle { .. } => Vec::new(),
    }
}

commands! {
    /// **Project** a body onto a **drawing**: the views the drawing names.
    ///
    /// The body is read from a solid document's derived facts — its solids,
    /// each a box or a cylinder with its bounds — and the drawing is written
    /// in the cad battery: one block per view, and in each block the outline
    /// of every solid, as lines or circles the drawing already knows.
    cad.drawing.project {
        area: "cad",
        layer: "cad",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The solid document whose body is projected.
            body: NodeRef,
            /// What to call the drawing.
            name: Text,
            /// The views the drawing names: a list of `front`, `back`, `top`,
            /// `bottom`, `left` and `right`.
            views: Json,
        },
        run: {
            let id = "cad.drawing.project".to_string();
            let fail = |message: String| EngineError::Failed { id: id.clone(), message };
            let body_id = self.body.0;
            let Some(node) = session.document().node(body_id) else {
                return Err(fail(format!("there is no solid document `{body_id}`")));
            };
            if node.kind != "solid.document" {
                return Err(fail(format!(
                    "the node `{body_id}` is a `{}` and not a solid document",
                    node.kind
                )));
            }
            let plan = session.evaluate();
            let Some(item) = plan.items.iter().find(|item| item.node == body_id) else {
                return Err(fail(format!("the body of `{body_id}` could not be evaluated")));
            };
            if item.kind != "solid.document" {
                return Err(fail(format!(
                    "the node `{body_id}` is a `{}` and not a solid document",
                    item.kind
                )));
            }
            let error = item.value.get("error").and_then(|error| error.as_str());
            if let Some(error) = error {
                return Err(fail(format!("the body cannot be projected: {error}")));
            }
            let Some(body) = item.value.get("body").filter(|body| !body.is_null()) else {
                return Err(fail("the body cannot be projected: it has no body".to_string()));
            };
            let solids = solids_of(body).map_err(fail)?;
            let views = views_of(&self.views).map_err(fail)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(fail("a drawing has a name".to_string()));
            }
            if session
                .document()
                .roots()
                .iter()
                .any(|root| root.kind == DRAWING_KIND && root.name == name)
            {
                return Err(fail(format!("the document already has a drawing named `{name}`")));
            }
            // Every view is worked out before anything is written, so a body
            // that cannot be projected writes no drawing at all.
            let mut outlines: Vec<(&str, Vec<Vec<Shape>>)> = Vec::with_capacity(views.len());
            for view in &views {
                let mut per_solid: Vec<Vec<Shape>> = Vec::with_capacity(solids.len());
                for solid in &solids {
                    per_solid.push(shapes_of(solid, view).map_err(fail)?);
                }
                outlines.push((view.as_str(), per_solid));
            }
            let drawing = session.document_mut()?.add_node_with_under(
                None,
                name.clone(),
                DRAWING_KIND,
                None,
                json!({}),
            );
            let mut entities = 0usize;
            for (view, per_solid) in &outlines {
                let block = session.document_mut()?.add_node_with_under(
                    Some(drawing),
                    view.to_string(),
                    BLOCK_KIND,
                    None,
                    json!({}),
                );
                for (solid_index, shapes) in per_solid.iter().enumerate() {
                    for shape in shapes {
                        match shape {
                            Shape::Rectangle { .. } => {
                                for (edge, (from, to)) in rectangle_edges(shape).into_iter().enumerate() {
                                    session.document_mut()?.add_node_with_under(
                                        Some(block),
                                        format!("outline {}-{}", solid_index + 1, edge + 1),
                                        LINE_KIND,
                                        None,
                                        json!({ "geometry": line_geometry(from, to) }),
                                    );
                                    entities += 1;
                                }
                            }
                            Shape::Circle { at, radius } => {
                                session.document_mut()?.add_node_with_under(
                                    Some(block),
                                    format!("outline {} circle", solid_index + 1),
                                    CIRCLE_KIND,
                                    None,
                                    json!({ "geometry": circle_geometry(*at, *radius) }),
                                );
                                entities += 1;
                            }
                        }
                    }
                }
            }
            Ok(Outcome::changed(format!("projected `{name}` in {} views", views.len())).with_data(json!({
                "id": drawing,
                "name": name,
                "views": views,
                "entities": entities,
            })))
        }
    }
}
