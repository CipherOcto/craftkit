//! The **regions** of a drawing: shapes with a boundary, and the
//! **boolean** that combines them.
//!
//! A region is a **loop** of points, or several: the first is the
//! solid and the ones that run the other way round are **holes** in it.
//! The way a loop runs says what it is — a loop that runs
//! counter-clockwise is solid, and a loop that runs clockwise is a
//! hole — and the region is the sum of its loops.
//!
//! # The rules
//!
//! - **A region is a boundary.** A region of fewer than three points
//!   encloses nothing, and is refused.
//! - **The boolean is a command, and its result is a region.** The two
//!   regions are combined and what comes out is a region of its own.
//! - **The boundary is worked out, not approximated.** Each boundary
//!   is split where it meets the other one, and the parts are put back
//!   together into the loops of the result.
//! - **A combination that is nothing is refused.** A thing that is
//!   nothing is not a region.
//! - **A region of more than one loop may not be combined here.** The
//!   tree combines two regions of one loop each.
//!
//! # What the port found
//!
//! - **The upstream's boolean works on closed curves of every kind** —
//!   circles, ellipses, splines, regions — and it has a way to keep
//!   the edges of a shape it could not work out. Here a region is a
//!   **loop of straight parts**, and the parts that are worked out are
//!   the ones that are straight.
//! - **The upstream's result keeps the curves it was given.** Here the
//!   result is a region: a boundary of straight parts, and nothing
//!   else.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Session, Text};

use crate::geometry::cross_of;

/// A **loop**: a closed boundary of points.
pub(crate) type Loop = Vec<(f64, f64)>;

/// How near two points have to be to be the **same** point.
///
/// It is the tree's own number for the rounding of a drawing: a
/// millimetre is a thousandth of a metre, and a part of a millimetre
/// is nothing to see.
const SAME: f64 = 1.0e-6;

/// The **loops** of a region, as its geometry holds them.
pub(crate) fn loops_of(geometry: &Json) -> Option<Vec<Loop>> {
    let list = geometry.get("loops")?.as_array()?;
    let mut loops: Vec<Loop> = Vec::with_capacity(list.len());
    for one in list {
        let points = one.as_array()?;
        let mut held: Loop = Vec::with_capacity(points.len());
        for point in points {
            let x = point.get("x")?.as_f64()?;
            let y = point.get("y")?.as_f64()?;
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            held.push((x, y));
        }
        loops.push(held);
    }
    Some(loops)
}

/// The **loops** of a region, written back.
fn loops_value(loops: &[Loop]) -> Json {
    let list: Vec<Json> = loops
        .iter()
        .map(|one| {
            let points: Vec<Json> = one.iter().map(|point| json!({ "x": point.0, "y": point.1 })).collect();
            Json::Array(points)
        })
        .collect();
    json!({ "loops": list })
}

/// The **area** of a loop, signed: it is positive when the loop runs
/// counter-clockwise, and negative when it runs the other way.
pub(crate) fn signed_area(one: &Loop) -> f64 {
    let mut total = 0.0;
    for index in 0..one.len() {
        let here = one[index];
        let next = one[(index + 1) % one.len()];
        total += here.0 * next.1 - next.0 * here.1;
    }
    total / 2.0
}

/// A loop that runs the **other way round**.
fn turned(one: &Loop) -> Loop {
    let mut out = one.clone();
    out.reverse();
    out
}

/// Whether a point is **inside** a loop.
///
/// The test is the **crossing** test: a ray from the point crosses the
/// boundary an odd number of times, and the point is inside.
fn inside(point: (f64, f64), one: &Loop) -> bool {
    if one.len() < 3 {
        return false;
    }
    let mut crossings = 0usize;
    for index in 0..one.len() {
        let (x0, y0) = one[index];
        let (x1, y1) = one[(index + 1) % one.len()];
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

/// Whether a point is **inside a region**: the winding of the point
/// about the region's loops is not zero.
pub(crate) fn inside_region(point: (f64, f64), loops: &[Loop]) -> bool {
    let mut winding = 0i64;
    for one in loops {
        if !inside(point, one) {
            continue;
        }
        winding += if signed_area(one) >= 0.0 { 1 } else { -1 };
    }
    winding != 0
}

/// A **part** of a boundary: a straight piece, and whether it lies
/// inside the other boundary.
#[derive(Clone)]
struct Part {
    /// Where the part starts.
    from: (f64, f64),
    /// Where the part ends.
    to: (f64, f64),
    /// Whether the part lies inside the other boundary.
    inside: bool,
}

/// The **parts** of a boundary, split where it meets another one.
///
/// Each part is labelled by the place it is in: the middle of the part
/// is inside the other boundary or it is not.
fn parts_of(one: &Loop, other: &Loop) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for index in 0..one.len() {
        let from = one[index];
        let to = one[(index + 1) % one.len()];
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = (dx * dx + dy * dy).sqrt();
        if length <= SAME {
            continue;
        }
        // The **crossings** of this edge with the other boundary, and
        // how far along the edge each one is.
        let mut cuts: Vec<f64> = Vec::new();
        for other_index in 0..other.len() {
            let other_from = other[other_index];
            let other_to = other[(other_index + 1) % other.len()];
            if let Some(point) = cross_of((from, to), (other_from, other_to)) {
                let along = ((point.0 - from.0).powi(2) + (point.1 - from.1).powi(2)).sqrt() / length;
                if along > SAME && along < 1.0 - SAME {
                    cuts.push(along);
                }
            }
        }
        cuts.sort_by(|first, second| first.total_cmp(second));
        cuts.dedup_by(|first, second| (*first - *second).abs() <= SAME);
        // The **parts** of the edge: from its start to the first
        // crossing, from one crossing to the next, and from the last
        // crossing to its end.
        let mut at = 0.0;
        for cut in cuts {
            if cut - at > SAME {
                parts.push(part_of(from, (dx, dy), at, cut, other));
            }
            at = cut;
        }
        if 1.0 - at > SAME {
            parts.push(part_of(from, (dx, dy), at, 1.0, other));
        }
    }
    parts
}

/// One **part** of an edge, and where it lies.
fn part_of(from: (f64, f64), (dx, dy): (f64, f64), start: f64, end: f64, other: &Loop) -> Part {
    let middle = (start + end) / 2.0;
    let point = (from.0 + dx * middle, from.1 + dy * middle);
    Part {
        from: (from.0 + dx * start, from.1 + dy * start),
        to: (from.0 + dx * end, from.1 + dy * end),
        inside: inside(point, other),
    }
}

/// The **loops** a set of parts makes.
///
/// The parts are put back together: each one starts where the last one
/// ended. A set of parts that does not close is **nothing** the tree
/// can work out, and is refused.
fn chain(parts: Vec<Part>) -> Option<Vec<Loop>> {
    let mut held: Vec<Part> = parts;
    let mut loops: Vec<Loop> = Vec::new();
    while !held.is_empty() {
        let first = held.remove(0);
        let mut loop_points: Loop = vec![first.from];
        let mut current = first.to;
        loop {
            let next = held.iter().position(|part| {
                (part.from.0 - current.0).abs() <= SAME && (part.from.1 - current.1).abs() <= SAME
            });
            let next = next?;
            let part = held.remove(next);
            current = part.to;
            loop_points.push(part.from);
            if (current.0 - loop_points[0].0).abs() <= SAME && (current.1 - loop_points[0].1).abs() <= SAME {
                break;
            }
        }
        if loop_points.len() >= 3 {
            loops.push(loop_points);
        }
    }
    Some(loops)
}

/// Whether a point lies **on** a straight piece.
fn on_piece(point: (f64, f64), piece: ((f64, f64), (f64, f64))) -> bool {
    let (from, to) = piece;
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= SAME {
        return false;
    }
    let across = dx * (point.1 - from.1) - dy * (point.0 - from.0);
    if across.abs() > SAME * length {
        return false;
    }
    let along = ((point.0 - from.0) * dx + (point.1 - from.1) * dy) / (length * length);
    (-SAME..=1.0 + SAME).contains(&along)
}

/// Whether two straight pieces **share** an edge: they lie on one
/// line and one of them lies along the other.
fn share_edge(first: ((f64, f64), (f64, f64)), second: ((f64, f64), (f64, f64))) -> bool {
    let (a0, a1) = first;
    let (b0, b1) = second;
    let (rx, ry) = (a1.0 - a0.0, a1.1 - a0.1);
    let (sx, sy) = (b1.0 - b0.0, b1.1 - b0.1);
    let first_length = (rx * rx + ry * ry).sqrt();
    let second_length = (sx * sx + sy * sy).sqrt();
    if first_length <= SAME || second_length <= SAME {
        return false;
    }
    // They lie on one line: the cross of their directions is nothing,
    // and the second lies on the first's line.
    if (rx * sy - ry * sx).abs() > SAME * first_length * second_length {
        return false;
    }
    let across = rx * (b0.1 - a0.1) - ry * (b0.0 - a0.0);
    if across.abs() > SAME * first_length {
        return false;
    }
    // They **overlap**: the far end of the second is beyond the start
    // of the first, or the other way about.
    let first_along =
        |point: (f64, f64)| ((point.0 - a0.0) * rx + (point.1 - a0.1) * ry) / (first_length * first_length);
    let (b0_along, b1_along) = (first_along(b0), first_along(b1));
    let low = b0_along.min(b1_along);
    let high = b0_along.max(b1_along);
    high > SAME && low < 1.0 - SAME
}

/// Whether two boundaries **meet in a way this tree does not work
/// out**: they share an edge, or one of them touches the other at a
/// point.
///
/// A shared edge is one piece of boundary that is in both of them, and
/// a touch is a vertex that lies on the other boundary. Neither is a
/// crossing, and the parts of the boundary cannot be worked out
/// around them.
fn meet_badly(one: &Loop, other: &Loop) -> bool {
    for index in 0..one.len() {
        let from = one[index];
        let to = one[(index + 1) % one.len()];
        for other_index in 0..other.len() {
            let other_from = other[other_index];
            let other_to = other[(other_index + 1) % other.len()];
            if share_edge((from, to), (other_from, other_to)) {
                return true;
            }
            if cross_of((from, to), (other_from, other_to)).is_none()
                && (on_piece(from, (other_from, other_to)) || on_piece(other_from, (from, to)))
            {
                return true;
            }
        }
    }
    false
}

/// The **result** of combining two regions.
///
/// The kind is `union`, `intersect` or `difference`, and the result is
/// the loops of the two boundaries put back together.
fn boolean(first: &Loop, second: &Loop, kind: &str) -> Option<Vec<Loop>> {
    // The loops run counter-clockwise, so that the way a loop runs
    // says what it is: a solid, or a hole.
    let mut one = first.clone();
    let mut other = second.clone();
    if signed_area(&one) < 0.0 {
        one = turned(&one);
    }
    if signed_area(&other) < 0.0 {
        other = turned(&other);
    }
    if meet_badly(&one, &other) {
        return None;
    }
    let parts_one = parts_of(&one, &other);
    let parts_other = parts_of(&other, &one);
    let mut chosen: Vec<Part> = Vec::new();
    match kind {
        "union" => {
            chosen.extend(parts_one.iter().filter(|part| !part.inside).cloned());
            chosen.extend(parts_other.iter().filter(|part| !part.inside).cloned());
        }
        "intersect" => {
            chosen.extend(parts_one.iter().filter(|part| part.inside).cloned());
            chosen.extend(parts_other.iter().filter(|part| part.inside).cloned());
        }
        "difference" => {
            chosen.extend(parts_one.iter().filter(|part| !part.inside).cloned());
            // The other region's boundary **inside** this one is the
            // hole, and a hole runs the other way round.
            chosen.extend(parts_other.iter().filter(|part| part.inside).map(|part| Part {
                from: part.to,
                to: part.from,
                inside: part.inside,
            }));
        }
        _ => return None,
    }
    let loops = chain(chosen)?;
    if loops.is_empty() {
        return None;
    }
    Some(loops)
}

/// The **region** a node is, if it is one: its loops.
fn the_region<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no region `{node}`"),
        });
    };
    if found.kind != "cad.region" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a region", found.kind),
        });
    }
    Ok(found)
}

/// The **one loop** a region is combined by.
///
/// A region of more than one loop is not combined here: the tree
/// combines two regions of one loop each.
fn the_loop(session: &Session, command: &str, node: u64) -> Result<Loop, EngineError> {
    let found = the_region(session, command, node)?;
    let Some(geometry) = found.data.get("geometry") else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the region `{node}` has no geometry"),
        });
    };
    let Some(loops) = loops_of(geometry) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the region `{node}` has no boundary"),
        });
    };
    if loops.len() != 1 {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!(
                "the region `{node}` has {} loops and this tree combines regions of one loop each",
                loops.len()
            ),
        });
    }
    Ok(loops[0].clone())
}

commands! {
    /// **Add** a **region** to a block.
    ///
    /// The region is a **loop** of points, and the loop is closed: the
    /// last point is joined to the first.
    cad.region.add {
        area: "cad",
        layer: "cad",
        icon: "polygon",
        mutates,
        undoable,
        params: {
            /// The block it goes in.
            block: NodeRef,
            /// What to call it.
            name: Text,
            /// Its **points**: `[{ "x": …, "y": … }, …]`.
            points: Json,
        },
        run: {
            let id = "cad.region.add".to_string();
            let Some(list) = self.points.as_array() else {
                return Err(EngineError::Failed {
                    id,
                    message: "the points of a region are a list of points".to_string(),
                });
            };
            let mut held: Loop = Vec::with_capacity(list.len());
            for value in list {
                let x = value.get("x").and_then(|x| x.as_f64());
                let y = value.get("y").and_then(|y| y.as_f64());
                let (Some(x), Some(y)) = (x, y) else {
                    return Err(EngineError::Failed {
                        id,
                        message: "the points of a region are points in the world's units".to_string(),
                    });
                };
                if !x.is_finite() || !y.is_finite() {
                    return Err(EngineError::Failed {
                        id,
                        message: "the points of a region are points in the world's units".to_string(),
                    });
                }
                held.push((x, y));
            }
            if held.len() < 3 {
                return Err(EngineError::Failed {
                    id,
                    message: "a region is a boundary, and fewer than three points enclose nothing"
                        .to_string(),
                });
            }
            // The loop runs counter-clockwise: a solid, and not a hole.
            if signed_area(&held) < 0.0 {
                held = turned(&held);
            }
            let made = crate::add_entity(
                session,
                self.block.0,
                &self.name.0,
                "cad.region",
                loops_value(&[held]),
                "cad.region.add",
            )?;
            Ok(Outcome::changed(format!("added the region `{}`", self.name.0))
                .with_data(json!({ "id": made, "name": self.name.0 })))

        }
    }

    /// **Combine** two regions, and the result is a region.
    ///
    /// The kind is `union`, `intersect` or `difference`: the first is
    /// what the two regions make together, the second is what they
    /// share, and the third is the first without the second.
    cad.region.boolean {
        area: "cad",
        layer: "cad",
        icon: "merge",
        mutates,
        undoable,
        params: {
            /// The block the result goes in.
            block: NodeRef,
            /// What to call the result.
            name: Text,
            /// The first region.
            first: NodeRef,
            /// The second region.
            second: NodeRef,
            /// The kind of combination: `union`, `intersect` or `difference`.
            kind: Text,
        },
        run: {
            let id = "cad.region.boolean".to_string();
            let kind = self.kind.0.trim().to_lowercase();
            if !matches!(kind.as_str(), "union" | "intersect" | "difference") {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "a combination is a `union`, an `intersect` or a `difference`, and not a `{kind}`"
                    ),
                });
            }
            let first = self.first.0;
            let second = self.second.0;
            let one = the_loop(session, &id, first)?;
            let other = the_loop(session, &id, second)?;
            let Some(loops) = boolean(&one, &other, &kind) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the two regions meet in a way this tree does not work out".to_string(),
                });
            };
            let made = crate::add_entity(
                session,
                self.block.0,
                &self.name.0,
                "cad.region",
                loops_value(&loops),
                "cad.region.boolean",
            )?;
            Ok(Outcome::changed(format!("combined the regions into `{}`", self.name.0))
                .with_data(json!({
                    "id": made,
                    "name": self.name.0,
                    "kind": kind,
                    "first": first,
                    "second": second,
                    "loops": loops.len(),
                    "area": area_of(&loops),
                })))

        }
    }
}

/// The **area** of a set of loops: the solid it covers less the holes
/// in it.
///
/// A hole runs the other way round, and its area is negative, and so it
/// takes away.
fn area_of(loops: &[Loop]) -> f64 {
    loops.iter().map(signed_area).sum()
}
