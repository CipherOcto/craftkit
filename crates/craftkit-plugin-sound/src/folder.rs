//! The **folder**: a group of tracks that the session names, and the name
//! is the fact.
//!
//! The tree's sound editor has a folder **track** — a track of its own
//! kind that holds the tracks under it in the track list. Here a folder
//! is a **node** of its own kind and the tracks in it point at it, the
//! way a clip points at its group: the tracks stay on their own rows
//! where they were, and the folder is the name the set is known by.
//!
//! # What the port found
//!
//! - **The tree's folder is a track; here a folder is a folder.** The
//!   tree's `track.move_to_new_folder` makes a track of the folder kind
//!   and moves the members under it in the list; here the tree has no
//!   track list of its own, so a folder is a node of kind `sound.folder`
//!   and the membership is an edge from the track to the folder.
//! - **The name is the fact.** The tree's folder names itself in its
//!   track record; here the folder's node name is its name, and putting
//!   tracks in a folder named by a name makes the folder if it is not
//!   there yet. A folder with no name is **refused**.
//! - **A track is in one folder.** The tree's track carries one folder
//!   field; here the track's edge to its old folder goes when it is put
//!   in a new one, and a track that is not there is **refused** by name.

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::serde_json;
use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::{Canvas, Document, EngineError, Node, Outcome, Point, Text};

/// The edge that says a track is in a folder.
///
/// It goes **from** the track **to** the folder, the way `sound.grouped`
/// goes from a clip to its group.
pub const FOLDERED: &str = "sound.foldered";

/// A **folder** of tracks.
///
/// It holds nothing: the tracks in a folder point at it and stay on
/// their own rows. It has no place — a folder is not anywhere, it is a
/// named set of tracks.
#[derive(NodeKind)]
#[node_kind(kind = "sound.folder", label = "Folder", layer = "sound", evaluates)]
pub struct FolderKind;

impl FolderKind {
    /// How a folder is drawn.
    ///
    /// Nothing: a folder is not a thing that is drawn, it is the name of
    /// a set of tracks.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn Canvas) {}

    /// Whether a point is inside a folder.
    ///
    /// Nothing: a folder is not anywhere.
    fn hit(_node: &Node, _document: &Document, _point: Point) -> bool {
        false
    }

    /// What a folder **means**, in the plan: the tracks in it.
    ///
    /// The members are **derived**: they are the edges that point at the
    /// folder, and they are worked out every time rather than kept.
    fn evaluate(node: &Node, document: &Document) -> Option<Json> {
        let members = members_of(document, node.id);
        Some(serde_json::json!({
            "name": node.name,
            "members": members,
            "size": members.len(),
        }))
    }
}

/// The tracks in a folder, in id order.
pub(crate) fn members_of(document: &Document, folder: u64) -> Vec<u64> {
    let mut members: Vec<u64> =
        document.relations_to(folder, Some(FOLDERED)).into_iter().map(|relation| relation.from).collect();
    members.sort_unstable();
    members
}

commands! {
    /// **Put tracks in a folder**, by its name.
    ///
    /// The folder is the one with that name, and it is made if it is not
    /// there yet. The tracks go into it, and a track is in **one**
    /// folder: a track that is put in a folder leaves the folder it was
    /// in. A folder with no name, a list that is not a list, a node that
    /// is not a track and a track that is not there are **refused** by
    /// name, and nothing is written before the check.
    sound.track.folder {
        area: "sound",
        layer: "sound",
        icon: "group",
        mutates,
        undoable,
        menu: ("Track", "Folder"),
        params: {
            /// The name of the folder.
            name: Text,
            /// The tracks to put in it: their ids.
            tracks: serde_json::Value,
        },
        run: {
            let id = "sound.track.folder".to_string();
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a folder needs a name".to_string() });
            }
            let Some(list) = self.tracks.as_array() else {
                return Err(EngineError::Failed {
                    id,
                    message: "the tracks are a list of their ids".to_string(),
                });
            };
            let mut tracks: Vec<u64> = Vec::new();
            for item in list {
                let Some(track) = item.as_u64() else {
                    return Err(EngineError::Failed {
                        id,
                        message: "a track's id is a number".to_string(),
                    });
                };
                if !tracks.contains(&track) {
                    tracks.push(track);
                }
            }
            for track in &tracks {
                match session.document().node(*track) {
                    Some(node) if node.kind == "sound.track" => {}
                    Some(node) => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the node `{track}` is a `{}` and not a track",
                                node.kind
                            ),
                        });
                    }
                    None => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("there is no track `{track}`"),
                        });
                    }
                }
            }
            // The folder: the one with that name, or a new one.
            let folder = match session
                .document()
                .walk()
                .find(|node| node.kind == "sound.folder" && node.name == name)
                .map(|node| node.id)
            {
                Some(folder) => folder,
                None => session.document_mut()?.add_node(name.clone(), "sound.folder", None),
            };
            for track in &tracks {
                // A track is in one folder: the edge it had goes, and the
                // new one comes.
                session.document_mut()?.remove_relations(|relation| {
                    relation.from == *track && relation.kind == FOLDERED
                });
                session
                    .document_mut()?
                    .add_relation(craftkit_sdk::Relation::new(*track, folder, FOLDERED));
            }
            Ok(Outcome::changed(format!("the tracks are in the folder `{name}`"))
                .with_data(serde_json::json!({
                    "folder": folder,
                    "name": name,
                    "tracks": tracks.len(),
                })))

        }
    }
}
