//! The **arrowheads** of a stroke.
//!
//! A line may carry a **head** at each of its ends: a shape that says
//! which way the line goes. The head is **part of the stroke** — it is
//! drawn in the line's own colour, and it is as big as the line says.
//!
//! # The heads
//!
//! The tree has **four** heads, and they are named:
//!
//! - `arrow` — a filled triangle, the tip at the end of the line;
//! - `open` — the same triangle as two arms, drawn as a line and not
//!   filled;
//! - `bar` — a bar across the end;
//! - `dot` — a disc at the end.
//!
//! A head that is not one of these is **refused by name**, and the name
//! `none` **takes a head away**.
//!
//! # The size
//!
//! A head is as big as the **line** says: its length is four widths of
//! the line and it spreads two widths either side of it. The upstream
//! measures a head the same way — in weights of the line — and this is
//! the tree's own set of shapes drawn from that measure.
//!
//! # The ends
//!
//! The **start** head is at the start of the path's first contour and
//! the **end** head is at the end of its last one. Both have their
//! **tip at the end of the line**, and the line runs under them: the
//! tree does not shorten the line for a head.
//!
//! # The rules
//!
//! - A head is drawn in the **line's colour**, so a path with **no
//!   line** is **refused**: there is no colour to draw it in.
//! - A head that is not one of the tree's is **refused by name**.
//! - A path with no head at an end has **none**: the head is an
//!   option, and not a zero.
//!
//! # What the port found
//!
//! - **The upstream has forty-one heads** and **custom heads** read
//!   from a file beside the preferences, with their own art. Here there
//!   are **four**, drawn in code, and a name that is not one of them is
//!   refused.
//! - **The upstream's head may be placed with its tip past the end**
//!   (`extend`, the default) or **on** it (`tip`), and the line is
//!   shortened for it. Here the tip is **on** the end of the line and
//!   the line is **not** shortened.
//! - **The upstream's head is not picked**: it is part of the stroke,
//!   and the stroke is not picked either. Here the head is part of the
//!   paint, and the path's own area is what is picked.
//!
//! # What it does not do
//!
//! - **There are no custom heads**: there is no file of art to read.
//! - **The line is not shortened** for a head.
//! - **A head is not picked**: the path's area is what is picked.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{
    BlendMode, Canvas, Cap, Colour, EngineError, Fill, FillRule, FormatValue, Join, NodeRef, Outcome, Path,
    Point, Segment, Stroke, SubPath, Text,
};

use crate::VectorNode;

/// The **heads** the tree has.
pub const HEADS: [&str; 4] = ["arrow", "open", "bar", "dot"];

/// The name that **takes a head away**.
const NONE: &str = "none";

/// The head's **length**, in widths of the line.
const LENGTH: f64 = 4.0;

/// The head's **half width**, in widths of the line.
const HALF_WIDTH: f64 = 2.0;

/// The **thickness of a bar**, in widths of the line.
const BAR: f64 = 0.75;

/// How many points a **disc** is drawn at.
const DISC_POINTS: usize = 32;

/// The heads at the two ends of a stroke.
///
/// The head at an end is **optional**: a path with no head has none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arrows {
    /// The head at the start of the path.
    pub start: Option<String>,
    /// The head at the end of the path.
    pub end: Option<String>,
}

impl FormatValue for Arrows {
    fn to_json(&self) -> Json {
        json!({
            "start": self.start,
            "end": self.end,
        })
    }

    fn from_json(value: &Json) -> Result<Self, String> {
        let name = |key: &str| -> Result<Option<String>, String> {
            match value.get(key) {
                Some(text) if !text.is_null() => {
                    let text = text.as_str().ok_or_else(|| "a head is named".to_string())?;
                    Ok(Some(text.to_string()))
                }
                _ => Ok(None),
            }
        };
        Ok(Arrows { start: name("start")?, end: name("end")? })
    }
}

/// One **end** of a path: where it is, and which way the path goes
/// there.
#[derive(Debug, Clone, Copy)]
struct End {
    /// Where the end is.
    at: Point,
    /// Which way the path goes there: a unit vector.
    along: Point,
}

/// The **ends** of a path: the start of its first contour, and the end
/// of its last one.
///
/// A path with no contour has no ends, and neither has a contour with
/// no segments at the end of it.
fn ends_of(path: &Path) -> (Option<End>, Option<End>) {
    let Some(first) = path.subpaths.first() else { return (None, None) };
    let start = End {
        at: first.start,
        along: match first.segments.first() {
            Some(Segment::Line { to }) => unit(first.start, *to),
            Some(Segment::Cubic { c1, .. }) => unit(first.start, *c1),
            None => Point::new(0.0, 0.0),
        },
    };
    let Some(last) = path.subpaths.last() else { return (Some(start), None) };
    let end = match last.segments.last() {
        Some(Segment::Line { to }) => {
            let from = match last.segments.len() {
                1 => last.start,
                _ => match &last.segments[last.segments.len() - 2] {
                    Segment::Line { to } => *to,
                    Segment::Cubic { to, .. } => *to,
                },
            };
            End { at: *to, along: unit(from, *to) }
        }
        Some(Segment::Cubic { c2, to, .. }) => End { at: *to, along: unit(*c2, *to) },
        None => End { at: last.start, along: Point::new(0.0, 0.0) },
    };
    (Some(start), Some(end))
}

/// The **unit** vector from one point to another.
///
/// Two points at the same place have no direction, and the unit vector
/// is nothing.
fn unit(from: Point, to: Point) -> Point {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let length = (dx * dx + dy * dy).sqrt();
    if !length.is_finite() || length <= f64::EPSILON {
        return Point::new(0.0, 0.0);
    }
    Point::new(dx / length, dy / length)
}

/// The **shape** of a head: its tip at `tip`, and the line going on
/// from there in the direction `along`.
///
/// The head is as big as the line says: `width` is the line's width.
fn shape_of(head: &str, tip: Point, along: Point, width: f64) -> Option<Path> {
    if !width.is_finite() || width <= 0.0 {
        return None;
    }
    let length = LENGTH * width;
    let half = HALF_WIDTH * width;
    // The direction the head points, and the way across it.
    let direction = along;
    let across = Point::new(-direction.y, direction.x);
    // A point **across** the line, at the back of the head.
    let back = |across_by: f64| {
        Point::new(
            tip.x - direction.x * length + across.x * across_by,
            tip.y - direction.y * length + across.y * across_by,
        )
    };
    // A point **across** the line, at the tip of the head.
    let front = |across_by: f64| Point::new(tip.x + across.x * across_by, tip.y + across.y * across_by);
    match head {
        "arrow" => Some(polygon(&[tip, back(half), back(-half)])),
        "open" => {
            // The two arms, as one path of two lines: the path is
            // stroked and not filled.
            let arm = |to: Point| SubPath { start: tip, segments: vec![Segment::Line { to }], closed: false };
            Some(Path { subpaths: vec![arm(back(half)), arm(back(-half))], rule: FillRule::NonZero })
        }
        "bar" => {
            let thickness = BAR * width;
            let behind = |across_by: f64| {
                Point::new(
                    front(across_by).x - direction.x * thickness,
                    front(across_by).y - direction.y * thickness,
                )
            };
            Some(polygon(&[front(half), behind(half), behind(-half), front(-half)]))
        }
        "dot" => {
            // A disc: the centre is half a length back from the tip.
            let centre = Point::new(tip.x - direction.x * half, tip.y - direction.y * half);
            let points: Vec<Point> = (0..DISC_POINTS)
                .map(|at| {
                    let angle = 2.0 * std::f64::consts::PI * at as f64 / DISC_POINTS as f64;
                    Point::new(centre.x + half * angle.cos(), centre.y + half * angle.sin())
                })
                .collect();
            Some(polygon(&points))
        }
        _ => None,
    }
}

/// A **polygon** of points, closed.
fn polygon(points: &[Point]) -> Path {
    let Some(first) = points.first() else { return Path { subpaths: Vec::new(), rule: FillRule::NonZero } };
    let mut segments = Vec::with_capacity(points.len());
    for point in points.iter().skip(1) {
        segments.push(Segment::Line { to: *point });
    }
    segments.push(Segment::Line { to: *first });
    Path { subpaths: vec![SubPath { start: *first, segments, closed: true }], rule: FillRule::NonZero }
}

/// A head, and how it is painted.
pub struct Head {
    /// The shape of the head.
    pub path: Path,
    /// Whether it is **filled** or drawn as a line.
    pub filled: bool,
}

/// The heads of a path, as they are drawn.
pub fn heads_of(vector: &VectorNode, placed: &Path) -> Vec<Head> {
    let Some(arrows) = &vector.arrows else { return Vec::new() };
    let Some(stroke) = &vector.stroke else { return Vec::new() };
    let (start, end) = ends_of(placed);
    let mut heads = Vec::new();
    // The head at the **start** points out of the path: it goes the
    // other way, and its body is behind the tip.
    if let (Some(name), Some(end)) = (&arrows.start, start) {
        let back = Point::new(-end.along.x, -end.along.y);
        if let Some(path) = shape_of(name, end.at, back, stroke.width) {
            heads.push(Head { path, filled: name != "open" });
        }
    }
    if let (Some(name), Some(end)) = (&arrows.end, end)
        && let Some(path) = shape_of(name, end.at, end.along, stroke.width)
    {
        heads.push(Head { path, filled: name != "open" });
    }
    heads
}

/// Draw the **heads** of a path, in the line's own colour.
pub fn draw(
    vector: &VectorNode,
    placed: &Path,
    stroke: Option<&Stroke>,
    blend: BlendMode,
    canvas: &mut dyn Canvas,
) {
    let Some(stroke) = stroke else { return };
    for head in heads_of(vector, placed) {
        if head.filled {
            canvas.path(&head.path, Fill::Solid(stroke.colour), blend, None);
        } else {
            let arm =
                Stroke { colour: stroke.colour, width: stroke.width, join: Join::Miter, cap: Cap::Butt };
            canvas.path(&head.path, Fill::Solid(Colour::NONE), blend, Some(arm));
        }
    }
}

/// A head's **name**, checked.
///
/// The name `none` takes a head away, and anything that is not one of
/// the tree's heads is refused by name.
fn head_name(name: &Option<Text>, id: &str) -> Result<Option<Option<String>>, EngineError> {
    let Some(name) = name else { return Ok(None) };
    let name = name.0.trim().to_ascii_lowercase();
    if name.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a head is named, and `none` takes it away".to_string(),
        });
    }
    if name == NONE {
        return Ok(Some(None));
    }
    if !HEADS.contains(&name.as_str()) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "`{name}` is not a head: the heads are {}, and `none` takes a head away",
                HEADS.join(", ")
            ),
        });
    }
    Ok(Some(Some(name)))
}

commands! {
    /// **Put heads** at the ends of a line.
    ///
    /// The **start** head is at the start of the path and the **end**
    /// head at its end, and both are drawn in the **line's own colour**,
    /// as big as the line says.
    ///
    /// The head is one of the tree's: `arrow`, `open`, `bar` or `dot`.
    /// The name **`none`** takes a head away, and an end that is not
    /// named keeps the head it has.
    ///
    /// A path with **no line** is refused: there is no colour to draw a
    /// head in.
    vector.stroke.arrowheads {
        area: "vector",
        layer: "vector",
        icon: "arrow",
        mutates,
        undoable,
        menu: ("Path", "Arrowheads"),
        params: {
            /// The path whose line carries the heads.
            path: NodeRef,
            /// The head at the start of the path. `none` takes it away.
            start: Option<Text>,
            /// The head at the end of the path. `none` takes it away.
            end: Option<Text>,
        },
        run: {
            let id = "vector.stroke.arrowheads".to_string();
            let start = head_name(&self.start, &id)?;
            let end = head_name(&self.end, &id)?;
            if start.is_none() && end.is_none() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a head is named: the start, the end, or both".to_string(),
                });
            }
            let mut vector = crate::vector_of(session, self.path.0)?;
            if vector.stroke.is_none() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the path `{}` has no line, and a head is drawn in the line's colour", self.path.0),
                });
            }
            let mut arrows = vector.arrows.clone().unwrap_or_default();
            if let Some(name) = start {
                arrows.start = name;
            }
            if let Some(name) = end {
                arrows.end = name;
            }
            vector.arrows = if arrows.start.is_none() && arrows.end.is_none() { None } else { Some(arrows) };
            crate::write_back(session, self.path.0, &vector)?;
            Ok(Outcome::changed(format!("the path `{}` carries its heads", self.path.0))
                .with_data(json!({
                    "path": self.path.0,
                    "start": vector.arrows.as_ref().and_then(|arrows| arrows.start.clone()),
                    "end": vector.arrows.as_ref().and_then(|arrows| arrows.end.clone()),
                })))
        }
    }

    /// **Read** the heads of a line, and where they are.
    ///
    /// The reader beside the setter: what heads the line carries, and
    /// the points of the head at each end.
    vector.stroke.arrowheads.get {
        area: "vector",
        layer: "vector",
        icon: "arrow",
        params: {
            /// The path whose line carries the heads.
            path: NodeRef,
        },
        run: {
            let vector = crate::vector_of(session, self.path.0)?;
            let placed = vector.placed();
            let (start, end) = ends_of(&placed);
            let head = |name: &Option<String>, end: Option<End>| -> Json {
                let Some(name) = name else { return Json::Null };
                let Some(end) = end else { return json!({ "name": name, "missing": true }) };
                json!({
                    "name": name,
                    "at": { "x": end.at.x, "y": end.at.y },
                    "along": { "x": end.along.x, "y": end.along.y },
                })
            };
            let arrows = vector.arrows.clone().unwrap_or_default();
            Ok(Outcome::new(format!("the path `{}` carries its heads", self.path.0)).with_data(json!({
                "path": self.path.0,
                "start": head(&arrows.start, start),
                "end": head(&arrows.end, end),
            })))
        }
    }
}
