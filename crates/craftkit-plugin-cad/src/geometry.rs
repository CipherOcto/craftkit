//! The **geometry** the battery's commands share.
//!
//! A point, a path, a crossing and a loop: the facts that more than
//! one command needs, written once and written here.
//!
//! # The rules
//!
//! - **A point is a point in the world's units**, and a point that is
//!   not one is refused.
//! - **A path is the points of a curve and how far along it each one
//!   is.** A trim is a distance along a path.
//! - **A crossing is a real crossing.** Two pieces that lie on one
//!   another do not cross: they share every point, and there is no one
//!   point to cut at.
//! - **A loop is a closed boundary, and the way it runs says what it
//!   is.** A loop that runs counter-clockwise is a solid, and a loop
//!   that runs the other way is a hole in one.

use craftkit_sdk::EngineError;
use craftkit_sdk::serde_json::{Value as Json, json};

/// A point of the world's units.
pub(crate) fn point_of(value: &Json, id: &str, what: &str) -> Result<(f64, f64), EngineError> {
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
pub(crate) fn point_value(value: &Json) -> Option<(f64, f64)> {
    let x = value.get("x").and_then(|x| x.as_f64())?;
    let y = value.get("y").and_then(|y| y.as_f64())?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

/// The **point** of a geometry, if it has one there.
pub(crate) fn point_in(geometry: &Json, key: &str) -> Option<(f64, f64)> {
    point_value(geometry.get(key)?)
}

/// A point, written back.
pub(crate) fn written(x: f64, y: f64) -> Json {
    json!({ "x": x, "y": y })
}

/// How near a point has to be to an entity to be **on** it.
///
/// It is the tree's own number for hitting a thing in a picture, and a
/// trim is a hit: the caller says where on the entity it picked.
pub(crate) const HIT: f64 = 1.0;

/// How small a thing has to be to be **nothing**: a piece of an entity
/// shorter than this is not a piece.
pub(crate) const NOTHING: f64 = 1.0e-9;

/// How near two points have to be to be the **same** point.
///
/// It is the tree's own number for the rounding of a drawing: a
/// millimetre is a thousandth of a metre, and a part of a millimetre
/// is nothing to see.
pub(crate) const SAME: f64 = 1.0e-6;

/// A **path**: the points of an entity, and how far along it each one
/// is.
///
/// A path is the entity as a **line** that may be bent: the points in
/// order, and the distance along them to each point. A trim is a
/// distance along a path, and so is a pick.
pub(crate) struct Path {
    /// The points of the path, in order.
    pub(crate) points: Vec<(f64, f64)>,
    /// How far along the path each point is.
    pub(crate) at: Vec<f64>,
}

impl Path {
    /// A path of some points.
    pub(crate) fn new(points: Vec<(f64, f64)>) -> Path {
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
    pub(crate) fn length(&self) -> f64 {
        self.at.last().copied().unwrap_or(0.0)
    }

    /// The **point** at a distance along the path.
    pub(crate) fn point_at(&self, along: f64) -> (f64, f64) {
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
    pub(crate) fn project(&self, point: (f64, f64)) -> (f64, f64) {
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
    pub(crate) fn piece(&self, from: f64, to: f64) -> Vec<(f64, f64)> {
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
pub(crate) fn path_of(kind: &str, geometry: &Json) -> Option<Path> {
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
pub(crate) enum Edge {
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
pub(crate) fn edges_of(kind: &str, geometry: &Json) -> Option<Vec<Edge>> {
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
pub(crate) fn cross_of(
    first: ((f64, f64), (f64, f64)),
    second: ((f64, f64), (f64, f64)),
) -> Option<(f64, f64)> {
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
pub(crate) fn circle_of(piece: ((f64, f64), (f64, f64)), center: (f64, f64), radius: f64) -> Vec<(f64, f64)> {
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
pub(crate) fn on_arc(point: (f64, f64), center: (f64, f64), start: f64, sweep: f64) -> bool {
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
pub(crate) fn crossings_of(path: &Path, edge: &Edge) -> Vec<f64> {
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
