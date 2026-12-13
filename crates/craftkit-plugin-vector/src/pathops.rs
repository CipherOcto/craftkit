//! The **pathfinder** over a whole selection.
//!
//! The pathfinder takes **paths** — the two that are named, or the
//! whole **selection** — and it makes **one** path out of them.
//!
//! # The operations
//!
//! - the **unite**: everything the paths cover;
//! - the **subtract**: the first path less everything in front of it —
//!   the upstream's *minus front*;
//! - the **intersect**: what all of them cover;
//! - the **exclude**: what an **odd** number of them cover, so that
//!   what two of them share is taken away and what they do not share
//!   is kept.
//!
//! # The order
//!
//! The paths are in the order of the **document**, the last in front,
//! and the **first** of them is the one the result goes into: the
//! result is the shape the set began with, and the rest of the set is
//! gone.
//!
//! And a path that is named is the **first** of the set, so that naming
//! two paths and selecting two say the same thing.
//!
//! # The rules
//!
//! - The pathfinder needs **two** paths at least: a selection of one
//!   path is refused.
//! - Every path must be a **path**, and it must not be **empty**.
//! - A result that is **nothing** is refused: paths that do not meet
//!   have nothing to keep.
//!
//! # What the port found
//!
//! - **The upstream's pathfinder is a panel of four operations** over
//!   the whole selection, back to front, and the result keeps the
//!   **front-most** path's paint. Here the result is the **first** path
//!   of the set and keeps **its** paint, and the set's order is the
//!   order of the document.
//! - **The upstream takes a precision**, a number of points, and it
//!   takes options for redundant points and unpainted shapes. The
//!   tree's boolean has no precision to give, and the tree has no
//!   options to read.
//! - **The upstream's exclude is the area an odd number of shapes
//!   cover.** Here the exclude is the same rule, folded over the set.
//! - **The upstream's subtract is the back-most less everything in
//!   front**, and it is the tree's subtract too: the first path of the
//!   set less the rest.
//!
//! # What it does not do
//!
//! - **There is no divide, no merge, no trim and no crop here**: they
//!   are the tree's own pathfinder (the module `pathfinder`), and they
//!   are not this panel.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Path, Session};

use crate::geom;

/// The **operations** the pathfinder does.
#[derive(Clone, Copy)]
enum Op {
    /// Everything either path covers.
    Unite,
    /// The first path less everything in front of it.
    MinusFront,
    /// What all of the paths cover.
    Intersect,
    /// What an odd number of the paths cover.
    Exclude,
}

impl Op {
    /// The **name** of the operation, for the answer.
    fn name(self) -> &'static str {
        match self {
            Op::Unite => "unite",
            Op::MinusFront => "minus_front",
            Op::Intersect => "intersect",
            Op::Exclude => "exclude",
        }
    }
}

/// The **paths** a pathfinder works on.
///
/// The ones that were **named**, or the whole **selection** — in the
/// order of the document, the last in front. A path that is named is
/// the **first** of the set.
fn the_paths(
    session: &Session,
    id: &str,
    first: Option<NodeRef>,
    second: Option<NodeRef>,
) -> Result<Vec<u64>, EngineError> {
    let need = |what: &str| EngineError::Failed {
        id: id.to_string(),
        message: format!("there is nothing {what}: name two paths or select two"),
    };
    // The **selection**, in the order of the document: the last is in
    // front.
    let order: Vec<u64> = session.document().walk().map(|node| node.id).collect();
    let mut selected = session.selected_whole_ids();
    selected.sort_by_key(|id| order.iter().position(|other| other == id).unwrap_or(0));
    match (first, second) {
        (Some(first), Some(second)) => Ok(vec![first.0, second.0]),
        (Some(first), None) => {
            let mut paths: Vec<u64> = selected.into_iter().filter(|other| *other != first.0).collect();
            if paths.is_empty() {
                return Err(need("selected"));
            }
            paths.insert(0, first.0);
            Ok(paths)
        }
        (None, Some(second)) => {
            if selected.is_empty() {
                return Err(need("selected"));
            }
            selected.push(second.0);
            Ok(selected)
        }
        (None, None) => {
            if selected.len() < 2 {
                return Err(need("selected"));
            }
            Ok(selected)
        }
    }
}

/// The **result** of the operation over the shapes of the paths.
fn result_of(shapes: &[Path], op: Op, id: &str) -> Result<Path, EngineError> {
    let boolean = |first: &Path, second: &Path, what: geom::BoolOp| {
        geom::boolean(first, second, what)
            .map_err(|error| EngineError::Failed { id: id.to_string(), message: error.to_string() })
    };
    let mut result = shapes[0].clone();
    match op {
        Op::Unite => {
            for shape in &shapes[1..] {
                result = boolean(&result, shape, geom::BoolOp::Union)?;
            }
        }
        Op::Intersect => {
            for shape in &shapes[1..] {
                result = boolean(&result, shape, geom::BoolOp::Intersect)?;
            }
        }
        Op::Exclude => {
            for shape in &shapes[1..] {
                result = boolean(&result, shape, geom::BoolOp::Xor)?;
            }
        }
        Op::MinusFront => {
            // The first path less everything in front of it.
            let mut front = shapes[1].clone();
            for shape in &shapes[2..] {
                front = boolean(&front, shape, geom::BoolOp::Union)?;
            }
            result = boolean(&shapes[0], &front, geom::BoolOp::Difference)?;
        }
    }
    Ok(result)
}

/// The pathfinder: make **one** path out of the set, and take the rest
/// away.
fn pathfinder(session: &mut Session, id: &str, paths: &[u64], op: Op) -> Result<Outcome, EngineError> {
    if paths.len() < 2 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the pathfinder needs two paths at least".to_string(),
        });
    }
    let mut shapes: Vec<Path> = Vec::new();
    for path in paths {
        let vector = crate::vector_of(session, *path)?;
        if vector.path.is_empty() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the path `{path}` is empty"),
            });
        }
        shapes.push(vector.path.clone());
    }
    let result = result_of(&shapes, op, id)?;
    if result.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the paths do not meet, and there is nothing to keep".to_string(),
        });
    }
    // The **result** goes into the first path of the set, and the rest
    // of the set is gone.
    let first = paths[0];
    let mut vector = crate::vector_of(session, first)?;
    vector.path = result;
    crate::write_back(session, first, &vector)?;
    for path in &paths[1..] {
        session.document_mut()?.remove_node(*path);
    }
    Ok(Outcome::changed(format!("the paths are one now, and the {} of them", op.name()))
        .with_data(json!({ "id": first, "removed": paths[1..], "operation": op.name() })))
}

commands! {
    /// **Unite** the paths into one.
    ///
    /// The **union**: everything the paths cover. The paths that are
    /// named are the ones the pathfinder works on, and the **whole
    /// selection** when none is named.
    ///
    /// The result is **one** path — the first of the set — and the rest
    /// of the set is gone.
    vector.path.unite {
        area: "vector",
        layer: "vector",
        icon: "path",
        mutates,
        undoable,
        menu: ("Path", "Combine"),
        params: {
            /// The first path.
            ///
            /// Leave it out and the **selection** is used instead.
            first: Option<NodeRef>,
            /// The second path.
            ///
            /// Leave it out and the **selection** is used instead.
            second: Option<NodeRef>,
        },
        run: {
            let id = "vector.path.unite".to_string();
            let paths = the_paths(session, &id, self.first, self.second)?;
            pathfinder(session, &id, &paths, Op::Unite)
        }
    }

    /// **Take** the paths in front away from the first one.
    ///
    /// The **difference**: what the first path covers and the paths in
    /// front of it do not. With two paths it is the first less the
    /// second; with a whole selection it is the back-most less
    /// everything in front of it — the upstream's *minus front*.
    vector.path.subtract {
        area: "vector",
        layer: "vector",
        icon: "path",
        mutates,
        undoable,
        menu: ("Path", "Combine"),
        params: {
            /// The path to take from.
            ///
            /// Leave it out and the **selection** is used instead.
            first: Option<NodeRef>,
            /// The path to take away.
            ///
            /// Leave it out and the **selection** is used instead.
            second: Option<NodeRef>,
        },
        run: {
            let id = "vector.path.subtract".to_string();
            let paths = the_paths(session, &id, self.first, self.second)?;
            pathfinder(session, &id, &paths, Op::MinusFront)
        }
    }

    /// Keep what **all** of the paths cover.
    ///
    /// The **intersection**: what the paths share. With two paths it is
    /// what the first and the second share; with a whole selection it
    /// is what every one of them covers.
    vector.path.intersect {
        area: "vector",
        layer: "vector",
        icon: "path",
        mutates,
        undoable,
        menu: ("Path", "Combine"),
        params: {
            /// The first path.
            ///
            /// Leave it out and the **selection** is used instead.
            first: Option<NodeRef>,
            /// The second path.
            ///
            /// Leave it out and the **selection** is used instead.
            second: Option<NodeRef>,
        },
        run: {
            let id = "vector.path.intersect".to_string();
            let paths = the_paths(session, &id, self.first, self.second)?;
            pathfinder(session, &id, &paths, Op::Intersect)
        }
    }

    /// Keep what is in **one** of the paths and not in the other.
    ///
    /// The **exclude**: what an odd number of the paths cover, so that
    /// what two of them share is taken away and what they do not share
    /// is kept.
    vector.path.exclude {
        area: "vector",
        layer: "vector",
        icon: "path",
        mutates,
        undoable,
        menu: ("Path", "Combine"),
        params: {
            /// The first path.
            ///
            /// Leave it out and the **selection** is used instead.
            first: Option<NodeRef>,
            /// The second path.
            ///
            /// Leave it out and the **selection** is used instead.
            second: Option<NodeRef>,
        },
        run: {
            let id = "vector.path.exclude".to_string();
            let paths = the_paths(session, &id, self.first, self.second)?;
            pathfinder(session, &id, &paths, Op::Exclude)
        }
    }
}
