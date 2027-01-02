//! **Connectors**: a line routed between two points or two ports of paths.
//!
//! A connector is a node of its own, `vector.connector`. Its payload
//! holds what does not change — the **route** (`straight`, `curved` or
//! `elbow`), the two **ends** and whether it has an arrowhead — and the
//! line itself is **derived**: every end is either a free point or a
//! **port** on a path, and the route is worked out from where those ends
//! are when the document is drawn or evaluated.
//!
//! # The ports
//!
//! A port is one of `top`, `right`, `bottom`, `left` and `center` on a
//! path's place. A port on an edge carries the direction out of it: the
//! top port points up, the right port right, and the centre port has no
//! direction.
//!
//! # The routes
//!
//! - `straight` joins the two ends with a line.
//! - `curved` takes the two ends' directions as the directions of its
//!   handles, a third of the distance long; a free end takes the
//!   direction toward the other end.
//! - `elbow` turns once or twice: two vertical ends meet at the middle
//!   height, two horizontal ends at the middle width, and one of each
//!   turns at the corner.
//!
//! # The rules
//!
//! - An end that names an object must name a `vector.path` that is in
//!   the document; a port that is not one of the five is refused by
//!   name, and so is a route that is not one of the three.
//! - The two ends must be at different positions.
//! - The line is **derived**: a connector follows a bound path when that
//!   path moves, because its route is worked out from the document each
//!   time it is drawn, evaluated or read.
//! - The node's stored place is the box of the route as it was made; the
//!   drawn route and the plan are the current ones.
//!
//! # What the port found
//!
//! - **The upstream resolves ports through each shape's own frame** —
//!   a live shape's local box, a turned or reflected path's box, a
//!   symbol instance's art, a placed file, a projection, and a line's
//!   straight segment. Here an object is a path and its place is the
//!   box of the path as drawn, square to the page; a port's direction is
//!   the side of that box.
//! - **The upstream rewrites a connector's path inside the edit that
//!   moved a bound object**, and detaches an end that is edited
//!   directly. Here nothing is stored to rewrite: the kind draws and
//!   evaluates the route from the bindings, so a connector follows a move
//!   with no hook and no stored geometry, and an edit to the connector
//!   itself does not happen because it has no anchors.
//! - **The upstream takes the stroke and width from the session's current
//!   paint**, and gives the arrow a triangle head. Here the stroke is the
//!   node's appearance when it has one, else a black one-point line, and
//!   `arrow` adds the head at the end.
//! - **The upstream selects the new connector and has edit scopes.**
//!   Here a command works on one node and a selection is a front end's
//!   fact.
//!
//! # What it does not do
//!
//! - **Ports are on the axis-aligned box of the path as drawn**, not on a
//!   rotated shape frame or a perspective projection.
//! - **An end cannot be bound to a connector**, a symbol instance, a
//!   shape node or any node that is not a `vector.path`.
//! - **The node's stored box is not moved when a bound path moves.**

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{
    BlendMode, Bool, Canvas, Cap, Colour, Document, EngineError, Fill, FillRule, FormatValue, Join, Node,
    NodeRef, Outcome, Path, Point, Segment, Stroke, SubPath, Text,
};

use crate::VectorNode;
use crate::geom;

/// The **ports** an end may be bound to.
const PORTS: [&str; 5] = ["top", "right", "bottom", "left", "center"];

/// The **routes** a connector may take.
const ROUTES: [&str; 3] = ["straight", "curved", "elbow"];

/// How far from a connector's line a point is still on it, for hit testing.
const HIT_WIDTH: f64 = 4.0;

/// How long an arrowhead is, and how wide.
const ARROW_LENGTH: f64 = 8.0;
const ARROW_HALF_WIDTH: f64 = 4.0;

/// A **port** on a path's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Port {
    Top,
    Right,
    Bottom,
    Left,
    Center,
}

impl Port {
    /// The port a name says, or `None` when there is no such port.
    fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "top" => Some(Port::Top),
            "right" => Some(Port::Right),
            "bottom" => Some(Port::Bottom),
            "left" => Some(Port::Left),
            "center" => Some(Port::Center),
            _ => None,
        }
    }

    /// The port's name.
    fn name(self) -> &'static str {
        match self {
            Port::Top => "top",
            Port::Right => "right",
            Port::Bottom => "bottom",
            Port::Left => "left",
            Port::Center => "center",
        }
    }

    /// The direction out of the port, across and down.
    fn direction(self) -> (f64, f64) {
        match self {
            Port::Top => (0.0, -1.0),
            Port::Right => (1.0, 0.0),
            Port::Bottom => (0.0, 1.0),
            Port::Left => (-1.0, 0.0),
            Port::Center => (0.0, 0.0),
        }
    }
}

/// One **end** of a connector: a free point, or a port on a path.
#[derive(Clone, Debug, PartialEq)]
enum End {
    Free { x: f64, y: f64 },
    Bound { object: u64, port: Port },
}

impl End {
    /// The end a parameter says, or a refusal that names the end.
    fn parse(value: &Json, key: &str, id: &str) -> Result<Self, EngineError> {
        if let Some(coords) = value.as_array() {
            let [x, y] = coords.as_slice() else {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!("the `{key}` end takes a point `[x, y]` or `{{object, port}}`"),
                });
            };
            let (Some(x), Some(y)) = (x.as_f64(), y.as_f64()) else {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!("the `{key}` end's coordinates are numbers"),
                });
            };
            if !x.is_finite() || !y.is_finite() {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!("the `{key}` end's coordinates are finite numbers"),
                });
            }
            return Ok(End::Free { x, y });
        }
        let Some(object) = value.get("object").and_then(|object| object.as_u64()) else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the `{key}` end says which object it is on, or is a point `[x, y]`"),
            });
        };
        let Some(port) = value.get("port").and_then(|port| port.as_str()) else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the `{key}` end says which port of the object it is: {}", PORTS.join(", ")),
            });
        };
        let Some(port) = Port::parse(port) else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("`{port}` is not a port: the ports are {}", PORTS.join(", ")),
            });
        };
        Ok(End::Bound { object, port })
    }

    /// The end as it is written in the payload and reported.
    fn to_json(&self) -> Json {
        match self {
            End::Free { x, y } => json!([x, y]),
            End::Bound { object, port } => json!({ "object": object, "port": port.name() }),
        }
    }

    /// The end read back from a payload, or `None` when it is not one.
    fn from_json(value: &Json) -> Option<Self> {
        if let Some(coords) = value.as_array() {
            let [x, y] = coords.as_slice() else { return None };
            let (x, y) = (x.as_f64()?, y.as_f64()?);
            return (x.is_finite() && y.is_finite()).then_some(End::Free { x, y });
        }
        let object = value.get("object")?.as_u64()?;
        let port = Port::parse(value.get("port")?.as_str()?)?;
        Some(End::Bound { object, port })
    }
}

/// The **route** a connector takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Straight,
    Curved,
    Elbow,
}

impl Route {
    /// The route a name says.
    fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "straight" => Some(Route::Straight),
            "curved" => Some(Route::Curved),
            "elbow" => Some(Route::Elbow),
            _ => None,
        }
    }

    /// The route's name.
    fn name(self) -> &'static str {
        match self {
            Route::Straight => "straight",
            Route::Curved => "curved",
            Route::Elbow => "elbow",
        }
    }
}

/// What a connector's payload holds.
#[derive(Clone, Debug, PartialEq)]
struct Connector {
    route: Route,
    start: End,
    end: End,
    arrow: bool,
}

impl Connector {
    /// The connector a node's payload carries, or `None` when it is not
    /// one.
    fn from_json(value: &Json) -> Option<Self> {
        let route = Route::parse(value.get("route")?.as_str()?)?;
        let start = End::from_json(value.get("start")?)?;
        let end = End::from_json(value.get("end")?)?;
        let arrow = value.get("arrow").and_then(|arrow| arrow.as_bool()).unwrap_or(false);
        Some(Self { route, start, end, arrow })
    }

    /// The payload of the connector.
    fn to_json(&self) -> Json {
        json!({
            "route": self.route.name(),
            "start": self.start.to_json(),
            "end": self.end.to_json(),
            "arrow": self.arrow,
        })
    }
}

/// Where an end is now, and the direction out of it.
fn resolve_end(document: &Document, end: &End) -> Option<(Point, (f64, f64))> {
    match end {
        End::Free { x, y } => Some((Point::new(*x, *y), (0.0, 0.0))),
        End::Bound { object, port } => {
            let node = document.node(*object)?;
            if node.kind != "vector.path" {
                return None;
            }
            let vector = VectorNode::from_json(&node.data).ok()?;
            let rect = geom::bounds(&vector.placed());
            if ![rect.x, rect.y, rect.w, rect.h].iter().all(|value| value.is_finite()) {
                return None;
            }
            let direction = port.direction();
            let x = rect.x + rect.w / 2.0 + direction.0 * rect.w / 2.0;
            let y = rect.y + rect.h / 2.0 + direction.1 * rect.h / 2.0;
            (x.is_finite() && y.is_finite()).then_some((Point::new(x, y), direction))
        }
    }
}

/// Whether a direction has no length.
fn zero(direction: (f64, f64)) -> bool {
    direction.0 == 0.0 && direction.1 == 0.0
}

/// The path the route takes between the two ends.
fn route_path(route: Route, a: Point, b: Point, a_dir: (f64, f64), b_dir: (f64, f64)) -> Option<Path> {
    let mut segments: Vec<Segment> = Vec::new();
    match route {
        Route::Straight => segments.push(Segment::Line { to: b }),
        Route::Curved => {
            let distance = ((b.x - a.x) * (b.x - a.x) + (b.y - a.y) * (b.y - a.y)).sqrt();
            let extent = distance / 3.0;
            let side = if b.x > a.x || (b.x == a.x && b.y >= a.y) { (1.0, 0.0) } else { (-1.0, 0.0) };
            let a_dir = if zero(a_dir) { side } else { a_dir };
            let b_dir = if zero(b_dir) { (-side.0, -side.1) } else { b_dir };
            let c1 = Point::new(a.x + a_dir.0 * extent, a.y + a_dir.1 * extent);
            let c2 = Point::new(b.x + b_dir.0 * extent, b.y + b_dir.1 * extent);
            segments.push(Segment::Cubic { c1, c2, to: b });
        }
        Route::Elbow => {
            let a_vertical = a_dir.1.abs() > a_dir.0.abs();
            let b_vertical = b_dir.1.abs() > b_dir.0.abs();
            if a_vertical && b_vertical {
                let y = (a.y + b.y) / 2.0;
                segments.push(Segment::Line { to: Point::new(a.x, y) });
                segments.push(Segment::Line { to: Point::new(b.x, y) });
            } else if a_vertical {
                segments.push(Segment::Line { to: Point::new(a.x, b.y) });
            } else if b_vertical {
                segments.push(Segment::Line { to: Point::new(b.x, a.y) });
            } else {
                let x = (a.x + b.x) / 2.0;
                segments.push(Segment::Line { to: Point::new(x, a.y) });
                segments.push(Segment::Line { to: Point::new(x, b.y) });
            }
            segments.push(Segment::Line { to: b });
        }
    }
    let finite = segments.iter().all(|segment| match segment {
        Segment::Line { to } => to.x.is_finite() && to.y.is_finite(),
        Segment::Cubic { c1, c2, to } => {
            [c1.x, c1.y, c2.x, c2.y, to.x, to.y].iter().all(|value| value.is_finite())
        }
    });
    finite.then_some(Path {
        subpaths: vec![SubPath { start: a, segments, closed: false }],
        rule: FillRule::NonZero,
    })
}

/// The connector resolved against the document: its path and the places
/// of its two ends.
fn resolved(document: &Document, connector: &Connector) -> Option<(Path, Point, Point)> {
    let (a, a_dir) = resolve_end(document, &connector.start)?;
    let (b, b_dir) = resolve_end(document, &connector.end)?;
    let path = route_path(connector.route, a, b, a_dir, b_dir)?;
    Some((path, a, b))
}

/// The triangle of an arrowhead at the end of `path`.
fn arrowhead(path: &Path) -> Option<Path> {
    let subpath = path.subpaths.first()?;
    let points = geom::flatten(subpath, 0.05);
    let tip = *points.last()?;
    let back = points.iter().rev().find(|point| {
        let dx = tip.x - point.x;
        let dy = tip.y - point.y;
        dx * dx + dy * dy > 1e-12
    })?;
    let dx = tip.x - back.x;
    let dy = tip.y - back.y;
    let length = (dx * dx + dy * dy).sqrt();
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    let base = Point::new(tip.x - ux * ARROW_LENGTH, tip.y - uy * ARROW_LENGTH);
    let side = (-uy * ARROW_HALF_WIDTH, ux * ARROW_HALF_WIDTH);
    let left = Point::new(base.x + side.0, base.y + side.1);
    let right = Point::new(base.x - side.0, base.y - side.1);
    let segments = vec![Segment::Line { to: left }, Segment::Line { to: right }, Segment::Line { to: tip }];
    Some(Path { subpaths: vec![SubPath { start: tip, segments, closed: true }], rule: FillRule::NonZero })
}

/// How far a point is from a segment.
fn distance_to_segment(point: Point, a: Point, b: Point) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length = dx * dx + dy * dy;
    if length <= f64::EPSILON {
        return ((point.x - a.x) * (point.x - a.x) + (point.y - a.y) * (point.y - a.y)).sqrt();
    }
    let t = (((point.x - a.x) * dx + (point.y - a.y) * dy) / length).clamp(0.0, 1.0);
    let x = a.x + dx * t;
    let y = a.y + dy * t;
    ((point.x - x) * (point.x - x) + (point.y - y) * (point.y - y)).sqrt()
}

/// The connector kind.
///
/// The kind owns the meaning of the payload: it draws the route from the
/// current ends, is hit along it, and says what it means.
#[derive(NodeKind)]
#[node_kind(kind = "vector.connector", label = "Connector", layer = "vector", evaluates)]
pub struct VectorConnectorKind;

impl VectorConnectorKind {
    /// How a connector is drawn: its route is worked out from where its
    /// ends are now, so it follows a path it is bound to.
    fn paint(node: &Node, document: &Document, canvas: &mut dyn Canvas) {
        let Some(connector) = Connector::from_json(&node.data) else { return };
        let Some((path, _, _)) = resolved(document, &connector) else { return };
        let stroke = document
            .appearance_of(node)
            .and_then(|appearance| appearance.stroke)
            .unwrap_or(Stroke { colour: Colour::BLACK, width: 1.0, join: Join::Round, cap: Cap::Round });
        canvas.path(&path, Fill::Solid(Colour::NONE), BlendMode::Normal, Some(stroke));
        if connector.arrow
            && let Some(head) = arrowhead(&path)
        {
            canvas.path(&head, Fill::Solid(stroke.colour), BlendMode::Normal, None);
        }
    }

    /// Whether a point is on a connector: within its hit width of the
    /// route.
    fn hit(node: &Node, document: &Document, point: Point) -> bool {
        let Some(connector) = Connector::from_json(&node.data) else { return false };
        let Some((path, _, _)) = resolved(document, &connector) else { return false };
        let Some(subpath) = path.subpaths.first() else { return false };
        let points = geom::flatten(subpath, 0.05);
        if points.len() < 2 {
            return points.first().is_some_and(|start| {
                ((point.x - start.x) * (point.x - start.x) + (point.y - start.y) * (point.y - start.y)).sqrt()
                    <= HIT_WIDTH
            });
        }
        points.windows(2).any(|pair| distance_to_segment(point, pair[0], pair[1]) <= HIT_WIDTH)
    }

    /// What a connector **means**: its route, its ends and where they are
    /// now.
    fn evaluate(node: &Node, document: &Document) -> Option<Json> {
        let connector = Connector::from_json(&node.data)?;
        let (_, a, b) = resolved(document, &connector)?;
        Some(json!({
            "route": connector.route.name(),
            "start": connector.start.to_json(),
            "end": connector.end.to_json(),
            "points": [[a.x, a.y], [b.x, b.y]],
            "arrow": connector.arrow,
        }))
    }
}

commands! {
    /// **Create** a connector between two points or two ports.
    ///
    /// Each end is a **free point** `[x, y]` or a **port** on a path:
    /// `{"object": id, "port": "top"}`. The ports are `top`, `right`,
    /// `bottom`, `left` and `center` on the path's place.
    ///
    /// The **route** is `straight`, `curved` or `elbow`, and `arrow` puts
    /// a head on the end. The line is derived from the ends each time
    /// the document is drawn or evaluated, so it follows a bound path
    /// when that path moves.
    vector.connector.create {
        area: "vector",
        layer: "vector",
        icon: "path",
        mutates,
        undoable,
        menu: ("Create", "Connector"),
        params: {
            /// The start: a point `[x, y]` or `{"object": id, "port": …}`.
            start: Json,
            /// The end: a point `[x, y]` or `{"object": id, "port": …}`.
            end: Json,
            /// The route: `straight` (the default), `curved` or `elbow`.
            route: Option<Text>,
            /// Whether the end carries an arrowhead. False by default.
            arrow: Option<Bool>,
        },
        run: {
            let id = "vector.connector.create".to_string();
            let start = End::parse(&self.start, "start", &id)?;
            let end = End::parse(&self.end, "end", &id)?;
            let route = match &self.route {
                Some(route) => {
                    let name = route.0.trim().to_ascii_lowercase();
                    match Route::parse(&name) {
                        Some(route) => route,
                        None => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!(
                                    "`{name}` is not a route: the routes are {}",
                                    ROUTES.join(", ")
                                ),
                            });
                        }
                    }
                }
                None => Route::Straight,
            };
            let arrow = self.arrow.is_some_and(|arrow| arrow.0);
            let connector = Connector { route, start, end, arrow };
            let document = session.document();
            for (name, value) in [("start", &connector.start), ("end", &connector.end)] {
                if let End::Bound { object, .. } = value {
                    let Some(node) = document.node(*object) else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the `{name}` end names the node `{object}`, which is not there"),
                        });
                    };
                    if node.kind != "vector.path" {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the `{name}` end names `{object}`, a `{}`: an end binds to a vector path",
                                node.kind
                            ),
                        });
                    }
                }
            }
            let (path, a, b) = resolved(document, &connector).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: "the connector has no finite route between its ends".to_string(),
            })?;
            if a.x == b.x && a.y == b.y {
                return Err(EngineError::Failed {
                    id,
                    message: "the endpoints must be at different positions".to_string(),
                });
            }
            let rect = geom::bounds(&path);
            let made = session
                .document_mut()?
                .add_node_with("Connector".to_string(), "vector.connector", Some(rect), connector.to_json());
            Ok(Outcome::changed("the connector is made")
                .with_data(json!({ "id": made })))
        }
    }

    /// **Read** a connector's route, ends and where its ends are now.
    ///
    /// The route is worked out from the current document, so a connector
    /// bound to a path that has moved reports the new end.
    vector.connector.get {
        area: "vector",
        layer: "vector",
        icon: "ruler",
        menu: ("Read"),
        params: {
            /// The connector.
            id: NodeRef,
        },
        run: {
            let id = "vector.connector.get".to_string();
            let document = session.document();
            let node = document.node(self.id.0).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no node `{}`", self.id.0),
            })?;
            if node.kind != "vector.connector" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{}` is a `{}` and not a connector", self.id.0, node.kind),
                });
            }
            let connector = Connector::from_json(&node.data).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the node `{}` has no connector payload", self.id.0),
            })?;
            let (_, a, b) = resolved(document, &connector).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the connector `{}` cannot be resolved against the document", self.id.0),
            })?;
            Ok(Outcome::new(format!("the connector `{}` is a {} route", self.id.0, connector.route.name()))
                .with_data(json!({
                    "id": self.id.0,
                    "route": connector.route.name(),
                    "start": connector.start.to_json(),
                    "end": connector.end.to_json(),
                    "points": [[a.x, a.y], [b.x, b.y]],
                    "arrow": connector.arrow,
                })))
        }
    }
}
