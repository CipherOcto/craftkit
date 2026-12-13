//! The **arrowheads** of a stroke.
//!
//! A line may carry a head at each of its ends, drawn in the line's
//! own colour and as big as the line says.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{BlendMode, Canvas, Colour, Ecosystem, Fill, Path, Point, Rect, Segment, Session, Stroke};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
fn session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// A canvas that records the **points** of every path it is asked to
/// draw.
#[derive(Default)]
struct PointsCanvas {
    /// The paths that were drawn.
    drawn: Vec<Vec<Point>>,
}

impl Canvas for PointsCanvas {
    fn rect(&mut self, _rect: Rect, _fill: Fill, _blend: BlendMode) {}

    fn text(&mut self, _at: Point, _text: &str, _colour: Colour, _size: f64) {}

    fn picture(&mut self, _at: Rect, _picture: &craftkit_sdk::picture::Picture) {}

    fn path(&mut self, path: &Path, _fill: Fill, _blend: BlendMode, _stroke: Option<Stroke>) {
        let mut points = Vec::new();
        for subpath in &path.subpaths {
            points.push(subpath.start);
            for segment in &subpath.segments {
                match segment {
                    Segment::Line { to } => points.push(*to),
                    Segment::Cubic { c1, c2, to } => {
                        points.push(*c1);
                        points.push(*c2);
                        points.push(*to);
                    }
                }
            }
        }
        self.drawn.push(points);
    }
}

/// A **line** across the page, and its id.
fn a_line(session: &mut Session) -> u64 {
    session
        .execute("vector.line", &json!({ "x1": 0.0, "y1": 0.0, "x2": 10.0, "y2": 0.0, "stroke": "#ff0000" }))
        .expect("the line is added");
    session
        .document()
        .walk()
        .filter(|node| node.kind == "vector.path")
        .last()
        .map(|node| node.id)
        .expect("the line is there")
}

/// The **payload** of a path.
fn payload_of(session: &Session, id: u64) -> craftkit_sdk::serde_json::Value {
    session.document().node(id).expect("the path is there").data.clone()
}

/// A line may carry a **head** at its end, and the head is kept.
#[test]
fn a_line_may_carry_a_head() {
    let mut session = session();
    let line = a_line(&mut session);
    session
        .execute("vector.stroke.arrowheads", &json!({ "path": line, "end": "arrow" }))
        .expect("the head is put on");
    let payload = payload_of(&session, line);
    assert_eq!(payload["arrows"]["end"], json!("arrow"), "the head is kept");
    assert!(payload["arrows"]["start"].is_null(), "and the other end has none");
}

/// The head is **drawn**: it is a shape of its own, at the end of the
/// line.
#[test]
fn the_head_is_drawn_at_the_end_of_the_line() {
    let mut session = session();
    let line = a_line(&mut session);
    session
        .execute("vector.stroke.arrowheads", &json!({ "path": line, "end": "arrow" }))
        .expect("the head is put on");
    let mut canvas = PointsCanvas::default();
    session.paint(&mut canvas);
    assert_eq!(canvas.drawn.len(), 2, "the line and the head are drawn");
    let head = &canvas.drawn[1];
    assert_eq!(head.len(), 4, "and the head is a closed triangle");
    // The **tip** is at the end of the line, and the head is four
    // widths long and two widths wide.
    assert!((head[0].x - 10.0).abs() < 0.001, "the tip is at the end: {}", head[0].x);
    assert!((head[0].y).abs() < 0.001, "and on the line: {}", head[0].y);
    assert!((head[1].x - 6.0).abs() < 0.001, "the head is four widths long: {}", head[1].x);
    assert!((head[1].y - 2.0).abs() < 0.001, "and two widths wide: {}", head[1].y);
    assert!((head[2].y + 2.0).abs() < 0.001, "on both sides: {}", head[2].y);
}

/// The head is as big as the **line** says: a wider line has a bigger
/// head.
#[test]
fn the_head_is_as_big_as_the_line_says() {
    let mut session = session();
    let line = a_line(&mut session);
    session
        .execute("vector.path.stroke", &json!({ "path": line, "colour": "#ff0000", "width": 2.0 }))
        .expect("the line is two wide");
    session
        .execute("vector.stroke.arrowheads", &json!({ "path": line, "end": "arrow" }))
        .expect("the head is put on");
    let mut canvas = PointsCanvas::default();
    session.paint(&mut canvas);
    let head = &canvas.drawn[1];
    assert!((head[1].x - 2.0).abs() < 0.001, "the head is four widths long: {}", head[1].x);
    assert!((head[1].y - 4.0).abs() < 0.001, "and two widths wide: {}", head[1].y);
}

/// A head at the **start** of the line points the other way.
#[test]
fn a_head_at_the_start_points_the_other_way() {
    let mut session = session();
    let line = a_line(&mut session);
    session
        .execute("vector.stroke.arrowheads", &json!({ "path": line, "start": "arrow" }))
        .expect("the head is put on");
    let mut canvas = PointsCanvas::default();
    session.paint(&mut canvas);
    let head = &canvas.drawn[1];
    assert!((head[0].x).abs() < 0.001, "the tip is at the start: {}", head[0].x);
    assert!((head[1].x - 4.0).abs() < 0.001, "and the head points out of the path: {}", head[1].x);
}

/// A head that is **not one of the tree's** is refused by name, and
/// `none` takes a head away.
#[test]
fn a_head_that_is_not_one_of_the_trees_is_refused() {
    let mut session = session();
    let line = a_line(&mut session);
    let refused = session.execute("vector.stroke.arrowheads", &json!({ "path": line, "end": "spike" }));
    let message = match refused {
        Ok(_) => panic!("a head that is not one of the tree's is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("spike"), "the refusal says the name: {message}");

    session
        .execute("vector.stroke.arrowheads", &json!({ "path": line, "end": "dot" }))
        .expect("the head is put on");
    session
        .execute("vector.stroke.arrowheads", &json!({ "path": line, "end": "none" }))
        .expect("the head is taken away");
    let payload = payload_of(&session, line);
    assert!(payload["arrows"].is_null(), "and the path has no heads: {payload}");
}

/// A path with **no line** has no head: there is no colour to draw it
/// in, and it is refused.
#[test]
fn a_path_with_no_line_is_refused() {
    let mut session = session();
    session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the rectangle is added");
    let rectangle = session
        .document()
        .walk()
        .filter(|node| node.kind == "vector.path")
        .last()
        .map(|node| node.id)
        .expect("the rectangle is there");
    let refused = session.execute("vector.stroke.arrowheads", &json!({ "path": rectangle, "end": "arrow" }));
    let message = match refused {
        Ok(_) => panic!("a path with no line is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no line"), "the refusal says why: {message}");
}

/// The reader says what heads the line carries, and **where** they are.
#[test]
fn the_reader_says_where_the_heads_are() {
    let mut session = session();
    let line = a_line(&mut session);
    session
        .execute("vector.stroke.arrowheads", &json!({ "path": line, "end": "arrow" }))
        .expect("the head is put on");
    let read = session
        .execute("vector.stroke.arrowheads.get", &json!({ "path": line }))
        .expect("the heads are read");
    let data = read.data.clone();
    assert_eq!(data["end"]["name"], json!("arrow"), "the head is named");
    assert!((data["end"]["at"]["x"].as_f64().unwrap_or(0.0) - 10.0).abs() < 0.001, "and it is at the end");
    assert!(
        (data["end"]["along"]["x"].as_f64().unwrap_or(0.0) - 1.0).abs() < 0.001,
        "and it points along the line"
    );
    assert!(data["start"].is_null(), "and the other end has none");
}

/// A line with **no heads** draws one thing: itself.
#[test]
fn a_line_with_no_heads_draws_itself() {
    let mut session = session();
    a_line(&mut session);
    let mut canvas = PointsCanvas::default();
    session.paint(&mut canvas);
    assert_eq!(canvas.drawn.len(), 1, "only the line is drawn: {:?}", canvas.drawn);
}
