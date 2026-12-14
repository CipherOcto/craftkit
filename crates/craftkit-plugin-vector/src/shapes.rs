//! The **shapes** the tree makes: the star, the line and the spiral,
//! and the shape, the WordArt and the text box.
//!
//! The tree's editor makes a star, a line and a spiral out of nothing
//! but a few numbers, and the geometry is the tree's own: the points
//! of a star alternate between two radii, a line is a contour of two
//! points, and a spiral is a run of quarter arcs that get smaller and
//! smaller.
//!
//! And a **shape** is a form with a name: a rectangle, a rounded
//! rectangle, an ellipse, a triangle, a line or an arrow. A shape is a
//! **node of its own** (`vector.shape`), and what the document holds is
//! its **box** — the outline is worked out from the box every time the
//! shape is drawn, and it is never stored.
//!
//! A shape may hold **text**. A **text box** holds it plainly, in the
//! box it is given; a **WordArt** holds it in one of the tree's own
//! **styles**, and it is drawn in the middle of its box.

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::document::{Canvas, Colour, Document, Fill, Path, Point, Rect, Segment, Stroke, SubPath};
use craftkit_sdk::format::FormatValue;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{BlendMode, Bool, EngineError, Node, Number, Outcome, Text};

use crate::VectorNode;
use crate::add_path;

/// The most points a **star** may have.
///
/// The tree's own bound is a thousand, and a star with more points
/// than that is a shape nobody drew.
const MAX_STAR_POINTS: u32 = 1000;

/// The least **decay** a spiral may have, in percent.
///
/// The tree's own bound is five percent: a spiral that decays faster
/// than that is a point and not a spiral.
const MIN_DECAY: f64 = 5.0;

/// The most **decay** a spiral may have, in percent.
const MAX_DECAY: f64 = 99.99;

/// The **kappa**: the constant that turns a quarter circle into a
/// cubic curve.
///
/// It is the tree's constant and it is the same in every place that
/// draws a quarter of a circle.
const KAPPA: f64 = 0.5522847498307936;

commands! {
    /// A **star**: points around a centre, at two radii.
    ///
    /// The points alternate: the first is at the **outer** radius, the
    /// second at the **inner** one, and so on. The star starts at the top
    /// and goes round, and the **rotation** turns it.
    vector.star {
        area: "vector",
        layer: "vector",
        icon: "star",
        mutates,
        undoable,
        menu: ("Create"),
        params: {
            /// Its centre, across.
            x: Number,
            /// Its centre, down.
            y: Number,
            /// How far its points are from the centre.
            radius: Number,
            /// How far its inner corners are from the centre.
            ///
            /// Without it, the inner radius is half the outer one.
            inner_radius: Option<Number>,
            /// How many points it has.
            points: Option<Number>,
            /// How far it is turned, in degrees.
            rotation: Option<Number>,
            /// What to call it.
            name: Option<Text>,
            /// The colour it is filled with, as `#rrggbb`.
            fill: Option<Text>,
        },
        run: {
            let id = "vector.star".to_string();
            let radius = self.radius.0;
            if !radius.is_finite() || radius < 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "a radius is a number and not a negative one".to_string(),
                });
            }
            let inner = match &self.inner_radius {
                Some(inner) => inner.0,
                None => radius / 2.0,
            };
            if !inner.is_finite() || inner < 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "a radius is a number and not a negative one".to_string(),
                });
            }
            let points = match &self.points {
                Some(points) => {
                    let count = points.0;
                    if !count.is_finite() || count < 2.0 || count > MAX_STAR_POINTS as f64 {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("a star has between two and {MAX_STAR_POINTS} points"),
                        });
                    }
                    count as u32
                }
                None => 5,
            };
            let rotation = self.rotation.map(|rotation| rotation.0).unwrap_or(0.0);
            if !rotation.is_finite() {
                return Err(EngineError::Failed { id, message: "a rotation is a number of degrees".to_string() });
            }
            let path = star(self.x.0, self.y.0, radius, inner, points, rotation);
            let name = match &self.name {
                Some(name) => name.0.clone(),
                None => format!("star {points}"),
            };
            let node = add_path(session, name, path, self.fill.as_ref())?;
            Ok(Outcome::changed(format!("added a star `{node}`")).with_data(json!({ "id": node })))

        }
    }

    /// A **line**: a contour of two points.
    ///
    /// A line is stroked and not filled: there is nothing inside it. The
    /// colour it is stroked with is the path's own stroke, and a path
    /// without a stroke is not drawn.
    vector.line {
        area: "vector",
        layer: "vector",
        icon: "line",
        mutates,
        undoable,
        menu: ("Create"),
        params: {
            /// Where it starts, across.
            x1: Number,
            /// Where it starts, down.
            y1: Number,
            /// Where it ends, across.
            x2: Number,
            /// Where it ends, down.
            y2: Number,
            /// What to call it.
            name: Option<Text>,
            /// The colour it is stroked with, as `#rrggbb`.
            stroke: Option<Text>,
        },
        run: {
            let id = "vector.line".to_string();
            for number in [self.x1.0, self.y1.0, self.x2.0, self.y2.0] {
                if !number.is_finite() {
                    return Err(EngineError::Failed { id, message: "a point is a number".to_string() });
                }
            }
            let start = Point::new(self.x1.0, self.y1.0);
            let end = Point::new(self.x2.0, self.y2.0);
            let path = Path::single(SubPath { start, segments: vec![Segment::Line { to: end }], closed: false });
            let name = match &self.name {
                Some(name) => name.0.clone(),
                None => "line".to_string(),
            };
            let node = add_path(session, name, path, None)?;
            // The **stroke**: a line is stroked, and a path with no stroke
            // is not drawn at all.
            if let Some(stroke) = &self.stroke {
                let colour = crate::parse_colour(&stroke.0)?;
                if let Some(node) = session.document_mut()?.node_mut(node)
                    && let Ok(mut vector) = VectorNode::from_json(&node.data)
                {
                    vector.stroke = Some(craftkit_sdk::document::Stroke { colour, ..Default::default() });
                    node.data = vector.to_json();
                }
            }
            Ok(Outcome::changed(format!("added a line `{node}`")).with_data(json!({ "id": node })))

        }
    }

    /// A **spiral**: quarter arcs that get smaller and smaller.
    ///
    /// The spiral winds **inward**: it starts at the outside and ends at
    /// the centre, and the **decay** is how much of the radius is left
    /// after each quarter turn.
    vector.spiral {
        area: "vector",
        layer: "vector",
        icon: "spiral",
        mutates,
        undoable,
        menu: ("Create"),
        params: {
            /// Its centre, across.
            x: Number,
            /// Its centre, down.
            y: Number,
            /// How far out it reaches.
            radius: Number,
            /// How much of the radius is left after each quarter turn, in
            /// percent.
            decay: Option<Number>,
            /// How many quarter turns it makes.
            segments: Option<Number>,
            /// Whether it winds clockwise.
            clockwise: Option<Bool>,
            /// What to call it.
            name: Option<Text>,
            /// The colour it is filled with, as `#rrggbb`.
            fill: Option<Text>,
        },
        run: {
            let id = "vector.spiral".to_string();
            let radius = self.radius.0;
            if !radius.is_finite() || radius <= 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "a radius is a number and not a negative one".to_string(),
                });
            }
            let decay = self.decay.map(|decay| decay.0).unwrap_or(80.0);
            if !decay.is_finite() || !(MIN_DECAY..=MAX_DECAY).contains(&decay) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("a decay is a number of percent from {MIN_DECAY} to {MAX_DECAY}"),
                });
            }
            let segments = match &self.segments {
                Some(segments) => {
                    let count = segments.0;
                    if !count.is_finite() || count < 2.0 || count > MAX_STAR_POINTS as f64 {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("a spiral has between two and {MAX_STAR_POINTS} turns"),
                        });
                    }
                    count as u32
                }
                None => 10,
            };
            let clockwise = self.clockwise.map(|clockwise| clockwise.0).unwrap_or(true);
            let path = spiral(self.x.0, self.y.0, radius, decay / 100.0, segments, clockwise);
            let name = match &self.name {
                Some(name) => name.0.clone(),
                None => "spiral".to_string(),
            };
            let node = add_path(session, name, path, self.fill.as_ref())?;
            Ok(Outcome::changed(format!("added a spiral `{node}`")).with_data(json!({ "id": node })))

        }
    }

    /// Put a **shape** in the document.
    ///
    /// The shape is one of the tree's own forms: a `rectangle`, a
    /// `rounded_rectangle`, an `ellipse`, a `triangle`, a `line` or an
    /// `arrow`. The **box** is what the document holds, and the outline
    /// is worked out from the box every time the shape is drawn.
    ///
    /// A shape holds no text: a **text box** and a **WordArt** have
    /// their own commands, and they are the shapes that hold text.
    vector.shape.add {
        area: "vector",
        layer: "vector",
        icon: "rect",
        mutates,
        undoable,
        menu: ("Create"),
        params: {
            /// Which shape it is.
            shape: Text,
            /// Where it starts, across.
            x: Number,
            /// Where it starts, down.
            y: Number,
            /// How wide it is.
            width: Number,
            /// How tall it is.
            height: Number,
            /// The radius of a rounded rectangle's corners.
            ///
            /// Without it, the radius is a quarter of the shorter side.
            radius: Option<Number>,
            /// What to call it.
            name: Option<Text>,
            /// The colour it is filled with, as `#rrggbb`.
            fill: Option<Text>,
            /// The colour it is outlined with, as `#rrggbb`.
            stroke: Option<Text>,
        },
        run: {
            let id = "vector.shape.add".to_string();
            let kind = match ShapeKind::parse(&self.shape.0) {
                Some(kind) => kind,
                None => {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("there is no shape called `{}`", self.shape.0),
                    });
                }
            };
            if kind.holds_text() {
                return Err(EngineError::Failed {
                    id,
                    message: "a shape holds no text: a text box and a WordArt have their own commands"
                        .to_string(),
                });
            }
            let box_of = read_box(self.x.0, self.y.0, self.width.0, self.height.0, &id)?;
            let radius = read_radius(self.radius.as_ref().map(|radius| radius.0), &box_of, &id)?;
            let fill = match &self.fill {
                Some(fill) => Fill::Solid(crate::parse_colour(&fill.0)?),
                None => Fill::Solid(Colour::BLACK),
            };
            let stroke = match &self.stroke {
                Some(stroke) => {
                    Some(Stroke { colour: crate::parse_colour(&stroke.0)?, ..Default::default() })
                }
                None => None,
            };
            let shape = ShapeNode {
                shape: kind,
                fill,
                stroke,
                text: String::new(),
                size: DEFAULT_TEXT_SIZE,
                style: None,
                radius,
            };
            let name = match &self.name {
                Some(name) => name.0.clone(),
                None => kind.label().to_string(),
            };
            let node =
                session.document_mut()?.add_node_with(name, "vector.shape", Some(box_of), shape.to_json());
            Ok(Outcome::changed(format!("added a {} `{node}`", kind.label())).with_data(json!({
                "id": node,
                "shape": kind.label(),
            })))

        }
    }

    /// Put a **text box** in the document.
    ///
    /// A text box is a box that holds text: the box is the document's
    /// and the text is the payload's. The text is **not** wrapped — the
    /// lines are the lines the caller gave, and a newline breaks one.
    vector.textbox.add {
        area: "vector",
        layer: "vector",
        icon: "text",
        mutates,
        undoable,
        menu: ("Create"),
        params: {
            /// Where it starts, across.
            x: Number,
            /// Where it starts, down.
            y: Number,
            /// How wide it is.
            width: Number,
            /// How tall it is.
            height: Number,
            /// The text it holds.
            text: Text,
            /// The size of the text: the height of its capitals.
            size: Option<Number>,
            /// What to call it.
            name: Option<Text>,
            /// The colour the box is filled with, as `#rrggbb`.
            fill: Option<Text>,
            /// The colour the box is outlined with, as `#rrggbb`.
            stroke: Option<Text>,
        },
        run: {
            let id = "vector.textbox.add".to_string();
            let box_of = read_box(self.x.0, self.y.0, self.width.0, self.height.0, &id)?;
            let text = self.text.0.clone();
            if text.chars().count() > MAX_SHAPE_TEXT_CHARS {
                return Err(EngineError::Failed {
                    id,
                    message: format!("a text box holds at most {MAX_SHAPE_TEXT_CHARS} characters"),
                });
            }
            let size = read_size(self.size.as_ref().map(|size| size.0), &id)?;
            let fill = match &self.fill {
                Some(fill) => Fill::Solid(crate::parse_colour(&fill.0)?),
                None => Fill::Solid(Colour::NONE),
            };
            let stroke = match &self.stroke {
                Some(stroke) => {
                    Some(Stroke { colour: crate::parse_colour(&stroke.0)?, ..Default::default() })
                }
                None => None,
            };
            let shape = ShapeNode {
                shape: ShapeKind::TextBox,
                fill,
                stroke,
                text,
                size,
                style: None,
                radius: 0.0,
            };
            let name = match &self.name {
                Some(name) => name.0.clone(),
                None => "text box".to_string(),
            };
            let node =
                session.document_mut()?.add_node_with(name, "vector.shape", Some(box_of), shape.to_json());
            Ok(Outcome::changed(format!("added a text box `{node}`")).with_data(json!({
                "id": node,
                "shape": ShapeKind::TextBox.label(),
            })))

        }
    }

    /// Put a **WordArt** in the document.
    ///
    /// A WordArt is decorative text: the text is drawn in the middle of
    /// its box, in the colour and the size of one of the tree's own
    /// **styles**. The style is named, and a name that is not a style of
    /// the tree's is refused by name.
    vector.wordart.add {
        area: "vector",
        layer: "vector",
        icon: "text",
        mutates,
        undoable,
        menu: ("Create"),
        params: {
            /// Where it starts, across.
            x: Number,
            /// Where it starts, down.
            y: Number,
            /// How wide it is.
            width: Number,
            /// How tall it is.
            height: Number,
            /// The text it holds.
            text: Text,
            /// The style it is drawn in: a name of the tree's own.
            style: Option<Text>,
            /// The size of the text: the height of its capitals.
            ///
            /// Without it, the size is the style's own.
            size: Option<Number>,
            /// The colour of the text, as `#rrggbb`.
            ///
            /// Without it, the colour is the style's own.
            fill: Option<Text>,
            /// What to call it.
            name: Option<Text>,
        },
        run: {
            let id = "vector.wordart.add".to_string();
            let box_of = read_box(self.x.0, self.y.0, self.width.0, self.height.0, &id)?;
            let text = self.text.0.clone();
            if text.trim().is_empty() {
                return Err(EngineError::Failed { id, message: "a WordArt has text".to_string() });
            }
            if text.chars().count() > MAX_WORDART_CHARS {
                return Err(EngineError::Failed {
                    id,
                    message: format!("a WordArt holds at most {MAX_WORDART_CHARS} characters"),
                });
            }
            let style = match &self.style {
                Some(name) => match wordart_style(&name.0) {
                    Some(style) => style,
                    None => {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("there is no WordArt style called `{}`", name.0),
                        });
                    }
                },
                None => &WORDART_STYLES[0],
            };
            let fill = match &self.fill {
                Some(fill) => Fill::Solid(crate::parse_colour(&fill.0)?),
                None => Fill::Solid(crate::parse_colour(style.fill)?),
            };
            let size = match &self.size {
                Some(size) => read_size(Some(size.0), &id)?,
                None => style.size,
            };
            let shape = ShapeNode {
                shape: ShapeKind::WordArt,
                fill,
                stroke: None,
                text,
                size,
                style: Some(style.name.to_string()),
                radius: 0.0,
            };
            let name = match &self.name {
                Some(name) => name.0.clone(),
                None => "WordArt".to_string(),
            };
            let node =
                session.document_mut()?.add_node_with(name, "vector.shape", Some(box_of), shape.to_json());
            Ok(Outcome::changed(format!("added a WordArt `{node}`")).with_data(json!({
                "id": node,
                "shape": ShapeKind::WordArt.label(),
                "style": style.name,
            })))

        }
    }
}

/// The **points** of a star: they alternate between the two radii.
///
/// The star starts at the **top** and turns the way the clock does,
/// and the rotation is added to that.
fn star(x: f64, y: f64, radius: f64, inner: f64, points: u32, rotation: f64) -> Path {
    let count = points.max(2) * 2;
    let turn = rotation.to_radians();
    let mut places = Vec::with_capacity(count as usize);
    for index in 0..count {
        let r = if index % 2 == 0 { radius } else { inner };
        let angle =
            -std::f64::consts::FRAC_PI_2 + turn + std::f64::consts::TAU * (index as f64) / (count as f64);
        places.push(Point::new(x + r * angle.cos(), y + r * angle.sin()));
    }
    Path::polygon(&places)
}

/// The **points** of a spiral: a run of quarter arcs that shrink.
///
/// The spiral winds inward: the anchors are worked out from the
/// outside in and then the contour is **reversed**, so that the path
/// starts at the centre and ends at the outside — the way a person
/// draws one.
fn spiral(x: f64, y: f64, radius: f64, decay: f64, segments: u32, clockwise: bool) -> Path {
    let direction = if clockwise { 1.0 } else { -1.0 };
    let mut anchors: Vec<(Point, Point, Point)> = Vec::with_capacity(segments as usize + 1);
    let mut r = radius;
    for _ in 0..=segments {
        let angle = direction * (anchors.len() as f64) * std::f64::consts::FRAC_PI_2;
        let point = Point::new(x + r * angle.cos(), y + r * angle.sin());
        // The **tangent** of a quarter arc of radius `r`: the
        // direction the curve leaves the point in.
        let tangent = Point::new(-angle.sin(), angle.cos());
        let before = r / decay;
        let after = r * decay;
        let in_handle = Point::new(
            point.x - tangent.x * direction * (KAPPA * (r + before) / 2.0),
            point.y - tangent.y * direction * (KAPPA * (r + before) / 2.0),
        );
        let out_handle = Point::new(
            point.x + tangent.x * direction * (KAPPA * (r + after) / 2.0),
            point.y + tangent.y * direction * (KAPPA * (r + after) / 2.0),
        );
        anchors.push((point, in_handle, out_handle));
        r *= decay;
    }
    // The spiral is **reversed**: it is worked out from the outside in
    // and it is drawn from the centre out, and a contour that is
    // turned around has its handles the other way round.
    anchors.reverse();
    let anchors: Vec<(Point, Point, Point)> =
        anchors.into_iter().map(|(point, in_handle, out_handle)| (point, out_handle, in_handle)).collect();
    let Some((first, _, first_out)) = anchors.first().copied() else { return Path::polygon(&[]) };
    let mut path = SubPath { start: first, segments: Vec::new(), closed: false };
    // The curve from one anchor to the next leaves by the first one's
    // **out** handle and arrives by the next one's **in** handle.
    let mut out = first_out;
    for (point, in_handle, _) in anchors.into_iter().skip(1) {
        path.segments.push(Segment::Cubic { c1: out, c2: in_handle, to: point });
        out = in_handle;
    }
    Path::single(path)
}

/// The most **characters** a text box may hold.
///
/// The number is this battery's own, and a text box that asks for more
/// is refused by name. A cell of a workbook holds about as many, and a
/// drawing's text box is a cell that happens to be in a picture.
pub const MAX_SHAPE_TEXT_CHARS: usize = 32_767;

/// The most **characters** a WordArt may hold.
///
/// A WordArt is a **line** of decorative text: it is drawn in the
/// middle of its box, and a line that runs for a thousand characters is
/// a line nobody read. The number is this battery's own.
pub const MAX_WORDART_CHARS: usize = 1_000;

/// The size of a text that is not given, in the world's units.
///
/// The size is the height of the **capitals**, and the tree's own
/// typeface has capitals two units tall at a size of one.
const DEFAULT_TEXT_SIZE: f64 = 2.0;

/// The most **size** a text may have.
///
/// A text that is a hundred units tall is not text that anybody reads,
/// and the number is this battery's own.
const MAX_TEXT_SIZE: f64 = 40.0;

/// What a **shape** is.
///
/// The names are the tree's own: a shape is a form with a name, and the
/// name is what a command is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    /// A rectangle with square corners.
    Rectangle,
    /// A rectangle with rounded corners.
    RoundedRectangle,
    /// An ellipse.
    Ellipse,
    /// A triangle: an apex at the top and a base at the bottom.
    Triangle,
    /// A line: the two corners of the box, and nothing inside it.
    Line,
    /// A line with a head at its end.
    Arrow,
    /// A box that holds text.
    TextBox,
    /// Decorative text.
    WordArt,
}

impl ShapeKind {
    /// The shape of that name.
    ///
    /// The names are the tree's own, and a name that is not one of them
    /// is not a shape: the caller is told so rather than being handed
    /// the nearest thing.
    pub fn parse(text: &str) -> Option<ShapeKind> {
        match text.trim().to_ascii_lowercase().as_str() {
            "rectangle" | "rect" => Some(ShapeKind::Rectangle),
            "rounded_rectangle" | "roundedrectangle" => Some(ShapeKind::RoundedRectangle),
            "ellipse" | "oval" => Some(ShapeKind::Ellipse),
            "triangle" => Some(ShapeKind::Triangle),
            "line" => Some(ShapeKind::Line),
            "arrow" => Some(ShapeKind::Arrow),
            "textbox" | "text_box" => Some(ShapeKind::TextBox),
            "wordart" | "word_art" => Some(ShapeKind::WordArt),
            _ => None,
        }
    }

    /// The name of that shape.
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Rectangle => "rectangle",
            ShapeKind::RoundedRectangle => "rounded_rectangle",
            ShapeKind::Ellipse => "ellipse",
            ShapeKind::Triangle => "triangle",
            ShapeKind::Line => "line",
            ShapeKind::Arrow => "arrow",
            ShapeKind::TextBox => "text_box",
            ShapeKind::WordArt => "wordart",
        }
    }

    /// Whether the shape holds **text**.
    ///
    /// Two of the tree's shapes hold text and the rest hold none, and
    /// the difference is the whole of what they are.
    pub fn holds_text(self) -> bool {
        matches!(self, ShapeKind::TextBox | ShapeKind::WordArt)
    }
}

/// A **style** of WordArt: a colour and a size.
///
/// The styles are the tree's own, and they are **data**: a colour and a
/// number, and nothing else. There is no typeface of the tree's own to
/// choose from — the one typeface the tree has is the one every text
/// is drawn with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordArtStyle {
    /// Its name.
    pub name: &'static str,
    /// The colour of the text, as `#rrggbb`.
    pub fill: &'static str,
    /// The size of the text: the height of its capitals.
    pub size: f64,
}

/// The tree's own WordArt styles.
///
/// Six of them, and every one is a colour and a size. The upstream's
/// gallery has ten, and each of its styles carries an outline and a
/// shadow as well — and the canvas draws a text in **one** colour, so
/// there is nowhere for an outline to go.
pub const WORDART_STYLES: [WordArtStyle; 6] = [
    WordArtStyle { name: "Plain", fill: "#1d2939", size: 4.0 },
    WordArtStyle { name: "Bold", fill: "#101828", size: 6.0 },
    WordArtStyle { name: "Ember", fill: "#b54708", size: 5.0 },
    WordArtStyle { name: "Forest", fill: "#05603a", size: 5.0 },
    WordArtStyle { name: "Ink", fill: "#344054", size: 4.5 },
    WordArtStyle { name: "Rose", fill: "#9e1659", size: 4.5 },
];

/// The style of that name, if the tree has one.
pub fn wordart_style(name: &str) -> Option<&'static WordArtStyle> {
    let name = name.trim();
    WORDART_STYLES.iter().find(|style| style.name.eq_ignore_ascii_case(name))
}

/// What a **shape** carries.
///
/// The payload of a `vector.shape` node: which shape it is, what it is
/// filled with, the line on its outline, and the text it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeNode {
    /// Which shape it is.
    pub shape: ShapeKind,
    /// What it is filled with.
    ///
    /// For a **WordArt** the fill is the colour of the **text**: the
    /// WordArt has no body, and the text is what is drawn.
    pub fill: Fill,
    /// The line on its outline, if it has one.
    pub stroke: Option<Stroke>,
    /// The text it holds.
    pub text: String,
    /// The size of that text: the height of its capitals.
    pub size: f64,
    /// The **style** a WordArt was made with.
    pub style: Option<String>,
    /// The radius of a rounded rectangle's corners.
    pub radius: f64,
}

impl FormatValue for ShapeNode {
    fn to_json(&self) -> crate::serde_json::Value {
        json!({
            "shape": self.shape.label(),
            "fill": self.fill.to_json(),
            "stroke": self.stroke.as_ref().map(|stroke| stroke.to_json()),
            "text": self.text,
            "size": self.size,
            "style": self.style,
            "radius": self.radius,
        })
    }

    fn from_json(value: &crate::serde_json::Value) -> Result<Self, String> {
        let shape = match value.get("shape").and_then(|shape| shape.as_str()) {
            Some(name) => {
                ShapeKind::parse(name).ok_or_else(|| format!("there is no shape called `{name}`"))?
            }
            None => return Err("a shape says which shape it is".to_string()),
        };
        let fill = match value.get("fill") {
            Some(fill) => Fill::from_json(fill)?,
            None => Fill::Solid(Colour::BLACK),
        };
        let stroke = match value.get("stroke") {
            Some(stroke) if !stroke.is_null() => Some(Stroke::from_json(stroke)?),
            _ => None,
        };
        let text = match value.get("text") {
            Some(text) => text.as_str().unwrap_or_default().to_string(),
            None => String::new(),
        };
        let size = match value.get("size").and_then(|size| size.as_f64()) {
            Some(size) if size.is_finite() && size > 0.0 => size,
            Some(_) => return Err("the size of a text is a number and not a negative one".to_string()),
            None => DEFAULT_TEXT_SIZE,
        };
        let style = value.get("style").and_then(|style| style.as_str()).map(|style| style.to_string());
        let radius = match value.get("radius").and_then(|radius| radius.as_f64()) {
            Some(radius) if radius.is_finite() && radius >= 0.0 => radius,
            Some(_) => return Err("the radius of a corner is a number and not a negative one".to_string()),
            None => 0.0,
        };
        Ok(ShapeNode { shape, fill, stroke, text, size, style, radius })
    }
}

/// The **shape** kind.
///
/// The kind owns the meaning of the payload: it draws it, it is hit by
/// it, and it says what it means.
#[derive(NodeKind)]
#[node_kind(kind = "vector.shape", label = "Shape", layer = "vector", evaluates)]
pub struct VectorShapeKind;

impl VectorShapeKind {
    /// How a shape is drawn.
    fn paint(node: &Node, _document: &Document, canvas: &mut dyn Canvas) {
        let Ok(shape) = ShapeNode::from_json(&node.data) else { return };
        let Some(box_of) = node.rect else { return };
        let fill = if node.muted { Fill::Solid(Colour::NONE) } else { shape.fill.clone() };
        match shape.shape {
            // A **text box** is a box, and the text is drawn in it.
            ShapeKind::TextBox => {
                canvas.path(&box_path(&box_of), fill, BlendMode::Normal, shape.stroke);
                draw_text(&box_of, &shape, canvas);
            }
            // A **WordArt** is the text alone: there is no box around it.
            ShapeKind::WordArt => draw_text(&box_of, &shape, canvas),
            // A **line** is stroked and not filled: there is nothing
            // inside it.
            ShapeKind::Line => {
                let stroke =
                    shape.stroke.unwrap_or_else(|| Stroke { colour: fill.colour(), ..Default::default() });
                canvas.path(&line_path(&box_of), Fill::Solid(Colour::NONE), BlendMode::Normal, Some(stroke));
            }
            // An **arrow** is a line with a head at its end, and the head
            // is filled with the shape's own colour.
            ShapeKind::Arrow => {
                let stroke =
                    shape.stroke.unwrap_or_else(|| Stroke { colour: fill.colour(), ..Default::default() });
                canvas.path(&line_path(&box_of), Fill::Solid(Colour::NONE), BlendMode::Normal, Some(stroke));
                canvas.path(&head_path(&box_of), fill, BlendMode::Normal, None);
            }
            // The rest are bodies: an outline, filled and stroked.
            _ => {
                let path = outline(shape.shape, &box_of, shape.radius);
                canvas.path(&path, fill, BlendMode::Normal, shape.stroke);
            }
        }
    }

    /// Whether a point is inside a shape.
    ///
    /// The outline is worked out from the box and flattened to a
    /// polygon, and the point is tested against it. A **line** is not
    /// inside anything: it is a line.
    fn hit(node: &Node, _document: &Document, point: Point) -> bool {
        let Ok(shape) = ShapeNode::from_json(&node.data) else { return false };
        let Some(box_of) = node.rect else { return false };
        if shape.shape == ShapeKind::Line || shape.shape == ShapeKind::Arrow {
            return false;
        }
        let path = outline(shape.shape, &box_of, shape.radius);
        path.subpaths
            .iter()
            .any(|subpath| crate::polygon_contains(&crate::geom::flatten(subpath, 0.05), point))
    }

    /// What a shape **means**, in the plan.
    fn evaluate(node: &Node, _document: &Document) -> Option<crate::serde_json::Value> {
        let shape = ShapeNode::from_json(&node.data).ok()?;
        let box_of = node.rect?;
        let path = outline(shape.shape, &box_of, shape.radius);
        let font = craftkit_font::Font::builtin();
        let metrics = craftkit_font::Metrics::new(shape.size);
        let width = match &metrics {
            Some(metrics) => craftkit_font::width(&shape.text, font, metrics),
            None => 0.0,
        };
        Some(json!({
            "shape": shape.shape.label(),
            "area": crate::geom::area(&path),
            "lines": shape.text.split('\n').count(),
            "text_width": width,
            "size": shape.size,
            "style": shape.style,
            "radius": shape.radius,
        }))
    }
}

/// The box of a shape, as an outline.
fn box_path(box_of: &Rect) -> Path {
    Path::polygon(&[
        Point::new(box_of.x, box_of.y),
        Point::new(box_of.x + box_of.w, box_of.y),
        Point::new(box_of.x + box_of.w, box_of.y + box_of.h),
        Point::new(box_of.x, box_of.y + box_of.h),
    ])
}

/// The outline of a shape, worked out from its box.
///
/// The outline is **derived**: the box is what the document holds, and
/// the shape is worked out from the box every time it is drawn.
fn outline(shape: ShapeKind, box_of: &Rect, radius: f64) -> Path {
    match shape {
        ShapeKind::Rectangle | ShapeKind::TextBox => box_path(box_of),
        ShapeKind::RoundedRectangle => rounded(box_of, radius),
        ShapeKind::Ellipse => crate::ellipse(box_of.x, box_of.y, box_of.w, box_of.h),
        ShapeKind::Triangle => Path::polygon(&[
            Point::new(box_of.x + box_of.w / 2.0, box_of.y),
            Point::new(box_of.x + box_of.w, box_of.y + box_of.h),
            Point::new(box_of.x, box_of.y + box_of.h),
        ]),
        _ => Path::polygon(&[]),
    }
}

/// A rectangle with **rounded corners**.
///
/// The corners are quarter circles, and a quarter circle is a curve:
/// the control points sit at the corner of the square the circle is
/// inscribed in, pulled in by the circle's constant.
fn rounded(box_of: &Rect, radius: f64) -> Path {
    let x = box_of.x;
    let y = box_of.y;
    let w = box_of.w;
    let h = box_of.h;
    let r = radius.min(w / 2.0).min(h / 2.0);
    let k = KAPPA * r;
    let mut path = SubPath { start: Point::new(x + r, y), segments: Vec::new(), closed: true };
    path.segments.push(Segment::Line { to: Point::new(x + w - r, y) });
    path.segments.push(Segment::Cubic {
        c1: Point::new(x + w - r + k, y),
        c2: Point::new(x + w, y + r - k),
        to: Point::new(x + w, y + r),
    });
    path.segments.push(Segment::Line { to: Point::new(x + w, y + h - r) });
    path.segments.push(Segment::Cubic {
        c1: Point::new(x + w, y + h - r + k),
        c2: Point::new(x + w - r + k, y + h),
        to: Point::new(x + w - r, y + h),
    });
    path.segments.push(Segment::Line { to: Point::new(x + r, y + h) });
    path.segments.push(Segment::Cubic {
        c1: Point::new(x + r - k, y + h),
        c2: Point::new(x, y + h - r + k),
        to: Point::new(x, y + h - r),
    });
    path.segments.push(Segment::Line { to: Point::new(x, y + r) });
    path.segments.push(Segment::Cubic {
        c1: Point::new(x, y + r - k),
        c2: Point::new(x + r - k, y),
        to: Point::new(x + r, y),
    });
    Path::single(path)
}

/// The **line** of a shape: from one corner of its box to the other.
fn line_path(box_of: &Rect) -> Path {
    Path::single(SubPath {
        start: Point::new(box_of.x, box_of.y),
        segments: vec![Segment::Line { to: Point::new(box_of.x + box_of.w, box_of.y + box_of.h) }],
        closed: false,
    })
}

/// The **head** of an arrow: a triangle at the end of the line.
fn head_path(box_of: &Rect) -> Path {
    let tip = Point::new(box_of.x + box_of.w, box_of.y + box_of.h);
    let size = box_of.w.min(box_of.h) / 4.0;
    Path::polygon(&[tip, Point::new(tip.x - size, tip.y - size / 2.0), Point::new(tip.x, tip.y - size)])
}

/// The text of a shape, drawn in its box.
///
/// The text is **not** wrapped: the lines are the lines the caller
/// gave, and each one is drawn on its own baseline. A **WordArt** is
/// drawn in the **middle** of its box, and a text box is drawn at its
/// top left corner.
fn draw_text(box_of: &Rect, shape: &ShapeNode, canvas: &mut dyn Canvas) {
    let Some(metrics) = craftkit_font::Metrics::new(shape.size) else { return };
    let font = craftkit_font::Font::builtin();
    let colour = shape.fill.colour();
    let mut baseline = box_of.y + metrics.em;
    for line in shape.text.split('\n') {
        let width = craftkit_font::width(line, font, &metrics);
        let across = match shape.shape {
            ShapeKind::WordArt => box_of.x + (box_of.w - width) / 2.0,
            _ => box_of.x,
        };
        canvas.text(Point::new(across, baseline), line, colour, shape.size);
        baseline += metrics.line_height;
    }
}

/// The box a shape is drawn in.
///
/// The four numbers are the box, and a box of numbers that are not
/// numbers is not a box: the caller is told so rather than being handed
/// a shape of nowhere.
fn read_box(x: f64, y: f64, width: f64, height: f64, id: &str) -> Result<Rect, EngineError> {
    for number in [x, y, width, height] {
        if !number.is_finite() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a box is four numbers".to_string(),
            });
        }
    }
    if width <= 0.0 || height <= 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a box is wider than nothing and taller than nothing".to_string(),
        });
    }
    Ok(Rect::new(x, y, width, height))
}

/// The radius of a rounded rectangle's corners.
///
/// A radius is **refused** when it is bigger than half the shorter side
/// of the box: a corner that is rounder than the box is a shape nobody
/// drew, and the tree refuses it rather than quietly making it smaller.
fn read_radius(radius: Option<f64>, box_of: &Rect, id: &str) -> Result<f64, EngineError> {
    let half = box_of.w.min(box_of.h) / 2.0;
    match radius {
        Some(radius) => {
            if !radius.is_finite() || radius < 0.0 {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "a radius is a number and not a negative one".to_string(),
                });
            }
            if radius > half {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!("a radius is at most half the shorter side of its box, which is {half}"),
                });
            }
            Ok(radius)
        }
        None => Ok(half / 2.0),
    }
}

/// The size of a text.
///
/// The size is the height of the capitals, and a size that is not a
/// number, or a size of nothing, is refused.
fn read_size(size: Option<f64>, id: &str) -> Result<f64, EngineError> {
    match size {
        Some(size) => {
            if !size.is_finite() || size <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the size of a text is a number and not a negative one".to_string(),
                });
            }
            if size > MAX_TEXT_SIZE {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!("the size of a text is at most {MAX_TEXT_SIZE}"),
                });
            }
            Ok(size)
        }
        None => Ok(DEFAULT_TEXT_SIZE),
    }
}
