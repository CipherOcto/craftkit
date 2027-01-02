//! **Push Together**: slide paths along an axis until their outlines touch.
//!
//! Every selected path is reduced to its two **silhouettes** along the
//! axis: the farthest point of its outline at every position across the
//! axis, seen from either end. Two paths touch where the far silhouette
//! of one meets the near silhouette of the other, so slanted and curved
//! sides meet properly and the bounding boxes may overlap.
//!
//! # The rules
//!
//! - There must be **two** paths with an outline at least.
//! - The **axis** is `horizontal` or `vertical`, and anything else is
//!   refused by name. The default is `horizontal`.
//! - The **spacing** is added where the outlines touch; a negative value
//!   lets them overlap by that much. The default is zero.
//! - The **key** path stays where it is and the others come to it from
//!   both sides; without one, or when the key has no outline, the first
//!   path with an outline stays put. A key that is not one of the
//!   selected paths is refused by name.
//! - The paths are placed in the order their outlines **start** along
//!   the axis. One that leans over another in its way stops just after
//!   the other's start, so paths in each other's way keep their order.
//! - A path that meets none of the placed paths stays where it is.
//!
//! # What the port found
//!
//! - **The upstream reduces each object to filled and stroked outlines
//!   in preview bounds.** Here the outline is the path as it is drawn,
//!   with its modifiers and transform, and the stroke is not in it: the
//!   tree has no preview bounds.
//! - **The upstream follows groups, symbols, text, images, clip groups
//!   and live objects.** Here the selection is paths; a selected node
//!   that is not a path is refused.
//! - **The upstream limits the work per object and per command**, and
//!   warns when it falls back to a bounding box. Here the segment count
//!   is bounded by the tree's own flattening, and a non-finite coordinate
//!   is refused rather than boxed.
//! - **The upstream snaps pixel-aligned objects to the pixel grid after
//!   the move.** The tree has no pixel grid.
//!
//! # What it does not do
//!
//! - **The stroke is not measured**: only the path's geometry is.
//! - **There is no preview or geometric bounds choice.**
//! - **There is no pattern transform switch**: moving a path is a
//!   translation, and the pattern travels with it.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Point, Session, Text};

use crate::geom;

/// How little of the shared span across the axis still counts as touching.
const SLIVER: f64 = 1e-6;
/// Half the thickness given to an open line that runs along the axis,
/// and the minimum gap between starts when a move would otherwise change
/// their order.
const LINE: f64 = 1e-3;

/// The **axes** there are.
const AXES: [&str; 2] = ["horizontal", "vertical"];

/// A straight piece of a silhouette: the part from `lo` to `hi` across
/// the axis of the line through two points, each given as (position
/// across the axis, position along it).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    lo: f64,
    hi: f64,
    line: [(f64, f64); 2],
}

impl Piece {
    /// The piece between two points, or `None` when the line runs along
    /// the axis.
    fn new(a: (f64, f64), b: (f64, f64)) -> Option<Self> {
        let line = if a.0 <= b.0 { [a, b] } else { [b, a] };
        (line[0].0 < line[1].0).then_some(Self { lo: line[0].0, hi: line[1].0, line })
    }

    /// The position along the axis at `v` across it.
    fn at(&self, v: f64) -> f64 {
        let [(v0, u0), (v1, u1)] = self.line;
        (u0 + (u1 - u0) * ((v - v0) / (v1 - v0))).clamp(u0.min(u1), u0.max(u1))
    }

    /// The same piece seen from the other end of the axis.
    fn flipped(self) -> Self {
        Self { line: self.line.map(|(v, u)| (v, -u)), ..self }
    }
}

/// Adds the part of `p` from `lo` to `hi` to the silhouette `out`,
/// joined to the last piece when it continues the same line.
fn push(out: &mut Vec<Piece>, p: &Piece, lo: f64, hi: f64) {
    if lo >= hi {
        return;
    }
    match out.last_mut() {
        Some(last) if last.hi == lo && last.line == p.line => last.hi = hi,
        _ => out.push(Piece { lo, hi, ..*p }),
    }
}

/// The farther of two silhouettes at each position across the axis.
fn farther(a: &[Piece], b: &[Piece]) -> Vec<Piece> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j, mut from) = (0, 0, f64::NEG_INFINITY);
    loop {
        let (p, q) = match (a.get(i), b.get(j)) {
            (Some(p), Some(q)) => (p, q),
            (Some(p), None) | (None, Some(p)) => {
                push(&mut out, p, p.lo.max(from), p.hi);
                (i, j) = (i + 1, j + 1);
                continue;
            }
            (None, None) => return out,
        };
        let (p_lo, q_lo) = (p.lo.max(from), q.lo.max(from));
        if p_lo < q_lo {
            let end = p.hi.min(q_lo);
            push(&mut out, p, p_lo, end);
            from = end;
        } else if q_lo < p_lo {
            let end = q.hi.min(p_lo);
            push(&mut out, q, q_lo, end);
            from = end;
        } else {
            let end = p.hi.min(q.hi);
            let (start_gap, end_gap) = (p.at(p_lo) - q.at(p_lo), p.at(end) - q.at(end));
            if start_gap >= 0.0 && end_gap >= 0.0 {
                push(&mut out, p, p_lo, end);
            } else if start_gap <= 0.0 && end_gap <= 0.0 {
                push(&mut out, q, p_lo, end);
            } else {
                let cross = (p_lo + (end - p_lo) * (start_gap / (start_gap - end_gap))).clamp(p_lo, end);
                let (first, second) = if start_gap > 0.0 { (p, q) } else { (q, p) };
                push(&mut out, first, p_lo, cross);
                push(&mut out, second, cross, end);
            }
            from = end;
        }
        i += usize::from(p.hi <= from);
        j += usize::from(q.hi <= from);
    }
}

/// The silhouette of `pieces`: the farthest of them at each position
/// across the axis.
fn silhouette(pieces: &[Piece]) -> Vec<Piece> {
    if pieces.len() < 2 {
        return pieces.to_vec();
    }
    let (a, b) = pieces.split_at(pieces.len() / 2);
    let (a, b) = (silhouette(a), silhouette(b));
    farther(&a, &b)
}

/// The outline of one path along the axis: its span across the axis, its
/// far silhouette, and its near silhouette with the positions along the
/// axis negated.
#[derive(Clone, Debug)]
struct Outline {
    lo: f64,
    hi: f64,
    near_edge: f64,
    far_edge: f64,
    near: Vec<Piece>,
    far: Vec<Piece>,
}

impl Outline {
    /// The outline `pieces` make. `None` without any.
    fn new(pieces: Vec<Piece>) -> Option<Self> {
        let first = pieces.first()?;
        let ends = |p: &Piece| [p.line[0].1, p.line[1].1];
        let [a, b] = ends(first);
        let (mut lo, mut hi, mut near_edge, mut far_edge) = (first.lo, first.hi, a.min(b), a.max(b));
        for p in &pieces {
            (lo, hi) = (lo.min(p.lo), hi.max(p.hi));
            for u in ends(p) {
                (near_edge, far_edge) = (near_edge.min(u), far_edge.max(u));
            }
        }
        let far = silhouette(&pieces);
        let flipped: Vec<Piece> = pieces.into_iter().map(Piece::flipped).collect();
        let near = silhouette(&flipped);
        Some(Self { lo, hi, near_edge, far_edge, near, far })
    }

    /// Where the outline starts along the axis.
    fn start(&self) -> f64 {
        self.near_edge
    }

    /// How far `next` moves along the axis until its near side touches
    /// the far side of this outline. `None` when the two share no span
    /// across the axis, so that they never touch.
    fn contact(&self, next: &Self) -> Option<f64> {
        let (lo, hi) = (self.lo.max(next.lo), self.hi.min(next.hi));
        // Only the pieces in the shared span can meet.
        let shared =
            |side: &[Piece]| side.partition_point(|p| p.hi <= lo)..side.partition_point(|p| p.lo < hi);
        let far = self.far.get(shared(&self.far)).unwrap_or_default();
        let near = next.near.get(shared(&next.near)).unwrap_or_default();
        let (mut i, mut j) = (0, 0);
        let mut best: Option<f64> = None;
        // A stretch of shared positions without a break: its start, its end and its contact.
        let mut run: Option<(f64, f64, f64)> = None;
        let close = |best: Option<f64>, run: Option<(f64, f64, f64)>| match run {
            Some((lo, hi, u)) if hi - lo > SLIVER => Some(best.map_or(u, |b| b.max(u))),
            _ => best,
        };
        while let (Some(p), Some(q)) = (far.get(i), near.get(j)) {
            let (lo, hi) = (p.lo.max(q.lo), p.hi.min(q.hi));
            if lo < hi {
                let u = (p.at(lo) + q.at(lo)).max(p.at(hi) + q.at(hi));
                run = match run {
                    Some((start, end, most)) if end == lo => Some((start, hi, most.max(u))),
                    _ => {
                        best = close(best, run);
                        Some((lo, hi, u))
                    }
                };
            }
            i += usize::from(p.hi <= q.hi);
            j += usize::from(q.hi <= p.hi);
        }
        close(best, run)
    }
}

/// How far each of `outlines`, in order along the axis, moves so that it
/// touches what is in its way, plus `spacing`. The one at `kept` stays
/// where it is. Those after it are placed from the nearest out, then
/// those before it, each against all those placed already. One that
/// meets none of them stays where it is too. One whose side reaches over
/// another in its way before they touch stops with their starts [`LINE`]
/// apart, so that outlines in each other's way keep their order.
fn shifts(outlines: &[Outline], kept: usize, spacing: f64) -> Vec<f64> {
    Placement::new(outlines).shifts(kept, spacing)
}

/// An index of placed outlines in about sqrt(n) equal rows across the
/// axis. Each entry bounds the largest moved far edge (the negated near
/// edge in the opposite direction) through that entry, so a backward scan
/// can stop when nothing earlier can improve contact.
struct Placement<'a> {
    outlines: &'a [Outline],
    lo: f64,
    span: f64,
    rows: Vec<Vec<(usize, f64)>>,
    /// Outlines spanning more than eight rows are stored once and checked
    /// for every lookup.
    wide: Vec<(usize, f64)>,
    /// The last outline for which each placed outline was considered,
    /// across all rows.
    seen: Vec<usize>,
}

impl<'a> Placement<'a> {
    fn new(outlines: &'a [Outline]) -> Self {
        let lo = outlines.iter().map(|o| o.lo).fold(f64::INFINITY, f64::min);
        let hi = outlines.iter().map(|o| o.hi).fold(f64::NEG_INFINITY, f64::max);
        let span = hi - lo;
        let count =
            if span.is_finite() && span > 0.0 { (outlines.len() as f64).sqrt().ceil() as usize } else { 1 };
        Self {
            outlines,
            lo,
            span,
            rows: vec![vec![]; count.max(1)],
            wide: vec![],
            seen: vec![usize::MAX; outlines.len()],
        }
    }

    fn row_range(&self, outline: &Outline) -> std::ops::RangeInclusive<usize> {
        let row = |v: f64| {
            if self.rows.len() == 1 {
                0
            } else {
                (((v - self.lo) / self.span * self.rows.len() as f64) as usize).min(self.rows.len() - 1)
            }
        };
        row(outline.lo)..=row(outline.hi)
    }

    fn insert(&mut self, j: usize, shift: f64, mirrored: bool) {
        let outline = &self.outlines[j];
        let edge = if mirrored { -outline.near_edge } else { outline.far_edge };
        let moved = if mirrored { edge - shift } else { edge + shift };
        // Allow for rounding when the box bound subtracts the other edge before adding the shift.
        let upper = (moved.next_up() + edge.abs() * f64::EPSILON).next_up();
        let range = self.row_range(outline);
        let rows = if range.end() - range.start() >= 8 {
            std::slice::from_mut(&mut self.wide)
        } else {
            &mut self.rows[range]
        };
        for row in rows {
            let most = row.last().map_or(upper, |&(_, previous)| previous.max(upper));
            row.push((j, most));
        }
    }

    /// The largest contact plus spacing, or the start clamp for a pair
    /// that can touch, whichever is farther along the placement
    /// direction. Negative values are valid; no contact means zero.
    fn shift(&mut self, k: usize, placed: &[f64], spacing: f64, mirrored: bool) -> f64 {
        let next = &self.outlines[k];
        let near = if mirrored { -next.far_edge } else { next.near_edge };
        let gap = spacing.max(LINE);
        let mut best: Option<f64> = None;
        for row in std::iter::once(&self.wide).chain(&self.rows[self.row_range(next)]) {
            for &(j, most) in row.iter().rev() {
                let bound = ((most - near).next_up() + near.abs() * f64::EPSILON).next_up() + gap;
                if best.is_some_and(|b| bound <= b) {
                    break;
                }
                if self.seen[j] == k {
                    continue;
                }
                self.seen[j] = k;
                let before = &self.outlines[j];
                if before.hi.min(next.hi) - before.lo.max(next.lo) <= SLIVER {
                    continue;
                }
                let start = before.near_edge + placed[j] - next.near_edge;
                let (before, next, add, start) = if mirrored {
                    (next, before, -placed[j], -start + LINE)
                } else {
                    (before, next, placed[j], start + LINE)
                };
                let boxes = before.far_edge - next.near_edge + add;
                if best.is_some_and(|b| (boxes + gap).max(start) <= b) {
                    continue;
                }
                if let Some(contact) = before.contact(next) {
                    let value = (contact + add + spacing).max(start);
                    best = Some(best.map_or(value, |b| b.max(value)));
                }
            }
        }
        best.map_or(0.0, |shift| if mirrored { -shift } else { shift })
    }

    fn shifts(&mut self, kept: usize, spacing: f64) -> Vec<f64> {
        let mut placed = vec![0.0; self.outlines.len()];
        if kept >= placed.len() {
            return placed;
        }
        self.insert(kept, 0.0, false);
        for k in kept + 1..placed.len() {
            placed[k] = self.shift(k, &placed, spacing, false);
            self.insert(k, placed[k], false);
        }
        if kept == 0 {
            return placed;
        }
        // In the opposite direction all outlines at and after the kept one are already placed.
        self.rows.iter_mut().for_each(Vec::clear);
        self.wide.clear();
        for j in (kept..placed.len()).rev() {
            self.insert(j, placed[j], true);
        }
        for k in (0..kept).rev() {
            placed[k] = self.shift(k, &placed, spacing, true);
            self.insert(k, placed[k], true);
        }
        placed
    }
}

/// Adds the polyline `line` to `out`, with the side from its last point
/// to its first when `closed`. Lines along the axis are covered by their
/// neighbors in a closed outline, which ignores a spike along the axis
/// that encloses no area. In an open one, and in an outline with no width
/// across the axis, they get the thickness of [`LINE`].
fn add_line(out: &mut Vec<Piece>, line: &[(f64, f64)], closed: bool) {
    let (Some(first), Some(last)) = (line.first(), line.last()) else { return };
    if line.len() < 2 {
        return;
    }
    let thin = |out: &mut Vec<Piece>, v: f64, a: f64, b: f64| {
        out.extend([a, b].into_iter().filter_map(|u| Piece::new((v - LINE, u), (v + LINE, u))));
    };
    let range = |at: fn(&(f64, f64)) -> f64| {
        line.iter().map(at).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    let (lo, hi) = range(|p| p.0);
    if hi - lo <= SLIVER {
        let (near, far) = range(|p| p.1);
        return thin(out, (lo + hi) / 2.0, near, far);
    }
    for pair in line.windows(2) {
        match Piece::new(pair[0], pair[1]) {
            Some(p) => out.push(p),
            None if !closed => thin(out, pair[0].0, pair[0].1, pair[1].1),
            None => {}
        }
    }
    if closed {
        out.extend(Piece::new(*last, *first));
    }
}

/// The outline of `path` as straight pieces with x along the axis when
/// `horiz`, else y. `None` when the path has no contour with two points,
/// and an error when a coordinate is not finite.
fn outline_of(path: &crate::Path, horiz: bool) -> Result<Option<Outline>, ()> {
    let rect = geom::bounds(path);
    let size = rect.w.max(rect.h);
    let tolerance = (size * 1e-4).min(1e-3).max(size * 1e-7);
    let place = |p: Point| if horiz { (p.y, p.x) } else { (p.x, p.y) };
    let mut out: Vec<Piece> = vec![];
    for subpath in &path.subpaths {
        let points = geom::flatten(subpath, tolerance);
        let mut line: Vec<(f64, f64)> = Vec::with_capacity(points.len());
        for point in points {
            if !point.x.is_finite() || !point.y.is_finite() {
                return Err(());
            }
            line.push(place(point));
        }
        add_line(&mut out, &line, subpath.closed);
    }
    Ok(Outline::new(out))
}

/// The **paths** a push together works on: the ones that are selected.
fn the_paths(session: &Session, id: &str) -> Result<Vec<u64>, EngineError> {
    let order: Vec<u64> = session.document().walk().map(|node| node.id).collect();
    let mut selected = session.selected_whole_ids();
    selected.sort_by_key(|id| order.iter().position(|other| other == id).unwrap_or(0));
    if selected.len() < 2 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "there is nothing to push together: select two paths at least".to_string(),
        });
    }
    Ok(selected)
}

commands! {
    /// **Push** the selected paths **together** along an axis until their
    /// outlines touch.
    ///
    /// The **axis** is `horizontal` or `vertical`. The **spacing** is left
    /// between the outlines where they touch. The **key** path stays put
    /// and the others come to it from both sides; without one, the first
    /// path with an outline stays where it is.
    ///
    /// The paths keep the order their outlines start in along the axis:
    /// one that leans over another in its way stops just after the other's
    /// start, even when they do not touch yet.
    vector.path.push.together {
        area: "vector",
        layer: "vector",
        icon: "align",
        mutates,
        undoable,
        menu: ("Arrange", "Push Together"),
        params: {
            /// The axis: `horizontal` or `vertical`. The default is
            /// `horizontal`.
            axis: Option<Text>,
            /// The gap left where the outlines touch; a negative value
            /// lets them overlap by that much. The default is zero.
            spacing: Option<Number>,
            /// The key path: the one that stays put. The first path with
            /// an outline when it is not named.
            key: Option<NodeRef>,
        },
        run: {
            let id = "vector.path.push.together".to_string();
            let axis = match &self.axis {
                Some(axis) => {
                    let axis = axis.0.trim().to_ascii_lowercase();
                    if !AXES.contains(&axis.as_str()) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{axis}` is not an axis: the axes are {}",
                                AXES.join(", ")
                            ),
                        });
                    }
                    axis
                }
                None => "horizontal".to_string(),
            };
            let horiz = axis == "horizontal";
            let spacing = self.spacing.map_or(0.0, |spacing| spacing.0);
            if !spacing.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the spacing is not a finite number".to_string(),
                });
            }
            let paths = the_paths(session, &id)?;
            let key = match &self.key {
                Some(key) => {
                    if !paths.contains(&key.0) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the key `{}` is not one of the selected paths", key.0),
                        });
                    }
                    Some(key.0)
                }
                None => None,
            };
            // The outline of every selected path, in the order they start along the axis.
            let mut items: Vec<(u64, Outline)> = Vec::new();
            for path in &paths {
                let vector = crate::vector_of(session, *path)?;
                let placed = vector.placed();
                let outline = outline_of(&placed, horiz).map_err(|()| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the path `{path}` has a coordinate that is not finite"),
                })?;
                if let Some(outline) = outline {
                    items.push((*path, outline));
                }
            }
            if items.len() < 2 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "select at least two paths with an outline".to_string(),
                });
            }
            items.sort_by(|a, b| {
                a.1.start().partial_cmp(&b.1.start()).unwrap_or(std::cmp::Ordering::Equal)
            });
            let kept = key
                .and_then(|key| items.iter().position(|item| item.0 == key))
                .unwrap_or(0);
            let kept_id = items[kept].0;
            let (order, outlines): (Vec<u64>, Vec<Outline>) = items.into_iter().unzip();
            let shifts = shifts(&outlines, kept, spacing);
            if !shifts.iter().all(|shift| shift.is_finite()) {
                return Err(EngineError::Failed {
                    id,
                    message: "the paths are too far apart to push together".to_string(),
                });
            }
            let mut moved: Vec<u64> = Vec::new();
            for (path, shift) in order.iter().zip(shifts) {
                if shift == 0.0 {
                    continue;
                }
                let mut vector = crate::vector_of(session, *path)?;
                let (dx, dy) = if horiz { (shift, 0.0) } else { (0.0, shift) };
                vector.transform = vector.transform.then(&geom::Matrix::translate(dx, dy));
                crate::write_back(session, *path, &vector)?;
                moved.push(*path);
            }
            let count = moved.len();
            Ok(Outcome::changed(format!("{count} path(s) are pushed together along the {axis}"))
                .with_data(json!({
                    "axis": axis,
                    "spacing": spacing,
                    "key": kept_id,
                    "moved": moved,
                })))
        }
    }
}
