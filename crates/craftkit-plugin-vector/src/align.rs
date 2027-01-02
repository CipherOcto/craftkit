//! The **align** of objects to one another.
//!
//! The objects of a selection are lined up: their edges, or their
//! centres, are put on one line.
//!
//! # The two lines
//!
//! The objects are lined up on **the key object's** line, and the key
//! object is the **first** of the selection — the one that stays put.
//! And they may be lined up on **the selection's** own line instead:
//! the common box of the whole set, which is the line every one of them
//! shares the edge of.
//!
//! And the tree has no **artboard**: the upstream may align to one, and
//! the tree has no page to align to.
//!
//! # The rules
//!
//! - The alignment is one of **six**: `left`, `centre`, `right`,
//!   `top`, `middle` and `bottom`. Anything else is **refused by
//!   name**.
//! - There must be **two** paths at least: one path has nothing to be
//!   lined up with.
//! - The **key** must be one of the paths of the set.
//!
//! # What the port found
//!
//! - **The upstream aligns to the artboard, to the selection or to the
//!   key object**, and its *auto* chooses between them. Here the key
//!   object and the selection are the two lines, and there is no
//!   artboard.
//! - **The upstream's alignment is by the object's bounds**, and the
//!   bounds may be the **preview** bounds — which take the stroke in —
//!   or the **geometric** ones. Here the bounds are the geometry's own,
//!   and the centre may be the **area centre** of the path's enclosed
//!   area instead (the upstream's optical centre).
//! - **The upstream aligns the selected anchor points too**, when the
//!   selection is a direct one. Here the objects are the things that are
//!   lined up.
//!
//! # What it does not do
//!
//! - **There is no artboard to align to.**
//! - **There is no preview bounds**: the stroke is not in the box.
//! - **The points of a path are not lined up**: the path is.
//! - **The area centre is the centroid of the filled contours**: there is
//!   no union with strokes, brushes or effects, and a path with no
//!   enclosed area falls back to its bounds centre.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Point, Rect, Session, Text};

use crate::geom;

/// The **alignments** there are.
const ALIGNS: [&str; 6] = ["left", "centre", "right", "top", "middle", "bottom"];

/// The **lines** the objects may be lined up on.
const LINES: [&str; 2] = ["key", "selection"];

/// What a path's **centre** is: its bounds centre, or the centre of its
/// enclosed area.
const CENTRES: [&str; 2] = ["bounds", "area"];

/// The **paths** an alignment works on: the ones that are selected.
fn the_paths(session: &Session, id: &str) -> Result<Vec<u64>, EngineError> {
    let order: Vec<u64> = session.document().walk().map(|node| node.id).collect();
    let mut selected = session.selected_whole_ids();
    selected.sort_by_key(|id| order.iter().position(|other| other == id).unwrap_or(0));
    if selected.len() < 2 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "there is nothing to align: select two paths at least".to_string(),
        });
    }
    Ok(selected)
}

/// The **box** of a path, as it is placed.
fn box_of(session: &Session, id: u64) -> Result<Rect, EngineError> {
    let vector = crate::vector_of(session, id)?;
    Ok(geom::bounds(&vector.placed()))
}

/// The **box** that holds them all.
fn common_box(boxes: &[Rect]) -> Rect {
    let mut left = f64::INFINITY;
    let mut top = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    for box_ in boxes {
        left = left.min(box_.x);
        top = top.min(box_.y);
        right = right.max(box_.x + box_.w);
        bottom = bottom.max(box_.y + box_.h);
    }
    Rect { x: left, y: top, w: right - left, h: bottom - top }
}

/// The **centre** of a box.
fn box_centre(box_: &Rect) -> Point {
    Point::new(box_.x + box_.w / 2.0, box_.y + box_.h / 2.0)
}

/// The **centre of the enclosed area** of a path, with its area, or
/// `None` when the path encloses none.
///
/// Every contour is flattened and the signed area and its first moments
/// are summed: a hole winds the other way and subtracts, as it does in
/// the tree's own area. A path whose signed area cancels or is not finite
/// has no area centre.
fn area_centre_of(path: &craftkit_sdk::Path) -> Option<(Point, f64)> {
    let mut twice = 0.0;
    let mut mx = 0.0;
    let mut my = 0.0;
    for points in geom::polygons(path, 0.05) {
        if points.len() < 3 {
            continue;
        }
        let count = points.len();
        for at in 0..count {
            let a = points[at];
            let b = points[(at + 1) % count];
            let cross = a.x * b.y - b.x * a.y;
            twice += cross;
            mx += (a.x + b.x) * cross;
            my += (a.y + b.y) * cross;
        }
    }
    if twice == 0.0 || !twice.is_finite() {
        return None;
    }
    let zero = (mx / (3.0 * twice), my / (3.0 * twice));
    if !zero.0.is_finite() || !zero.1.is_finite() {
        return None;
    }
    Some((Point::new(zero.0, zero.1), twice.abs() / 2.0))
}

/// The **centre** of a path by area, or its bounds centre when it encloses
/// no area, with the weight it has when a selection is weighed.
fn centre_of(session: &Session, id: u64, box_: &Rect) -> Result<(Point, f64, bool), EngineError> {
    let vector = crate::vector_of(session, id)?;
    match area_centre_of(&vector.placed()) {
        Some((centre, area)) => Ok((centre, area, true)),
        None => {
            let weight = (box_.w * box_.h).max(0.0);
            Ok((box_centre(box_), if weight.is_finite() { weight } else { 0.0 }, false))
        }
    }
}

/// How far a box must move to be on another's line.
fn delta_of(align: &str, from: &Rect, to: &Rect) -> (f64, f64) {
    match align {
        "left" => (to.x - from.x, 0.0),
        "centre" => ((to.x + to.w / 2.0) - (from.x + from.w / 2.0), 0.0),
        "right" => ((to.x + to.w) - (from.x + from.w), 0.0),
        "top" => (0.0, to.y - from.y),
        "middle" => (0.0, (to.y + to.h / 2.0) - (from.y + from.h / 2.0)),
        _ => (0.0, (to.y + to.h) - (from.y + from.h)),
    }
}

commands! {
    /// **Align** the objects to one another.
    ///
    /// The **alignment** is one of six: `left`, `centre`, `right`,
    /// `top`, `middle` and `bottom`. Anything else is **refused by
    /// name**.
    ///
    /// The **line** is the **key object's** — the one that stays put,
    /// and it is the first of the selection — or the **selection's** own
    /// common box. The tree has no artboard to align to.
    ///
    /// The **centre** of a path is its bounds centre by default, or the
    /// centre of its **enclosed area** when `by` is `area`: an object
    /// with no enclosed area falls back to its bounds centre, and on the
    /// selection line the centres are weighed by area when any object
    /// has an area centre.
    ///
    /// The objects that move are **moved**, and the key object is not.
    vector.align.objects {
        area: "vector",
        layer: "vector",
        icon: "align",
        mutates,
        undoable,
        menu: ("Arrange", "Align"),
        params: {
            /// The alignment: `left`, `centre`, `right`, `top`, `middle`
            /// or `bottom`.
            align: Text,
            /// The line: `key` — the key object — or `selection`, the
            /// common box of the whole set.
            line: Option<Text>,
            /// The key object: the one that stays put. The first of the
            /// selection when it is not named.
            key: Option<NodeRef>,
            /// What a path's centre is: `bounds` (the default) or `area`,
            /// the centre of its enclosed area. `area` is only used when
            /// aligning `centre` or `middle`.
            by: Option<Text>,
        },
        run: {
            let id = "vector.align.objects".to_string();
            let align = self.align.0.trim().to_ascii_lowercase();
            if !ALIGNS.contains(&align.as_str()) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "`{align}` is not an alignment: the alignments are {}",
                        ALIGNS.join(", ")
                    ),
                });
            }
            let line = match &self.line {
                Some(line) => {
                    let line = line.0.trim().to_ascii_lowercase();
                    if !LINES.contains(&line.as_str()) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("`{line}` is not a line: the lines are {}", LINES.join(", ")),
                        });
                    }
                    line
                }
                None => "key".to_string(),
            };
            let by = match &self.by {
                Some(by) => {
                    let by = by.0.trim().to_ascii_lowercase();
                    if !CENTRES.contains(&by.as_str()) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{by}` is not a centre: the centres are {}",
                                CENTRES.join(", ")
                            ),
                        });
                    }
                    by
                }
                None => "bounds".to_string(),
            };
            let central = align == "centre" || align == "middle";
            if by == "area" && !central {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the `area` centre is only used when aligning `centre` or `middle`"
                        .to_string(),
                });
            }
            let paths = the_paths(session, &id)?;
            // The **key**: the one that stays put.
            let key = match &self.key {
                Some(key) => {
                    if !paths.contains(&key.0) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the key `{}` is not one of the paths", key.0),
                        });
                    }
                    key.0
                }
                None => paths[0],
            };
            let boxes: Vec<Rect> = paths.iter().map(|path| box_of(session, *path)).collect::<Result<Vec<Rect>, EngineError>>()?;
            let common = common_box(&boxes);
            let key_at = paths.iter().position(|path| *path == key).unwrap_or(0);
            let target_box = match line.as_str() {
                "selection" => common,
                _ => boxes[key_at],
            };
            // The centres the alignments use: the boxes' centres, or the
            // enclosed areas' centres and their weights.
            let mut centres: Vec<Point> = boxes.iter().map(box_centre).collect();
            let mut target_point = box_centre(&target_box);
            if by == "area" {
                let measured: Vec<(Point, f64, bool)> = paths
                    .iter()
                    .zip(&boxes)
                    .map(|(path, box_)| centre_of(session, *path, box_))
                    .collect::<Result<Vec<(Point, f64, bool)>, EngineError>>()?;
                centres = measured.iter().map(|(centre, _, _)| *centre).collect();
                target_point = match line.as_str() {
                    "selection" => {
                        let any_area = measured.iter().any(|(_, _, has_area)| *has_area);
                        let total: f64 = measured.iter().map(|(_, weight, _)| *weight).sum();
                        if any_area && total > 0.0 && total.is_finite() {
                            let x = measured.iter().map(|(centre, weight, _)| centre.x * weight).sum::<f64>()
                                / total;
                            let y = measured.iter().map(|(centre, weight, _)| centre.y * weight).sum::<f64>()
                                / total;
                            Point::new(x, y)
                        } else {
                            box_centre(&common)
                        }
                    }
                    _ => centres[key_at],
                };
            }
            // The objects that move are moved, and the key is not.
            let mut moved: Vec<u64> = Vec::new();
            for (at, path) in paths.iter().enumerate() {
                if *path == key {
                    continue;
                }
                let (dx, dy) = if by == "area" {
                    match align.as_str() {
                        "centre" => (target_point.x - centres[at].x, 0.0),
                        _ => (0.0, target_point.y - centres[at].y),
                    }
                } else {
                    delta_of(&align, &boxes[at], &target_box)
                };
                if dx == 0.0 && dy == 0.0 {
                    continue;
                }
                let mut vector = crate::vector_of(session, *path)?;
                vector.transform = vector.transform.then(&geom::Matrix::translate(dx, dy));
                crate::write_back(session, *path, &vector)?;
                moved.push(*path);
            }
            let count = moved.len();
            Ok(Outcome::changed(format!("{count} path(s) are aligned on the {align}"))
                .with_data(json!({ "align": align, "line": line, "key": key, "moved": moved })))

        }
    }
}
