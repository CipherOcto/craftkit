//! The **modification** of an entity: moving it, turning it, making
//! it bigger or smaller, and taking it away.
//!
//! A drawing is not a picture: it is a set of things that may be
//! **moved**, **turned** and **scaled**, and every one of those is a
//! change of the geometry and of nothing else. The name of the
//! entity stays, the layer it is on stays, and the geometry is worked
//! out again.
//!
//! The tree's rules, and they are the finding:
//!
//! - a **turn** is about a **point**, and it is in **degrees**;
//! - a **scale** is about a **point** too, and its factor is above
//!   nothing: a scale of nothing is not a scale, and a scale of less
//!   than nothing turns a thing inside out;
//! - a **circle** that is scaled gets a **bigger radius**, and a
//!   circle that is turned keeps its radius;
//! - an **ellipse** that is scaled keeps its **ratio** — the minor
//!   axis is still the same part of the major one — and an ellipse
//!   that is turned has its **major axis turned** with it.
//!
//! # What the port found
//!
//! - **The tree's entities are a closed union and their modification
//!   is a change of the variant's fields**: here an entity is a node
//!   of an **open kind** and its modification is a change of the
//!   **geometry in its payload** — so a new kind of entity is
//!   modified by writing one more case and not by touching four
//!   places at once.
//! - **The tree's turn of a text turns the text's own angle** and here
//!   the same: a text carries its angle and the turn adds to it.
//!
//! # The cut
//!
//! - A curve is **trimmed or extended by a command**, and never by
//!   writing its geometry: the command finds the crossing itself.
//! - **The crossing is real.** It is the crossing of the entity with
//!   the cutting edge, worked out and not guessed at.
//! - **The piece the pick was on is taken away**, and the nearest cut
//!   on each side of the pick says where that piece began and ended.
//! - **A trim that cuts the middle out leaves two pieces**, and the
//!   second one is an entity of its own.
//! - **What cannot be cut is refused by name.** A circle and a closed
//!   polyline have no end to cut at, and an edge that is not a line, a
//!   polyline, a circle or an arc would have to be approximated.
//!
//! # What the port found
//!
//! - **The upstream's trim is a command with a mode and a fence.** It
//!   has Quick and Standard modes, a crossing window, a fence, and a
//!   whole drawing of edges to cut against. Here the **cutting edges
//!   are named**, one by one: the tree refuses a name it does not
//!   know, and a drawing is not a pile of edges that cut whatever they
//!   happen to touch.
//! - **The upstream's circle is trimmed into an arc, and its arc is
//!   trimmed by its angle.** Here a circle and an arc are refused as
//!   the thing being trimmed: this tree cuts things that have ends.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session};

use crate::geometry::{
    Edge, HIT, NOTHING, crossings_of, edges_of, on_arc, path_of, point_in, point_of, point_value, written,
};

/// The **geometry** of an entity, moved by a vector.
pub(crate) fn moved(kind: &str, geometry: &Json, dx: f64, dy: f64) -> Option<Json> {
    let mut out = geometry.clone();
    let shift = |value: &mut Json| {
        let x = value.get("x").and_then(|x| x.as_f64())? + dx;
        let y = value.get("y").and_then(|y| y.as_f64())? + dy;
        *value = written(x, y);
        Some(())
    };
    match kind {
        "cad.entity.line" => {
            shift(out.get_mut("from")?)?;
            shift(out.get_mut("to")?)?;
        }
        "cad.entity.circle" | "cad.entity.arc" => {
            shift(out.get_mut("center")?)?;
            if kind == "cad.entity.arc" {
                shift(out.get_mut("start")?)?;
                shift(out.get_mut("end")?)?;
            }
        }
        "cad.entity.ellipse" => {
            shift(out.get_mut("center")?)?;
        }
        "cad.entity.polyline" => {
            let points = out.get_mut("points")?.as_array_mut()?;
            for point in points.iter_mut() {
                shift(point)?;
            }
        }
        "cad.entity.text" | "cad.entity.insert" => {
            shift(out.get_mut("at")?)?;
        }
        _ => return None,
    }
    Some(out)
}

/// The **geometry** of an entity, turned about a point.
pub(crate) fn turned(kind: &str, geometry: &Json, about: (f64, f64), degrees: f64) -> Option<Json> {
    let mut out = geometry.clone();
    let angle = degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    let turn = |x: f64, y: f64| -> (f64, f64) {
        let dx = x - about.0;
        let dy = y - about.1;
        (about.0 + dx * cos - dy * sin, about.1 + dx * sin + dy * cos)
    };
    match kind {
        "cad.entity.line" => {
            for key in ["from", "to"] {
                let point = point_in(&out, key)?;
                let (x, y) = turn(point.0, point.1);
                *out.get_mut(key)? = written(x, y);
            }
        }
        "cad.entity.circle" | "cad.entity.arc" => {
            let center = point_in(&out, "center")?;
            let (x, y) = turn(center.0, center.1);
            out["center"] = written(x, y);
            if kind == "cad.entity.arc" {
                for key in ["start", "end"] {
                    let point = point_in(&out, key)?;
                    let (x, y) = turn(point.0, point.1);
                    *out.get_mut(key)? = written(x, y);
                }
            }
        }
        "cad.entity.ellipse" => {
            let center = point_in(&out, "center")?;
            let (x, y) = turn(center.0, center.1);
            out["center"] = written(x, y);
            // The major axis is a **vector**, and it turns with the
            // ellipse.
            let major = point_in(&out, "major")?;
            let (mx, my) = turn(major.0, major.1);
            out["major"] = written(mx - x, my - y);
        }
        "cad.entity.polyline" => {
            let points = out.get_mut("points")?.as_array_mut()?;
            for point in points.iter_mut() {
                let (x, y) = point_value(point)?;
                let (x, y) = turn(x, y);
                *point = written(x, y);
            }
        }
        "cad.entity.text" | "cad.entity.insert" => {
            let at = point_in(&out, "at")?;
            let (x, y) = turn(at.0, at.1);
            out["at"] = written(x, y);
            // A text carries its own angle, and the turn adds to it.
            if let Some(angle) = out.get("angle").and_then(|angle| angle.as_f64()) {
                out["angle"] = json!(angle + degrees);
            }
        }
        _ => return None,
    }
    Some(out)
}

/// Why a geometry could not be scaled.
enum NoScale {
    /// The kind of entity has no scaling rule here.
    Kind,
    /// The numbers ran past what a coordinate holds.
    Limits,
}

/// What a scale did: the kind, when it changed, and the geometry.
struct Scaled {
    /// The new kind, when an unequal scale turns a circle or an arc
    /// into an ellipse.
    kind: Option<&'static str>,
    /// The scaled geometry.
    geometry: Json,
}

/// The **sweep** from one angle to another, from nothing to a whole turn.
fn sweep_between(start: f64, end: f64) -> f64 {
    let mut sweep = end - start;
    while sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    }
    while sweep > std::f64::consts::TAU {
        sweep -= std::f64::consts::TAU;
    }
    sweep
}

/// An **angle** folded into nothing up to a whole turn.
fn folded(angle: f64) -> f64 {
    angle.rem_euclid(std::f64::consts::TAU)
}

/// The **major vector**, **ratio** and **parameter offset** of a circle
/// scaled into an ellipse by the half axes `sx` and `sy`.
///
/// The major axis is the longer of the two, and the ratio is the shorter
/// over the longer; an axis that is not above nothing has no ratio.
fn ellipse_basis(sx: f64, sy: f64) -> Result<((f64, f64), f64, f64), NoScale> {
    if !sx.is_finite() || !sy.is_finite() || sx <= 0.0 || sy <= 0.0 {
        return Err(NoScale::Limits);
    }
    if sx >= sy {
        Ok(((sx, 0.0), sy / sx, 0.0))
    } else {
        Ok(((0.0, sy), sx / sy, -std::f64::consts::FRAC_PI_2))
    }
}

/// The **geometry** of an entity, scaled about a point by the factors
/// `x` and `y`: the same factor on both axes, or one each.
fn scaled(kind: &str, geometry: &Json, about: (f64, f64), x: f64, y: f64) -> Result<Scaled, NoScale> {
    let mut out = geometry.clone();
    let at = |px: f64, py: f64| -> Result<(f64, f64), NoScale> {
        let (nx, ny) = (about.0 + (px - about.0) * x, about.1 + (py - about.1) * y);
        if !nx.is_finite() || !ny.is_finite() {
            return Err(NoScale::Limits);
        }
        Ok((nx, ny))
    };
    let uniform = x == y;
    let mut next_kind: Option<&'static str> = None;
    match kind {
        "cad.entity.line" => {
            for key in ["from", "to"] {
                let point = point_in(&out, key).ok_or(NoScale::Kind)?;
                let (px, py) = at(point.0, point.1)?;
                *out.get_mut(key).ok_or(NoScale::Kind)? = written(px, py);
            }
        }
        "cad.entity.circle" if uniform => {
            let center = point_in(&out, "center").ok_or(NoScale::Kind)?;
            let (px, py) = at(center.0, center.1)?;
            out["center"] = written(px, py);
            // A circle that is scaled gets a bigger radius.
            if let Some(radius) = out.get("radius").and_then(|radius| radius.as_f64()) {
                let radius = radius * x;
                if !radius.is_finite() || radius <= 0.0 {
                    return Err(NoScale::Limits);
                }
                out["radius"] = json!(radius);
            }
        }
        "cad.entity.circle" => {
            // An unequal scale turns a circle into an ellipse.
            let center = point_in(&out, "center").ok_or(NoScale::Kind)?;
            let radius = out.get("radius").and_then(|radius| radius.as_f64()).ok_or(NoScale::Kind)?;
            if !radius.is_finite() || radius <= 0.0 {
                return Err(NoScale::Kind);
            }
            let (px, py) = at(center.0, center.1)?;
            let (major, ratio, _offset) = ellipse_basis(radius * x, radius * y)?;
            out = json!({
                "center": written(px, py),
                "major": written(major.0, major.1),
                "ratio": ratio,
                "start": 0.0,
                "end": std::f64::consts::TAU,
            });
            next_kind = Some("cad.entity.ellipse");
        }
        "cad.entity.arc" if uniform => {
            let center = point_in(&out, "center").ok_or(NoScale::Kind)?;
            let (px, py) = at(center.0, center.1)?;
            out["center"] = written(px, py);
            if let Some(radius) = out.get("radius").and_then(|radius| radius.as_f64()) {
                let radius = radius * x;
                if !radius.is_finite() || radius <= 0.0 {
                    return Err(NoScale::Limits);
                }
                out["radius"] = json!(radius);
            }
            for key in ["start", "end"] {
                let point = point_in(&out, key).ok_or(NoScale::Kind)?;
                let (sx, sy) = at(point.0, point.1)?;
                *out.get_mut(key).ok_or(NoScale::Kind)? = written(sx, sy);
            }
        }
        "cad.entity.arc" => {
            // An unequal scale turns an arc into an elliptical arc, and
            // its ends are the parameters the new ellipse runs from.
            let center = point_in(&out, "center").ok_or(NoScale::Kind)?;
            let radius = crate::arcs::arc_radius(&out).ok_or(NoScale::Kind)?;
            let start = point_in(&out, "start").ok_or(NoScale::Kind)?;
            let end = point_in(&out, "end").ok_or(NoScale::Kind)?;
            let first = (start.1 - center.1).atan2(start.0 - center.0);
            let last = (end.1 - center.1).atan2(end.0 - center.0);
            let (px, py) = at(center.0, center.1)?;
            let (major, ratio, offset) = ellipse_basis(radius * x, radius * y)?;
            out = json!({
                "center": written(px, py),
                "major": written(major.0, major.1),
                "ratio": ratio,
                "start": folded(first + offset),
                "end": folded(last + offset),
            });
            next_kind = Some("cad.entity.ellipse");
        }
        "cad.entity.ellipse" if uniform => {
            let center = point_in(&out, "center").ok_or(NoScale::Kind)?;
            let (px, py) = at(center.0, center.1)?;
            out["center"] = written(px, py);
            // The major axis is a **vector** from the centre, and the
            // **ratio** is not scaled: the minor axis is still the same
            // part of the major one.
            let major = point_in(&out, "major").ok_or(NoScale::Kind)?;
            let (mx, my) = (major.0 * x, major.1 * y);
            if !mx.is_finite() || !my.is_finite() {
                return Err(NoScale::Limits);
            }
            out["major"] = written(mx, my);
        }
        "cad.entity.ellipse" => {
            // The major axis is a vector from the centre and the minor one
            // is it turned a quarter and made shorter by the ratio: the
            // two are scaled as vectors and the ellipse is read back from
            // the pair. The major axis may turn, and the two axes may
            // exchange places.
            let center = point_in(&out, "center").ok_or(NoScale::Kind)?;
            let major = point_in(&out, "major").ok_or(NoScale::Kind)?;
            let ratio = out.get("ratio").and_then(|ratio| ratio.as_f64()).ok_or(NoScale::Kind)?;
            if !ratio.is_finite() || ratio <= 0.0 || ratio > 1.0 {
                return Err(NoScale::Kind);
            }
            let start = out.get("start").and_then(|start| start.as_f64()).unwrap_or(0.0);
            let end = out.get("end").and_then(|end| end.as_f64()).unwrap_or(std::f64::consts::TAU);
            let (cx, cy) = at(center.0, center.1)?;
            let u = (major.0 * x, major.1 * y);
            let v = (-major.1 * ratio * x, major.0 * ratio * y);
            let xx = u.0 * u.0 + v.0 * v.0;
            let yy = u.1 * u.1 + v.1 * v.1;
            let xy = u.0 * u.1 + v.0 * v.1;
            let major_radius = ((xx + yy + (xx - yy).hypot(2.0 * xy)) * 0.5).sqrt();
            if !major_radius.is_finite() || major_radius <= 0.0 {
                return Err(NoScale::Limits);
            }
            let minor_radius = (u.0 * v.1 - u.1 * v.0).abs() / major_radius;
            if !minor_radius.is_finite() || minor_radius <= 0.0 {
                return Err(NoScale::Limits);
            }
            let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
            let (sin, cos) = angle.sin_cos();
            let new_major = (cos * major_radius, sin * major_radius);
            let new_ratio = minor_radius / major_radius;
            if !new_major.0.is_finite() || !new_major.1.is_finite() || !new_ratio.is_finite() {
                return Err(NoScale::Limits);
            }
            let whole = (sweep_between(start, end) - std::f64::consts::TAU).abs() < 1e-9;
            let (new_start, new_end) = if whole {
                (0.0, std::f64::consts::TAU)
            } else {
                let param = |t: f64| -> Result<f64, NoScale> {
                    let p = (u.0 * t.cos() + v.0 * t.sin(), u.1 * t.cos() + v.1 * t.sin());
                    let along = p.0 * cos + p.1 * sin;
                    let across = -p.0 * sin + p.1 * cos;
                    let value = (across / minor_radius).atan2(along / major_radius);
                    if value.is_finite() { Ok(folded(value)) } else { Err(NoScale::Limits) }
                };
                (param(start)?, param(end)?)
            };
            out = json!({
                "center": written(cx, cy),
                "major": written(new_major.0, new_major.1),
                "ratio": new_ratio,
                "start": new_start,
                "end": new_end,
            });
        }
        "cad.entity.polyline" => {
            let points = out.get_mut("points").ok_or(NoScale::Kind)?.as_array_mut().ok_or(NoScale::Kind)?;
            for point in points.iter_mut() {
                let (px, py) = point_value(point).ok_or(NoScale::Kind)?;
                let (nx, ny) = at(px, py)?;
                *point = written(nx, ny);
            }
        }
        "cad.entity.text" | "cad.entity.insert" => {
            let point = point_in(&out, "at").ok_or(NoScale::Kind)?;
            let (px, py) = at(point.0, point.1)?;
            out["at"] = written(px, py);
            // A text that is scaled is a bigger text, its height along y.
            if kind == "cad.entity.text"
                && let Some(height) = out.get("height").and_then(|height| height.as_f64())
            {
                let height = height * y;
                if !height.is_finite() || height <= 0.0 {
                    return Err(NoScale::Limits);
                }
                out["height"] = json!(height);
            }
        }
        _ => return Err(NoScale::Kind),
    }
    Ok(Scaled { kind: next_kind, geometry: out })
}

/// The **two factors** of a scale: one factor for both axes, or an x and
/// a y.
fn scale_factors(
    factor: Option<Number>,
    x: Option<Number>,
    y: Option<Number>,
    id: &str,
) -> Result<(f64, f64), EngineError> {
    let above_nothing = |value: f64| -> Result<f64, EngineError> {
        if !value.is_finite() || value <= 0.0 {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a factor is a number above nothing".to_string(),
            });
        }
        Ok(value)
    };
    match (factor, x, y) {
        (Some(factor), None, None) => {
            let value = above_nothing(factor.0)?;
            Ok((value, value))
        }
        (None, Some(x), Some(y)) => Ok((above_nothing(x.0)?, above_nothing(y.0)?)),
        (Some(_), _, _) => Err(EngineError::Failed {
            id: id.to_string(),
            message: "give a factor or an x and a y, not both".to_string(),
        }),
        (None, Some(_), None) | (None, None, Some(_)) => {
            Err(EngineError::Failed { id: id.to_string(), message: "give both an x and a y".to_string() })
        }
        (None, None, None) => Err(EngineError::Failed {
            id: id.to_string(),
            message: "give a factor, or an x and a y".to_string(),
        }),
    }
}

/// The **entity** a node is, if it is one.
pub(crate) fn the_entity<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no entity `{node}`"),
        });
    };
    if !found.kind.starts_with("cad.entity.") {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not an entity", found.kind),
        });
    }
    Ok(found)
}

// ---------------------------------------------------------------------------
// The **cut**: a curve trimmed or extended by a command.
// ---------------------------------------------------------------------------

/// The **distance along a ray** at which it meets a cutting edge.
///
/// The ray is a half line: it starts at a point and goes on in one
/// direction for ever. The answer is the distance to the **first**
/// meeting, or nothing when the edge is not met at all.
fn reach_of(edge: &Edge, from: (f64, f64), direction: (f64, f64)) -> Option<f64> {
    let (dx, dy) = direction;
    match edge {
        Edge::Segment(one, other) => {
            let (ax, ay) = *one;
            let (bx, by) = *other;
            let (sx, sy) = (bx - ax, by - ay);
            let denominator = dx * sy - dy * sx;
            if denominator.abs() <= NOTHING {
                return None;
            }
            let (qx, qy) = (ax - from.0, ay - from.1);
            let along = (qx * sy - qy * sx) / denominator;
            let across = (qx * dy - qy * dx) / denominator;
            if along < 0.0 || !(0.0..=1.0).contains(&across) {
                return None;
            }
            Some(along)
        }
        Edge::Circle(center, radius) => {
            let (fx, fy) = (from.0 - center.0, from.1 - center.1);
            let square = dx * dx + dy * dy;
            if square <= NOTHING {
                return None;
            }
            let twice = 2.0 * (fx * dx + fy * dy);
            let rest = fx * fx + fy * fy - radius * radius;
            let under = twice * twice - 4.0 * square * rest;
            if under < 0.0 {
                return None;
            }
            let root = under.sqrt();
            let mut best: Option<f64> = None;
            for share in [(-twice - root) / (2.0 * square), (-twice + root) / (2.0 * square)] {
                if share >= 0.0 && best.is_none_or(|held| share < held) {
                    best = Some(share);
                }
            }
            best
        }
        Edge::Arc(center, radius, start, sweep) => {
            let (fx, fy) = (from.0 - center.0, from.1 - center.1);
            let square = dx * dx + dy * dy;
            if square <= NOTHING {
                return None;
            }
            let twice = 2.0 * (fx * dx + fy * dy);
            let rest = fx * fx + fy * fy - radius * radius;
            let under = twice * twice - 4.0 * square * rest;
            if under < 0.0 {
                return None;
            }
            let root = under.sqrt();
            let mut best: Option<f64> = None;
            for share in [(-twice - root) / (2.0 * square), (-twice + root) / (2.0 * square)] {
                if share < 0.0 {
                    continue;
                }
                let point = (from.0 + share * dx, from.1 + share * dy);
                if !on_arc(point, *center, *start, *sweep) {
                    continue;
                }
                if best.is_none_or(|held| share < held) {
                    best = Some(share);
                }
            }
            best
        }
    }
}

/// The **geometry** of a piece of a path, as the entity's own kind.
fn geometry_of(kind: &str, piece: &[(f64, f64)]) -> Option<Json> {
    match kind {
        "cad.entity.line" => {
            if piece.len() != 2 {
                return None;
            }
            Some(json!({
                "from": written(piece[0].0, piece[0].1),
                "to": written(piece[1].0, piece[1].1),
            }))
        }
        "cad.entity.polyline" => {
            let points: Vec<Json> = piece.iter().map(|point| written(point.0, point.1)).collect();
            Some(json!({ "points": points, "closed": false }))
        }
        _ => None,
    }
}

/// The **cutting edges** of a caller's list: the entities it names.
///
/// Every edge is an entity that may be cut against, and an edge that
/// is not there is refused by name.
fn edges_named(session: &Session, command: &str, list: &Json) -> Result<Vec<(u64, Vec<Edge>)>, EngineError> {
    let Some(items) = list.as_array() else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: "the cutting edges are a list of entities".to_string(),
        });
    };
    if items.is_empty() {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: "a cut needs a cutting edge".to_string(),
        });
    }
    let mut edges: Vec<(u64, Vec<Edge>)> = Vec::with_capacity(items.len());
    for item in items {
        let Some(number) = item.as_u64() else {
            return Err(EngineError::Failed {
                id: command.to_string(),
                message: "a cutting edge is an entity".to_string(),
            });
        };
        let node = the_entity(session, command, number)?;
        let Some(geometry) = node.data.get("geometry") else {
            return Err(EngineError::Failed {
                id: command.to_string(),
                message: format!("the entity `{number}` has no geometry"),
            });
        };
        let Some(shapes) = edges_of(&node.kind, geometry) else {
            return Err(EngineError::Failed {
                id: command.to_string(),
                message: format!(
                    "this tree cuts against a line, a polyline, a circle or an arc, and not a `{}`",
                    node.kind
                ),
            });
        };
        edges.push((number, shapes));
    }
    Ok(edges)
}

commands! {
    /// **Move** an entity by a vector.
    cad.entity.move {
        area: "cad",
        layer: "cad",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The entity.
            entity: NodeRef,
            /// The vector it moves by.
            by: Json,
        },
        run: {
            let id = "cad.entity.move".to_string();
            let entity = self.entity.0;
            let node = the_entity(session, &id, entity)?;
            crate::editable::may_edit(session.document(), entity, &id)?;
            let (dx, dy) = point_of(&self.by, &id, "the vector")?;
            let Some(geometry) = node.data.get("geometry") else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the entity `{entity}` has no geometry"),
                });
            };
            let Some(new) = moved(&node.kind, geometry, dx, dy) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("an entity of the kind `{}` may not be moved", node.kind),
                });
            };
            let Some(node) = session.document_mut()?.node_mut(entity) else {
                return Err(EngineError::Failed {
                    id: "cad.entity.move".to_string(),
                    message: format!("there is no entity `{entity}`"),
                });
            };
            node.data["geometry"] = new;
            Ok(Outcome::changed(format!("moved the entity `{entity}`"))
                .with_data(json!({ "entity": entity, "by": { "x": dx, "y": dy } })))

        }
    }

    /// **Turn** an entity about a point.
    cad.entity.rotate {
        area: "cad",
        layer: "cad",
        icon: "rotate",
        mutates,
        undoable,
        params: {
            /// The entity.
            entity: NodeRef,
            /// The point it turns about.
            about: Json,
            /// The angle, in degrees.
            degrees: Number,
        },
        run: {
            let id = "cad.entity.rotate".to_string();
            let entity = self.entity.0;
            let node = the_entity(session, &id, entity)?;
            crate::editable::may_edit(session.document(), entity, &id)?;
            let about = point_of(&self.about, &id, "the point")?;
            if !self.degrees.0.is_finite() {
                return Err(EngineError::Failed { id, message: "an angle is a number of degrees".to_string() });
            }
            let Some(geometry) = node.data.get("geometry") else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the entity `{entity}` has no geometry"),
                });
            };
            let Some(new) = turned(&node.kind, geometry, about, self.degrees.0) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("an entity of the kind `{}` may not be turned", node.kind),
                });
            };
            let Some(node) = session.document_mut()?.node_mut(entity) else {
                return Err(EngineError::Failed {
                    id: "cad.entity.rotate".to_string(),
                    message: format!("there is no entity `{entity}`"),
                });
            };
            node.data["geometry"] = new;
            Ok(Outcome::changed(format!("turned the entity `{entity}`"))
                .with_data(json!({ "entity": entity, "degrees": self.degrees.0 })))

        }
    }

    /// **Scale** an entity about a point.
    cad.entity.scale {
        area: "cad",
        layer: "cad",
        icon: "scale",
        mutates,
        undoable,
        params: {
            /// The entity.
            entity: NodeRef,
            /// The point it scales about.
            about: Json,
            /// The factor when both axes scale alike: above nothing.
            factor: Option<Number>,
            /// The factor along x, when the axes scale by different
            /// amounts: above nothing.
            x: Option<Number>,
            /// The factor along y, when the axes scale by different
            /// amounts: above nothing.
            y: Option<Number>,
        },
        run: {
            let id = "cad.entity.scale".to_string();
            let entity = self.entity.0;
            let node = the_entity(session, &id, entity)?;
            crate::editable::may_edit(session.document(), entity, &id)?;
            let about = point_of(&self.about, &id, "the point")?;
            let (x, y) = scale_factors(self.factor, self.x, self.y, &id)?;
            let Some(geometry) = node.data.get("geometry") else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the entity `{entity}` has no geometry"),
                });
            };
            let new = match scaled(&node.kind, geometry, about, x, y) {
                Ok(new) => new,
                Err(NoScale::Kind) => {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("an entity of the kind `{}` may not be scaled", node.kind),
                    });
                }
                Err(NoScale::Limits) => {
                    return Err(EngineError::Failed {
                        id,
                        message: "the scaled geometry exceeds numeric limits".to_string(),
                    });
                }
            };
            let Some(node) = session.document_mut()?.node_mut(entity) else {
                return Err(EngineError::Failed {
                    id: "cad.entity.scale".to_string(),
                    message: format!("there is no entity `{entity}`"),
                });
            };
            node.data["geometry"] = new.geometry;
            if let Some(kind) = new.kind {
                node.kind = kind.to_string();
            }
            let mut data = json!({ "entity": entity, "x": x, "y": y });
            if x == y {
                data["factor"] = json!(x);
            }
            Ok(Outcome::changed(format!("scaled the entity `{entity}`")).with_data(data))

        }
    }

    /// **Take** an entity **away**.
    cad.entity.remove {
        area: "cad",
        layer: "cad",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The entity.
            entity: NodeRef,
        },
        run: {
            let id = "cad.entity.remove".to_string();
            let entity = self.entity.0;
            the_entity(session, &id, entity)?;
            crate::editable::may_edit(session.document(), entity, &id)?;
            if !session.document_mut()?.remove_node(entity) {
                return Err(EngineError::Failed { id, message: format!("there is no entity `{entity}`") });
            }
            Ok(Outcome::changed(format!("took the entity `{entity}` away"))
                .with_data(json!({ "entity": entity })))

        }
    }

    /// **Trim** an entity with a cutting edge.
    ///
    /// The **pick** is where the caller touched the entity, and the
    /// **cut** is where a cutting edge crosses it, nearest the pick.
    /// The part of the entity **between the pick and the cut** is taken
    /// away, and what is left is what the entity becomes.
    ///
    /// A trim that cuts the middle out of an entity leaves **two
    /// pieces**: the entity keeps the one that holds its start, and the
    /// other is a **new entity** of its own in the same block.
    cad.entity.trim {
        area: "cad",
        layer: "cad",
        icon: "scissors",
        mutates,
        undoable,
        params: {
            /// The entity to trim.
            entity: NodeRef,
            /// Where the caller picked on the entity.
            at: Json,
            /// The **cutting edges**: the entities the cut is made on.
            edges: Json,
        },
        run: {
            let id = "cad.entity.trim".to_string();
            let entity = self.entity.0;
            let node = the_entity(session, &id, entity)?;
            crate::editable::may_edit(session.document(), entity, &id)?;
            let kind = node.kind.clone();
            let name = node.name.clone();
            let Some(geometry) = node.data.get("geometry") else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the entity `{entity}` has no geometry"),
                });
            };
            let Some(path) = path_of(&kind, geometry) else {
                return Err(EngineError::Failed {
                    id,
                    message: if kind == "cad.entity.polyline" {
                        "a closed polyline has no end to trim at".to_string()
                    } else {
                        format!("this tree trims a line or a polyline, and not a `{kind}`")
                    },
                });
            };
            let pick = point_of(&self.at, &id, "the pick")?;
            let (pick_at, away) = path.project(pick);
            if away > HIT {
                return Err(EngineError::Failed {
                    id,
                    message: "the pick is not on the entity".to_string(),
                });
            }
            let edges = edges_named(session, &id, &self.edges)?;
            // The **cuts**: every crossing of the entity with a cutting
            // edge.
            let mut cuts: Vec<f64> = Vec::new();
            for (_, shapes) in &edges {
                for shape in shapes {
                    cuts.extend(crossings_of(&path, shape));
                }
            }
            let length = path.length();
            // A cut at the very end of the entity does not cut it.
            cuts.retain(|cut| *cut > NOTHING && *cut < length - NOTHING);
            if cuts.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "nothing cuts the entity".to_string(),
                });
            }
            // The **nearest cut on each side** of the pick: the piece of
            // the entity the pick is on is the one that is taken away.
            let low = cuts.iter().copied().filter(|cut| *cut < pick_at).fold(None, |held: Option<f64>, cut| {
                Some(held.map_or(cut, |held: f64| held.max(cut)))
            });
            let high =
                cuts.iter().copied().filter(|cut| *cut > pick_at).fold(None, |held: Option<f64>, cut| {
                    Some(held.map_or(cut, |held: f64| held.min(cut)))
                });
            if low.is_none() && high.is_none() {
                let on_the_cut = cuts.iter().any(|cut| (cut - pick_at).abs() <= NOTHING);
                return Err(EngineError::Failed {
                    id,
                    message: if on_the_cut {
                        "the pick is on the cut already".to_string()
                    } else {
                        "nothing cuts the entity".to_string()
                    },
                });
            }
            let first = match low {
                Some(low) if low > NOTHING => Some(path.piece(0.0, low)),
                _ => None,
            };
            let second = match high {
                Some(high) if length - high > NOTHING => Some(path.piece(high, length)),
                _ => None,
            };
            let removed = high.unwrap_or(length) - low.unwrap_or(0.0);
            if first.is_none() && second.is_none() {
                // The whole entity was the piece the pick was on.
                session.document_mut()?.remove_node(entity);
                return Ok(Outcome::changed(format!("trimmed the entity `{entity}` away"))
                    .with_data(json!({
                        "entity": entity,
                        "erased": true,
                        "removed": removed,
                        "at": written(path.point_at(pick_at).0, path.point_at(pick_at).1),
                    })));
            }
            let block = crate::block_of(session.document(), entity).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the entity `{entity}` is in no block"),
            })?;
            let (kept, split) = match (first, second) {
                (Some(first), Some(second)) => (first, Some(second)),
                (Some(first), None) => (first, None),
                (None, Some(second)) => (second, None),
                (None, None) => (Vec::new(), None),
            };
            let Some(new_geometry) = geometry_of(&kind, &kept) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("an entity of the kind `{kind}` may not be trimmed"),
                });
            };
            if let Some(node) = session.document_mut()?.node_mut(entity) {
                node.data["geometry"] = new_geometry;
            }
            // The **other piece**: it is an entity of its own, on the
            // same layer and in the same block as the one it came from.
            let mut piece: Option<u64> = None;
            if let Some(split) = split {
                let Some(geometry) = geometry_of(&kind, &split) else {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("an entity of the kind `{kind}` may not be trimmed"),
                    });
                };
                let layer = session
                    .document()
                    .relations_from(entity, Some(craftkit_sdk::layer::ON_LAYER))
                    .first()
                    .map(|relation| relation.to);
                let made = crate::add_entity(
                    session,
                    block,
                    &format!("{name} (2)"),
                    &kind,
                    geometry,
                    "cad.entity.trim",
                )?;
                if let Some(layer) = layer {
                    let label =
                        session.document().node(layer).map(|node| node.name.clone()).unwrap_or_default();
                    session.document_mut()?.add_relation(craftkit_sdk::Relation::with_payload(
                        made,
                        layer,
                        craftkit_sdk::layer::ON_LAYER,
                        json!({ "layer": label }),
                    ));
                }
                piece = Some(made);
            }
            Ok(Outcome::changed(format!("trimmed the entity `{entity}`"))
                .with_data(json!({
                    "entity": entity,
                    "erased": false,
                    "removed": removed,
                    "at": written(path.point_at(pick_at).0, path.point_at(pick_at).1),
                    "piece": piece,
                })))

        }
    }

    /// **Extend** an entity until it meets a cutting edge.
    ///
    /// The entity is extended **along its own last part**, and it stops
    /// at the **first** cutting edge it meets: the end of the entity
    /// moves, and nothing else does.
    cad.entity.extend {
        area: "cad",
        layer: "cad",
        icon: "arrow",
        mutates,
        undoable,
        params: {
            /// The entity to extend.
            entity: NodeRef,
            /// The **cutting edges**: the entities the extension stops at.
            edges: Json,
        },
        run: {
            let id = "cad.entity.extend".to_string();
            let entity = self.entity.0;
            let node = the_entity(session, &id, entity)?;
            crate::editable::may_edit(session.document(), entity, &id)?;
            let kind = node.kind.clone();
            let Some(geometry) = node.data.get("geometry") else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the entity `{entity}` has no geometry"),
                });
            };
            let Some(path) = path_of(&kind, geometry) else {
                return Err(EngineError::Failed {
                    id,
                    message: if kind == "cad.entity.polyline" {
                        "a closed polyline has no end to extend".to_string()
                    } else {
                        format!("this tree extends a line or a polyline, and not a `{kind}`")
                    },
                });
            };
            let edges = edges_named(session, &id, &self.edges)?;
            // The **ray** the entity goes on along: it starts at the end
            // of the entity and goes on in the direction of its last
            // part.
            let last = path.points.last().copied().unwrap_or((0.0, 0.0));
            let before = path
                .points
                .get(path.points.len().saturating_sub(2))
                .copied()
                .unwrap_or(last);
            let (dx, dy) = (last.0 - before.0, last.1 - before.1);
            if (dx * dx + dy * dy).sqrt() <= NOTHING {
                return Err(EngineError::Failed {
                    id,
                    message: "the entity has no last part to extend along".to_string(),
                });
            }
            let mut reach: Option<f64> = None;
            for (_, shapes) in &edges {
                for shape in shapes {
                    if let Some(along) = reach_of(shape, last, (dx, dy)) {
                        reach = Some(reach.map_or(along, |held: f64| held.min(along)));
                    }
                }
            }
            let Some(along) = reach else {
                return Err(EngineError::Failed {
                    id,
                    message: "nothing extends the entity".to_string(),
                });
            };
            let end = (last.0 + dx * along, last.1 + dy * along);
            let grown = along * (dx * dx + dy * dy).sqrt();
            let mut new_geometry = geometry.clone();
            match kind.as_str() {
                "cad.entity.line" => {
                    new_geometry["to"] = written(end.0, end.1);
                }
                "cad.entity.polyline" => {
                    let Some(points) = new_geometry.get_mut("points").and_then(|points| points.as_array_mut())
                    else {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("the entity `{entity}` has no points"),
                        });
                    };
                    if let Some(last) = points.last_mut() {
                        *last = written(end.0, end.1);
                    }
                }
                _ => {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("this tree extends a line or a polyline, and not a `{kind}`"),
                    });
                }
            }
            if let Some(node) = session.document_mut()?.node_mut(entity) {
                node.data["geometry"] = new_geometry;
            }
            Ok(Outcome::changed(format!("extended the entity `{entity}`"))
                .with_data(json!({
                    "entity": entity,
                    "at": written(end.0, end.1),
                    "by": grown,
                })))

        }
    }
}
