//! The **PDF** a drawing is written as.
//!
//! A drawing is a set of paths, and a **PDF file** is a way of writing
//! a drawing down: a page, and the paths drawn on it.
//!
//! The export is a **canvas**: the kit's own seam, and the paths draw
//! themselves on it. There is no second rule for what a drawing looks
//! like — the export asks each kind to paint itself, exactly as the
//! window and the browser door do.
//!
//! # The rules
//!
//! - **The page is the drawing.** The box of the drawing is the box of
//!   the page, and a point of the world is a point of the page.
//! - **The world has Y up** and a page of a PDF has Y down from its
//!   top, so the drawing is turned over as it is written.
//! - **The transform of a path is baked into it**: the path is written
//!   where it is, and not with a matrix on it.
//! - **A gradient is written as the colour at its middle**: a page of a
//!   PDF written by this tree has no shading in it.
//! - **A drawing with no path** is refused: a file with nothing in it
//!   is not a drawing.
//! - **A file is written where the caller says**, and a path that is
//!   not a path is refused.
//!
//! # What the port found
//!
//! - **The upstream exports PDF** from the same document model, and its
//!   file carries the **boxes** of the objects as named destinations,
//!   the **layers** as optional content groups, and the **outlines**
//!   of the document. Here the file carries the drawing and nothing
//!   else.
//! - **The upstream writes a curve as a curve**: a page of a PDF has
//!   curves of its own. Here a curve is written as straight pieces,
//!   the way the tree's other PDF exports write it.
//!
//! # What it does not do
//!
//! - **There are no named destinations, no optional content groups and
//!   no outlines**: the file is the drawing.
//! - **A gradient is a colour**: the one in the middle.

use craftkit_derive::commands;

use craftkit_pdf_writer::{Page, PdfDoc};
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{
    BlendMode, Canvas, Colour, EngineError, Fill, FillRule, Outcome, Path, Point, Rect, Session, Stroke, Text,
};

/// The name of the command, in the messages.
const COMMAND: &str = "vector.export.pdf";

/// The **kinds** the export draws: the paths, the masks that clip
/// them, and the instances of a symbol.
const KINDS: [&str; 3] = ["vector.path", "vector.mask", "vector.symbol.instance"];

/// How many straight pieces a curve is written as.
const FLAT: usize = 16;

/// The **colour** of a fill, as a PDF wants it.
///
/// A colour that is transparent is nothing to draw, and it is nothing.
/// A gradient has no one colour, and the colour in its middle is the
/// one it has.
fn colour_of(colour: Colour) -> Option<[u8; 3]> {
    if colour.0[3] <= 0.0 {
        return None;
    }
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some([channel(colour.0[0]), channel(colour.0[1]), channel(colour.0[2])])
}

/// The **point** of a curve, at a distance along it.
fn cubic_at(from: Point, first: Point, second: Point, to: Point, at: f64) -> Point {
    let one = 1.0 - at;
    let x = one * one * one * from.x
        + 3.0 * one * one * at * first.x
        + 3.0 * one * at * at * second.x
        + at * at * at * to.x;
    let y = one * one * one * from.y
        + 3.0 * one * one * at * first.y
        + 3.0 * one * at * at * second.y
        + at * at * at * to.y;
    Point::new(x, y)
}

/// A canvas that **measures** what it is asked to draw: the box of
/// everything that was drawn.
#[derive(Default)]
struct BoundsCanvas {
    /// The left of the drawing.
    left: Option<f64>,
    /// The right of the drawing.
    right: Option<f64>,
    /// The bottom of the drawing: the world's Y is up.
    bottom: Option<f64>,
    /// The top of the drawing.
    top: Option<f64>,
}

impl BoundsCanvas {
    /// A **point** of the drawing.
    fn see(&mut self, x: f64, y: f64) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        self.left = Some(self.left.map_or(x, |left| left.min(x)));
        self.right = Some(self.right.map_or(x, |right| right.max(x)));
        self.bottom = Some(self.bottom.map_or(y, |bottom| bottom.min(y)));
        self.top = Some(self.top.map_or(y, |top| top.max(y)));
    }

    /// The **box** of everything that was drawn.
    fn box_(&self) -> Option<Rect> {
        let (left, right) = (self.left?, self.right?);
        let (bottom, top) = (self.bottom?, self.top?);
        Some(Rect { x: left, y: bottom, w: right - left, h: top - bottom })
    }
}

impl Canvas for BoundsCanvas {
    fn rect(&mut self, rect: Rect, _fill: Fill, _blend: BlendMode) {
        self.see(rect.x, rect.y);
        self.see(rect.x + rect.w, rect.y + rect.h);
    }

    fn text(&mut self, at: Point, _text: &str, _colour: Colour, _size: f64) {
        self.see(at.x, at.y);
    }

    fn picture(&mut self, at: Rect, _picture: &craftkit_sdk::picture::Picture) {
        self.see(at.x, at.y);
        self.see(at.x + at.w, at.y + at.h);
    }

    fn path(&mut self, path: &Path, _fill: Fill, _blend: BlendMode, _stroke: Option<Stroke>) {
        for subpath in &path.subpaths {
            self.see(subpath.start.x, subpath.start.y);
            for segment in &subpath.segments {
                match segment {
                    craftkit_sdk::Segment::Line { to } => self.see(to.x, to.y),
                    craftkit_sdk::Segment::Cubic { c1, c2, to } => {
                        self.see(c1.x, c1.y);
                        self.see(c2.x, c2.y);
                        self.see(to.x, to.y);
                    }
                }
            }
        }
    }
}

/// A canvas that **writes** into a page of a PDF.
struct PdfCanvas<'a> {
    /// The page it writes into.
    page: &'a mut Page,
    /// The left of the drawing, in the world's units.
    left: f64,
    /// The top of the drawing, in the world's units.
    top: f64,
}

impl PdfCanvas<'_> {
    /// A point of the **world**, as a point of the page.
    ///
    /// The page's own y runs **down** and the world's runs up, so the
    /// top of the drawing is the top of the page.
    fn at(&self, x: f64, y: f64) -> [f32; 2] {
        [(x - self.left) as f32, (self.top - y) as f32]
    }

    /// The **contours** of a path: each one, as points of the page.
    fn contours(&self, path: &Path) -> Vec<Vec<[f32; 2]>> {
        path.subpaths
            .iter()
            .map(|subpath| {
                let mut points: Vec<[f32; 2]> = Vec::new();
                let mut here = subpath.start;
                points.push(self.at(here.x, here.y));
                for segment in &subpath.segments {
                    match segment {
                        craftkit_sdk::Segment::Line { to } => {
                            here = *to;
                            points.push(self.at(here.x, here.y));
                        }
                        craftkit_sdk::Segment::Cubic { c1, c2, to } => {
                            // A **curve** is written as straight pieces:
                            // a page of a PDF has curves of its own, but
                            // this tree writes the curve it was given.
                            let from = here;
                            for step in 1..=FLAT {
                                let t = step as f64 / FLAT as f64;
                                let point = cubic_at(from, *c1, *c2, *to, t);
                                points.push(self.at(point.x, point.y));
                            }
                            here = *to;
                        }
                    }
                }
                points
            })
            .collect()
    }
}

impl Canvas for PdfCanvas<'_> {
    /// Draw a rectangle.
    fn rect(&mut self, rect: Rect, fill: Fill, _blend: BlendMode) {
        let Some(colour) = colour_of(fill.colour()) else { return };
        let [x, y] = self.at(rect.x, rect.y + rect.h);
        self.page.fill_rect(x, y, rect.w as f32, rect.h as f32, colour);
    }

    /// Draw a line of text: not into a page of a PDF by this tree.
    fn text(&mut self, _at: Point, _text: &str, _colour: Colour, _size: f64) {}

    /// Draw a **picture**: not into a page of a PDF by this tree.
    fn picture(&mut self, _at: Rect, _picture: &craftkit_sdk::picture::Picture) {}

    /// Draw a path: filled, and stroked on its outline.
    fn path(&mut self, path: &Path, fill: Fill, _blend: BlendMode, stroke: Option<Stroke>) {
        let contours = self.contours(path);
        let fill = colour_of(fill.colour());
        let stroke = stroke.and_then(|stroke| {
            let colour = colour_of(stroke.colour)?;
            if stroke.width <= 0.0 {
                return None;
            }
            Some((colour, stroke.width as f32))
        });
        if fill.is_none() && stroke.is_none() {
            return;
        }
        self.page.path(&contours, fill, stroke, path.rule == FillRule::EvenOdd);
    }
}

/// The **drawing** of the document: the nodes the export draws.
fn drawn(document: &craftkit_sdk::Document) -> Vec<u64> {
    document.walk().filter(|node| KINDS.contains(&node.kind.as_str())).map(|node| node.id).collect()
}

/// The **file** of the drawing: the PDF of the document's paths.
///
/// The **bytes**, the **page** and how many paths were drawn.
pub fn the_pdf(session: &Session) -> Result<(Vec<u8>, Rect, usize), EngineError> {
    let document = session.document();
    let nodes = drawn(document);
    if nodes.is_empty() {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the document holds no path to write".to_string(),
        });
    }
    // The **box** of the drawing: everything the paths draw.
    let mut bounds = BoundsCanvas::default();
    for id in &nodes {
        let Some(node) = document.node(*id) else { continue };
        let Some(kind) = session.kinds().get(&node.kind) else { continue };
        (kind.paint)(node, document, &mut bounds);
    }
    let Some(box_) = bounds.box_() else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the paths of the document have no box".to_string(),
        });
    };
    let width = box_.w;
    let height = box_.h;
    if !width.is_finite() || !height.is_finite() {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the drawing has no size to write".to_string(),
        });
    }
    // A page is at least **a point** wide and tall: a drawing of one
    // straight line has a page to be on.
    let width = width.max(1.0) as f32;
    let height = height.max(1.0) as f32;
    // The **file**: a page, the drawing on it, and the bytes.
    let mut pdf = PdfDoc::new();
    pdf.add_page(width, height);
    {
        let Some(page) = pdf.page_mut(0) else {
            return Err(EngineError::Failed {
                id: COMMAND.to_string(),
                message: "the page was not made".to_string(),
            });
        };
        let mut canvas = PdfCanvas { page, left: box_.x, top: box_.y + box_.h };
        for id in &nodes {
            let Some(node) = document.node(*id) else { continue };
            let Some(kind) = session.kinds().get(&node.kind) else { continue };
            (kind.paint)(node, document, &mut canvas);
        }
    }
    Ok((pdf.finish(), box_, nodes.len()))
}

commands! {
    /// **Write** a drawing as a **PDF file**.
    ///
    /// The **page** is the box of the drawing, and a point of the world
    /// is a point of the page. The paths draw themselves: the export is
    /// a canvas and not a second rule for what a drawing looks like.
    ///
    /// A gradient is written as the **colour at its middle**, and a
    /// drawing with **no path** is refused.
    vector.export.pdf {
        area: "vector",
        layer: "vector",
        icon: "file",
        params: {
            /// The file to write.
            path: Text,
        },
        run: {
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: "a file has a path".to_string(),
                });
            }
            let (bytes, page, count) = the_pdf(session)?;
            std::fs::write(&path, &bytes).map_err(|error| EngineError::Failed {
                id: COMMAND.to_string(),
                message: format!("the file cannot be written to `{path}`: {error}"),
            })?;
            Ok(Outcome::changed(format!("`{path}` was written with {count} path(s)")).with_data(json!({
                "path": path,
                "count": count,
                "page": { "x": page.x, "y": page.y, "width": page.w, "height": page.h },
                "bytes": bytes.len(),
            })))
        }
    }
}
