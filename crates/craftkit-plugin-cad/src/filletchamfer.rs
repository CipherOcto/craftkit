//! The **corner** of a polyline: rounded or broken, by a command.
//!
//! A corner is a **vertex** of a polyline, and the two edges that meet
//! there. A **fillet** rounds it with an arc, and a **chamfer**
//! breaks it with a straight cut.
//!
//! # The rules
//!
//! - **A corner is rounded or broken by a command**, and never by
//!   editing the geometry: the command works the corner out.
//! - **A corner is a vertex of a polyline.** The end of a polyline is
//!   not a corner, and a line has no corner at all.
//! - **The tangent points are worked out, not approximated.** The
//!   centre of a fillet is at the right distance from the corner, and
//!   the arc is tangent to both edges.
//! - **A fillet that is longer than the edge it is on is refused.**
//!   The tangent point would fall outside the edge.
//! - **A chamfer is a straight cut**: two points, each the given
//!   distance from the corner.
//!
//! # What the port found
//!
//! - **The upstream's fillet rounds a corner of anything** — of two
//!   lines, of a polyline, of a solid's edge — and it has a trim and a
//!   extend option for the edges it touches. Here a corner is a
//!   **vertex of a polyline**, and the edges are the ones the polyline
//!   has.
//! - **The upstream's chamfer cuts a corner at a distance, or at two
//!   distances**, and it may keep the edges or trim them. Here a
//!   chamfer is a straight cut at **one** distance on each side.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session};

/// The **points** of a polyline, as its geometry holds them.
fn points_of(geometry: &Json) -> Option<Vec<(f64, f64)>> {
    let list = geometry.get("points")?.as_array()?;
    let mut points: Vec<(f64, f64)> = Vec::with_capacity(list.len());
    for one in list {
        let x = one.get("x")?.as_f64()?;
        let y = one.get("y")?.as_f64()?;
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        points.push((x, y));
    }
    Some(points)
}

/// The **length** of a straight piece.
fn length_of(from: (f64, f64), to: (f64, f64)) -> f64 {
    ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt()
}

/// The **corner** of a polyline: the two edges that meet at a vertex.
///
/// The answer is the corner's own point, the two directions of the
/// edges, and the **turn**: how far the polyline turns at the corner.
struct Corner {
    /// The corner's own point.
    at: (f64, f64),
    /// The direction of the edge before it.
    before: (f64, f64),
    /// The direction of the edge after it.
    after: (f64, f64),
    /// The **turn**, in radians: how far the polyline turns at the
    /// corner. It is signed — a left turn is positive.
    turn: f64,
}

impl Corner {
    /// The corner at a vertex of a polyline.
    fn of(points: &[(f64, f64)], index: usize) -> Option<Corner> {
        if index == 0 || index + 1 >= points.len() {
            return None;
        }
        let before_point = points[index - 1];
        let at = points[index];
        let after_point = points[index + 1];
        let before_length = length_of(before_point, at);
        let after_length = length_of(at, after_point);
        if before_length <= f64::MIN_POSITIVE || after_length <= f64::MIN_POSITIVE {
            return None;
        }
        let before = ((at.0 - before_point.0) / before_length, (at.1 - before_point.1) / before_length);
        let after = ((after_point.0 - at.0) / after_length, (after_point.1 - at.1) / after_length);
        // The **turn**: the angle from the first direction to the
        // second, signed.
        let cross = before.0 * after.1 - before.1 * after.0;
        let dot = before.0 * after.0 + before.1 * after.1;
        let turn = cross.atan2(dot);
        Some(Corner { at, before, after, turn })
    }

    /// The **tangent points** of a fillet of a radius: where the arc
    /// touches the two edges.
    ///
    /// The answer is the fillet: the two points, the centre of the
    /// arc, and how far along the edges the tangent points are.
    fn tangent_of(&self, radius: f64) -> Option<Fillet> {
        let turn = self.turn.abs();
        if turn <= f64::EPSILON || (std::f64::consts::PI - turn).abs() <= f64::EPSILON {
            // A corner that does not turn, or that turns right round, is
            // not a corner this tree fills.
            return None;
        }
        // The **tangent distance**: how far from the corner the arc
        // touches the edge.
        let tangent = radius * (turn / 2.0).tan();
        if !tangent.is_finite() || tangent <= 0.0 {
            return None;
        }
        // The **normals** of the two edges, pointing to the inside of
        // the turn.
        let sign = if self.turn > 0.0 { 1.0 } else { -1.0 };
        let first_normal = (sign * -self.before.1, sign * self.before.0);
        let second_normal = (sign * -self.after.1, sign * self.after.0);
        // The **centre**: where the two edges, moved out by the radius,
        // meet.
        let denominator = 1.0 + first_normal.0 * second_normal.0 + first_normal.1 * second_normal.1;
        if denominator.abs() <= f64::EPSILON {
            return None;
        }
        let centre = (
            self.at.0 + radius * (first_normal.0 + second_normal.0) / denominator,
            self.at.1 + radius * (first_normal.1 + second_normal.1) / denominator,
        );
        // The **tangent points**: on the edges, the distance of the
        // tangent from the corner.
        let first = (self.at.0 - self.before.0 * tangent, self.at.1 - self.before.1 * tangent);
        let second = (self.at.0 + self.after.0 * tangent, self.at.1 + self.after.1 * tangent);
        Some(Fillet { first, second, centre, tangent })
    }
}

/// A **fillet**: the two tangent points, the centre of the arc, and
/// how far along the edges the tangent points are.
struct Fillet {
    /// Where the arc touches the edge before the corner.
    first: (f64, f64),
    /// Where the arc touches the edge after the corner.
    second: (f64, f64),
    /// The centre of the arc.
    centre: (f64, f64),
    /// How far along the edges the tangent points are.
    tangent: f64,
}

/// A **polyline** and the **corner** of it that a command was asked
/// about.
struct At {
    /// The polyline's own id.
    entity: u64,
    /// Its name.
    name: String,
    /// Its points.
    points: Vec<(f64, f64)>,
    /// The corner.
    corner: Corner,
}

/// The **polyline** of some points.
fn polyline_value(points: &[(f64, f64)]) -> Json {
    let points: Vec<Json> = points.iter().map(|point| json!({ "x": point.0, "y": point.1 })).collect();
    json!({ "points": points, "closed": false })
}

/// The **polyline** a node is, and the corner it is asked about.
fn the_corner(session: &Session, command: &str, entity: u64, corner: usize) -> Result<At, EngineError> {
    let Some(node) = session.document().node(entity) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no entity `{entity}`"),
        });
    };
    if node.kind != "cad.entity.polyline" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("a corner is a vertex of a polyline, and a `{}` has none", node.kind),
        });
    }
    let Some(geometry) = node.data.get("geometry") else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the entity `{entity}` has no geometry"),
        });
    };
    if geometry.get("closed").and_then(|closed| closed.as_bool()).unwrap_or(false) {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: "a closed polyline has no corner to fillet here".to_string(),
        });
    }
    let Some(points) = points_of(geometry) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the entity `{entity}` has no points"),
        });
    };
    let Some(found) = Corner::of(&points, corner) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the vertex `{corner}` is not a corner of the polyline"),
        });
    };
    Ok(At { entity, name: node.name.clone(), points, corner: found })
}

commands! {
    /// **Round** a corner of a polyline with a **fillet**.
    ///
    /// The corner is replaced by an **arc**, tangent to both edges, and
    /// the polyline is cut in two: the two parts and the arc are three
    /// entities, and the arc joins them.
    cad.entity.fillet {
        area: "cad",
        layer: "cad",
        icon: "arc",
        mutates,
        undoable,
        params: {
            /// The polyline.
            entity: NodeRef,
            /// The **corner**: the number of the vertex.
            corner: Number,
            /// The radius of the arc: above nothing.
            radius: Number,
        },
        run: {
            let id = "cad.entity.fillet".to_string();
            let radius = self.radius.0;
            if !radius.is_finite() || radius <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the radius of a fillet is a number above nothing".to_string(),
                });
            }
            let corner = self.corner.0.round();
            if corner < 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a corner is a vertex of a polyline, and it is not a negative one".to_string(),
                });
            }
            let at = the_corner(session, &id, self.entity.0, corner as usize)?;
            let (entity, name, points, found) = (at.entity, at.name, at.points, at.corner);
            let Some(fillet) = found.tangent_of(radius) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "there is no corner to round here".to_string(),
                });
            };
            // The **tangent points** must lie on the edges: a fillet
            // that is longer than the edge it is on has no place to go.
            let (first, second, centre, tangent) =
                (fillet.first, fillet.second, fillet.centre, fillet.tangent);
            let before_length = length_of(points[corner as usize - 1], points[corner as usize]);
            let after_length = length_of(points[corner as usize], points[corner as usize + 1]);
            if tangent > before_length || tangent > after_length {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the fillet is longer than the edge it is on".to_string(),
                });
            }
            let block = crate::block_of(session.document(), entity).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the entity `{entity}` is in no block"),
            })?;
            // The **two parts** of the polyline, and the arc that joins
            // them.
            let mut first_part: Vec<(f64, f64)> = points[..corner as usize].to_vec();
            first_part.push(first);
            let mut second_part: Vec<(f64, f64)> = vec![second];
            second_part.extend_from_slice(&points[corner as usize + 1..]);
            let made = crate::add_entity(
                session,
                block,
                &name,
                "cad.entity.polyline",
                polyline_value(&first_part),
                "cad.entity.fillet",
            )?;
            let other = crate::add_entity(
                session,
                block,
                &format!("{name} (2)"),
                "cad.entity.polyline",
                polyline_value(&second_part),
                "cad.entity.fillet",
            )?;
            // The **arc**: its centre, its radius and its two ends. The
            // ends are the tangent points, and the arc runs the way the
            // polyline turns.
            // The arc runs **counter-clockwise**, so a corner that turns
            // to the right is written the other way round.
            let (start, end) = if found.turn > 0.0 { (first, second) } else { (second, first) };
            let arc = crate::add_entity(
                session,
                block,
                &format!("{name} (fillet)"),
                "cad.entity.arc",
                json!({
                    "center": { "x": centre.0, "y": centre.1 },
                    "radius": radius,
                    "start": { "x": start.0, "y": start.1 },
                    "end": { "x": end.0, "y": end.1 },
                }),
                "cad.entity.fillet",
            )?;
            // The old polyline is gone: it has become the two parts and
            // the arc.
            session.document_mut()?.remove_node(entity);
            Ok(Outcome::changed(format!("rounded the corner of `{name}`"))
                .with_data(json!({
                    "entity": made,
                    "other": other,
                    "arc": arc,
                    "corner": corner,
                    "radius": radius,
                    "centre": { "x": centre.0, "y": centre.1 },
                })))

        }
    }

    /// **Break** a corner of a polyline with a **chamfer**.
    ///
    /// The corner is cut by a **straight line**: two points, each the
    /// given distance from the corner, and the polyline keeps its own
    /// shape with the corner gone.
    cad.entity.chamfer {
        area: "cad",
        layer: "cad",
        icon: "cut",
        mutates,
        undoable,
        params: {
            /// The polyline.
            entity: NodeRef,
            /// The **corner**: the number of the vertex.
            corner: Number,
            /// The distance of the cut from the corner: above nothing.
            distance: Number,
        },
        run: {
            let id = "cad.entity.chamfer".to_string();
            let distance = self.distance.0;
            if !distance.is_finite() || distance <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the distance of a chamfer is a number above nothing".to_string(),
                });
            }
            let corner = self.corner.0.round();
            if corner < 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a corner is a vertex of a polyline, and it is not a negative one".to_string(),
                });
            }
            let at = the_corner(session, &id, self.entity.0, corner as usize)?;
            let (entity, points, found) = (at.entity, at.points, at.corner);
            // The **two points** of the cut: each the distance from the
            // corner, along its own edge.
            let before_length = length_of(points[corner as usize - 1], points[corner as usize]);
            let after_length = length_of(points[corner as usize], points[corner as usize + 1]);
            if distance > before_length || distance > after_length {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the chamfer is longer than the edge it is on".to_string(),
                });
            }
            let first = (
                found.at.0 - found.before.0 * distance,
                found.at.1 - found.before.1 * distance,
            );
            let second = (
                found.at.0 + found.after.0 * distance,
                found.at.1 + found.after.1 * distance,
            );
            let mut kept: Vec<(f64, f64)> = points[..corner as usize].to_vec();
            kept.push(first);
            kept.push(second);
            kept.extend_from_slice(&points[corner as usize + 1..]);
            let Some(node) = session.document_mut()?.node_mut(entity) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no entity `{entity}`"),
                });
            };
            node.data["geometry"] = polyline_value(&kept);
            Ok(Outcome::changed(format!("broke the corner of the polyline `{entity}`"))
                .with_data(json!({
                    "entity": entity,
                    "corner": corner,
                    "distance": distance,
                    "points": kept.len(),
                })))

        }
    }
}
