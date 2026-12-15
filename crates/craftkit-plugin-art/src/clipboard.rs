//! The **timeline clipboard**: copy elements and paste them somewhere else.
//!
//! A copy of an element is a **snapshot** of it: its kind, its name, its
//! payload (which carries its effects and its animations), the flags, and
//! the things under it, and the track it was on. The paste puts the
//! snapshot back as an element of its own, at the point on the timeline
//! that is asked for.
//!
//! # What the port found
//!
//! - **The clipboard keeps the offsets between the copied elements.** A
//!   paste at a point on the timeline places the earliest element at that
//!   point and the others at the same distance from it that they were.
//! - **A copy of nothing is refused.** The upstream's paste is a no-op
//!   when the clipboard is empty; here an empty clipboard is a refusal by
//!   name, because a paste that silently does nothing is a paste nobody
//!   can tell from a lost one.
//! - **The pasted element is an element of its own**: a new id, and
//!   everything under it copied one for one.
//! - **The clipboard is in the document's own data**, the way the view
//!   is. The upstream's clipboard is a singleton in the editor core; here
//!   it travels with the document and the history holds it.
//!
//! # What it does not do
//!
//! - **There is no keyframe-only clipboard.** The upstream's second
//!   clipboard kind copies the keyframes of an element and pastes them
//!   into another; here a keyframe is part of the element's payload, and
//!   the keyframe arcs of this plan build the keyframe model first.
//! - **The paste puts the elements on a track it is told to, or on the
//!   track they were copied from.** The upstream looks for a track above
//!   the source when the time span is taken; here a track is named, and a
//!   track that is not there is refused by name.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::{self, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Session};

/// The key the clipboard is kept under in the document's own data.
const CLIPBOARD_KEY: &str = "art.clipboard";

/// **Copy** a set of elements to the clipboard.
#[derive(Command)]
#[command(id = "art.clipboard.copy", area = "art", layer = "art", icon = "copy", mutates, undoable)]
pub struct CopyElements {
    /// The elements to copy, as the numbers of the nodes.
    pub elements: serde_json::Value,
}

impl CopyElements {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.clipboard.copy";
        let Some(list) = self.elements.as_array() else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: "a copy takes a list of elements".to_string(),
            });
        };
        if list.is_empty() {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: "a copy of nothing is refused".to_string(),
            });
        }
        let mut snapshots: Vec<serde_json::Value> = Vec::with_capacity(list.len());
        for entry in list {
            let Some(id) = entry.as_u64() else {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!("a copy takes elements by number, and {entry} is not one"),
                });
            };
            let Some(node) = session.document().node(id) else {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!("there is no element `{id}`"),
                });
            };
            if !node.kind.starts_with("art.element.") {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!("`{id}` is not an element"),
                });
            }
            let track = session.document().parent_of(id).flatten();
            let track = match track {
                Some(track)
                    if session
                        .document()
                        .node(track)
                        .is_some_and(|node| node.kind.starts_with("art.track.")) =>
                {
                    Some(track)
                }
                _ => {
                    return Err(EngineError::Failed {
                        id: ID.to_string(),
                        message: format!("the element `{id}` is not on a track"),
                    });
                }
            };
            snapshots.push(snapshot(node, track));
        }
        let count = snapshots.len();
        let document = session.document_mut()?;
        document.data[CLIPBOARD_KEY] = json!({ "elements": snapshots });
        Ok(Outcome::changed(format!("copied {count} element(s)")).with_data(json!({ "copied": count })))
    }
}

/// **Paste** the clipboard onto a track, at a point on the timeline.
///
/// The earliest copied element is placed at `at`, and the others keep the
/// distance from it that they had. The pasted elements are elements of
/// their own, with ids of their own.
#[derive(Command)]
#[command(id = "art.clipboard.paste", area = "art", layer = "art", icon = "paste", mutates, undoable)]
pub struct PasteElements {
    /// The track the pasted elements go on. When it is not given, each
    /// element goes back on the track it was copied from.
    pub track: Option<NodeRef>,
    /// Where the earliest copied element starts, in ticks.
    pub at: Number,
}

impl PasteElements {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.clipboard.paste";
        let at = crate::whole(self.at, ID, "a place on the timeline")?;
        let snapshots: Vec<serde_json::Value> = session
            .document()
            .data
            .get(CLIPBOARD_KEY)
            .and_then(|clipboard| clipboard.get("elements"))
            .and_then(|elements| elements.as_array())
            .cloned()
            .unwrap_or_default();
        if snapshots.is_empty() {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: "the clipboard is empty".to_string(),
            });
        }
        if let Some(track) = self.track {
            let track = track.0;
            let Some(node) = session.document().node(track) else {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!("there is no track `{track}`"),
                });
            };
            if !node.kind.starts_with("art.track.") {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!("`{track}` is not a track"),
                });
            }
        }
        // The **earliest** start of what was copied: every pasted element
        // keeps its distance from it.
        let origin = snapshots
            .iter()
            .filter_map(|snapshot| {
                snapshot.get("data").and_then(|data| data.get("start")).and_then(|start| start.as_u64())
            })
            .min()
            .unwrap_or(0);

        let mut pasted: Vec<u64> = Vec::with_capacity(snapshots.len());
        for snapshot in &snapshots {
            let track = match self.track {
                Some(track) => track.0,
                None => {
                    let Some(track) = snapshot.get("track").and_then(|track| track.as_u64()) else {
                        return Err(EngineError::Failed {
                            id: ID.to_string(),
                            message: "the clipboard does not say which track the element was on".to_string(),
                        });
                    };
                    let exists = session
                        .document()
                        .node(track)
                        .is_some_and(|node| node.kind.starts_with("art.track."));
                    if !exists {
                        return Err(EngineError::Failed {
                            id: ID.to_string(),
                            message: format!("the track `{track}` the element was copied from is not there"),
                        });
                    }
                    track
                }
            };
            let start = snapshot
                .get("data")
                .and_then(|data| data.get("start"))
                .and_then(|start| start.as_u64())
                .unwrap_or(origin)
                .saturating_sub(origin);
            let id = paste(session, track, snapshot, Some(at.saturating_add(start)))?;
            pasted.push(id);
        }
        let count = pasted.len();
        Ok(Outcome::changed(format!("pasted {count} element(s) at {at}"))
            .with_data(json!({ "pasted": pasted, "at": at, "count": count })))
    }
}

/// A **snapshot** of an element: everything a paste has to put back.
fn snapshot(node: &Node, track: Option<u64>) -> serde_json::Value {
    json!({
        "track": track,
        "name": node.name,
        "kind": node.kind,
        "rect": node.rect.as_ref().map(|rect| json!({
            "x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h,
        })),
        "muted": node.muted,
        "hidden": node.hidden,
        "locked": node.locked,
        "stream": node.stream,
        "data": node.data,
        "children": node.children.iter().map(|child| snapshot(child, None)).collect::<Vec<_>>(),
    })
}

/// Put a snapshot back under a track, and give back the id of what came
/// back.
///
/// The `start` is given only for the element that was copied: what is
/// under it keeps the payload it had.
fn paste(
    session: &mut Session,
    parent: u64,
    snapshot: &serde_json::Value,
    start: Option<u64>,
) -> Result<u64, EngineError> {
    let name = snapshot.get("name").and_then(|name| name.as_str()).unwrap_or("").to_string();
    let kind = snapshot.get("kind").and_then(|kind| kind.as_str()).unwrap_or("").to_string();
    let mut data = snapshot.get("data").cloned().unwrap_or_else(|| json!({}));
    if let Some(start) = start {
        data["start"] = json!(start);
    }
    let rect = snapshot.get("rect").and_then(|rect| {
        Some(craftkit_sdk::Rect {
            x: rect.get("x")?.as_f64()?,
            y: rect.get("y")?.as_f64()?,
            w: rect.get("w")?.as_f64()?,
            h: rect.get("h")?.as_f64()?,
        })
    });
    let id = session.document_mut()?.add_node_with_under(Some(parent), name, kind, rect, data);
    if let Some(node) = session.document_mut()?.node_mut(id) {
        node.muted = snapshot.get("muted").and_then(|flag| flag.as_bool()).unwrap_or(false);
        node.hidden = snapshot.get("hidden").and_then(|flag| flag.as_bool()).unwrap_or(false);
        node.locked = snapshot.get("locked").and_then(|flag| flag.as_bool()).unwrap_or(false);
        node.stream = snapshot.get("stream").and_then(|stream| stream.as_str()).map(str::to_string);
    }
    // The things under the element are under the pasted one too, each a
    // thing of its own.
    let children: Vec<serde_json::Value> =
        snapshot.get("children").and_then(|children| children.as_array()).cloned().unwrap_or_default();
    for child in &children {
        paste(session, id, child, None)?;
    }
    Ok(id)
}
