//! The **distribute** of objects along a span.
//!
//! The objects of a selection are spread along an **axis**: the gaps
//! between them are the same, and the first and the last stay put.
//!
//! # The axis and the edge
//!
//! The **axis** is `horizontal` or `vertical`, and the **edge** is the
//! one that is spread along it: the `left`, `centre` or `right` edge
//! across, and the `top`, `middle` or `bottom` edge down. The default
//! is the `left` edge and the `top` edge.
//!
//! And the objects are spread in **their order along the axis**: the
//! leftmost is the first and the rightmost is the last, and they are
//! the two that stay put.
//!
//! # The rules
//!
//! - There must be **two** paths at least: one path has no span to be
//!   spread over.
//! - With **two** paths nothing moves: they are the first and the last
//!   of the span, and the span is what they already are. The upstream
//!   says the same and moves nothing with fewer than three.
//! - The axis and the edge are **refused by name** when they are not
//!   one of the tree's.
//!
//! # What the port found
//!
//! - **The upstream distributes the selection**, and it may distribute
//!   the **left edges**, the **centres** or the **right edges** (the
//!   **top edges**, the **centres** or the **bottom edges**). Here the
//!   edge is named and the axis with it.
//! - **The upstream may distribute by a spacing** instead of evenly,
//!   with a key object that stays put. Here the spread is **even**, and
//!   the equal gaps are the upstream's other command.
//! - **The upstream may distribute across the artboard**. The tree has
//!   no artboard.
//! - **The upstream moves nothing when there are fewer than three**.
//!   Here two paths are the two ends of the span and nothing moves,
//!   and one path is refused.
//!
//! # What it does not do
//!
//! - **There is no artboard to spread across.**
//! - **The gaps are not made equal**: the objects are spread evenly,
//!   which is not the same thing when the objects are of different
//!   sizes.
//! - **There is no spacing to give**: the spread is even.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Rect, Session, Text};

use crate::geom;

/// The **axes** there are.
const AXES: [&str; 2] = ["horizontal", "vertical"];

/// The **edges** across, and the edges down.
const ACROSS: [&str; 3] = ["left", "centre", "right"];
const DOWN: [&str; 3] = ["top", "middle", "bottom"];

/// The **paths** a distribution works on: the ones that are selected.
fn the_paths(session: &Session, id: &str) -> Result<Vec<u64>, EngineError> {
    let selected = session.selected_whole_ids();
    if selected.len() < 2 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "there is nothing to distribute: select two paths at least".to_string(),
        });
    }
    Ok(selected)
}

/// The **place** of a path, as it is put.
fn box_of(session: &Session, id: u64) -> Result<Rect, EngineError> {
    let vector = crate::vector_of(session, id)?;
    Ok(geom::bounds(&vector.placed()))
}

/// Where the **edge** of a box is, along the axis.
fn edge_of(box_: &Rect, edge: &str) -> f64 {
    match edge {
        "centre" => box_.x + box_.w / 2.0,
        "right" => box_.x + box_.w,
        "top" => box_.y,
        "middle" => box_.y + box_.h / 2.0,
        "bottom" => box_.y + box_.h,
        _ => box_.x,
    }
}

/// Whether the edge is **across** or **down**.
fn across(edge: &str) -> bool {
    ACROSS.contains(&edge)
}

commands! {
    /// **Distribute** the objects along a span, evenly.
    ///
    /// The **axis** is `horizontal` or `vertical`, and the **edge** is
    /// the one that is spread along it: `left`, `centre` or `right`
    /// across, and `top`, `middle` or `bottom` down. The default is the
    /// `left` edge and the `top` edge.
    ///
    /// The first and the last of the span **stay put**, and the ones
    /// between them are spread evenly.
    ///
    /// There must be **two** paths at least, and with two nothing moves:
    /// they are the two ends of the span.
    vector.distribute.objects {
        area: "vector",
        layer: "vector",
        icon: "distribute",
        mutates,
        undoable,
        menu: ("Arrange", "Distribute"),
        params: {
            /// The axis: `horizontal` or `vertical`.
            axis: Text,
            /// The edge that is spread: `left`, `centre` or `right`
            /// across, and `top`, `middle` or `bottom` down.
            edge: Option<Text>,
        },
        run: {
            let id = "vector.distribute.objects".to_string();
            let axis = self.axis.0.trim().to_ascii_lowercase();
            if !AXES.contains(&axis.as_str()) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("`{axis}` is not an axis: the axes are {}", AXES.join(", ")),
                });
            }
            let edge = match &self.edge {
                Some(edge) => {
                    let edge = edge.0.trim().to_ascii_lowercase();
                    let names: &[&str] = if axis == "horizontal" { &ACROSS } else { &DOWN };
                    if !names.contains(&edge.as_str()) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("`{edge}` is not an edge of a {axis} span: the edges are {}", names.join(", ")),
                        });
                    }
                    edge
                }
                None => if axis == "horizontal" { "left".to_string() } else { "top".to_string() },
            };
            let paths = the_paths(session, &id)?;
            let boxes: Vec<Rect> = paths.iter().map(|path| box_of(session, *path)).collect::<Result<Vec<Rect>, EngineError>>()?;
            // The objects are spread in **their order along the axis**.
            let mut order: Vec<usize> = (0..paths.len()).collect();
            order.sort_by(|one, other| {
                edge_of(&boxes[*one], &edge)
                    .partial_cmp(&edge_of(&boxes[*other], &edge))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let first = order[0];
            let last = order[order.len() - 1];
            let from = edge_of(&boxes[first], &edge);
            let to = edge_of(&boxes[last], &edge);
            let step = (to - from) / (order.len() - 1) as f64;
            // The **first and the last** stay put, and the ones between
            // them are spread evenly.
            let mut moved: Vec<u64> = Vec::new();
            for (place, at) in order.iter().enumerate() {
                if *at == first || *at == last {
                    continue;
                }
                let wanted = from + step * place as f64;
                let delta = wanted - edge_of(&boxes[*at], &edge);
                if delta == 0.0 {
                    continue;
                }
                let (dx, dy) = if across(&edge) { (delta, 0.0) } else { (0.0, delta) };
                let mut vector = crate::vector_of(session, paths[*at])?;
                vector.transform = vector.transform.then(&geom::Matrix::translate(dx, dy));
                crate::write_back(session, paths[*at], &vector)?;
                moved.push(paths[*at]);
            }
            let count = moved.len();
            Ok(Outcome::changed(format!("{count} path(s) are spread along the {axis}"))
                .with_data(json!({ "axis": axis, "edge": edge, "moved": moved })))

        }
    }
}
