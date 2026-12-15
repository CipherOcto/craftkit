//! The **track** commands: mute, visibility and removal.
//!
//! A track is a lane of the timeline, and these three commands are the
//! properties of the lane itself rather than of what sits on it.
//!
//! # What the port found
//!
//! - **Muting is for a track that has sound.** A track of video may be
//!   muted and a track of audio may be muted; a track of text, of a
//!   graphic or of an effect has nothing to mute, and muting one is
//!   refused by name.
//! - **Hiding is for a track that is seen.** Every kind of track but the
//!   audio one may be hidden; an audio track is not drawn, so hiding it
//!   is refused by name.
//! - **A muted or hidden track keeps its elements.** The flag is on the
//!   lane: the elements are still on the timeline, and the timeline still
//!   measures them.
//! - **Removing a track takes its elements with it.** The elements are
//!   under the track, and a track that is not there is not a track whose
//!   elements are there either.
//!
//! # What it does not do
//!
//! - **The flag is a field of the node**, not a number in the payload:
//!   `muted` and `hidden` are the two flags every node of the tree has,
//!   and a track does not need a second spelling for them.
//! - **The command toggles when it is not given a value.** The upstream
//!   toggle flips the flag; here the flag may be given the value it is to
//!   have, and when it is not given the flag flips.

use craftkit_derive::Command;

use craftkit_sdk::{Bool, EngineError, NodeRef, Outcome, Session};

/// **Mute** a track, or say whether it is muted.
///
/// A track of video and a track of audio may be muted. A track that has
/// no sound to mute is refused by name.
#[derive(Command)]
#[command(
    id = "art.track.mute",
    label = "Mute",
    area = "art",
    layer = "art",
    icon = "mute",
    mutates,
    undoable
)]
pub struct MuteTrack {
    /// The track.
    pub track: NodeRef,
    /// Whether the track is muted. When it is not given, the flag flips.
    pub muted: Option<Bool>,
}

impl MuteTrack {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.track.0;
        let kind = track_kind(session, id, "art.track.mute")?;
        if !matches!(kind.as_str(), "art.track.video" | "art.track.audio") {
            return Err(EngineError::Failed {
                id: "art.track.mute".to_string(),
                message: format!("a track of kind `{kind}` has no sound to mute"),
            });
        }
        let muted = {
            let Some(node) = session.document_mut()?.node_mut(id) else {
                return Err(EngineError::Failed {
                    id: "art.track.mute".to_string(),
                    message: format!("there is no track `{id}`"),
                });
            };
            node.muted = self.muted.map(|muted| muted.0).unwrap_or(!node.muted);
            node.muted
        };
        Ok(Outcome::changed(format!("the track {id} is {}", if muted { "muted" } else { "not muted" }))
            .with_data(craftkit_sdk::serde_json::json!({ "track": id, "muted": muted })))
    }
}

/// **Hide** a track, or say whether it is hidden.
///
/// Every kind of track but the audio one may be hidden. A hidden track
/// keeps its elements: they are still on the timeline, and the timeline
/// still measures them.
#[derive(Command)]
#[command(
    id = "art.track.visibility",
    label = "Visibility",
    area = "art",
    layer = "art",
    icon = "eye",
    mutates,
    undoable
)]
pub struct VisibilityTrack {
    /// The track.
    pub track: NodeRef,
    /// Whether the track is hidden. When it is not given, the flag flips.
    pub hidden: Option<Bool>,
}

impl VisibilityTrack {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.track.0;
        let kind = track_kind(session, id, "art.track.visibility")?;
        if kind == "art.track.audio" {
            return Err(EngineError::Failed {
                id: "art.track.visibility".to_string(),
                message: "a track of audio is not drawn, so hiding it says nothing".to_string(),
            });
        }
        let hidden = {
            let Some(node) = session.document_mut()?.node_mut(id) else {
                return Err(EngineError::Failed {
                    id: "art.track.visibility".to_string(),
                    message: format!("there is no track `{id}`"),
                });
            };
            node.hidden = self.hidden.map(|hidden| hidden.0).unwrap_or(!node.hidden);
            node.hidden
        };
        Ok(Outcome::changed(format!("the track {id} is {}", if hidden { "hidden" } else { "shown" }))
            .with_data(craftkit_sdk::serde_json::json!({ "track": id, "hidden": hidden })))
    }
}

/// **Remove** a track, and its elements with it.
#[derive(Command)]
#[command(
    id = "art.track.remove",
    label = "Remove",
    area = "art",
    layer = "art",
    icon = "minus",
    mutates,
    undoable
)]
pub struct RemoveTrack {
    /// The track to take away.
    pub track: NodeRef,
}

impl RemoveTrack {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.track.0;
        let kind = track_kind(session, id, "art.track.remove")?;
        let elements = session
            .document()
            .node(id)
            .map(|track| track.children.iter().filter(|child| child.kind.starts_with("art.element.")).count())
            .unwrap_or(0);
        if !session.document_mut()?.remove_node(id) {
            return Err(EngineError::Failed {
                id: "art.track.remove".to_string(),
                message: format!("there is no track `{id}`"),
            });
        }
        Ok(Outcome::changed(format!("took the track {id} away with {elements} element(s)"))
            .with_data(craftkit_sdk::serde_json::json!({ "track": id, "kind": kind, "elements": elements })))
    }
}

/// The kind of a track, and a refusal when the node is not one.
fn track_kind(session: &Session, id: u64, command: &str) -> Result<String, EngineError> {
    let Some(node) = session.document().node(id) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no track `{id}`"),
        });
    };
    if !node.kind.starts_with("art.track.") {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("`{id}` is not a track"),
        });
    }
    Ok(node.kind.clone())
}
