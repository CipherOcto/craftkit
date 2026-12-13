//! The **clipping mask**: a node that clips what is inside it.
//!
//! A mask is **a node of the document** — of the kind `vector.mask` —
//! and not a flag on a shape. What it clips are its **children**: the
//! paths under it, and they are drawn only where the mask's own path
//! is.
//!
//! # What a mask is made of
//!
//! The mask **is** the path that clips: the path that was made into a
//! mask keeps its place in the document and keeps its own geometry, and
//! it becomes the mask. And the paths it clips are **moved under it**,
//! so the tree says which is which without a reference and without a
//! flag.
//!
//! And the mask's **paint is taken away** when it is made: the
//! upstream wipes it, and the tree wipes it too. A mask is not a shape
//! that is painted; it is the shape that clips.
//!
//! # The rules
//!
//! - A mask with **no target** is refused: a mask that clips nothing
//!   clips nothing.
//! - A path may be clipped by **one** mask: a path that is already
//!   inside a mask is refused.
//! - A mask may not be **inside** a mask: the tree has no nested
//!   clipping.
//! - A mask may not be **its own** target, and a target may not hold
//!   the mask: a node cannot be in itself.
//!
//! # What the port found
//!
//! - **The upstream's clip group is a group with a flag**, and the
//!   clipping path is its **first child** with a flag of its own. Here
//!   the mask is a **kind**, the clip path is the mask itself, and the
//!   clipped art are its children.
//! - **The upstream clips with a region**, at draw time, and the
//!   clipped art keeps its own paint. Here the clip is **geometry**:
//!   the part of a path that is inside the mask is worked out, and the
//!   part that is outside is not drawn.
//! - **The upstream's clip path may be painted later**, and its fill
//!   shows behind the clipped art and its stroke over it. Here the
//!   mask's paint is gone and stays gone: the tree has no command that
//!   paints a mask.
//! - **The upstream's release keeps the clip path** with the paint it
//!   has. Here the mask becomes a plain path again, with the paint it
//!   has — which is none.
//!
//! # What it does not do
//!
//! - **There is no text clip and no compound clip**: the tree's clip is
//!   a path, and that is all it is.
//! - **There is no inverted clip**: that is the upstream's opacity
//!   mask, and it is another feature.
//! - **There is no nesting**: a mask may not be inside a mask.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Colour, EngineError, Fill, FormatValue, Node, NodeRef, Outcome, Path, Session};

use crate::VectorNode;
use crate::geom;

/// The **mask** a node is, if it is one.
pub(crate) fn the_mask(document: &craftkit_sdk::Document, id: u64) -> Option<&Node> {
    let node = document.node(id)?;
    if node.kind == "vector.mask" {
        return Some(node);
    }
    None
}

/// The **mask** a node is inside, if it is inside one.
pub(crate) fn mask_around(document: &craftkit_sdk::Document, id: u64) -> Option<&Node> {
    let parent = document.parent_of(id).flatten()?;
    the_mask(document, parent)
}

/// Whether a node is **inside a mask**.
pub(crate) fn inside_a_mask(document: &craftkit_sdk::Document, id: u64) -> bool {
    mask_around(document, id).is_some()
}

/// The **clip** of the mask a node is inside: the mask's own path, where
/// it is put.
pub(crate) fn clip_of(document: &craftkit_sdk::Document, id: u64) -> Option<Path> {
    let mask = mask_around(document, id)?;
    let vector = VectorNode::from_json(&mask.data).ok()?;
    Some(vector.placed())
}

/// The **targets** a mask clips: the one that is named, or the ones
/// that are selected.
fn targets_of(
    session: &Session,
    id: &str,
    mask: u64,
    named: Option<NodeRef>,
) -> Result<Vec<u64>, EngineError> {
    if let Some(target) = named {
        return Ok(vec![target.0]);
    }
    let targets: Vec<u64> = session.selected_whole_ids().into_iter().filter(|other| *other != mask).collect();
    if targets.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a mask with no target is refused: name a path or select one".to_string(),
        });
    }
    Ok(targets)
}

/// Check that a **target** may be clipped: it is a path, it is not the
/// mask, it is not already in a mask, and it does not hold the mask.
fn check_target(session: &Session, id: &str, mask: u64, target: u64) -> Result<(), EngineError> {
    let document = session.document();
    let Some(node) = document.node(target) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no node `{target}`"),
        });
    };
    if node.kind != "vector.path" {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{target}` is a `{}` and not a path", node.kind),
        });
    }
    if target == mask {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a mask may not clip itself".to_string(),
        });
    }
    if inside_a_mask(document, target) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "the path `{target}` is already inside a mask, and a path is clipped by one mask"
            ),
        });
    }
    // A target that holds the mask would put the mask in itself.
    if node.children.iter().any(|child| child.id == mask) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the path `{target}` holds the mask, and a node cannot be in itself"),
        });
    }
    Ok(())
}

commands! {
    /// Make a **clipping mask**: a path that clips the paths under it.
    ///
    /// The **mask** is the path that clips, and the **target** is the
    /// path it clips — or, when no target is named, the paths that are
    /// selected. A mask with no target is **refused**.
    ///
    /// The mask's **paint is taken away**: a mask is the shape that
    /// clips, and not a shape that is painted. And the targets are
    /// **moved under** the mask, so the tree says which clips which.
    ///
    /// A path that is already inside a mask is refused, and a mask may
    /// not be inside a mask.
    vector.mask.clip {
        area: "vector",
        layer: "vector",
        icon: "mask",
        mutates,
        undoable,
        menu: ("Arrange"),
        params: {
            /// The path that becomes the mask.
            mask: NodeRef,
            /// The path the mask clips. The selected paths when it is not
            /// named.
            target: Option<NodeRef>,
        },
        run: {
            let id = "vector.mask.clip".to_string();
            let mask = self.mask.0;
            let document = session.document();
            let Some(node) = document.node(mask) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no node `{mask}`"),
                });
            };
            if node.kind != "vector.path" {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{mask}` is a `{}` and not a path", node.kind),
                });
            }
            // A mask may not be inside a mask: the tree has no nested
            // clipping.
            if inside_a_mask(document, mask) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the path `{mask}` is already inside a mask, and a mask may not be inside a mask"),
                });
            }
            let targets = targets_of(session, &id, mask, self.target)?;
            for target in &targets {
                check_target(session, &id, mask, *target)?;
            }
            // The **paint** of the mask is taken away, and the node
            // becomes a mask.
            let mut vector = VectorNode::from_json(&node.data).map_err(|reason| EngineError::Failed {
                id: id.clone(),
                message: format!("the node `{mask}` has no path: {reason}"),
            })?;
            vector.fill = Fill::Solid(Colour::NONE);
            vector.stroke = None;
            {
                let Some(node) = session.document_mut()?.node_mut(mask) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("there is no node `{mask}`"),
                    });
                };
                node.kind = "vector.mask".to_string();
                node.data = vector.to_json();
            }
            // The **targets** go under the mask.
            for target in &targets {
                session.document_mut()?.move_node_under(*target, Some(mask));
            }
            Ok(Outcome::changed(format!("the path `{mask}` is a mask, and it clips {} path(s)", targets.len()))
                .with_data(json!({ "mask": mask, "targets": targets })))

        }
    }

    /// Put a path **into** a mask, so that the mask clips it.
    ///
    /// The path may not be inside a mask already: a path is clipped by
    /// **one** mask.
    vector.mask.add {
        area: "vector",
        layer: "vector",
        icon: "plus",
        mutates,
        undoable,
        menu: ("Arrange"),
        params: {
            /// The mask.
            mask: NodeRef,
            /// The path the mask clips.
            target: NodeRef,
        },
        run: {
            let id = "vector.mask.add".to_string();
            let mask = self.mask.0;
            let target = self.target.0;
            if the_mask(session.document(), mask).is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{mask}` is not a mask"),
                });
            }
            check_target(session, &id, mask, target)?;
            session.document_mut()?.move_node_under(target, Some(mask));
            Ok(Outcome::changed(format!("the path `{target}` is clipped by the mask `{mask}`"))
                .with_data(json!({ "mask": mask, "target": target })))

        }
    }

    /// **Take** the mask away: the mask stops clipping, and the paths
    /// it clipped come out of it.
    ///
    /// The mask becomes a **plain path** again, with the paint it has —
    /// and the paint it has is none, because the paint was taken away
    /// when the mask was made.
    vector.mask.release {
        area: "vector",
        layer: "vector",
        icon: "minus",
        mutates,
        undoable,
        menu: ("Arrange"),
        params: {
            /// The mask that stops clipping.
            mask: NodeRef,
        },
        run: {
            let id = "vector.mask.release".to_string();
            let mask = self.mask.0;
            let Some(node) = the_mask(session.document(), mask) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{mask}` is not a mask"),
                });
            };
            let children: Vec<u64> = node.children.iter().map(|child| child.id).collect();
            let parent = session.document().parent_of(mask).flatten();
            // The **children** come out, and the mask becomes a path.
            for child in &children {
                session.document_mut()?.move_node_under(*child, parent);
            }
            if let Some(node) = session.document_mut()?.node_mut(mask) {
                node.kind = "vector.path".to_string();
            }
            Ok(Outcome::changed(format!("the mask `{mask}` is a path again, and {} path(s) are out of it", children.len()))
                .with_data(json!({ "mask": mask, "released": children })))

        }
    }

    /// **Read** a mask: the path it clips, and how much of what it
    /// clips is inside it.
    ///
    /// The area **inside** the mask and the area **outside** it are
    /// **derived** from the geometry: they are worked out where they
    /// are read, and they are not written down.
    vector.mask.get {
        area: "vector",
        layer: "vector",
        icon: "list",
        params: {
            /// The mask.
            mask: NodeRef,
        },
        run: {
            let id = "vector.mask.get".to_string();
            let mask = self.mask.0;
            let Some(node) = the_mask(session.document(), mask) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{mask}` is not a mask"),
                });
            };
            let clip = VectorNode::from_json(&node.data)
                .ok()
                .map(|vector| vector.placed())
                .unwrap_or_default();
            let bounds = geom::bounds(&clip);
            let mut clipped: Vec<Json> = Vec::new();
            for child in node.children.iter() {
                let Ok(vector) = VectorNode::from_json(&child.data) else { continue };
                let placed = vector.placed();
                let inside = geom::boolean(&placed, &clip, geom::BoolOp::Intersect)
                    .map(|path| geom::area(&path))
                    .unwrap_or(0.0);
                let outside = geom::boolean(&placed, &clip, geom::BoolOp::Difference)
                    .map(|path| geom::area(&path))
                    .unwrap_or_else(|_| geom::area(&placed));
                clipped.push(json!({
                    "id": child.id,
                    "name": child.name,
                    "area": geom::area(&placed),
                    "inside": inside,
                    "outside": outside,
                }));
            }
            Ok(Outcome::new(format!("the mask `{mask}` clips {} path(s)", clipped.len())).with_data(json!({
                "mask": mask,
                "clip": {
                    "area": geom::area(&clip),
                    "bounds": {
                        "x": bounds.x,
                        "y": bounds.y,
                        "w": bounds.w,
                        "h": bounds.h,
                    },
                },
                "clipped": clipped,
            })))

        }
    }
}
