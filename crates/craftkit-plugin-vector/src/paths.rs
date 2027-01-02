//! The **modifiers** of a path.
//!
//! A path is not only the path that was drawn: it may be **trimmed**,
//! **repeated**, or have its **corners rounded** before it is drawn —
//! and what it is after that is **derived**. The modifiers are held on
//! the path, and the path the world sees is worked out from them.
//!
//! # What the port found
//!
//! - **The upstream's modifiers are groups under the shape's contents**:
//!   a Trim Paths group with a start, an end and an offset, a Repeater
//!   with its copies and its transform, a Round Corners group with its
//!   radius. Here they are **held on the path** — one of each kind — and
//!   the path they make is derived from them.
//! - **The upstream's trim works on the whole length of the shape**, and
//!   its offset in degrees turns the ends of the trim. Here the trim is
//!   between two **percentages** of the length, and there is no offset:
//!   the tree's facts are small on purpose.
//! - **The upstream's repeater repeats the shape with a whole
//!   transform** — a position, a rotation and a scale. Here the copies
//!   are moved by an **offset**, and that is all.
//! - **The upstream's round corners rounds every corner of the shape**,
//!   and a radius that does not fit is **clamped** to what fits. Here a
//!   corner the radius does not fit is **left as it is**, and the
//!   command says how many corners were rounded.
//!
//! # What it does not do
//!
//! - **The modifiers do not stack without end**: a path carries one
//!   trim, one repeater and one set of rounded corners, and they are
//!   applied in that order.
//! - **A gradient stroke is not here**: the kit's line carries **one
//!   colour**, and a line painted with a gradient would be a change to
//!   the kit's own painting.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::{EngineError, FormatValue, NodeRef, Number, Outcome, Point, Segment, SubPath};

use craftkit_vector_geom as geom;

use crate::{vector_of, write_back};

/// The most **steps** a segment is sampled at.
///
/// The length of a curve is worked out by sampling it, and this is how
/// many samples there are: enough for the answer, and not more.
const STEPS: usize = 16;

/// A **modifier** of a path: what is done to it before it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Modifier {
    /// The path is **trimmed**: the part between two percentages of its
    /// length.
    Trim {
        /// Where the trim starts, as a percentage of the length.
        start: f64,
        /// Where the trim ends, as a percentage of the length.
        end: f64,
    },
    /// The path is **repeated**: copies of it, each one moved.
    Repeat {
        /// How many copies there are, the path itself included.
        copies: u32,
        /// How far each copy is moved from the one before it.
        offset: Point,
    },
    /// The **corners** of the path are rounded.
    Round {
        /// The radius of the roundness.
        radius: f64,
    },
}

impl FormatValue for Modifier {
    fn to_json(&self) -> Json {
        match self {
            Modifier::Trim { start, end } => {
                serde_json::json!({ "kind": "trim", "start": start, "end": end })
            }
            Modifier::Repeat { copies, offset } => {
                serde_json::json!({ "kind": "repeat", "copies": copies, "offset": offset.to_json() })
            }
            Modifier::Round { radius } => serde_json::json!({ "kind": "round", "radius": radius }),
        }
    }

    fn from_json(value: &Json) -> Result<Self, String> {
        let kind = value
            .get("kind")
            .and_then(|kind| kind.as_str())
            .ok_or_else(|| "a modifier says what it is".to_string())?;
        match kind {
            "trim" => {
                let start = value
                    .get("start")
                    .and_then(|start| start.as_f64())
                    .ok_or_else(|| "a trim has a start".to_string())?;
                let end = value
                    .get("end")
                    .and_then(|end| end.as_f64())
                    .ok_or_else(|| "a trim has an end".to_string())?;
                Ok(Modifier::Trim { start, end })
            }
            "repeat" => {
                let copies = value
                    .get("copies")
                    .and_then(|copies| copies.as_u64())
                    .ok_or_else(|| "a repeater has a number of copies".to_string())?;
                let offset = value.get("offset").ok_or_else(|| "a repeater has an offset".to_string())?;
                let offset = Point::from_json(offset)?;
                Ok(Modifier::Repeat { copies: copies as u32, offset })
            }
            "round" => {
                let radius = value
                    .get("radius")
                    .and_then(|radius| radius.as_f64())
                    .ok_or_else(|| "a roundness has a radius".to_string())?;
                Ok(Modifier::Round { radius })
            }
            other => Err(format!("there is no modifier `{other}`")),
        }
    }
}

/// The path a node is **drawn with**: the path it holds, with the
/// modifiers applied.
pub fn modified(path: &crate::Path, modifiers: &[Modifier]) -> crate::Path {
    let mut path = path.clone();
    for modifier in modifiers {
        path = match modifier {
            Modifier::Trim { start, end } => trimmed(&path, *start, *end),
            Modifier::Repeat { copies, offset } => repeated(&path, *copies, *offset),
            Modifier::Round { radius } => rounded(&path, *radius),
        };
    }
    path
}

/// The **length** of a path: every contour of it.
fn total_length(path: &crate::Path) -> f64 {
    path.subpaths.iter().map(subpath_length).sum()
}

/// The **length** of a contour.
///
/// A **closed** contour that leaves its closing edge out has that edge
/// too: it is the straight line from the last point back to the first.
fn subpath_length(subpath: &SubPath) -> f64 {
    let mut walked = 0.0;
    for index in 0..subpath.segments.len() {
        let from = segment_start(subpath, index);
        walked += segment_length(&subpath.segments[index], from);
    }
    if subpath.closed && !subpath.segments.is_empty() && crate::closing_segment(subpath).is_none() {
        walked += distance(subpath.end(), subpath.start);
    }
    walked
}

/// The **point** a segment starts at.
fn segment_start(subpath: &SubPath, index: usize) -> Point {
    if index == 0 { subpath.start } else { subpath.segments[index - 1].end() }
}

/// The **point** of a segment at a fraction of it.
fn point_at(segment: &Segment, from: Point, t: f64) -> Point {
    match segment {
        Segment::Line { to } => Point { x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t },
        Segment::Cubic { c1, c2, to } => {
            let p01 = lerp(from, *c1, t);
            let p12 = lerp(*c1, *c2, t);
            let p23 = lerp(*c2, *to, t);
            let p012 = lerp(p01, p12, t);
            let p123 = lerp(p12, p23, t);
            lerp(p012, p123, t)
        }
    }
}

/// The **point** between two points.
fn lerp(a: Point, b: Point, t: f64) -> Point {
    Point { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }
}

/// The **length** of a segment, worked out by sampling it.
fn segment_length(segment: &Segment, from: Point) -> f64 {
    let mut walked = 0.0;
    let mut last = from;
    for step in 1..=STEPS {
        let point = point_at(segment, from, step as f64 / STEPS as f64);
        walked += distance(last, point);
        last = point;
    }
    walked
}

/// The **distance** between two points.
fn distance(a: Point, b: Point) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    (dx * dx + dy * dy).sqrt()
}

/// The **fraction** of a segment at a length from its start.
///
/// The segment is sampled, and the length is read off the samples: the
/// length of a curve is worked out this way in this tree, and the answer
/// is as good as the samples are.
fn t_at_length(segment: &Segment, from: Point, length: f64) -> f64 {
    let mut walked = 0.0;
    let mut last = from;
    for step in 1..=STEPS {
        let point = point_at(segment, from, step as f64 / STEPS as f64);
        let piece = distance(last, point);
        if walked + piece >= length {
            let inside = if piece > 0.0 { (length - walked) / piece } else { 0.0 };
            let low = (step - 1) as f64 / STEPS as f64;
            let high = step as f64 / STEPS as f64;
            return (low + (high - low) * inside.clamp(0.0, 1.0)).min(1.0);
        }
        walked += piece;
        last = point;
    }
    1.0
}

/// The **split** of a segment at a fraction of it: the piece before and
/// the piece after.
fn split_at(segment: &Segment, from: Point, t: f64) -> (Segment, Segment) {
    match segment {
        Segment::Line { to } => {
            let point = point_at(segment, from, t);
            (Segment::Line { to: point }, Segment::Line { to: *to })
        }
        Segment::Cubic { c1, c2, to } => {
            let p01 = lerp(from, *c1, t);
            let p12 = lerp(*c1, *c2, t);
            let p23 = lerp(*c2, *to, t);
            let p012 = lerp(p01, p12, t);
            let p123 = lerp(p12, p23, t);
            let point = lerp(p012, p123, t);
            (Segment::Cubic { c1: p01, c2: p012, to: point }, Segment::Cubic { c1: p123, c2: p23, to: *to })
        }
    }
}

/// The path **trimmed**: the part between two percentages of its length.
fn trimmed(path: &crate::Path, start: f64, end: f64) -> crate::Path {
    let total = total_length(path);
    if total <= 0.0 {
        return path.clone();
    }
    let (from, to) = if start <= end { (start, end) } else { (end, start) };
    let from = (from / 100.0).clamp(0.0, 1.0) * total;
    let to = (to / 100.0).clamp(0.0, 1.0) * total;
    let mut kept: Vec<SubPath> = Vec::new();
    let mut walked = 0.0;
    for subpath in &path.subpaths {
        let length = subpath_length(subpath);
        let low = (from - walked).max(0.0);
        let high = (to - walked).min(length);
        walked += length;
        if high <= low {
            continue;
        }
        if low <= 0.0 && high >= length {
            kept.push(subpath.clone());
            continue;
        }
        if let Some(piece) = cut_between(subpath, low, high) {
            kept.push(piece);
        }
    }
    crate::Path { subpaths: kept, rule: path.rule }
}

/// The **piece** of a contour between two lengths.
fn cut_between(subpath: &SubPath, low: f64, high: f64) -> Option<SubPath> {
    let (_, rest) = cut_at(subpath, low)?;
    let (middle, _) = cut_at(&rest, high - low)?;
    Some(middle)
}

/// A contour **cut** at a length: the piece before and the piece after.
fn cut_at(subpath: &SubPath, length: f64) -> Option<(SubPath, SubPath)> {
    if length <= 0.0 {
        let mut before = subpath.clone();
        before.segments.clear();
        return Some((before, subpath.clone()));
    }
    let mut walked = 0.0;
    for index in 0..subpath.segments.len() {
        let segment = subpath.segments[index];
        let from = segment_start(subpath, index);
        let whole = segment_length(&segment, from);
        if walked + whole >= length {
            let t = t_at_length(&segment, from, length - walked);
            let (head, tail) = split_at(&segment, from, t);
            let point = point_at(&segment, from, t);
            let mut before = subpath.clone();
            before.segments.truncate(index);
            before.segments.push(head);
            let mut after = SubPath { start: point, segments: Vec::new(), closed: false };
            after.segments.push(tail);
            after.segments.extend(subpath.segments[index + 1..].iter().copied());
            return Some((before, after));
        }
        walked += whole;
    }
    None
}

/// The path **repeated**: copies of it, each one moved.
fn repeated(path: &crate::Path, copies: u32, offset: Point) -> crate::Path {
    let mut out = path.clone();
    for copy in 1..copies {
        let matrix = geom::Matrix::translate(offset.x * copy as f64, offset.y * copy as f64);
        let moved = matrix.transform_path(path);
        out.subpaths.extend(moved.subpaths);
    }
    out
}

/// The path with its **corners rounded**.
fn rounded(path: &crate::Path, radius: f64) -> crate::Path {
    let mut out = path.clone();
    out.subpaths = path.subpaths.iter().map(|sub| rounded_subpath(sub, radius)).collect();
    out
}

/// A contour with its **corners rounded**.
fn rounded_subpath(subpath: &SubPath, radius: f64) -> SubPath {
    let count = subpath.segments.len();
    if count < 2 || radius <= 0.0 {
        return subpath.clone();
    }
    // The **fillets**: one for each corner, and a corner that the radius
    // does not fit has none.
    let mut fillets: Vec<Option<Fillet>> = Vec::with_capacity(count);
    for index in 0..count {
        let next = (index + 1) % count;
        if next == 0 && !subpath.closed {
            fillets.push(None);
            continue;
        }
        let from = segment_start(subpath, index);
        let corner = subpath.segments[index].end();
        let to = subpath.segments[next].end();
        let incoming = &subpath.segments[index];
        let outgoing = &subpath.segments[next];
        fillets.push(fillet(incoming, from, corner, outgoing, to, radius));
    }
    let mut segments: Vec<Segment> = Vec::with_capacity(count + fillets.len());
    for index in 0..count {
        let segment = subpath.segments[index];
        let from = segment_start(subpath, index);
        // The segment is **trimmed** at both ends: back to where the
        // roundness before it ends, and forward to where the roundness
        // after it begins.
        let head = match &fillets[(index + count - 1) % count] {
            Some(fillet) => fillet.t_out,
            None => 0.0,
        };
        let tail = match &fillets[index] {
            Some(fillet) => fillet.t_in,
            None => 1.0,
        };
        if tail > head {
            segments.push(between(&segment, from, head, tail));
        }
        if let Some(fillet) = &fillets[index] {
            segments.push(fillet.arc);
        }
    }
    SubPath { start: subpath.start, segments, closed: subpath.closed }
}

/// The **piece** of a segment between two fractions of it.
fn between(segment: &Segment, from: Point, head: f64, tail: f64) -> Segment {
    let start = point_at(segment, from, head);
    let (_, rest) = split_at(segment, from, head);
    let span = 1.0 - head;
    let along = if span > 0.0 { ((tail - head) / span).clamp(0.0, 1.0) } else { 0.0 };
    let (_, piece) = split_at(&rest, start, along);
    piece
}

/// A **fillet**: the roundness at one corner.
struct Fillet {
    /// Where the roundness starts on the segment before the corner.
    t_in: f64,
    /// Where the roundness ends on the segment after the corner.
    t_out: f64,
    /// The curve of the roundness.
    arc: Segment,
}

/// The **fillet** at a corner, if the radius fits it.
fn fillet(
    incoming: &Segment,
    from: Point,
    corner: Point,
    outgoing: &Segment,
    to: Point,
    radius: f64,
) -> Option<Fillet> {
    let incoming_length = segment_length(incoming, from);
    let outgoing_length = segment_length(outgoing, corner);
    let back = unit(corner.x - from.x, corner.y - from.y)?;
    let forward = unit(to.x - corner.x, to.y - corner.y)?;
    // The **angle** at the corner: the angle between the way the path
    // came in and the way it goes out.
    let opposite = Point { x: -back.x, y: -back.y };
    let cosine = (opposite.x * forward.x + opposite.y * forward.y).clamp(-1.0, 1.0);
    let angle = cosine.acos();
    if angle <= 0.0 || angle >= std::f64::consts::PI {
        return None;
    }
    // The **tangent** length: how far back the roundness reaches.
    let tangent = radius / (angle / 2.0).tan();
    if !tangent.is_finite() || tangent <= 0.0 {
        return None;
    }
    // A radius that does not fit the corner is **left as it is**.
    if tangent > incoming_length || tangent > outgoing_length {
        return None;
    }
    let t_in = t_at_length(incoming, from, incoming_length - tangent);
    let t_out = t_at_length(outgoing, corner, tangent);
    let first = point_at(incoming, from, t_in);
    let last = point_at(outgoing, corner, t_out);
    // The **centre** of the roundness, on the bisector of the corner.
    let bisector = unit(opposite.x + forward.x, opposite.y + forward.y)?;
    let distance = radius / (angle / 2.0).sin();
    if !distance.is_finite() {
        return None;
    }
    let centre = Point { x: corner.x + bisector.x * distance, y: corner.y + bisector.y * distance };
    // The **arc**: from the first tangent point to the last, the short
    // way round, as a curve.
    let start = (first.y - centre.y).atan2(first.x - centre.x);
    let end = (last.y - centre.y).atan2(last.x - centre.x);
    let mut sweep = end - start;
    while sweep > std::f64::consts::PI {
        sweep -= 2.0 * std::f64::consts::PI;
    }
    while sweep <= -std::f64::consts::PI {
        sweep += 2.0 * std::f64::consts::PI;
    }
    if sweep == 0.0 {
        return None;
    }
    let handle = 4.0 / 3.0 * (sweep / 4.0).tan() * radius;
    let turn = if sweep > 0.0 { 1.0 } else { -1.0 };
    let start_radius = Point { x: first.x - centre.x, y: first.y - centre.y };
    let end_radius = Point { x: last.x - centre.x, y: last.y - centre.y };
    let start_tangent = Point { x: -start_radius.y * turn, y: start_radius.x * turn };
    let end_tangent = Point { x: -end_radius.y * turn, y: end_radius.x * turn };
    let arc = Segment::Cubic {
        c1: Point { x: first.x + start_tangent.x * handle, y: first.y + start_tangent.y * handle },
        c2: Point { x: last.x - end_tangent.x * handle, y: last.y - end_tangent.y * handle },
        to: last,
    };
    Some(Fillet { t_in, t_out, arc })
}

/// The **unit** of a direction, if it is one.
fn unit(x: f64, y: f64) -> Option<Point> {
    let length = (x * x + y * y).sqrt();
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    Some(Point { x: x / length, y: y / length })
}

/// The **kind** of a modifier: what it is called.
fn kind_of(modifier: &Modifier) -> &'static str {
    match modifier {
        Modifier::Trim { .. } => "trim",
        Modifier::Repeat { .. } => "repeat",
        Modifier::Round { .. } => "round",
    }
}

/// The **modifier** of a kind, if the path has one.
fn modifier_of<'a>(vector: &'a crate::VectorNode, kind: &str) -> Option<&'a Modifier> {
    vector.modifiers.iter().find(|held| kind_of(held) == kind)
}

/// Put a **modifier** on a path, and take the one of that kind away.
///
/// A path carries **one** modifier of each kind: the new one replaces
/// the old one, and without a new one the old one is taken away.
fn set_modifier(vector: &mut crate::VectorNode, kind: &str, modifier: Option<Modifier>) {
    vector.modifiers.retain(|held| kind_of(held) != kind);
    if let Some(modifier) = modifier {
        vector.modifiers.push(modifier);
    }
}

commands! {
    /// Read the **path** as it is drawn.
    ///
    /// The path a node carries and the **modifiers** it holds are two
    /// things, and the path that is drawn is worked out from them. This
    /// is the door to that answer: the path as it is drawn, and the
    /// modifiers it was worked out from.
    vector.path.get {
        area: "vector",
        layer: "vector",
        icon: "list",
        params: {
            /// The path.
            node: NodeRef,
        },
        run: {
            let vector = vector_of(session, self.node.0)?;
            let path = crate::paths::modified(&vector.path, &vector.modifiers);
            Ok(Outcome::new(format!("the path `{}` is drawn", self.node.0)).with_data(serde_json::json!({
                "id": self.node.0,
                "path": path.to_json(),
                "placed": vector.placed().to_json(),
                "modifiers": vector.modifiers.iter().map(|modifier| modifier.to_json()).collect::<Vec<_>>(),
            })))

        }
    }

    /// **Trim** a path: the part between two percentages of its length.
    ///
    /// The trim is a **modifier** of the path: it is held, and the path
    /// that is drawn is worked out from it. Without a start and an end
    /// the trim is **taken away**.
    vector.modifier.trim {
        area: "vector",
        layer: "vector",
        icon: "path",
        mutates,
        undoable,
        menu: ("Path"),
        params: {
            /// The path.
            node: NodeRef,
            /// Where the trim starts, as a percentage of the path's length.
            start: Option<Number>,
            /// Where the trim ends, as a percentage of the path's length.
            end: Option<Number>,
        },
        run: {
            let id = "vector.modifier.trim".to_string();
            let mut vector = vector_of(session, self.node.0)?;
            let start = self.start.map(|start| start.0);
            let end = self.end.map(|end| end.0);
            match (start, end) {
                (None, None) => {
                    if modifier_of(&vector, "trim").is_none() {
                        return Err(EngineError::Failed {
                            id,
                            message: "the path has no trim to take away".to_string(),
                        });
                    }
                    set_modifier(&mut vector, "trim", None);
                }
                (Some(start), Some(end)) => {
                    if !start.is_finite() || !end.is_finite() || start < 0.0 || start > 100.0 || end < 0.0 || end > 100.0 {
                        return Err(EngineError::Failed {
                            id,
                            message: "a trim is between 0 and 100 percent, and this one is not".to_string(),
                        });
                    }
                    set_modifier(&mut vector, "trim", Some(Modifier::Trim { start, end }));
                }
                _ => {
                    return Err(EngineError::Failed {
                        id,
                        message: "a trim has a start and an end: name both, or name neither".to_string(),
                    });
                }
            }
            write_back(session, self.node.0, &vector)?;
            Ok(Outcome::changed("the trim of the path is set")
                .with_data(serde_json::json!({ "id": self.node.0 })))

        }
    }

    /// **Repeat** a path: copies of it, each one moved.
    ///
    /// The repeater is a **modifier** of the path: it is held, and the
    /// path that is drawn is worked out from it. Without a number of
    /// copies the repeater is **taken away**.
    vector.modifier.repeat {
        area: "vector",
        layer: "vector",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Path"),
        params: {
            /// The path.
            node: NodeRef,
            /// How many copies there are, the path itself included.
            copies: Option<Number>,
            /// How far each copy is moved from the one before it.
            offset: Option<serde_json::Value>,
        },
        run: {
            let id = "vector.modifier.repeat".to_string();
            let mut vector = vector_of(session, self.node.0)?;
            let copies = self.copies.map(|copies| copies.0);
            let offset = match self.offset.clone() {
                Some(offset) => Some(point_of(&offset).map_err(|message| EngineError::Failed { id: id.clone(), message })?),
                None => None,
            };
            match (copies, offset) {
                (None, None) => {
                    if modifier_of(&vector, "repeat").is_none() {
                        return Err(EngineError::Failed {
                            id,
                            message: "the path has no repeater to take away".to_string(),
                        });
                    }
                    set_modifier(&mut vector, "repeat", None);
                }
                (Some(copies), Some(offset)) => {
                    if !copies.is_finite() || copies < 1.0 || copies.fract() != 0.0 {
                        return Err(EngineError::Failed {
                            id,
                            message: "a repeater has a whole number of copies, and this one is not".to_string(),
                        });
                    }
                    if copies > crate::MAX_COPIES as f64 {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "a repeater is at most {} copies, and this one is {copies}",
                                crate::MAX_COPIES
                            ),
                        });
                    }
                    set_modifier(&mut vector, "repeat", Some(Modifier::Repeat { copies: copies as u32, offset }));
                }
                _ => {
                    return Err(EngineError::Failed {
                        id,
                        message: "a repeater has a number of copies and an offset: name both, or name neither"
                            .to_string(),
                    });
                }
            }
            write_back(session, self.node.0, &vector)?;
            Ok(Outcome::changed("the repeater of the path is set")
                .with_data(serde_json::json!({ "id": self.node.0 })))

        }
    }

    /// **Round** the corners of a path.
    ///
    /// The roundness is a **modifier** of the path: it is held, and the
    /// path that is drawn is worked out from it. Without a radius the
    /// roundness is **taken away**.
    ///
    /// A corner the radius does not fit is **left as it is**, and the
    /// command says how many corners were rounded.
    vector.modifier.round {
        area: "vector",
        layer: "vector",
        icon: "corner",
        mutates,
        undoable,
        menu: ("Path"),
        params: {
            /// The path.
            node: NodeRef,
            /// The radius of the roundness.
            radius: Option<Number>,
        },
        run: {
            let id = "vector.modifier.round".to_string();
            let mut vector = vector_of(session, self.node.0)?;
            match self.radius.map(|radius| radius.0) {
                None => {
                    if modifier_of(&vector, "round").is_none() {
                        return Err(EngineError::Failed {
                            id,
                            message: "the path has no roundness to take away".to_string(),
                        });
                    }
                    set_modifier(&mut vector, "round", None);
                }
                Some(radius) => {
                    if !radius.is_finite() || radius < 0.0 {
                        return Err(EngineError::Failed {
                            id,
                            message: "a radius is a number and not a negative one".to_string(),
                        });
                    }
                    set_modifier(&mut vector, "round", Some(Modifier::Round { radius }));
                }
            }
            write_back(session, self.node.0, &vector)?;
            let corners = rounded_corners(&vector);
            Ok(Outcome::changed(format!("the roundness of the path is set, and {corners} corner(s) are rounded"))
                .with_data(serde_json::json!({ "id": self.node.0, "corners": corners })))

        }
    }

    /// The **length** of a path as it is drawn.
    ///
    /// The length is the outline length of the path as it is placed:
    /// its modifiers are applied and its transform is put on, and the
    /// answer is every contour's length together. It is worked out from
    /// the curve every time that it is asked for, and it is never stored.
    vector.path.length {
        area: "vector",
        layer: "vector",
        icon: "ruler",
        params: {
            /// The path.
            path: NodeRef,
        },
        run: {
            let id = "vector.path.length".to_string();
            let vector = vector_of(session, self.path.0)?;
            let length = total_length(&vector.placed());
            if !length.is_finite() {
                return Err(EngineError::Failed {
                    id,
                    message: "the path has no finite length".to_string(),
                });
            }
            Ok(Outcome::new(format!("the path `{}` is {length} long", self.path.0))
                .with_data(serde_json::json!({ "path": self.path.0, "length": length })))

        }
    }

    /// **Scale** a path to a length.
    ///
    /// The path is scaled evenly about a point, so that the outline
    /// length of the path as it is drawn becomes the length asked for.
    /// The point is the centre of the path's bounds when it is not
    /// said, and the scale is the wanted length over the length it has.
    vector.path.set.length {
        area: "vector",
        layer: "vector",
        icon: "ruler",
        mutates,
        undoable,
        menu: ("Path"),
        params: {
            /// The path.
            path: NodeRef,
            /// The length it has afterwards: 0.01 or more.
            length: Number,
            /// The point it scales about: the centre of its bounds when
            /// it is not said.
            about: Option<Json>,
        },
        run: {
            let id = "vector.path.set.length".to_string();
            let wanted = self.length.0;
            if !wanted.is_finite() || wanted < 0.01 {
                return Err(EngineError::Failed {
                    id,
                    message: "the length to set is 0.01 or more".to_string(),
                });
            }
            let mut vector = vector_of(session, self.path.0)?;
            let placed = vector.placed();
            let current = total_length(&placed);
            if !current.is_finite() {
                return Err(EngineError::Failed {
                    id,
                    message: "the path has no finite length".to_string(),
                });
            }
            if current <= 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "the path has no length to set".to_string(),
                });
            }
            let centre = match &self.about {
                Some(value) => {
                    let number = |name: &str| {
                        value.get(name).and_then(|value| value.as_f64()).filter(|value| value.is_finite())
                    };
                    let (Some(cx), Some(cy)) = (number("x"), number("y")) else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the point the path scales about says where it is, across and down"
                                .to_string(),
                        });
                    };
                    Point::new(cx, cy)
                }
                None => {
                    let rect = geom::bounds(&placed);
                    Point::new(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
                }
            };
            let factor = wanted / current;
            if !factor.is_finite() || factor <= 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "the path cannot be scaled to that length".to_string(),
                });
            }
            let scale = geom::Matrix {
                a: factor,
                b: 0.0,
                c: 0.0,
                d: factor,
                e: centre.x * (1.0 - factor),
                f: centre.y * (1.0 - factor),
            };
            if ![scale.a, scale.b, scale.c, scale.d, scale.e, scale.f].iter().all(|value| value.is_finite()) {
                return Err(EngineError::Failed {
                    id,
                    message: "the path cannot be scaled to that length".to_string(),
                });
            }
            vector.transform = vector.transform.then(&scale);
            let measured = total_length(&vector.placed());
            if !measured.is_finite() {
                return Err(EngineError::Failed {
                    id,
                    message: "the path cannot be scaled to that length".to_string(),
                });
            }
            write_back(session, self.path.0, &vector)?;
            Ok(Outcome::changed(format!("the path `{}` is scaled to the length {wanted}", self.path.0))
                .with_data(serde_json::json!({
                    "path": self.path.0,
                    "length": measured,
                    "factor": factor,
                    "about": { "x": centre.x, "y": centre.y },
                })))

        }
    }
}

/// The **point** a value holds: a pair of numbers.
fn point_of(value: &serde_json::Value) -> Result<Point, String> {
    let Some(list) = value.as_array() else {
        return Err("the offset of a repeater is a point of two numbers".to_string());
    };
    if list.len() != 2 {
        return Err("the offset of a repeater is a point of two numbers".to_string());
    }
    let Some(x) = list.first().and_then(|x| x.as_f64()) else {
        return Err("the offset of a repeater is a point of two numbers".to_string());
    };
    let Some(y) = list.get(1).and_then(|y| y.as_f64()) else {
        return Err("the offset of a repeater is a point of two numbers".to_string());
    };
    if !x.is_finite() || !y.is_finite() {
        return Err("the offset of a repeater is a point of two numbers".to_string());
    }
    Ok(Point { x, y })
}

/// The **corners** of a path that a radius of the roundness would round.
fn rounded_corners(vector: &crate::VectorNode) -> usize {
    let mut count = 0;
    for subpath in &vector.path.subpaths {
        let segments = subpath.segments.len();
        if segments < 2 {
            continue;
        }
        for index in 0..segments {
            let next = (index + 1) % segments;
            if next == 0 && !subpath.closed {
                continue;
            }
            let from = segment_start(subpath, index);
            let corner = subpath.segments[index].end();
            let to = subpath.segments[next].end();
            let incoming = &subpath.segments[index];
            let outgoing = &subpath.segments[next];
            if fillet(incoming, from, corner, outgoing, to, 1.0).is_some() {
                count += 1;
            }
        }
    }
    count
}
