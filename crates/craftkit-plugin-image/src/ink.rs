//! The **ink**: a drawing made by hand.
//!
//! An ink drawing is a **stroke** — a run of points and the width of the
//! line that joins them. The points are the payload, and they are held
//! **relative to the drawing's own place**, so that moving the drawing
//! moves the stroke with it.
//!
//! The upstream's ink is a shape whose text holds the points as
//! `x,y;x,y` and whose fill holds the width in its red channel, because
//! a spreadsheet's shape has no field for either. The tree's ink is a
//! node of its own, and it holds the points and the width as numbers.

use craftkit_derive::{Command, NodeKind};

use craftkit_sdk::document::{Canvas, Colour, Document, Fill, Path, Point, Segment, Stroke, SubPath};
use craftkit_sdk::format::FormatValue;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{BlendMode, EngineError, Node, Number, Outcome, Session, Text};

/// The most **points** one ink drawing may hold.
///
/// A stroke of a hundred thousand points is a stroke nobody drew, and
/// the number is this battery's own. A drawing that asks for more is
/// **refused** by name: the upstream keeps the first twenty thousand
/// points and throws the rest away, and a drawing that is quietly
/// shorter than it was asked to be is a drawing nobody drew.
pub const MAX_INK_POINTS: usize = 20_000;

/// The most **width** an ink stroke may have.
///
/// The number is this battery's own, and a stroke that asks for more is
/// refused by name.
pub const MAX_INK_WIDTH: f64 = 40.0;

/// The least **width** an ink stroke may have.
///
/// A stroke of nothing is not a stroke, and the number is this
/// battery's own.
const MIN_INK_WIDTH: f64 = 0.5;

/// The width a stroke has when the caller does not say.
const DEFAULT_INK_WIDTH: f64 = 2.0;

/// What an **ink drawing** carries.
///
/// The points of the stroke, relative to the drawing's own place, the
/// colour of the line and how wide it is.
#[derive(Debug, Clone, PartialEq)]
pub struct InkNode {
    /// The points of the stroke, relative to the drawing's place.
    pub points: Vec<(f64, f64)>,
    /// The colour of the line.
    pub colour: Colour,
    /// How wide the line is.
    pub width: f64,
}

impl FormatValue for InkNode {
    fn to_json(&self) -> craftkit_sdk::serde_json::Value {
        json!({
            "points": self.points.iter().map(|(x, y)| json!([x, y])).collect::<Vec<_>>(),
            "colour": self.colour.to_json(),
            "width": self.width,
        })
    }

    fn from_json(value: &craftkit_sdk::serde_json::Value) -> Result<Self, String> {
        let mut points = Vec::new();
        if let Some(list) = value.get("points").and_then(|points| points.as_array()) {
            for point in list {
                let across = point.get(0).and_then(|across| across.as_f64());
                let down = point.get(1).and_then(|down| down.as_f64());
                match (across, down) {
                    (Some(across), Some(down)) => points.push((across, down)),
                    _ => return Err("a point of an ink drawing is a pair of numbers".to_string()),
                }
            }
        }
        let colour = match value.get("colour") {
            Some(colour) => Colour::from_json(colour)?,
            None => Colour::BLACK,
        };
        let width = match value.get("width").and_then(|width| width.as_f64()) {
            Some(width) if width.is_finite() && width > 0.0 => width,
            Some(_) => {
                return Err("the width of an ink stroke is a number and not a negative one".to_string());
            }
            None => DEFAULT_INK_WIDTH,
        };
        Ok(InkNode { points, colour, width })
    }
}

/// The **ink** kind.
///
/// The kind owns the meaning of the payload: it draws it, and it says
/// what it means.
#[derive(NodeKind)]
#[node_kind(kind = "image.ink", label = "Ink", layer = "image", evaluates)]
pub struct InkKind;

impl InkKind {
    /// How an ink drawing is drawn.
    ///
    /// The stroke is the line that joins the points, and it is stroked
    /// and not filled: there is nothing inside a line.
    fn paint(node: &Node, _document: &Document, canvas: &mut dyn Canvas) {
        let Ok(ink) = InkNode::from_json(&node.data) else { return };
        let Some(rect) = node.rect else { return };
        let path = ink.path(rect);
        if path.subpaths.is_empty() {
            return;
        }
        let colour = if node.muted { Colour::NONE } else { ink.colour };
        canvas.path(
            &path,
            Fill::Solid(Colour::NONE),
            BlendMode::Normal,
            Some(Stroke { colour, width: ink.width, ..Default::default() }),
        );
    }

    /// Not hit.
    ///
    /// A line has no inside, and a point on a line is a point on a
    /// line: the ink is drawn and it is not picked.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What an ink drawing **means**.
    ///
    /// The number of its points and the **length** of the stroke are
    /// **derived**: the length is worked out from the points every time
    /// it is asked for, and it is never stored.
    fn evaluate(node: &Node, _document: &Document) -> Option<craftkit_sdk::serde_json::Value> {
        let ink = InkNode::from_json(&node.data).ok()?;
        Some(json!({
            "points": ink.points.len(),
            "length": ink.length(),
            "width": ink.width,
            "colour": ink.colour.to_json(),
        }))
    }
}

impl InkNode {
    /// The stroke, in the world's coordinates.
    ///
    /// The points are held relative to the drawing's own place, and the
    /// place is the box the drawing is in.
    fn path(&self, rect: craftkit_sdk::Rect) -> Path {
        let Some((first, rest)) = self.points.split_first() else { return Path::polygon(&[]) };
        let mut path = SubPath {
            start: Point::new(rect.x + first.0, rect.y + first.1),
            segments: Vec::new(),
            closed: false,
        };
        for (across, down) in rest {
            path.segments.push(Segment::Line { to: Point::new(rect.x + across, rect.y + down) });
        }
        Path::single(path)
    }

    /// How long the stroke is.
    ///
    /// The length is the sum of the distances between the points, and it
    /// is **derived**: it is worked out every time it is asked for.
    fn length(&self) -> f64 {
        let mut length = 0.0;
        let mut previous: Option<(f64, f64)> = None;
        for point in &self.points {
            if let Some((across, down)) = previous {
                let dx = point.0 - across;
                let dy = point.1 - down;
                length += (dx * dx + dy * dy).sqrt();
            }
            previous = Some(*point);
        }
        length
    }
}

/// Draw a line **by hand**.
#[derive(Command)]
#[command(id = "image.ink.draw", area = "image", layer = "image", icon = "brush", mutates, undoable)]
pub struct InkDraw {
    /// The points of the stroke: `[[x, y], …]`.
    ///
    /// A stroke needs at least **two** points: one point is a mark and
    /// not a line.
    pub points: craftkit_sdk::serde_json::Value,
    /// The colour of the line, as `#rrggbb`.
    pub colour: Option<Text>,
    /// How wide the line is.
    pub width: Option<Number>,
    /// What to call it.
    pub name: Option<Text>,
}

impl InkDraw {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let points = read_points(&self.points)?;
        let colour = match &self.colour {
            Some(colour) => Colour::from_hex(&colour.0)
                .map_err(|message| EngineError::Failed { id: "image.ink.draw".to_string(), message })?,
            None => Colour::BLACK,
        };
        let width = match &self.width {
            Some(width) => width.0,
            None => DEFAULT_INK_WIDTH,
        };
        if !width.is_finite() || width < MIN_INK_WIDTH || width > MAX_INK_WIDTH {
            return Err(EngineError::Failed {
                id: "image.ink.draw".to_string(),
                message: format!("the width of a stroke is a number from {MIN_INK_WIDTH} to {MAX_INK_WIDTH}"),
            });
        }
        // The **place** of the drawing is the box the points fill, and
        // the points are held relative to it.
        let (min_across, min_down, max_across, max_down) = bounds_of(&points);
        let rect = craftkit_sdk::Rect::new(
            min_across,
            min_down,
            (max_across - min_across).max(1.0),
            (max_down - min_down).max(1.0),
        );
        let relative: Vec<(f64, f64)> =
            points.iter().map(|(across, down)| (across - min_across, down - min_down)).collect();
        let ink = InkNode { points: relative, colour, width };
        let name = match &self.name {
            Some(name) => name.0.clone(),
            None => "ink".to_string(),
        };
        let id = session.document_mut()?.add_node_with(name, "image.ink", Some(rect), ink.to_json());
        Ok(Outcome::changed(format!("added an ink drawing `{id}`")).with_data(json!({
            "id": id,
            "kind": "image.ink",
            "points": points.len(),
            "width": width,
        })))
    }
}

/// The points of a stroke.
///
/// The points are **pairs of numbers**, and a drawing that asks for more
/// than the bound allows is refused by name.
fn read_points(value: &craftkit_sdk::serde_json::Value) -> Result<Vec<(f64, f64)>, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(EngineError::Failed {
            id: "image.ink.draw".to_string(),
            message: "the points of a stroke are a list of pairs".to_string(),
        });
    };
    if list.len() > MAX_INK_POINTS {
        return Err(EngineError::Failed {
            id: "image.ink.draw".to_string(),
            message: format!("a stroke holds at most {MAX_INK_POINTS} points"),
        });
    }
    let mut points = Vec::with_capacity(list.len());
    for point in list {
        let across = point.get(0).and_then(|across| across.as_f64());
        let down = point.get(1).and_then(|down| down.as_f64());
        match (across, down) {
            (Some(across), Some(down)) if across.is_finite() && down.is_finite() => {
                points.push((across, down));
            }
            _ => {
                return Err(EngineError::Failed {
                    id: "image.ink.draw".to_string(),
                    message: "a point of a stroke is a pair of numbers".to_string(),
                });
            }
        }
    }
    if points.len() < 2 {
        return Err(EngineError::Failed {
            id: "image.ink.draw".to_string(),
            message: "a stroke needs at least two points".to_string(),
        });
    }
    Ok(points)
}

/// The box the points of a stroke fill.
fn bounds_of(points: &[(f64, f64)]) -> (f64, f64, f64, f64) {
    let mut min_across = f64::INFINITY;
    let mut min_down = f64::INFINITY;
    let mut max_across = f64::NEG_INFINITY;
    let mut max_down = f64::NEG_INFINITY;
    for (across, down) in points {
        min_across = min_across.min(*across);
        min_down = min_down.min(*down);
        max_across = max_across.max(*across);
        max_down = max_down.max(*down);
    }
    (min_across, min_down, max_across, max_down)
}
