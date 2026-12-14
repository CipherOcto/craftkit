//! The **trace** of a picture: the picture read, and paths made of it.
//!
//! A picture is pixels, and pixels are not a shape. A **trace** turns a
//! picture into paths: the ink is traced along the **edges of the
//! pixels**, and the edges are chained into contours.
//!
//! # The picture is read, and read under a limit
//!
//! The trace reads the picture's **file** itself, and it reads it under
//! a limit **of its own** — a small one. That is the whole difference
//! between this and asking the picture's owner to draw it: a decoder's
//! own limit is a limit on one call, and a picture of a hundred million
//! pixels costs gigabytes before anybody knows it is too big.
//!
//! So the trace refuses a picture that is bigger than it will trace —
//! and it refuses it **before** the pixels are read, not after.
//!
//! # The ink
//!
//! A pixel is **ink** when it is dark enough and it is not nothing: the
//! **threshold** says how dark, and the tree's own is half of the
//! range. A pixel that is transparent is not ink whatever its colour.
//!
//! # The rules
//!
//! - A node with **no picture file** is refused: there is nothing to
//!   trace.
//! - A picture that is **too big** is refused, and so is a picture in a
//!   format the tree cannot read.
//! - A picture with **no ink** is refused: a trace of nothing is
//!   nothing.
//! - The **threshold** is from **0 to 255**, and a threshold outside
//!   that is refused.
//! - The trace is **one path** with **all** the contours in it, and the
//!   rule is **even-odd**: a contour inside another one is a hole, the
//!   way it was in the picture.
//!
//! # What the port found
//!
//! - **The upstream traces a placed picture** and it has many options:
//!   the colours, the number of paths, the detail, the smoothing, the
//!   layers, the fill and the stroke of the result. Here the trace is
//!   **one path**, with one colour and the tree's own detail.
//! - **The upstream smooths** the curves it finds and it fits them to
//!   the picture's detail. Here the trace follows the **edges of the
//!   pixels**: the shape is exact and it is not smooth.
//!
//! # What it does not do
//!
//! - **There is no smoothing and no curve fitting**: the trace is the
//!   pixels' edges.
//! - **There is one path**: the trace does not choose how many paths
//!   the picture is worth.
//! - **The colours of the picture are not traced**: the trace is one
//!   colour.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{
    EngineError, FillRule, NodeRef, Number, Outcome, Path, Point, Rect, Segment, SubPath, Text,
};

use craftkit_sdk::picture::Picture;

use crate::geom;

/// The most **pixels** a picture may have to be traced: 256 by 256.
///
/// The trace's memory follows the picture: the ink is a byte a pixel,
/// the edges of the ink are four a pixel, and the path holds them
/// again. So the trace says how big a picture may be, and it says so
/// **before** the picture is read.
const MAX_TRACE_PIXELS: u64 = 256 * 256;

/// The most **bytes** the picture's own rows may take when they are
/// read: four a pixel and a byte a row, and twice over for a picture
/// of sixteen bits a sample.
///
/// This is the **reader's** limit: it is what stops a file that claims
/// to be a picture of a hundred million pixels from being read at all.
const MAX_TRACE_BYTES: u64 = 1024 * 1024;

/// The most **bytes** a picture's file may take.
///
/// A file that is longer than the picture it holds is a file with
/// something else in it, and the trace has no use for it.
const MAX_TRACE_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The most bytes a **JPEG decoder** may hold at once: the samples it
/// makes and its own working buffers together.
const MAX_TRACE_JPEG_BYTES: u64 = 16 * 1024 * 1024;

/// The **ways** an edge may go: right, down, left and up.
///
/// The direction is two bits, and an edge is four bytes: a corner and a
/// way. That is a quarter of what the corners alone would take.
const RIGHT: u32 = 0;
const DOWN: u32 = 1;
const LEFT: u32 = 2;
const UP: u32 = 3;

/// The **ink** of a picture: the pixels that are dark enough to be
/// traced.
///
/// A pixel that is **nothing** — transparent — is not ink whatever its
/// colour says.
fn ink_of(picture: &Picture, threshold: u8) -> Vec<bool> {
    let mut ink = Vec::with_capacity(picture.pixels_count() as usize);
    for y in 0..picture.height {
        for x in 0..picture.width {
            let Some([red, green, blue, alpha]) = picture.pixel(x, y) else {
                ink.push(false);
                continue;
            };
            let dark = (299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue)) / 1000;
            ink.push(alpha >= 128 && dark < u32::from(threshold));
        }
    }
    ink
}

/// The **contours** of the ink: the boundaries of the inked pixels.
///
/// Every inked pixel whose neighbour is not inked gives an **edge**, and
/// the edges are chained into contours. The chains are exact: they
/// follow the pixels' corners.
fn contours_of(ink: &[bool], width: usize, height: usize) -> Vec<Vec<(i32, i32)>> {
    let at = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 {
            return false;
        }
        let (x, y) = (x as usize, y as usize);
        if x >= width || y >= height {
            return false;
        }
        ink[y * width + x]
    };
    // The corners of the pixels are numbered on the grid: a corner is a
    // row and a column, and the row is the width plus one.
    let corner = |x: i32, y: i32| -> u32 { (y as u32) * (width as u32 + 1) + x as u32 };
    // The **edges**: a corner and the way the edge goes.
    let mut edges: Vec<u32> = Vec::new();
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            if !at(x, y) {
                continue;
            }
            if !at(x, y - 1) {
                edges.push(corner(x, y) << 2 | RIGHT);
            }
            if !at(x + 1, y) {
                edges.push(corner(x + 1, y) << 2 | DOWN);
            }
            if !at(x, y + 1) {
                edges.push(corner(x + 1, y + 1) << 2 | LEFT);
            }
            if !at(x - 1, y) {
                edges.push(corner(x, y + 1) << 2 | UP);
            }
        }
    }
    // The edge that **starts** at each corner. A corner has one edge
    // and, where two pixels touch at a corner, sometimes two: the
    // second is kept beside the first.
    let mut starts = vec![0u32; (width + 1) * (height + 1)];
    let mut second: Vec<(u32, u32)> = Vec::new();
    for (index, edge) in edges.iter().enumerate() {
        let at = edge >> 2;
        if starts[at as usize] == 0 {
            starts[at as usize] = index as u32 + 1;
        } else {
            second.push((at, index as u32 + 1));
        }
    }
    // The **contours**: the edges chained.
    let mut used = vec![false; edges.len()];
    let mut contours: Vec<Vec<(i32, i32)>> = Vec::new();
    for start in 0..edges.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let first = edges[start] >> 2;
        let mut corner = first;
        let mut contour = vec![corner_of(corner, width)];
        let mut edge = start;
        loop {
            let next = next_corner(corner, edges[edge] & 3, width);
            corner = next;
            contour.push(corner_of(corner, width));
            if corner == first {
                break;
            }
            let Some(next) = edge_at(&starts, &second, &used, corner) else { break };
            used[next] = true;
            edge = next;
        }
        contours.push(contour);
    }
    contours
}

/// The **corner** a number names, as a point of the picture's grid.
fn corner_of(corner: u32, width: usize) -> (i32, i32) {
    let at = corner as usize;
    ((at % (width + 1)) as i32, (at / (width + 1)) as i32)
}

/// The corner an edge **ends** at.
fn next_corner(corner: u32, direction: u32, width: usize) -> u32 {
    match direction {
        RIGHT => corner + 1,
        DOWN => corner + width as u32 + 1,
        LEFT => corner - 1,
        _ => corner - width as u32 - 1,
    }
}

/// The edge that starts at a corner and has not been used.
fn edge_at(starts: &[u32], second: &[(u32, u32)], used: &[bool], corner: u32) -> Option<usize> {
    let first = starts[corner as usize];
    if first != 0 {
        let index = (first - 1) as usize;
        if !used[index] {
            return Some(index);
        }
    }
    second
        .iter()
        .find(|(at, edge)| *at == corner && !used[(*edge - 1) as usize])
        .map(|(_, edge)| (*edge - 1) as usize)
}

/// A **polygon** of points, closed.
fn polygon(points: &[Point]) -> SubPath {
    let Some(first) = points.first() else {
        return SubPath { start: Point::new(0.0, 0.0), segments: Vec::new(), closed: true };
    };
    let mut segments = Vec::with_capacity(points.len());
    for point in points.iter().skip(1) {
        segments.push(Segment::Line { to: *point });
    }
    segments.push(Segment::Line { to: *first });
    SubPath { start: *first, segments, closed: true }
}

/// A **corner** of the picture, as a point of the world.
///
/// The picture's rows run **down** and the world's runs up, so the
/// picture's first row is the top of the place the picture is in.
fn corner_at(corner: (i32, i32), at: &Rect, width: u32, height: u32) -> Point {
    let across = at.x + f64::from(corner.0) * at.w / f64::from(width);
    let down = at.y + at.h - f64::from(corner.1) * at.h / f64::from(height);
    Point::new(across, down)
}

/// The **picture** of a node: its file, read under the trace's own
/// limits.
///
/// The node's **stream** is the file, and the file's own bytes say what
/// format it is: the trace does not ask the picture's owner, and it
/// does not read a picture under a limit it did not choose.
fn the_picture(node: &craftkit_sdk::Node, id: &str) -> Result<Picture, EngineError> {
    let Some(path) = node.stream.clone() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{}` has no picture file", node.id),
        });
    };
    let bytes = craftkit_sdk::files::read_bounded(std::path::Path::new(&path), MAX_TRACE_FILE_BYTES)
        .map_err(|message| EngineError::Failed {
            id: id.to_string(),
            message: format!("the picture cannot be read: {message}"),
        })?;
    let picture = if craftkit_image::is_png(&bytes) {
        let limits = craftkit_png::Limits { max_output: MAX_TRACE_BYTES as usize };
        let picture = craftkit_png::read(&bytes, &limits).map_err(|error| EngineError::Failed {
            id: id.to_string(),
            message: format!("the picture cannot be read: {error}"),
        })?;
        Picture::from_samples(picture.width, picture.height, picture.channels, picture.samples)
    } else if craftkit_image::is_jpeg(&bytes) {
        let mut limits = craftkit_jpeg::Limits::default();
        limits.max_pixels = MAX_TRACE_PIXELS;
        limits.max_alloc = MAX_TRACE_JPEG_BYTES;
        let decoded = craftkit_jpeg::decode(&bytes, &limits, None).map_err(|error| EngineError::Failed {
            id: id.to_string(),
            message: format!("the picture cannot be read: {error}"),
        })?;
        // A JPEG may be eight or twelve bits a sample, and a canvas
        // wants eight.
        let samples = match decoded.samples {
            craftkit_jpeg::Samples::U8(samples) => samples,
            craftkit_jpeg::Samples::U16(samples) => {
                samples.into_iter().map(|sample| (sample >> 8) as u8).collect()
            }
        };
        Picture::from_samples(decoded.width, decoded.height, decoded.components, samples)
    } else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the picture is not a PNG or a JPEG, and the trace reads those two".to_string(),
        });
    };
    // The picture's own **size** is the bound, and it is checked before
    // anything is worked out from it.
    if picture.pixels_count() > MAX_TRACE_PIXELS {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "the picture holds {} pixels, and the trace reads at most {MAX_TRACE_PIXELS}",
                picture.pixels_count()
            ),
        });
    }
    Ok(picture)
}

commands! {
    /// **Trace** a picture into a path.
    ///
    /// The picture is **read**: its file is read under the trace's own
    /// limit, and the ink is traced along the **edges of the pixels**.
    /// The result is **one path** with every contour in it, and a
    /// contour inside another one is a hole.
    ///
    /// The **threshold** says how dark a pixel must be to be ink, and
    /// the tree's own is half of the range. A picture with **no ink** is
    /// refused, and so is a picture that is **too big** to trace.
    vector.trace.image {
        area: "vector",
        layer: "vector",
        icon: "trace",
        mutates,
        undoable,
        menu: ("Path", "Trace"),
        params: {
            /// The picture that is traced: any node with a picture file.
            picture: NodeRef,
            /// How dark a pixel must be to be ink: from 0 to 255. The
            /// tree's own is 128.
            threshold: Option<Number>,
            /// The colour of the trace, as `#rrggbb`.
            colour: Option<Text>,
            /// What to call the traced path.
            name: Option<Text>,
        },
        run: {
            let id = "vector.trace.image".to_string();
            let threshold = match self.threshold {
                Some(threshold) => {
                    let value = threshold.0;
                    if !value.is_finite() || !(0.0..=255.0).contains(&value) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the threshold is from 0 to 255, not {value}"),
                        });
                    }
                    value.round() as u8
                }
                None => 128,
            };
            // The **picture**: the node's file, read under the trace's
            // own limit.
            let document = session.document();
            let Some(node) = document.node(self.picture.0) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}`", self.picture.0),
                });
            };
            let Some(at) = node.rect else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the picture `{}` has no place, and a trace needs one", self.picture.0),
                });
            };
            let picture = the_picture(node, &id)?;
            // The **ink**, and the **contours** of it.
            let ink = ink_of(&picture, threshold);
            let contours = contours_of(&ink, picture.width as usize, picture.height as usize);
            if contours.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the picture has nothing to trace".to_string(),
                });
            }
            // The **path**: every contour, in the picture's place.
            let mut path = Path { subpaths: Vec::new(), rule: FillRule::EvenOdd };
            for contour in &contours {
                let points: Vec<Point> = contour
                    .iter()
                    .map(|corner| corner_at(*corner, &at, picture.width, picture.height))
                    .collect();
                path.subpaths.push(polygon(&points));
            }
            let area = geom::area(&path);
            let name = match &self.name {
                Some(name) => name.0.clone(),
                None => format!("trace {}", self.picture.0),
            };
            let node = crate::add_path(session, name, path, self.colour.as_ref())?;
            Ok(Outcome::changed(format!("the picture `{}` is traced", self.picture.0)).with_data(json!({
                "id": node,
                "picture": self.picture.0,
                "contours": contours.len(),
                "threshold": threshold,
                "area": area,
            })))
        }
    }
}
