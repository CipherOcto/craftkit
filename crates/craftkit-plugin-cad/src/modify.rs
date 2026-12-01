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

/// A point of the world's units.
fn point_of(value: &Json, id: &str, what: &str) -> Result<(f64, f64), EngineError> {
    let x = value.get("x").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
    let y = value.get("y").and_then(|y| y.as_f64()).unwrap_or(f64::NAN);
    if !x.is_finite() || !y.is_finite() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a point in the world's units"),
        });
    }
    Ok((x, y))
}

/// A value that **is** a point.
fn point_value(value: &Json) -> Option<(f64, f64)> {
    let x = value.get("x").and_then(|x| x.as_f64())?;
    let y = value.get("y").and_then(|y| y.as_f64())?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

/// The **point** of a geometry, if it has one there.
fn point_in(geometry: &Json, key: &str) -> Option<(f64, f64)> {
    point_value(geometry.get(key)?)
}

/// A point, written back.
fn written(x: f64, y: f64) -> Json {
    json!({ "x": x, "y": y })
}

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

/// The **geometry** of an entity, scaled about a point.
fn scaled(kind: &str, geometry: &Json, about: (f64, f64), factor: f64) -> Option<Json> {
    let mut out = geometry.clone();
    let scale = |x: f64, y: f64| -> (f64, f64) {
        (about.0 + (x - about.0) * factor, about.1 + (y - about.1) * factor)
    };
    match kind {
        "cad.entity.line" => {
            for key in ["from", "to"] {
                let point = point_in(&out, key)?;
                let (x, y) = scale(point.0, point.1);
                *out.get_mut(key)? = written(x, y);
            }
        }
        "cad.entity.circle" | "cad.entity.arc" => {
            let center = point_in(&out, "center")?;
            let (x, y) = scale(center.0, center.1);
            out["center"] = written(x, y);
            // A circle that is scaled gets a bigger radius.
            if let Some(radius) = out.get("radius").and_then(|radius| radius.as_f64()) {
                out["radius"] = json!(radius * factor);
            }
            if kind == "cad.entity.arc" {
                for key in ["start", "end"] {
                    let point = point_in(&out, key)?;
                    let (x, y) = scale(point.0, point.1);
                    *out.get_mut(key)? = written(x, y);
                }
            }
        }
        "cad.entity.ellipse" => {
            let center = point_in(&out, "center")?;
            let (x, y) = scale(center.0, center.1);
            out["center"] = written(x, y);
            // The major axis is scaled and the **ratio** is not: the
            // minor axis is still the same part of the major one.
            let major = point_in(&out, "major")?;
            let (mx, my) = scale(major.0, major.1);
            out["major"] = written(mx - x, my - y);
        }
        "cad.entity.polyline" => {
            let points = out.get_mut("points")?.as_array_mut()?;
            for point in points.iter_mut() {
                let (x, y) = point_value(point)?;
                let (x, y) = scale(x, y);
                *point = written(x, y);
            }
        }
        "cad.entity.text" | "cad.entity.insert" => {
            let at = point_in(&out, "at")?;
            let (x, y) = scale(at.0, at.1);
            out["at"] = written(x, y);
            // A text that is scaled is a bigger text.
            if let Some(height) = out.get("height").and_then(|height| height.as_f64()) {
                out["height"] = json!(height * factor);
            }
        }
        _ => return None,
    }
    Some(out)
}

/// The **entity** a node is, if it is one.
fn the_entity<'a>(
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

/// How near a point has to be to an entity to be **on** it.
///
/// It is the tree's own number for hitting a thing in a picture, and a
/// trim is a hit: the caller says where on the entity it picked.
const HIT: f64 = 1.0;

/// How small a thing has to be to be **nothing**: a piece of an entity
/// shorter than this is not a piece.
const NOTHING: f64 = 1.0e-9;

/// A **path**: the points of an entity, and how far along it each one
/// is.
///
/// A path is the entity as a **line** that may be bent: the points in
/// order, and the distance along them to each point. A trim is a
/// distance along a path, and so is a pick.
struct Path {
    /// The points of the path, in order.
    points: Vec<(f64, f64)>,
    /// How far along the path each point is.
    at: Vec<f64>,
}

impl Path {
    /// A path of some points.
    fn new(points: Vec<(f64, f64)>) -> Path {
        let mut at = Vec::with_capacity(points.len());
        let mut walked = 0.0;
        for (index, point) in points.iter().enumerate() {
            if index > 0 {
                let before = points[index - 1];
                walked += ((point.0 - before.0).powi(2) + (point.1 - before.1).powi(2)).sqrt();
            }
            at.push(walked);
        }
        Path { points, at }
    }

    /// How long the path is.
    fn length(&self) -> f64 {
        self.at.last().copied().unwrap_or(0.0)
    }

    /// The **point** at a distance along the path.
    fn point_at(&self, along: f64) -> (f64, f64) {
        let along = along.clamp(0.0, self.length());
        for index in 0..self.points.len().saturating_sub(1) {
            let start = self.at[index];
            let end = self.at[index + 1];
            if along <= end || index + 2 == self.points.len() {
                let span = end - start;
                let share = if span <= NOTHING { 0.0 } else { (along - start) / span };
                let (x0, y0) = self.points[index];
                let (x1, y1) = self.points[index + 1];
                return (x0 + (x1 - x0) * share, y0 + (y1 - y0) * share);
            }
        }
        self.points.last().copied().unwrap_or((0.0, 0.0))
    }

    /// Where a point **lands** on the path: how far along it is, and how
    /// far off the path it is.
    fn project(&self, point: (f64, f64)) -> (f64, f64) {
        let mut best = (0.0, f64::INFINITY);
        for index in 0..self.points.len().saturating_sub(1) {
            let (x0, y0) = self.points[index];
            let (x1, y1) = self.points[index + 1];
            let across = x1 - x0;
            let down = y1 - y0;
            let span = across * across + down * down;
            let share = if span <= NOTHING {
                0.0
            } else {
                (((point.0 - x0) * across + (point.1 - y0) * down) / span).clamp(0.0, 1.0)
            };
            let near = (x0 + across * share, y0 + down * share);
            let away = ((point.0 - near.0).powi(2) + (point.1 - near.1).powi(2)).sqrt();
            if away < best.1 {
                best = (self.at[index] + share * span.sqrt(), away);
            }
        }
        best
    }

    /// The **piece** of the path between two distances along it.
    ///
    /// The piece holds the two ends and every point of the path that
    /// lies between them.
    fn piece(&self, from: f64, to: f64) -> Vec<(f64, f64)> {
        let mut points = vec![self.point_at(from)];
        for index in 1..self.points.len() {
            let at = self.at[index];
            if at > from && at < to {
                points.push(self.points[index]);
            }
        }
        points.push(self.point_at(to));
        points
    }
}

/// The **path** of an entity, if it has one.
///
/// A line and an **open** polyline have a path: they have ends, and a
/// cut is made along one. A circle and a closed polyline have none —
/// there is no end of them to cut at.
fn path_of(kind: &str, geometry: &Json) -> Option<Path> {
    match kind {
        "cad.entity.line" => {
            let (from, to) = (point_in(geometry, "from")?, point_in(geometry, "to")?);
            Some(Path::new(vec![from, to]))
        }
        "cad.entity.polyline" => {
            let closed = geometry.get("closed").and_then(|closed| closed.as_bool()).unwrap_or(false);
            if closed {
                return None;
            }
            let points = geometry.get("points")?.as_array()?;
            let mut held: Vec<(f64, f64)> = Vec::with_capacity(points.len());
            for point in points {
                held.push(point_value(point)?);
            }
            if held.len() < 2 {
                return None;
            }
            Some(Path::new(held))
        }
        _ => None,
    }
}

/// A **cutting edge**: the shape a cut is made against.
enum Edge {
    /// A straight piece: its two ends.
    Segment((f64, f64), (f64, f64)),
    /// A whole circle: its centre and its radius.
    Circle((f64, f64), f64),
    /// A piece of a circle: its centre, its radius, the angle it starts
    /// at, and how far round it goes.
    Arc((f64, f64), f64, f64, f64),
}

/// The **edges** an entity is, if it may be cut against.
///
/// A line, a polyline, a circle and an arc may be cut against: they
/// are the shapes a cut can be made on. Anything else is refused by
/// name, because a cut against it would have to be approximated.
fn edges_of(kind: &str, geometry: &Json) -> Option<Vec<Edge>> {
    match kind {
        "cad.entity.line" => {
            let (from, to) = (point_in(geometry, "from")?, point_in(geometry, "to")?);
            Some(vec![Edge::Segment(from, to)])
        }
        "cad.entity.polyline" => {
            let points = geometry.get("points")?.as_array()?;
            let mut held: Vec<(f64, f64)> = Vec::with_capacity(points.len());
            for point in points {
                held.push(point_value(point)?);
            }
            if held.len() < 2 {
                return None;
            }
            let closed = geometry.get("closed").and_then(|closed| closed.as_bool()).unwrap_or(false);
            let mut edges: Vec<Edge> = Vec::new();
            for index in 0..held.len() - 1 {
                edges.push(Edge::Segment(held[index], held[index + 1]));
            }
            if closed {
                edges.push(Edge::Segment(held[held.len() - 1], held[0]));
            }
            Some(edges)
        }
        "cad.entity.circle" => {
            let center = point_in(geometry, "center")?;
            let radius = geometry
                .get("radius")
                .and_then(|radius| radius.as_f64())
                .filter(|radius| radius.is_finite() && *radius > 0.0)?;
            Some(vec![Edge::Circle(center, radius)])
        }
        "cad.entity.arc" => {
            let center = point_in(geometry, "center")?;
            let radius = crate::arcs::arc_radius(geometry)?;
            let start = point_in(geometry, "start")?;
            let sweep = crate::arcs::arc_sweep(geometry)?;
            let angle = (start.1 - center.1).atan2(start.0 - center.0);
            Some(vec![Edge::Arc(center, radius, angle, sweep)])
        }
        _ => None,
    }
}

/// Where two straight pieces **cross**, if they do.
///
/// The crossing is a real one: the pieces meet at a point that is on
/// both of them. Two pieces that lie on one another do not cross — they
/// share every point, and there is no one point to cut at.
fn cross_of(first: ((f64, f64), (f64, f64)), second: ((f64, f64), (f64, f64))) -> Option<(f64, f64)> {
    let (a0, a1) = first;
    let (b0, b1) = second;
    let (rx, ry) = (a1.0 - a0.0, a1.1 - a0.1);
    let (sx, sy) = (b1.0 - b0.0, b1.1 - b0.1);
    let denominator = rx * sy - ry * sx;
    if denominator.abs() <= NOTHING {
        return None;
    }
    let (qx, qy) = (b0.0 - a0.0, b0.1 - a0.1);
    let along = (qx * sy - qy * sx) / denominator;
    let across = (qx * ry - qy * rx) / denominator;
    if !(0.0..=1.0).contains(&along) || !(0.0..=1.0).contains(&across) {
        return None;
    }
    Some((a0.0 + along * rx, a0.1 + along * ry))
}

/// Where a straight piece **meets a circle**, if it does.
///
/// The piece may meet it twice, and both meetings are real.
fn circle_of(piece: ((f64, f64), (f64, f64)), center: (f64, f64), radius: f64) -> Vec<(f64, f64)> {
    let (a0, a1) = piece;
    let (dx, dy) = (a1.0 - a0.0, a1.1 - a0.1);
    let (fx, fy) = (a0.0 - center.0, a0.1 - center.1);
    let square = dx * dx + dy * dy;
    if square <= NOTHING {
        return Vec::new();
    }
    let twice = 2.0 * (fx * dx + fy * dy);
    let rest = fx * fx + fy * fy - radius * radius;
    let under = twice * twice - 4.0 * square * rest;
    if under < 0.0 {
        return Vec::new();
    }
    let root = under.sqrt();
    let mut found = Vec::new();
    for share in [(-twice - root) / (2.0 * square), (-twice + root) / (2.0 * square)] {
        if (0.0..=1.0).contains(&share) {
            found.push((a0.0 + share * dx, a0.1 + share * dy));
        }
    }
    found
}

/// Whether a point is **on an arc**: within the arc's own sweep.
fn on_arc(point: (f64, f64), center: (f64, f64), start: f64, sweep: f64) -> bool {
    let angle = (point.1 - center.1).atan2(point.0 - center.0);
    let mut difference = angle - start;
    while difference < 0.0 {
        difference += std::f64::consts::TAU;
    }
    while difference >= std::f64::consts::TAU {
        difference -= std::f64::consts::TAU;
    }
    difference <= sweep + 1.0e-9
}

/// The **distances along a path** where a cutting edge crosses it.
fn crossings_of(path: &Path, edge: &Edge) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    for index in 0..path.points.len().saturating_sub(1) {
        let from = path.points[index];
        let to = path.points[index + 1];
        let span = path.at[index + 1] - path.at[index];
        let length = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt();
        if length <= NOTHING {
            continue;
        }
        let mut hits: Vec<(f64, f64)> = Vec::new();
        match edge {
            Edge::Segment(one, other) => {
                if let Some(point) = cross_of((from, to), (*one, *other)) {
                    hits.push(point);
                }
            }
            Edge::Circle(center, radius) => {
                hits.extend(circle_of((from, to), *center, *radius));
            }
            Edge::Arc(center, radius, start, sweep) => {
                for point in circle_of((from, to), *center, *radius) {
                    if on_arc(point, *center, *start, *sweep) {
                        hits.push(point);
                    }
                }
            }
        }
        for (x, y) in hits {
            let along = ((x - from.0).powi(2) + (y - from.1).powi(2)).sqrt() / length * span;
            found.push(path.at[index] + along);
        }
    }
    found
}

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

/// The **block** an entity is in.
fn block_of(document: &craftkit_sdk::Document, entity: u64) -> Option<u64> {
    document.roots().iter().find_map(|root| parent_in(root, entity))
}

/// The node that **holds** a node, if it is held by one.
fn parent_in(node: &craftkit_sdk::Node, entity: u64) -> Option<u64> {
    for child in node.children.iter() {
        if child.id == entity {
            return Some(node.id);
        }
        if let Some(found) = parent_in(child, entity) {
            return Some(found);
        }
    }
    None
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
            /// The factor: above nothing.
            factor: Number,
        },
        run: {
            let id = "cad.entity.scale".to_string();
            let entity = self.entity.0;
            let node = the_entity(session, &id, entity)?;
            crate::editable::may_edit(session.document(), entity, &id)?;
            let about = point_of(&self.about, &id, "the point")?;
            if !self.factor.0.is_finite() || self.factor.0 <= 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "a factor is a number above nothing".to_string(),
                });
            }
            let Some(geometry) = node.data.get("geometry") else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the entity `{entity}` has no geometry"),
                });
            };
            let Some(new) = scaled(&node.kind, geometry, about, self.factor.0) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("an entity of the kind `{}` may not be scaled", node.kind),
                });
            };
            let Some(node) = session.document_mut()?.node_mut(entity) else {
                return Err(EngineError::Failed {
                    id: "cad.entity.scale".to_string(),
                    message: format!("there is no entity `{entity}`"),
                });
            };
            node.data["geometry"] = new;
            Ok(Outcome::changed(format!("scaled the entity `{entity}`"))
                .with_data(json!({ "entity": entity, "factor": self.factor.0 })))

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
            let block = block_of(session.document(), entity).ok_or_else(|| EngineError::Failed {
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
