//! The **scene** commands: removal and bookmarks.
//!
//! A scene is one segment of the work, and it holds the timeline: its
//! tracks, and the elements on them. These two commands are what the
//! upstream's scene surface has beyond adding a scene.
//!
//! # What the port found
//!
//! - **The main scene is not removed.** The project's length is the length
//!   of its main scene, so a main scene that vanished would take the
//!   project's own length with it. The upstream refuses to delete it, and
//!   so does this.
//! - **A bookmark is a point in time on a scene.** It is a whole number of
//!   ticks, and it sits inside the scene: a bookmark before the start of
//!   the scene or past its end is refused.
//! - **Toggling is the same command twice.** A bookmark at a time that
//!   has none is added; the same command at a time that has one takes it
//!   away.
//! - **The bookmarks of a scene are kept in the scene's payload**, in
//!   order of time, and nothing about them is derived.
//!
//! # What it does not do
//!
//! - **The upstream's move, update and remove of a single bookmark are
//!   not here.** A bookmark is toggled at a time; moving it or removing
//!   it by name is a later arc of this plan.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::{self, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session, Text};

/// **Remove** a scene, and its tracks with it.
///
/// The main scene is not removed: the project's length is the length of
/// its main scene, and a project with no main scene has no length.
#[derive(Command)]
#[command(
    id = "art.scene.remove",
    label = "Remove",
    area = "art",
    layer = "art",
    icon = "minus",
    mutates,
    undoable
)]
pub struct RemoveScene {
    /// The scene to take away.
    pub scene: NodeRef,
}

impl RemoveScene {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.scene.0;
        let Some(node) = session.document().node(id) else {
            return Err(EngineError::Failed {
                id: "art.scene.remove".to_string(),
                message: format!("there is no scene `{id}`"),
            });
        };
        if node.kind != "art.scene" {
            return Err(EngineError::Failed {
                id: "art.scene.remove".to_string(),
                message: format!("`{id}` is not a scene"),
            });
        }
        if node.data.get("main").and_then(|main| main.as_bool()) == Some(true) {
            return Err(EngineError::Failed {
                id: "art.scene.remove".to_string(),
                message: format!("the scene `{id}` is the main scene, and the main scene is not removed"),
            });
        }
        let tracks = node.children.iter().filter(|child| child.kind.starts_with("art.track.")).count();
        let name = node.name.clone();
        if !session.document_mut()?.remove_node(id) {
            return Err(EngineError::Failed {
                id: "art.scene.remove".to_string(),
                message: format!("there is no scene `{id}`"),
            });
        }
        Ok(Outcome::changed(format!("took the scene `{name}` away with {tracks} track(s)"))
            .with_data(json!({ "scene": id, "name": name, "tracks": tracks })))
    }
}

/// **Toggle** a bookmark on a scene at a point in time.
///
/// A bookmark at a time that has none is added; the same command at a
/// time that has one takes it away. A time before the start of the scene
/// or past its end is refused.
#[derive(Command)]
#[command(
    id = "art.scene.bookmark",
    label = "Bookmark",
    area = "art",
    layer = "art",
    icon = "bookmark",
    mutates,
    undoable
)]
pub struct BookmarkScene {
    /// The scene.
    pub scene: NodeRef,
    /// The time of the bookmark, in ticks from the start of the scene.
    pub at: Number,
    /// What the bookmark is called, when it is added.
    pub note: Option<Text>,
}

impl BookmarkScene {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.scene.0;
        let at = crate::whole(self.at, "art.scene.bookmark", "a bookmark time")?;
        let Some(node) = session.document().node(id) else {
            return Err(EngineError::Failed {
                id: "art.scene.bookmark".to_string(),
                message: format!("there is no scene `{id}`"),
            });
        };
        if node.kind != "art.scene" {
            return Err(EngineError::Failed {
                id: "art.scene.bookmark".to_string(),
                message: format!("`{id}` is not a scene"),
            });
        }
        let end = scene_end(node);
        if at > end {
            return Err(EngineError::Failed {
                id: "art.scene.bookmark".to_string(),
                message: format!("the scene ends at {end} ticks and a bookmark at {at} is past its end"),
            });
        }
        let note = self.note.as_ref().map(|note| note.0.trim().to_string()).filter(|note| !note.is_empty());

        let existing: Vec<serde_json::Value> = node
            .data
            .get("bookmarks")
            .and_then(|bookmarks| bookmarks.as_array())
            .cloned()
            .unwrap_or_default();
        let mut bookmarks: Vec<(u64, Option<String>)> = Vec::with_capacity(existing.len() + 1);
        let mut removed = false;
        for bookmark in existing {
            let time = bookmark.get("time").and_then(|time| time.as_u64());
            let Some(time) = time else { continue };
            if time == at {
                removed = true;
                continue;
            }
            let note = bookmark.get("note").and_then(|note| note.as_str()).map(str::to_string);
            bookmarks.push((time, note));
        }
        if !removed {
            bookmarks.push((at, note));
        }
        bookmarks.sort_by_key(|(time, _)| *time);
        let bookmarks: Vec<serde_json::Value> = bookmarks
            .iter()
            .map(|(time, note)| match note {
                Some(note) => json!({ "time": time, "note": note }),
                None => json!({ "time": time }),
            })
            .collect();
        let Some(scene) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: "art.scene.bookmark".to_string(),
                message: format!("there is no scene `{id}`"),
            });
        };
        scene.data["bookmarks"] = json!(bookmarks.clone());
        let bookmarked = !removed;
        Ok(Outcome::changed(format!("the bookmark at {at} is {}", if bookmarked { "set" } else { "gone" }))
            .with_data(json!({ "scene": id, "at": at, "bookmarks": bookmarks, "bookmarked": bookmarked })))
    }
}

/// The **end** of a scene: the end of the longest of its tracks.
///
/// It is derived: an element that moves changes it, and nobody writes it
/// down.
fn scene_end(scene: &craftkit_sdk::Node) -> u64 {
    scene
        .children
        .iter()
        .filter(|child| child.kind.starts_with("art.track."))
        .filter_map(|track| {
            track
                .children
                .iter()
                .filter(|child| child.kind.starts_with("art.element."))
                .filter_map(|element| {
                    let start = element.data.get("start").and_then(|start| start.as_u64())?;
                    Some(start.saturating_add(crate::timeline_duration(element)))
                })
                .max()
        })
        .max()
        .unwrap_or(0)
}
