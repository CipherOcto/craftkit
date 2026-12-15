//! The **duplicate** of an element.
//!
//! A copy of an element is an **element of its own**: it has its own id,
//! it has its own place on the timeline, and changing it does not change
//! the element it was made from.
//!
//! # What the port found
//!
//! - **The upstream copies the element whole** — its name, its place, its
//!   media and its **animations** — and gives the copy a new id. Here the
//!   copy is the element's own payload with a new id, and everything that
//!   was **under** the element is copied one for one.
//! - **The upstream puts the copy on a new track**, a track it makes for
//!   the copy. Here the copy goes on the track it is told to go on, or on
//!   the track the original is on: the tree's containment is the truth
//!   about which track a thing is on.
//! - **The upstream's copy keeps the name of the original.** Here the
//!   copy is named after the original and says it is a copy, because two
//!   elements with the same name are two things a reader cannot tell
//!   apart.
//!
//! # What it does not do
//!
//! - **There is no duplicate of a whole selection.** The element is the
//!   thing that is duplicated, and a selection of many is many
//!   duplications.
//! - **The copy is not moved.** It starts where the original starts, or
//!   where the caller says, and moving it is the job of
//!   `art.element.move`.

use craftkit_derive::Command;

use craftkit_sdk::serde_json;
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Session};

/// **Duplicate** an element: a copy of it, with its own identity.
#[derive(Command)]
#[command(id = "art.element.duplicate", area = "art", layer = "art", icon = "copy", mutates, undoable)]
pub struct DuplicateElement {
    /// The element to copy.
    pub element: NodeRef,
    /// The track the copy goes on. When it is not given, the copy goes on
    /// the track the original is on.
    pub track: Option<NodeRef>,
    /// Where the copy starts, in ticks. When it is not given, the copy
    /// starts where the original starts.
    pub start: Option<Number>,
}

impl DuplicateElement {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.element.0;
        let original = session.document().node(id).cloned();
        let Some(original) = original else {
            return Err(EngineError::Failed {
                id: "art.element.duplicate".to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        if !original.kind.starts_with("art.element.") {
            return Err(EngineError::Failed {
                id: "art.element.duplicate".to_string(),
                message: format!("`{id}` is not an element"),
            });
        }

        // The **track** the copy goes on.
        let track = match self.track {
            Some(track) => {
                let track = track.0;
                match session.document().node(track) {
                    Some(node) if node.kind.starts_with("art.track.") => track,
                    Some(_) => {
                        return Err(EngineError::Failed {
                            id: "art.element.duplicate".to_string(),
                            message: format!("`{track}` is not a track"),
                        });
                    }
                    None => {
                        return Err(EngineError::Failed {
                            id: "art.element.duplicate".to_string(),
                            message: format!("there is no track `{track}`"),
                        });
                    }
                }
            }
            None => {
                let parent = session.document().parent_of(id).flatten();
                let Some(parent) = parent else {
                    return Err(EngineError::Failed {
                        id: "art.element.duplicate".to_string(),
                        message: format!("there is no element `{id}`"),
                    });
                };
                let is_track =
                    session.document().node(parent).is_some_and(|node| node.kind.starts_with("art.track."));
                if !is_track {
                    return Err(EngineError::Failed {
                        id: "art.element.duplicate".to_string(),
                        message: format!("the element `{id}` is not on a track"),
                    });
                }
                parent
            }
        };

        // Where the copy **starts**.
        let start = match &self.start {
            Some(start) => crate::whole(*start, "art.element.duplicate", "a start")?,
            None => original.data.get("start").and_then(|start| start.as_u64()).unwrap_or(0),
        };
        let mut data = original.data.clone();
        data["start"] = serde_json::json!(start);

        // The **copy**: the same kind, the same payload, and a name that
        // says it is a copy.
        let name = format!("{} (copy)", original.name);
        let copy = session.document_mut()?.add_node_with_under(
            Some(track),
            name.clone(),
            original.kind.clone(),
            original.rect,
            data,
        );
        if let Some(node) = session.document_mut()?.node_mut(copy) {
            node.muted = original.muted;
            node.hidden = original.hidden;
            node.locked = original.locked;
            node.appearance = original.appearance;
            node.appearance_from = original.appearance_from;
            node.unknown = original.unknown.clone();
            node.stream = original.stream.clone();
        }
        // The **animations**: what was under the original is under the copy
        // too, one for one, and each of them is a thing of its own.
        for child in &original.children {
            copy_under(session, copy, child)?;
        }

        Ok(Outcome::changed(format!("duplicated the element {id} as {copy}")).with_data(serde_json::json!({
            "element": id,
            "copy": copy,
            "track": track,
            "start": start,
            "name": name,
        })))
    }
}

/// Copy what is **under** a node under another one, one for one.
///
/// The copy has its own id, and it carries what the original carried: the
/// kind, the payload, the flags and the things under it.
fn copy_under(session: &mut Session, parent: u64, source: &Node) -> Result<u64, EngineError> {
    let id = session.document_mut()?.add_node_with_under(
        Some(parent),
        source.name.clone(),
        source.kind.clone(),
        source.rect,
        source.data.clone(),
    );
    if let Some(node) = session.document_mut()?.node_mut(id) {
        node.muted = source.muted;
        node.hidden = source.hidden;
        node.locked = source.locked;
        node.appearance = source.appearance.clone();
        node.appearance_from = source.appearance_from;
        node.unknown = source.unknown.clone();
        node.stream = source.stream.clone();
    }
    for child in &source.children {
        copy_under(session, id, child)?;
    }
    Ok(id)
}
