//! The **PDF** a drawing is written as.
//!
//! This is the battery's own export door: the drawing is written as a
//! PDF file, and the entities draw themselves — the export is a
//! **canvas** that the kit paints on, and not a second rule for what
//! a drawing looks like.
//!
//! # The rules
//!
//! - **The entities draw themselves.** The export asks each kind to
//!   paint itself, and the kit's seam is the same seam every other
//!   front end uses.
//! - **The drawing is fitted to the page.** The page is A4 and the
//!   drawing is scaled to fit it, with a margin, and the scale is
//!   **derived**: it is worked out from the extents of the drawing.
//! - **What cannot be drawn is said.** A picture is not written into
//!   a page of a PDF by this tree, and the answer says what it left
//!   out.
//! - **A file is written where the caller says**, and a path that is
//!   not a path is refused.

use craftkit_derive::commands;

use craftkit_pdf_writer::{Font, Page, PdfDoc};
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{
    BlendMode, Canvas, Colour, EngineError, Fill, FillRule, NodeRef, Outcome, Point, Rect, Stroke, Text,
};

/// The width of the page, in points: **A4**, across.
const PAGE_WIDTH: f32 = 595.28;

/// The height of the page, in points: **A4**, down.
const PAGE_HEIGHT: f32 = 841.89;

/// The margin around the drawing, in points.
const MARGIN: f64 = 36.0;

/// How many straight pieces a curve is written as.
const FLAT: usize = 16;

/// The **colour** of a fill, as the PDF wants it.
///
/// A colour that is transparent is nothing to draw, and it is
/// nothing.
fn colour_of(colour: Colour) -> Option<[u8; 3]> {
    if colour.0[3] <= 0.0 {
        return None;
    }
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some([channel(colour.0[0]), channel(colour.0[1]), channel(colour.0[2])])
}

/// The **colour** a fill is, and the PDF's own rules for a gradient
/// are not here: a gradient is written as the colour at its middle.
fn fill_colour(fill: &Fill) -> Option<[u8; 3]> {
    colour_of(fill.colour())
}

/// A **canvas** that writes into a page of a PDF.
///
/// The canvas is the kit's own seam, and this is one of its
/// backends: the entities paint themselves, and this is what they
/// paint on.
struct PdfCanvas<'a> {
    /// The page it writes into.
    page: &'a mut Page,
    /// The scale: the world's units to the page's points.
    scale: f64,
    /// The drawing's **left** edge, in the world's units.
    left: f64,
    /// The drawing's **top** edge, in the world's units.
    top: f64,
    /// The things the canvas could not draw.
    left_out: Vec<String>,
}

impl PdfCanvas<'_> {
    /// A point of the world's units, as a point of the page.
    ///
    /// The page's own y runs **down**, and the world's runs up, so the
    /// top of the drawing is the top of the page.
    fn at(&self, x: f64, y: f64) -> [f32; 2] {
        [(MARGIN + (x - self.left) * self.scale) as f32, (MARGIN + (self.top - y) * self.scale) as f32]
    }

    /// The **contours** of a path: each one, as points of the page.
    fn contours(&self, path: &craftkit_sdk::Path) -> Vec<Vec<[f32; 2]>> {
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

impl Canvas for PdfCanvas<'_> {
    /// Draw a rectangle.
    fn rect(&mut self, rect: Rect, fill: Fill, _blend: BlendMode) {
        let Some(colour) = fill_colour(&fill) else { return };
        let [x, y] = self.at(rect.x, rect.y + rect.h);
        self.page.fill_rect(x, y, (rect.w * self.scale) as f32, (rect.h * self.scale) as f32, colour);
    }

    /// Draw a line of text.
    fn text(&mut self, at: Point, text: &str, colour: Colour, size: f64) {
        let Some(colour) = colour_of(colour) else { return };
        let [x, y] = self.at(at.x, at.y);
        self.page.text(x, y, (size * self.scale) as f32, Font::Helvetica, colour, text);
    }

    /// Draw a **picture**: not into a page of a PDF by this tree.
    fn picture(&mut self, _at: Rect, _picture: &craftkit_sdk::picture::Picture) {
        self.left_out.push("a picture".to_string());
    }

    /// Draw a path: filled, and stroked on its outline.
    fn path(&mut self, path: &craftkit_sdk::Path, fill: Fill, _blend: BlendMode, stroke: Option<Stroke>) {
        let contours = self.contours(path);
        let fill = fill_colour(&fill);
        let stroke = stroke.and_then(|stroke| {
            let colour = colour_of(stroke.colour)?;
            if stroke.width <= 0.0 {
                return None;
            }
            Some((colour, (stroke.width * self.scale) as f32))
        });
        if fill.is_none() && stroke.is_none() {
            return;
        }
        self.page.path(&contours, fill, stroke, path.rule == FillRule::EvenOdd);
    }
}

commands! {
    /// **Write** a drawing as a **PDF file**.
    ///
    /// The drawing is written on a page of **A4**, scaled to fit it,
    /// and the entities draw themselves: the export is a canvas and
    /// not a second rule for what a drawing looks like.
    cad.export.pdf {
        area: "cad",
        layer: "cad",
        icon: "file",
        params: {
            /// Where to write the file.
            path: Text,
            /// The drawing to write.
            drawing: NodeRef,
        },
        run: {
            let id = "cad.export.pdf".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a file has a path".to_string(),
                });
            }
            let drawing_id = self.drawing.0;
            let document = session.document();
            let Some(drawing) = document.node(drawing_id) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no drawing `{drawing_id}`"),
                });
            };
            if drawing.kind != "cad.drawing" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{drawing_id}` is a `{}` and not a drawing", drawing.kind),
                });
            }
            // The **block** the entities come from: the model space, or
            // the first block of a drawing that has no model space.
            let blocks: Vec<&std::sync::Arc<craftkit_sdk::Node>> =
                drawing.children.iter().filter(|child| child.kind == "cad.block").collect();
            let model = blocks.iter().find(|block| block.name == "*Model_Space");
            let chosen = model.or_else(|| blocks.first());
            let entities: Vec<&std::sync::Arc<craftkit_sdk::Node>> =
                chosen.map(|block| block.children.iter().collect()).unwrap_or_default();
            // The **extents** of the drawing: they are derived, and the
            // scale is worked out from them.
            let mut lowest = (f64::INFINITY, f64::INFINITY);
            let mut highest = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for entity in &entities {
                let extents = crate::extents_of(entity);
                let (Some(min), Some(max)) = (
                    extents.get("min"),
                    extents.get("max"),
                ) else {
                    continue;
                };
                let (Some(x), Some(y)) = (
                    min.get("x").and_then(|x| x.as_f64()),
                    min.get("y").and_then(|y| y.as_f64()),
                ) else {
                    continue;
                };
                let (Some(right), Some(above)) = (
                    max.get("x").and_then(|x| x.as_f64()),
                    max.get("y").and_then(|y| y.as_f64()),
                ) else {
                    continue;
                };
                if !x.is_finite() || !y.is_finite() {
                    continue;
                }
                lowest.0 = lowest.0.min(x);
                lowest.1 = lowest.1.min(y);
                highest.0 = highest.0.max(right);
                highest.1 = highest.1.max(above);
            }
            let (left, top, scale) = if lowest.0.is_finite() && highest.0.is_finite() {
                let width = (highest.0 - lowest.0).max(f64::MIN_POSITIVE);
                let height = (highest.1 - lowest.1).max(f64::MIN_POSITIVE);
                let across = (PAGE_WIDTH as f64 - 2.0 * MARGIN) / width;
                let down = (PAGE_HEIGHT as f64 - 2.0 * MARGIN) / height;
                (lowest.0, highest.1, across.min(down))
            } else {
                (0.0, 0.0, 1.0)
            };
            // The **file**: a page, the entities drawn on it, and the
            // bytes.
            let mut pdf = PdfDoc::new();
            pdf.add_page(PAGE_WIDTH, PAGE_HEIGHT);
            let left_out: Vec<String>;
            {
                let Some(page) = pdf.page_mut(0) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the page was not made".to_string(),
                    });
                };
                let mut canvas = PdfCanvas { page, scale, left, top, left_out: Vec::new() };
                for entity in &entities {
                    let Some(kind) = session.kinds().get(&entity.kind) else { continue };
                    (kind.paint)(entity, document, &mut canvas);
                }
                left_out = canvas.left_out.clone();
            }
            let bytes = pdf.finish();
            std::fs::write(&path, &bytes).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the file cannot be written to `{path}`: {error}"),
            })?;
            Ok(Outcome::new(format!("wrote {path}")).with_data(json!({
                "path": path,
                "page": { "width": PAGE_WIDTH, "height": PAGE_HEIGHT },
                "entities": entities.len(),
                "scale": scale,
                "left_out": left_out,
                "bytes": bytes.len(),
            })))

        }
    }
}
