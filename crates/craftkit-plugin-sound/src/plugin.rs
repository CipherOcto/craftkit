//! The **state** of a plug-in: the bytes a plugin keeps in the session, on
//! its insert.
//!
//! A plug-in tells its host what it is doing as opaque bytes, and the
//! session keeps those bytes so that a new instance is restored to what it
//! was. The document is JSON, so the bytes are carried as base64 text on
//! the insert's own payload, and an insert that names no state holds none —
//! clearing is leaving the state out, and not storing zero bytes.
//!
//! # What the port found
//!
//! - **The tree addresses a slot; here an insert is a node.** The tree's
//!   `mix.insert_state` names a track and a slot — a number, a letter, or
//!   `instrument` — and fills the slot the chain holds. Here an insert is
//!   a node of its own and the command names it, the way the battery's
//!   other insert commands do.
//! - **The tree's state is bytes; the document is JSON.** The tree stores
//!   the decoded bytes on the insert and says how many there were. Here
//!   the base64 text is kept on the payload, after it has been decoded to
//!   prove it is base64 and re-encoded so that one state has one spelling,
//!   and the outcome says how many bytes it holds.
//! - **Storing the same state again changes nothing.** The tree does not
//!   modify the session when the state is already there; neither does this,
//!   so a plugin that reports an unchanged state does not make an undo step.
//! - **A state has a size, and it is bounded.** The tree's base64 reader
//!   refuses a blob that is too large; here the cap is named, and a state
//!   larger than the cap is refused before it is decoded.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text, bytes};

use crate::mixer::InsertPayload;

/// The largest plug-in state the battery keeps, in bytes.
///
/// A plug-in's state is opaque bytes and the tree does not put a number on
/// it beyond the reader's own cap; here it is named, so that a hostile or
/// runaway blob is refused before it is decoded and stored.
pub const MAX_PLUGIN_STATE_BYTES: usize = 16 * 1024 * 1024;

/// How many bytes a stored base64 state holds, and nothing at all reads as
/// zero bytes.
pub(crate) fn state_bytes(state: Option<&str>) -> usize {
    state.and_then(|text| bytes::decode(text).ok()).map_or(0, |decoded| decoded.len())
}

commands! {
    /// **Store the state** of a plug-in on its insert.
    ///
    /// The state is base64 text — the bytes the plug-in gave back — and it
    /// is kept on the insert's own payload, so that the session says what
    /// the plug-in's state is. Leaving the state out, or giving `null`,
    /// **clears** it: an insert with no state holds none, and not zero
    /// bytes. A state that is not base64, a state larger than
    /// `MAX_PLUGIN_STATE_BYTES`, an insert that is not there and a node
    /// that is not an insert are all **refused** by name.
    sound.plugin.state.set {
        area: "sound",
        layer: "sound",
        icon: "pencil",
        mutates,
        undoable,
        menu: ("Track", "Inserts"),
        params: {
            /// The insert whose plug-in state is stored.
            insert: NodeRef,
            /// The state as base64 text; leave it out to clear the state.
            state: Option<Text>,
        },
        run: {
            let id = "sound.plugin.state.set".to_string();
            let insert = self.insert.0;
            let Some(node) = session.document().node(insert) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no insert `{insert}`"),
                });
            };
            if node.kind != "sound.insert" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{insert}` is a `{}` and not an insert", node.kind),
                });
            }
            let state = match &self.state {
                None => None,
                Some(text) => {
                    let text = text.0.trim();
                    if text.len() > (MAX_PLUGIN_STATE_BYTES / 3 + 1) * 4 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the plug-in state is larger than {MAX_PLUGIN_STATE_BYTES} bytes"
                            ),
                        });
                    }
                    if text.is_empty() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a plug-in state is some bytes in base64, and this is empty; \
                                      leave the state out to clear it"
                                .to_string(),
                        });
                    }
                    let decoded = bytes::decode(text).map_err(|error| EngineError::Failed {
                        id: id.clone(),
                        message: format!("the plug-in state is not base64: {error}"),
                    })?;
                    if decoded.len() > MAX_PLUGIN_STATE_BYTES {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the plug-in state is larger than {MAX_PLUGIN_STATE_BYTES} bytes"
                            ),
                        });
                    }
                    Some(bytes::encode(&decoded))
                }
            };
            let mut payload = InsertPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            let plugin = payload.plugin.clone();
            let count = state.as_deref().map_or(0, |text| state_bytes(Some(text)));
            if payload.state == state {
                return Ok(Outcome::new(format!(
                    "the insert `{insert}` already holds this plug-in state"
                ))
                .with_data(json!({ "id": insert, "plugin": plugin, "bytes": count })));
            }
            payload.state = state;
            let data = payload.to_json();
            let Some(node) = session.document_mut()?.node_mut(insert) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no insert `{insert}`"),
                });
            };
            node.data = data;
            Ok(Outcome::changed(format!("the insert `{insert}` holds {count} bytes of plug-in state"))
                .with_data(json!({ "id": insert, "plugin": plugin, "bytes": count })))

        }
    }
}
