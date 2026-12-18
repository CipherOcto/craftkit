//! **A lane of automation copied** from one owner to another: a track's
//! curve becomes a lane of its own on a send.
//!
//! The copy is a **lane of its own**: the source lane is not moved and
//! not changed, and the send holds a lane of the same parameter with the
//! same breakpoints. A send that already has a lane of that parameter
//! takes the copied points; a track that has no lane of the parameter
//! asked for is **refused** by name, and so is a send that is not on the
//! track.
//!
//! # What the port found
//!
//! - **The tree copies the track's volume lane onto a send.** Its
//!   `automation.copy_to_send` takes the selected tracks and a send
//!   slot, and writes the track's volume breakpoints into the send-level
//!   lane. Here a lane is a node under its owner and a send is a node of
//!   its own, so the copy names the track and the send, and the lane it
//!   copies is named — the volume lane without a name.
//! - **The copy is a second owner's lane.** The source lane keeps its
//!   own breakpoints under the track, and the send gets a lane node of
//!   its own, so undoing one leaves the other alone.
//! - **A copy of nothing is refused.** A track that has no lane of the
//!   parameter asked for has nothing to copy, and it is refused by name
//!   rather than making an empty lane on the send.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

use crate::mixer::{LanePayload, lanes_of};
use crate::timeline::parent_of;

commands! {
    /// **Copy a track's automation** onto a send, as a lane of its own.
    ///
    /// The track's lane of the parameter asked for — the volume lane
    /// without a name — is copied onto the send: a lane under the send
    /// holds the same parameter and the same breakpoints. The lane on
    /// the track is **unchanged**. A track with no lane of that
    /// parameter, a send that is not on the track, and a node that is
    /// not a track or a send are **refused** by name.
    sound.send.automation.copy {
        area: "sound",
        layer: "sound",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Edit", "Automation"),
        params: {
            /// The track whose lane is copied.
            track: NodeRef,
            /// The send the lane is copied onto.
            send: NodeRef,
            /// Which parameter's lane is copied: `volume` without it.
            param: Option<Text>,
        },
        run: {
            let id = "sound.send.automation.copy".to_string();
            let track = self.track.0;
            let send = self.send.0;
            match session.document().node(track) {
                Some(node) if node.kind == "sound.track" => {}
                Some(node) => {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "the node `{track}` is a `{}` and not a track",
                            node.kind
                        ),
                    });
                }
                None => {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("there is no track `{track}`"),
                    });
                }
            }
            match session.document().node(send) {
                Some(node) if node.kind == "sound.send" => {}
                Some(node) => {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("the node `{send}` is a `{}` and not a send", node.kind),
                    });
                }
                None => {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("there is no send `{send}`"),
                    });
                }
            }
            if parent_of(session.document(), send).map(|parent| parent.id) != Some(track) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the send `{send}` is not on the track `{track}`"),
                });
            }
            let param = self
                .param
                .as_ref()
                .map(|param| param.0.trim().to_string())
                .filter(|param| !param.is_empty())
                .unwrap_or_else(|| "volume".to_string());
            let source = lanes_of(session.document(), track)
                .into_iter()
                .find(|(_, lane)| lane.param == param)
                .map(|(_, lane)| lane);
            let Some(source) = source else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the track `{track}` has no `{param}` lane to copy"),
                });
            };
            let payload = LanePayload { param: param.clone(), points: source.points.clone(), mode: source.mode.clone() };
            // The send's lane of the parameter, if it has one, takes the
            // copied points; a send without one gets a lane of its own.
            let existing = session
                .document()
                .walk()
                .filter(|node| node.kind == "sound.lane")
                .find(|node| {
                    parent_of(session.document(), node.id).map(|parent| parent.id) == Some(send)
                        && node.data.get("param").and_then(|param| param.as_str())
                            == Some(param.as_str())
                })
                .map(|node| node.id);
            let (lane, created) = match existing {
                Some(lane) => {
                    if let Some(node) = session.document_mut()?.node_mut(lane) {
                        node.data = payload.to_json();
                    }
                    (lane, false)
                }
                None => {
                    let lane = session.document_mut()?.add_node_with_under(
                        Some(send),
                        format!("{param} automation"),
                        "sound.lane",
                        None,
                        payload.to_json(),
                    );
                    (lane, true)
                }
            };
            Ok(Outcome::changed(format!(
                "copied the `{param}` automation of the track `{track}` onto the send `{send}`"
            ))
            .with_data(json!({
                "lane": lane,
                "created": created,
                "track": track,
                "send": send,
                "param": param,
                "points": payload.points,
            })))

        }
    }
}
