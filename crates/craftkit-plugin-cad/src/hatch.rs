//! The **fill** of a drawing: a hatch, and the **patterns** it is made
//! of.
//!
//! A hatch is a **drawn entity**: it has a boundary, and the boundary
//! is filled with a **pattern**. The pattern is not written into the
//! hatch: it is an **entry in a pattern library**, and the hatch names
//! it. A pattern that is not in the library is refused by name.
//!
//! # The rules
//!
//! - **A pattern has a name, an angle and a spacing.** The angle is
//!   in degrees, and the spacing is above nothing.
//! - **A pattern is an entry in a library.** A hatch's pattern is
//!   named, and a name that is not in the library is refused.
//! - **A hatch has a boundary.** A boundary of fewer than three points
//!   encloses nothing, and is refused.
//! - **The pattern is derived, never stored.** The hatch holds the
//!   **name** of its pattern and a **relation** to the entry; the
//!   lines of the pattern are worked out from the entry every time.
//!
//! # What the port found
//!
//! - **The upstream's pattern is a file of its own** — a `.pat` with
//!   its own numbers, its own names and its own line families — and
//!   the hatch names a pattern of that file. Here the library is the
//!   drawing's own: the patterns are nodes of the drawing, and the
//!   hatch names one of them.
//! - **The upstream's hatch has a seed point, an origin and a style**,
//!   and it draws its lines in the order the file says. Here the
//!   pattern's lines are **worked out**: the angle and the spacing say
//!   where they are, and the boundary says where they stop.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Text};

/// The **relation** a hatch holds to its pattern.
pub(crate) const PATTERN: &str = "cad.pattern";

/// The **points** of a boundary, read from the caller's JSON.
fn boundary_of(value: &Json, id: &str) -> Result<Vec<(f64, f64)>, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the boundary of a hatch is a list of points".to_string(),
        });
    };
    let mut points: Vec<(f64, f64)> = Vec::with_capacity(list.len());
    for one in list {
        let x = one.get("x").and_then(|x| x.as_f64());
        let y = one.get("y").and_then(|y| y.as_f64());
        let (Some(x), Some(y)) = (x, y) else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "the boundary of a hatch is made of points in the world's units".to_string(),
            });
        };
        if !x.is_finite() || !y.is_finite() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "the boundary of a hatch is made of points in the world's units".to_string(),
            });
        }
        points.push((x, y));
    }
    if points.len() < 3 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a boundary of fewer than three points encloses nothing".to_string(),
        });
    }
    Ok(points)
}

/// The **lines** of a pattern over a boundary: where each of them is,
/// and how far it goes.
///
/// The lines are the pattern's own: they run at its angle, one
/// **spacing** from the next. A line is cut off where the boundary
/// ends: the crossings of the line with the boundary say where.
pub(crate) fn lines_of(degrees: f64, spacing: f64, boundary: &[(f64, f64)]) -> Vec<((f64, f64), (f64, f64))> {
    if spacing <= 0.0 || boundary.len() < 3 {
        return Vec::new();
    }
    // The **box** the boundary covers: the pattern's lines are worked
    // out over it, and nowhere else.
    let mut lowest = (f64::INFINITY, f64::INFINITY);
    let mut highest = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (x, y) in boundary {
        lowest.0 = lowest.0.min(*x);
        lowest.1 = lowest.1.min(*y);
        highest.0 = highest.0.max(*x);
        highest.1 = highest.1.max(*y);
    }
    // The **direction** of the lines, and the **normal** they step
    // along.
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (dx, dy) = (cos, sin);
    let (nx, ny) = (-sin, cos);
    // How far the box reaches along the normal: that is how many lines
    // there are.
    let corners =
        [(lowest.0, lowest.1), (highest.0, lowest.1), (highest.0, highest.1), (lowest.0, highest.1)];
    let mut along: Vec<f64> = corners.iter().map(|point| point.0 * nx + point.1 * ny).collect();
    along.sort_by(|first, second| first.total_cmp(second));
    let first = along.first().copied().unwrap_or(0.0);
    let last = along.last().copied().unwrap_or(0.0);
    let mut lines: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let mut step = first;
    // The number of lines is bounded by the box and the spacing: a
    // spacing of nothing would be an infinity of them.
    let mut guard = 0usize;
    while step <= last + spacing * 0.5 && guard < 100_000 {
        guard += 1;
        // The **line**: a point on it and its direction.
        let centre = (lowest.0 + highest.0) / 2.0;
        let middle = (lowest.1 + highest.1) / 2.0;
        let base = (
            centre + nx * (step - (centre * nx + middle * ny)),
            middle + ny * (step - (centre * nx + middle * ny)),
        );
        let reach = (highest.0 - lowest.0).abs() + (highest.1 - lowest.1).abs();
        let from = (base.0 - dx * reach, base.1 - dy * reach);
        let to = (base.0 + dx * reach, base.1 + dy * reach);
        for piece in cuts_of(from, to, boundary) {
            lines.push(piece);
        }
        step += spacing;
    }
    lines
}

/// The **pieces** of a straight line that lie inside a boundary.
///
/// The crossings of the line with the boundary say where the line
/// goes in and out, and the pieces between them are inside.
fn cuts_of(from: (f64, f64), to: (f64, f64), boundary: &[(f64, f64)]) -> Vec<((f64, f64), (f64, f64))> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= f64::MIN_POSITIVE {
        return Vec::new();
    }
    let mut crossings: Vec<f64> = Vec::new();
    for index in 0..boundary.len() {
        let (ax, ay) = boundary[index];
        let (bx, by) = boundary[(index + 1) % boundary.len()];
        let (sx, sy) = (bx - ax, by - ay);
        let denominator = dx * sy - dy * sx;
        if denominator.abs() <= f64::MIN_POSITIVE {
            continue;
        }
        let (qx, qy) = (ax - from.0, ay - from.1);
        let along = (qx * sy - qy * sx) / denominator;
        let across = (qx * dy - qy * dx) / denominator;
        if !(0.0..=1.0).contains(&along) || !(0.0..=1.0).contains(&across) {
            continue;
        }
        crossings.push(along);
    }
    crossings.sort_by(|first, second| first.total_cmp(second));
    crossings.dedup_by(|first, second| (*first - *second).abs() < 1.0e-9);
    let mut pieces: Vec<((f64, f64), (f64, f64))> = Vec::new();
    for pair in crossings.windows(2) {
        // Between two crossings the line is inside the boundary: the
        // first crossing is where it goes in, and the second is where
        // it comes out.
        let (start, end) = (pair[0], pair[1]);
        if end - start <= 1.0e-9 {
            continue;
        }
        let piece = ((from.0 + dx * start, from.1 + dy * start), (from.0 + dx * end, from.1 + dy * end));
        // A line that lies **along** the boundary is the boundary, and
        // it is not drawn again.
        if along_the_boundary(piece, boundary) {
            continue;
        }
        pieces.push(piece);
    }
    pieces
}

/// Whether a straight piece lies **along** an edge of the boundary.
fn along_the_boundary(piece: ((f64, f64), (f64, f64)), boundary: &[(f64, f64)]) -> bool {
    let (from, to) = piece;
    for index in 0..boundary.len() {
        let (ax, ay) = boundary[index];
        let (bx, by) = boundary[(index + 1) % boundary.len()];
        let (dx, dy) = (bx - ax, by - ay);
        let length = (dx * dx + dy * dy).sqrt();
        if length <= f64::MIN_POSITIVE {
            continue;
        }
        let first = (from.0 - ax) * dy - (from.1 - ay) * dx;
        let second = (to.0 - ax) * dy - (to.1 - ay) * dx;
        if first.abs() <= 1.0e-6 * length && second.abs() <= 1.0e-6 * length {
            return true;
        }
    }
    false
}

/// The **boundary** of a hatch, as its geometry holds it.
pub(crate) fn boundary_of_geometry(geometry: &Json) -> Option<Vec<(f64, f64)>> {
    let list = geometry.get("boundary")?.as_array()?;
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

/// Whether a point is **inside** a boundary.
pub(crate) fn inside_boundary(point: (f64, f64), boundary: &[(f64, f64)]) -> bool {
    if boundary.len() < 3 {
        return false;
    }
    let mut crossings = 0usize;
    for index in 0..boundary.len() {
        let (x0, y0) = boundary[index];
        let (x1, y1) = boundary[(index + 1) % boundary.len()];
        if (y0 > point.1) == (y1 > point.1) {
            continue;
        }
        let across = (x1 - x0) * (point.1 - y0) / (y1 - y0) + x0;
        if across > point.0 {
            crossings += 1;
        }
    }
    crossings % 2 == 1
}

/// The **pattern** a hatch is drawn with: the entry the hatch names.
pub(crate) fn pattern_of<'a>(
    document: &'a craftkit_sdk::Document,
    node: &craftkit_sdk::Node,
) -> Option<&'a craftkit_sdk::Node> {
    let relations = document.relations_from(node.id, Some(PATTERN));
    let relation = relations.first()?;
    document.node(relation.to)
}

/// The **angle** of a pattern, in radians.
pub(crate) fn angle_of(pattern: &craftkit_sdk::Node) -> Option<f64> {
    pattern.data.get("angle").and_then(|angle| angle.as_f64()).filter(|angle| angle.is_finite())
}

/// The **spacing** of a pattern.
pub(crate) fn spacing_of(pattern: &craftkit_sdk::Node) -> Option<f64> {
    pattern
        .data
        .get("spacing")
        .and_then(|spacing| spacing.as_f64())
        .filter(|spacing| spacing.is_finite() && *spacing > 0.0)
}

commands! {
    /// **Add** a **pattern** to a drawing's library.
    ///
    /// A pattern is an **entry**: a name, the angle its lines run at,
    /// and the distance between them.
    cad.pattern.add {
        area: "cad",
        layer: "cad",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The drawing whose library it goes in.
            drawing: NodeRef,
            /// The pattern's name.
            name: Text,
            /// The angle its lines run at, in degrees.
            angle: Number,
            /// The distance between its lines: above nothing.
            spacing: Number,
        },
        run: {
            let id = "cad.pattern.add".to_string();
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a pattern has a name".to_string(),
                });
            }
            let drawing = self.drawing.0;
            let Some(node) = session.document().node(drawing) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no drawing `{drawing}`"),
                });
            };
            if node.kind != "cad.drawing" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{drawing}` is a `{}` and not a drawing", node.kind),
                });
            }
            if node.children.iter().any(|child| child.kind == "cad.pattern" && child.name == name) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the library already has a pattern called `{name}`"),
                });
            }
            let angle = self.angle.0;
            if !angle.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the angle of a pattern is a number of degrees".to_string(),
                });
            }
            let spacing = self.spacing.0;
            if !spacing.is_finite() || spacing <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the spacing of a pattern is a number above nothing".to_string(),
                });
            }
            let made = session.document_mut()?.add_node_with_under(
                Some(drawing),
                name.clone(),
                "cad.pattern",
                None,
                json!({ "angle": angle, "spacing": spacing }),
            );
            Ok(Outcome::changed(format!("added the pattern `{name}`"))
                .with_data(json!({ "id": made, "name": name })))

        }
    }

    /// **Add** a **hatch** to a block.
    ///
    /// The hatch is filled with a **pattern** of the drawing's library,
    /// and the pattern is named: a name that is not in the library is
    /// refused.
    cad.entity.hatch.add {
        area: "cad",
        layer: "cad",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The block it goes in.
            block: NodeRef,
            /// What to call it.
            name: Text,
            /// The **boundary** it fills: `[{ "x": …, "y": … }, …]`.
            boundary: Json,
            /// The **pattern** it is filled with: the name of an entry
            /// in the drawing's library.
            pattern: Text,
        },
        run: {
            let id = "cad.entity.hatch.add".to_string();
            let boundary = boundary_of(&self.boundary, &id)?;
            let pattern_name = self.pattern.0.trim().to_string();
            if pattern_name.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a hatch is filled with a pattern, and it names one".to_string(),
                });
            }
            // The **pattern**: it is an entry in the drawing's library,
            // and a name that is not in it is refused by name.
            let block = self.block.0;
            let Some(block_node) = session.document().node(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no block `{block}`"),
                });
            };
            if block_node.kind != "cad.block" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{block}` is a `{}` and not a block", block_node.kind),
                });
            }
            let drawing = session
                .document()
                .roots()
                .iter()
                .find_map(|root| crate::parent_in(root, block))
                .ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the block `{block}` is in no drawing"),
                })?;
            let Some(pattern) = session
                .document()
                .node(drawing)
                .and_then(|drawing| {
                    drawing
                        .children
                        .iter()
                        .find(|child| child.kind == "cad.pattern" && child.name == pattern_name)
                        .cloned()
                })
            else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the library has no pattern called `{pattern_name}`"),
                });
            };
            let points: Vec<Json> =
                boundary.iter().map(|point| json!({ "x": point.0, "y": point.1 })).collect();
            let made = crate::add_entity(
                session,
                block,
                &self.name.0,
                "cad.entity.hatch",
                json!({ "boundary": points }),
                "cad.entity.hatch.add",
            )?;
            // The **relation** to the pattern: the hatch holds the name
            // and the edge, and the pattern's own facts are worked out
            // from the entry and not written into the hatch.
            session.document_mut()?.add_relation(craftkit_sdk::Relation::with_payload(
                made,
                pattern.id,
                PATTERN,
                json!({ "pattern": pattern_name }),
            ));
            Ok(Outcome::changed(format!("added the hatch `{}`", self.name.0))
                .with_data(json!({ "id": made, "name": self.name.0, "pattern": pattern_name })))

        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A **square** of a side, at a corner.
    fn a_square(at: (f64, f64), side: f64) -> Vec<(f64, f64)> {
        vec![(at.0, at.1), (at.0 + side, at.1), (at.0 + side, at.1 + side), (at.0, at.1 + side)]
    }

    /// The lines of a pattern are **worked out** from its angle and its
    /// spacing, and they stop at the boundary.
    #[test]
    fn the_lines_of_a_pattern_are_worked_out() {
        let lines = lines_of(0.0, 2.0, &a_square((0.0, 0.0), 10.0));
        assert_eq!(lines.len(), 4, "a square of ten with a spacing of two has four lines in it");
        for (from, to) in &lines {
            assert!((from.1 - to.1).abs() < 1.0e-6, "and they run at the pattern's angle");
            assert!(from.0 >= -1.0e-6 && to.0 <= 10.0 + 1.0e-6, "and they stop at the boundary");
            assert!((from.1 - from.1.round()).abs() < 1.0e-6, "and they are two apart");
        }
    }

    /// A pattern at an **angle** runs at that angle.
    #[test]
    fn a_pattern_at_an_angle_runs_at_that_angle() {
        let lines = lines_of(45.0, 5.0, &a_square((0.0, 0.0), 10.0));
        assert!(!lines.is_empty(), "the pattern has lines");
        for (from, to) in &lines {
            let across = (to.0 - from.0).abs();
            let down = (to.1 - from.1).abs();
            assert!((across - down).abs() < 1.0e-6, "and they run at forty-five degrees");
        }
    }

    /// A pattern of **nothing** has no lines.
    #[test]
    fn a_pattern_of_nothing_has_no_lines() {
        assert!(
            lines_of(0.0, 0.0, &a_square((0.0, 0.0), 10.0)).is_empty(),
            "and a spacing of nothing is no pattern"
        );
    }
}
