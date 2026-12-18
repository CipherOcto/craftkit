//! The **playlist a track plays**: selecting which take is its own, and
//! promoting a take into the one it plays.
//!
//! A track holds several **playlists** — the alternative takes of the
//! same track — and one of them is the one it plays. `sound.playlist.active`
//! already writes that fact from the takes family by name; the tree's
//! track command selects by a name, and promoting copies the material of
//! an alternate playlist into the one the track plays, so that the range
//! is on the track's own take and the alternate one is left as it was.
//!
//! # What the port found
//!
//! - **The tree selects a playlist by an index or a name; here by a
//!   name.** The tree's `track.playlist_select` takes a track, an index
//!   or a name, and sets the active playlist; here the take is named,
//!   because a name is what a person says. The fact is the track's
//!   `active_playlist`, the same field the takes family writes.
//! - **Promoting copies the range into the active playlist.** The tree's
//!   `track.playlist_promote` copies the clips of the alternate playlist
//!   inside a range into the playlist the track plays, at the range's
//!   start. Here the range may be left out — the whole playlist is
//!   promoted — and a playlist that is not on the track, or that is the
//!   active one already, is **refused** by name.
//! - **A promotion of nothing is refused.** A range with no material in
//!   it has nothing to promote, and it is refused rather than making an
//!   empty change.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Text};

use crate::clipboard::{clips_of_playlist, copy_of_clip};
use crate::{TrackPayload, active_playlist};

/// The track named by `track`, which must be a track.
fn track_of(session: &craftkit_sdk::Session, id: &str, track: u64) -> Result<(), EngineError> {
    match session.document().node(track) {
        Some(node) if node.kind == "sound.track" => Ok(()),
        Some(node) => Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{track}` is a `{}` and not a track", node.kind),
        }),
        None => {
            Err(EngineError::Failed { id: id.to_string(), message: format!("there is no track `{track}`") })
        }
    }
}

/// A playlist of a track, by its name.
fn playlist_of(
    session: &craftkit_sdk::Session,
    id: &str,
    track: u64,
    name: &str,
) -> Result<u64, EngineError> {
    let node = session.document().node(track).ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!("there is no track `{track}`"),
    })?;
    node.children
        .iter()
        .find(|child| child.kind == "sound.playlist" && child.name == name)
        .map(|child| child.id)
        .ok_or_else(|| EngineError::Failed {
            id: id.to_string(),
            message: format!("the track `{track}` has no playlist called `{name}`"),
        })
}

commands! {
    /// **Select** the playlist a track plays.
    ///
    /// The track's playlist with the name given becomes the one the
    /// track plays, and the takes family reads the same fact. A track
    /// that is not there, a node that is not a track and a playlist the
    /// track does not have are **refused** by name, and nothing is
    /// written before the check.
    sound.track.playlist.select {
        area: "sound",
        layer: "sound",
        icon: "check",
        mutates,
        undoable,
        menu: ("Track", "Playlist"),
        params: {
            /// The track whose playlist is selected.
            track: NodeRef,
            /// The playlist that is played: its name.
            playlist: Text,
        },
        run: {
            let id = "sound.track.playlist.select".to_string();
            let track = self.track.0;
            track_of(session, &id, track)?;
            let name = self.playlist.0.trim().to_string();
            playlist_of(session, &id, track, &name)?;
            let node = session.document().node(track).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no track `{track}`"),
            })?;
            let mut payload = TrackPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            payload.active_playlist = Some(name.clone());
            let data = payload.to_json();
            if let Some(node) = session.document_mut()?.node_mut(track) {
                node.data = data;
            }
            Ok(Outcome::changed(format!("the track `{track}` plays the playlist `{name}`"))
                .with_data(json!({ "track": track, "playlist": name })))

        }
    }

    /// **Promote** a playlist of a track into the one it plays.
    ///
    /// The clips of the named playlist inside the range — the whole
    /// playlist without a range — are copied into the track's active
    /// playlist at the range's start. The alternate playlist is left as
    /// it was. A playlist the track does not have, the active playlist
    /// itself and a range with no material in it are **refused** by
    /// name.
    sound.track.playlist.promote {
        area: "sound",
        layer: "sound",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Track", "Playlist"),
        params: {
            /// The track whose playlist is promoted.
            track: NodeRef,
            /// The playlist that is promoted: its name.
            playlist: Text,
            /// Where the range starts, in samples. The whole playlist
            /// without it.
            start: Option<Number>,
            /// Where the range ends, in samples.
            end: Option<Number>,
        },
        run: {
            let id = "sound.track.playlist.promote".to_string();
            let track = self.track.0;
            track_of(session, &id, track)?;
            let name = self.playlist.0.trim().to_string();
            let from = playlist_of(session, &id, track, &name)?;
            let to = {
                let node = session.document().node(track).ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no track `{track}`"),
                })?;
                active_playlist(session.document(), node)
            };
            let Some(to) = to else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the track `{track}` has no playlist to promote into"),
                });
            };
            if to == from {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the playlist `{name}` is the track's active playlist already"),
                });
            }
            let clips = clips_of_playlist(session, from);
            let mut last = 0_i64;
            for (_, payload) in &clips {
                last = last.max(payload.start.max(0) + payload.length.max(0));
            }
            let start = match self.start {
                Some(start) => crate::samples(start.0, "where the range starts")?,
                None => 0,
            };
            let end = match self.end {
                Some(end) => crate::samples(end.0, "where the range ends")?,
                None => last,
            };
            if end <= start {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the range ends at {end} and starts at {start}"),
                });
            }
            let mut made = Vec::new();
            for (clip_id, payload) in &clips {
                let Some(mut copy) = copy_of_clip(payload, start, end) else { continue };
                let clip_name = session
                    .document()
                    .node(*clip_id)
                    .map(|node| node.name.clone())
                    .unwrap_or_else(|| format!("clip {clip_id}"));
                copy.start += start;
                let placed = session.document_mut()?.add_node_with_under(
                    Some(to),
                    clip_name,
                    "sound.clip",
                    None,
                    copy.to_json(),
                );
                if let Some(source) = copy.source {
                    session
                        .document_mut()?
                        .add_relation(craftkit_sdk::Relation::new(placed, source, "source"));
                }
                made.push(placed);
            }
            if made.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "there is no material in the range from {start} to {end} to promote"
                    ),
                });
            }
            let length = end - start;
            Ok(Outcome::changed(format!(
                "promoted {} clip(s) from `{name}` into the track's playlist",
                made.len()
            ))
            .with_data(json!({
                "track": track,
                "from": from,
                "to": to,
                "clips": made,
                "length": length,
            })))

        }
    }
}
