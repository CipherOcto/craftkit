//! The **clip's own facts**: its colour, the capture of a range as a clip
//! and the regrouping of clips.
//!
//! A clip carries three facts of its own that the battery already had
//! no command for: the **colour** the timeline draws it with, the
//! **capture** that turns a range of a track's material into a clip, and
//! the **regroup** that puts a set of clips back into one group. Each is
//! a command of its own here.
//!
//! # What the port found
//!
//! - **The colour is the kit's appearance.** The tree keeps a colour
//!   array on the clip; the kit already says how every node is drawn —
//!   an appearance is the colour a node is filled with — so the colour
//!   of a clip is the appearance of the clip node, written `#rrggbb`
//!   the way a person writes one, and a colour that is not one is
//!   refused.
//! - **A capture is a range turned into a clip.** The tree's command
//!   renames the selected clips; here a capture makes new clips of the
//!   range's material and leaves the range as it was, because a capture
//!   is a copy of the material as a clip and not a change of it.
//! - **A regroup is a move between named groups.** The tree's group is a
//!   number and its regroup picks the number most of the clips already
//!   had; here a group is a named node, so a regroup moves the clips
//!   into the group named, or into the group most of them already
//!   belong to, and an emptied group goes.

use std::collections::BTreeMap;

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Appearance, Colour, EngineError, Fill, FormatValue, NodeRef, Number, Outcome, Text};

use crate::group::{GROUPED, GroupPayload, group_of};

commands! {
    /// Set a clip's **colour**.
    ///
    /// The colour is the **appearance** of the clip node: the kit
    /// already says how every node is drawn, and a clip's colour is the
    /// same fact under the clip's own name. The colour is written
    /// `#rrggbb` and a text that is not one is **refused**.
    sound.clip.color {
        area: "sound",
        layer: "sound",
        icon: "pencil",
        mutates,
        undoable,
        menu: ("Clip", "Color"),
        params: {
            /// The clip to colour.
            clip: NodeRef,
            /// Its colour, as `#rrggbb`.
            color: Text,
        },
        run: {
            let id = "sound.clip.color".to_string();
            let clip = self.clip.0;
            let Some(node) = session.document().node(clip) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{clip}`"),
                });
            };
            if node.kind != "sound.clip" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{clip}` is a `{}` and not a clip", node.kind),
                });
            }
            let colour = Colour::from_hex(&self.color.0)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let mut appearance = node.appearance.clone().unwrap_or_else(|| Appearance::filled(colour));
            appearance.fill = Fill::Solid(colour);
            let shown = appearance.to_json();
            let Some(node) = session.document_mut()?.node_mut(clip) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{clip}`"),
                });
            };
            node.appearance = Some(appearance);
            Ok(Outcome::changed(format!("the clip `{clip}` is coloured {}", self.color.0))
                .with_data(json!({ "clip": clip, "color": self.color.0, "appearance": shown })))

        }
    }

    /// **Capture** a range of a track's material as a clip.
    ///
    /// The range's material becomes new clips on the track, at the place
    /// given (the range's head without one), and the material the range
    /// was taken from is left as it was: a capture is a copy of the
    /// material as a clip and not a change of it. A range that holds no
    /// material is refused: there is nothing to capture.
    sound.clip.capture {
        area: "sound",
        layer: "sound",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Clip", "Capture"),
        params: {
            /// The track whose range is captured.
            track: NodeRef,
            /// Where the range starts, in samples.
            start: Option<Number>,
            /// Where the range ends, in samples.
            end: Option<Number>,
            /// Where the captured clips are put, in samples.
            at: Option<Number>,
            /// What to call the captured clip; the clip it came from without it.
            name: Option<Text>,
        },
        run: {
            let id = "sound.clip.capture".to_string();
            let track = self.track.0;
            let Some(node) = session.document().node(track) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no track `{track}`"),
                });
            };
            if node.kind != "sound.track" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{track}` is a `{}` and not a track", node.kind),
                });
            }
            let (start, end) = crate::range_of(session, track, &id, self.start, self.end)?;
            let copies = crate::copies_of_range(session, track, start, end);
            if copies.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no material in the range from {start} to {end} to capture"),
                });
            }
            let at = match self.at {
                Some(at) => crate::samples(at.0, "where the material is captured")?,
                None => start,
            };
            let playlist = crate::playlist_of(session, track, None)?;
            let mut made = Vec::with_capacity(copies.len());
            for (name, mut payload) in copies {
                payload.start += at;
                let name = match &self.name {
                    Some(name) => name.0.clone(),
                    None => name,
                };
                let placed = session.document_mut()?.add_node_with_under(
                    Some(playlist),
                    name,
                    "sound.clip",
                    None,
                    payload.to_json(),
                );
                if let Some(source) = payload.source {
                    session.document_mut()?.add_relation(craftkit_sdk::Relation::new(placed, source, "source"));
                }
                made.push(placed);
            }
            let length = end - start;
            Ok(Outcome::changed(format!("captured {} clip(s) from {start} to {end}", made.len())).with_data(
                json!({ "clips": made, "at": at, "length": length }),
            ))

        }
    }

    /// **Regroup** clips: put them back into one group.
    ///
    /// The clips go into the group named, or — when no name is given —
    /// into the group most of them already belong to, so that a person
    /// who regroups clips that were already in a group means to put them
    /// back together. A group that is left with no clips is **emptied**
    /// and goes. A set of clips that is in no group and names no group
    /// is refused, for there is no group to put them in.
    sound.clip.regroup {
        area: "sound",
        layer: "sound",
        icon: "group",
        mutates,
        undoable,
        menu: ("Clip", "Regroup"),
        params: {
            /// The clips to put back into one group: their ids.
            clips: serde_json::Value,
            /// The group to put them in; the one most of them are in without it.
            name: Option<Text>,
        },
        run: {
            let id = "sound.clip.regroup".to_string();
            let clips = crate::clip_ids_of(&self.clips, &id)?;
            if clips.len() < 2 {
                return Err(EngineError::Failed {
                    id,
                    message: "a group is two clips or more, and this is one".to_string(),
                });
            }
            for clip in &clips {
                let node = session.document().node(*clip).ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{clip}`"),
                })?;
                if node.kind != "sound.clip" {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the node `{clip}` is a `{}` and not a clip", node.kind),
                    });
                }
            }
            // The **group**: the one named, or the one most of the clips
            // already belong to. A named group that is not there is made.
            let (group, name) = match &self.name {
                Some(name) => {
                    let name = name.0.trim().to_string();
                    if name.is_empty() {
                        return Err(EngineError::Failed { id, message: "a group has a name".to_string() });
                    }
                    let group = match session
                        .document()
                        .walk()
                        .find(|node| node.kind == "sound.group" && node.name == name)
                        .map(|node| node.id)
                    {
                        Some(group) => group,
                        None => {
                            let group = session.document_mut()?.add_node(name.clone(), "sound.group", None);
                            if let Some(node) = session.document_mut()?.node_mut(group) {
                                node.data = GroupPayload::none().to_json();
                            }
                            group
                        }
                    };
                    (group, name)
                }
                None => {
                    let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
                    for clip in &clips {
                        if let Some(group) = group_of(session.document(), *clip) {
                            *counts.entry(group).or_default() += 1;
                        }
                    }
                    let Some((group, _)) = counts.iter().max_by_key(|(_, count)| **count) else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the clips are in no group, and no group is named".to_string(),
                        });
                    };
                    let group = *group;
                    let name = session
                        .document()
                        .node(group)
                        .map(|node| node.name.clone())
                        .unwrap_or_else(|| format!("group {group}"));
                    (group, name)
                }
            };
            for clip in &clips {
                session
                    .document_mut()?
                    .remove_relations(|relation| relation.from == *clip && relation.kind == GROUPED);
                session.document_mut()?.add_relation(craftkit_sdk::Relation::new(*clip, group, GROUPED));
            }
            crate::group::prune_empty_groups(session.document_mut()?);
            Ok(Outcome::changed(format!("the clips are back in the group `{name}`"))
                .with_data(json!({ "group": group, "name": name, "clips": clips.len() })))

        }
    }
}
