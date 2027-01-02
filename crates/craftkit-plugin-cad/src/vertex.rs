//! The **vertices** of a line or a polyline, and moving them.
//!
//! An entity is moved whole by `cad.entity.move`, and a line or a
//! polyline is more than one point: a corner may be **picked up** and
//! moved on its own. A line has two vertices, its ends; a polyline has
//! its points, in order, numbered from nothing.
//!
//! # The rules
//!
//! - Only a **line** and a **polyline** have vertices to move: any
//!   other entity in the list is refused by name.
//! - A vertex is chosen by a **window** (both corners given) or by an
//!   **explicit list** of `{entity, index}`; both at once is refused,
//!   and a vertex outside the entities or past the end is refused.
//! - The move is a **vector** applied to every chosen vertex and
//!   nothing else; a move that selects no vertex is refused.
//! - Every entity is checked before anything is written: a locked or
//!   frozen layer refuses the whole move, and a vertex count past the
//!   bound is refused rather than walked.
//! - Every coordinate stays finite: a move that would make it not
//!   finite is refused before any geometry is written.

use std::collections::BTreeSet;

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Outcome, Session};

/// The most **vertices** one move may touch: the tree's own bound.
const MOST_VERTICES: usize = 50_000;

/// A **failure** of the command, naming it.
fn failed(id: &str, message: String) -> EngineError {
    EngineError::Failed { id: id.to_string(), message }
}

/// A **point**, read from the caller's JSON.
fn point_of(value: &Json, id: &str, what: &str) -> Result<(f64, f64), EngineError> {
    let x = value.get("x").and_then(|x| x.as_f64());
    let y = value.get("y").and_then(|y| y.as_f64());
    match (x, y) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok((x, y)),
        _ => Err(failed(id, format!("{what} is a point in the world's units"))),
    }
}

/// A **vertex** of a geometry: the two ends of a line, or the points of
/// a polyline.
fn vertices_of(kind: &str, geometry: &Json) -> Option<Vec<(f64, f64)>> {
    match kind {
        "cad.entity.line" => {
            let from = geometry.get("from")?;
            let to = geometry.get("to")?;
            let from = point_in(from)?;
            let to = point_in(to)?;
            Some(vec![from, to])
        }
        "cad.entity.polyline" => {
            let points = geometry.get("points")?.as_array()?;
            let mut out = Vec::with_capacity(points.len());
            for point in points {
                out.push(point_in(point)?);
            }
            Some(out)
        }
        _ => None,
    }
}

/// A **point** value, if it is one.
fn point_in(value: &Json) -> Option<(f64, f64)> {
    let x = value.get("x")?.as_f64()?;
    let y = value.get("y")?.as_f64()?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

/// The geometry with the chosen vertices moved by `delta`.
fn moved(kind: &str, geometry: &Json, moved_at: &[usize], delta: (f64, f64)) -> Option<Json> {
    let mut out = geometry.clone();
    let write = |x: f64, y: f64| json!({ "x": x, "y": y });
    match kind {
        "cad.entity.line" => {
            for (index, key) in ["from", "to"].into_iter().enumerate() {
                if !moved_at.contains(&index) {
                    continue;
                }
                let (x, y) = point_in(out.get(key)?)?;
                let (x, y) = (x + delta.0, y + delta.1);
                if !x.is_finite() || !y.is_finite() {
                    return None;
                }
                *out.get_mut(key)? = write(x, y);
            }
            Some(out)
        }
        "cad.entity.polyline" => {
            let points = out.get_mut("points")?.as_array_mut()?;
            for (index, point) in points.iter_mut().enumerate() {
                if !moved_at.contains(&index) {
                    continue;
                }
                let (x, y) = point_in(point)?;
                let (x, y) = (x + delta.0, y + delta.1);
                if !x.is_finite() || !y.is_finite() {
                    return None;
                }
                *point = write(x, y);
            }
            Some(out)
        }
        _ => None,
    }
}

/// One **entity** a move acts on, with its geometry and vertices.
struct Editable {
    entity: u64,
    kind: String,
    geometry: Json,
    vertices: Vec<(f64, f64)>,
}

/// The **entities** a move acts on, each with its geometry.
fn entities_of(session: &Session, value: &Json, id: &str) -> Result<Vec<Editable>, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(failed(id, "`entities` is a list of entities".to_string()));
    };
    if list.is_empty() {
        return Err(failed(id, "there are no entities to edit".to_string()));
    }
    if list.len() > MOST_VERTICES {
        return Err(failed(id, format!("at most {MOST_VERTICES} entities may be edited in one move")));
    }
    let mut out = Vec::with_capacity(list.len());
    for entry in list {
        let Some(entity) = entry.as_u64() else {
            return Err(failed(id, "an entity is the number of a node".to_string()));
        };
        let Some(node) = session.document().node(entity) else {
            return Err(failed(id, format!("there is no entity `{entity}`")));
        };
        if !matches!(node.kind.as_str(), "cad.entity.line" | "cad.entity.polyline") {
            return Err(failed(
                id,
                format!(
                    "only lines and polylines have vertices to move, and `{entity}` is a `{}`",
                    node.kind
                ),
            ));
        }
        crate::editable::may_edit(session.document(), entity, id)?;
        let Some(geometry) = node.data.get("geometry") else {
            return Err(failed(id, format!("the entity `{entity}` has no geometry")));
        };
        let Some(vertices) = vertices_of(&node.kind, geometry) else {
            return Err(failed(id, format!("the entity `{entity}` has no vertices")));
        };
        out.push(Editable { entity, kind: node.kind.clone(), geometry: geometry.clone(), vertices });
    }
    let total: usize = out.iter().map(|entry| entry.vertices.len()).sum();
    if total > MOST_VERTICES {
        return Err(failed(id, format!("at most {MOST_VERTICES} vertices may be moved in one operation")));
    }
    Ok(out)
}

commands! {
    /// **Move** chosen **vertices** of lines and polylines by a vector.
    ///
    /// A vertex is chosen by a window (both corners) or by an explicit
    /// list of `{entity, index}`; the chosen vertices move by `delta`
    /// and the rest of the geometry stays.
    cad.entity.vertex.move {
        area: "cad",
        layer: "cad",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The lines and polylines whose vertices may move.
            entities: Json,
            /// The vector the chosen vertices move by.
            delta: Json,
            /// The vertices to move: a list of `{entity, index}`, with
            /// the index numbered from nothing.
            vertices: Option<Json>,
            /// The first corner of the window of vertices to move.
            first: Option<Json>,
            /// The second corner of the window of vertices to move.
            second: Option<Json>,
        },
        run: {
            let id = "cad.entity.vertex.move";
            let delta = point_of(&self.delta, id, "the vector")?;
            let entities = entities_of(session, &self.entities, id)?;
            let window = self.first.as_ref().zip(self.second.as_ref());
            if self.vertices.is_some() && (self.first.is_some() || self.second.is_some()) {
                return Err(failed(id, "choose a window or explicit vertices".to_string()));
            }
            let selected: BTreeSet<(u64, usize)> = if let Some(list) = &self.vertices {
                let Some(entries) = list.as_array() else {
                    return Err(failed(id, "`vertices` is a list of `{entity, index}`".to_string()));
                };
                if entries.len() > MOST_VERTICES {
                    return Err(failed(
                        id,
                        format!("at most {MOST_VERTICES} vertices may be moved in one operation"),
                    ));
                }
                let mut chosen = BTreeSet::new();
                for entry in entries {
                    let entity = entry.get("entity").and_then(|value| value.as_u64());
                    let index = entry.get("index").and_then(|value| value.as_u64()).and_then(|value| usize::try_from(value).ok());
                    let (Some(entity), Some(index)) = (entity, index) else {
                        return Err(failed(id, "a vertex is an entity and an index".to_string()));
                    };
                    let Some(entry) = entities.iter().find(|entry| entry.entity == entity) else {
                        return Err(failed(
                            id,
                            format!("the vertex `{entity}:{index}` is outside the selection"),
                        ));
                    };
                    if index >= entry.vertices.len() {
                        return Err(failed(
                            id,
                            format!("the vertex `{entity}:{index}` is outside the selection or its index is invalid"),
                        ));
                    }
                    chosen.insert((entity, index));
                }
                chosen
            } else {
                let Some((first, second)) = window else {
                    return Err(failed(
                        id,
                        "choose a window (first and second) or explicit vertices".to_string(),
                    ));
                };
                let first = point_of(first, id, "the first corner")?;
                let second = point_of(second, id, "the second corner")?;
                let (min_x, max_x) = (first.0.min(second.0), first.0.max(second.0));
                let (min_y, max_y) = (first.1.min(second.1), first.1.max(second.1));
                let mut chosen = BTreeSet::new();
                for entry in &entities {
                    for (index, (x, y)) in entry.vertices.iter().enumerate() {
                        if (min_x..=max_x).contains(x) && (min_y..=max_y).contains(y) {
                            chosen.insert((entry.entity, index));
                        }
                    }
                }
                chosen
            };
            if selected.is_empty() {
                return Err(failed(id, "no vertices selected".to_string()));
            }
            let mut planned: Vec<(u64, Json)> = Vec::new();
            let mut count = 0usize;
            for entry in &entities {
                let moved_at: Vec<usize> = selected
                    .iter()
                    .filter(|(chosen, _)| *chosen == entry.entity)
                    .map(|(_, index)| *index)
                    .collect();
                if moved_at.is_empty() {
                    continue;
                }
                let Some(next) = moved(&entry.kind, &entry.geometry, &moved_at, delta) else {
                    return Err(failed(
                        id,
                        "the displacement exceeds the numeric limits of the geometry".to_string(),
                    ));
                };
                count += moved_at.len();
                planned.push((entry.entity, next));
            }
            if count == 0 {
                return Err(failed(id, "no vertices selected".to_string()));
            }
            for (entity, geometry) in &planned {
                let Some(node) = session.document_mut()?.node_mut(*entity) else {
                    return Err(failed(id, format!("there is no entity `{entity}`")));
                };
                node.data["geometry"] = geometry.clone();
            }
            let edited: Vec<u64> = planned.iter().map(|(entity, _)| *entity).collect();
            Ok(Outcome::changed(format!("moved {count} vertex/vertices")).with_data(json!({
                "vertices": count,
                "entities": edited,
            })))
        }
    }
}
