//! The **gain** of a clip: how loud the clip is.
//!
//! The tree's sound editor has a gain on every clip, and a command to
//! set it, a pair of commands to nudge it and a third to bypass it. The
//! v2 sound battery had a **gain field** in the clip's payload and
//! nothing that set it — every clip was played at unity, whatever the
//! document said.
//!
//! # What the gain is
//!
//! A level in **decibels**, from minus one hundred and forty-four to
//! thirty-six. It is the level of the clip itself: the track's trim
//! and the track's automation are other things, and a clip that is
//! loud and a track that is quiet are two different facts.
//!
//! # The tree clamps and this tree refuses
//!
//! The tree's `clip.gain` takes any number and **clamps** it into the
//! range: a gain of a hundred decibels becomes thirty-six, and a gain
//! of minus a thousand becomes minus one hundred and forty-four. A
//! gain asked for as a hundred decibels is not a gain, so here it is
//! **refused** (§ the kit's own rule: a bound is not negotiable, and a
//! refusal never truncates).
//!
//! # The tree's bypass is a reset and this one is a bypass
//!
//! The tree's `clip.gain_bypass` sets the clip's gain to zero and
//! throws the old gain away — the clip plays as it is, and the gain
//! that was there is gone for good. That is a **reset**, and the name
//! says otherwise.
//!
//! Here the gain is **bypassed** and **kept**: the clip plays as it is
//! while the bypass is on, and the gain comes back when the bypass is
//! taken off. A flag says it, and the flag is in the clip's payload,
//! so a file says whether the gain was in the path.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Text};

use crate::ClipPayload;

/// The quietest a clip may be, in decibels.
///
/// Minus one hundred and forty-four is the tree's own floor: it is
/// below anything anybody can hear, and a clip that is quieter than
/// that is silent.
pub(crate) const MIN_GAIN_DB: f64 = -144.0;

/// The loudest a clip may be, in decibels.
pub(crate) const MAX_GAIN_DB: f64 = 36.0;

commands! {
    /// **Set the gain** of clips.
    ///
    /// The gain is set absolutely — `db` — or by a change — `delta_db` —
    /// and one of the two is needed: a command with neither does not know
    /// what the gain should be.
    ///
    /// A gain outside the range is **refused** and the clips keep the gain
    /// they had: the tree's command clamps such a gain into the range, and
    /// a gain asked for as a hundred decibels is not a gain. A **change**
    /// that would take a clip out of the range is refused as well, because
    /// the change is what was asked for and the result is not a gain.
    sound.clip.gain {
        area: "sound",
        layer: "sound",
        icon: "sound",
        mutates,
        undoable,
        menu: ("Clip", "Gain"),
        params: {
            /// The clips to set the gain of: their ids.
            clips: serde_json::Value,
            /// The gain, in decibels.
            db: Option<Number>,
            /// The change in the gain, in decibels.
            delta_db: Option<Number>,
        },
        run: {
            let id = "sound.clip.gain".to_string();
            let clips = crate::clip_ids_of(&self.clips, &id)?;
            let (absolute, delta) = match (self.db, self.delta_db) {
                (Some(db), _) => (Some(db.0), None),
                (None, Some(delta)) => (None, Some(delta.0)),
                (None, None) => {
                    return Err(EngineError::Failed {
                        id,
                        message: "the gain in decibels, or the change in it, is needed".to_string(),
                    });
                }
            };
            if let Some(value) = absolute
                && !value.is_finite()
            {
                return Err(EngineError::Failed { id, message: "a gain is a number of decibels".to_string() });
            }
            if let Some(value) = delta
                && !value.is_finite()
            {
                return Err(EngineError::Failed {
                    id,
                    message: "a change in the gain is a number of decibels".to_string(),
                });
            }
            let mut set = 0;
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
                let mut payload = ClipPayload::from_json(&node.data)
                    .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
                let gain = match absolute {
                    Some(gain) => gain,
                    None => payload.gain_db + delta.unwrap_or(0.0),
                };
                if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "a gain is from {MIN_GAIN_DB} to {MAX_GAIN_DB} decibels, and {gain} is not one"
                        ),
                    });
                }
                if gain == payload.gain_db {
                    continue;
                }
                payload.gain_db = gain;
                if let Some(node) = session.document_mut()?.node_mut(*clip) {
                    node.data = payload.to_json();
                }
                set += 1;
            }
            if set == 0 {
                return Ok(Outcome::new("the clips are at that gain already"));
            }
            Ok(Outcome::changed(format!("the gain of {set} clips is set"))
                .with_data(serde_json::json!({ "clips": set })))

        }
    }

    /// **Bypass the gain** of clips.
    ///
    /// While the bypass is on, the clip plays as it is: the gain is not in
    /// the path. The gain itself is **kept**, so taking the bypass off
    /// brings it back — the tree's bypass throws the gain away, which is a
    /// reset and not a bypass.
    ///
    /// Without a bypass given, the bypass is **toggled**.
    sound.clip.gain.bypass {
        area: "sound",
        layer: "sound",
        icon: "sound",
        mutates,
        undoable,
        menu: ("Clip", "Bypass Gain"),
        params: {
            /// The clips to bypass the gain of: their ids.
            clips: serde_json::Value,
            /// Whether the gain is bypassed. Without it, the bypass is toggled.
            bypassed: Option<Bool>,
        },
        run: {
            let id = "sound.clip.gain.bypass".to_string();
            let clips = crate::clip_ids_of(&self.clips, &id)?;
            let mut set = 0;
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
                let mut payload = ClipPayload::from_json(&node.data)
                    .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
                let bypassed = self.bypassed.map(|bypassed| bypassed.0).unwrap_or(!payload.gain_bypassed);
                if bypassed == payload.gain_bypassed {
                    continue;
                }
                payload.gain_bypassed = bypassed;
                if let Some(node) = session.document_mut()?.node_mut(*clip) {
                    node.data = payload.to_json();
                }
                set += 1;
            }
            if set == 0 {
                return Ok(Outcome::new("the clips are as they are"));
            }
            Ok(Outcome::changed(format!("the gain of {set} clips is bypassed"))
                .with_data(serde_json::json!({ "clips": set })))

        }
    }

    /// **Render the gain** of a clip into its audio.
    ///
    /// The clip is rendered **as it is played**: its source, its stretch,
    /// its pitch, its processes, its level curve and its gain are written
    /// into a new sound in the directory, and the clip then plays that
    /// sound at unity — the gain, the curve, the stretch, the pitch and
    /// the processes are in the audio now, and leaving any of them on the
    /// clip would apply it twice.
    ///
    /// The **fades** are not rendered: a fade stays on the clip, and the
    /// rendered audio is the clip before its fades.
    ///
    /// A clip that is not there, a node that is not a clip, a clip that
    /// plays no source, a muted clip, a clip whose gain is bypassed, a
    /// clip that is not in the active take and an empty directory are all
    /// **refused**, and nothing is written before every check.
    sound.clip.gain.render {
        area: "sound",
        layer: "sound",
        icon: "sound",
        mutates,
        undoable,
        menu: ("Clip", "Render Gain"),
        params: {
            /// The clip whose gain is rendered into its audio.
            clip: NodeRef,
            /// The directory the rendered sound is written into.
            directory: Text,
        },
        run: {
            let id = "sound.clip.gain.render".to_string();
            let clip = self.clip.0;
            let Some(node) = session.document().node(clip) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no clip `{clip}`"),
                });
            };
            if node.kind != "sound.clip" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{clip}` is a `{}` and not a clip", node.kind),
                });
            }
            let payload = ClipPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            if payload.source.is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip `{clip}` plays no source: there is nothing to render"),
                });
            }
            if payload.muted {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the clip `{clip}` is muted and plays nothing"),
                });
            }
            if payload.gain_bypassed {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the gain of the clip `{clip}` is bypassed: there is no gain in the path to render"
                    ),
                });
            }
            if payload.length <= 0 {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip `{clip}` has no length to render"),
                });
            }
            let directory = self.directory.0.clone();
            if directory.trim().is_empty() {
                return Err(EngineError::Failed { id, message: "a directory is a path".to_string() });
            }
            std::fs::create_dir_all(&directory).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the directory `{directory}` cannot be made: {error}"),
            })?;
            let document = session.document().clone();
            let Some(track) = crate::timeline::track_of(&document, node).map(|track| track.id) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip `{clip}` is not on a track: there is nothing to render"),
                });
            };
            // The clip is heard only when it is in the track's active take.
            if let Some(active) = document.node(track).and_then(|track| crate::active_playlist(&document, track))
                && crate::timeline::parent_of(&document, clip).map(|playlist| playlist.id) != Some(active)
            {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the clip `{clip}` is not in the track's active take: it is not played"),
                });
            }
            // The clip is **rendered alone**: the other clips of the
            // document are out of the render, and the clip's fades are out
            // of it too — a fade is a gain over the clip and stays on the
            // clip.
            let mut alone = document.clone();
            let others: Vec<u64> = alone
                .walk()
                .filter(|node| node.kind == "sound.clip" && node.id != clip)
                .map(|node| node.id)
                .collect();
            for other in others {
                alone.remove_node(other);
            }
            if let Some(node) = alone.node_mut(clip) {
                let mut bare = payload.clone();
                bare.fade_in = crate::FadePayload::none();
                bare.fade_out = crate::FadePayload::none();
                node.data = bare.to_json();
            }
            let mix = crate::mix_of(&alone, &id, Some(track))?;
            let channels = mix.channels.max(1) as usize;
            let Some((_, signal)) = mix.raw else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the track of the clip `{clip}` has no sound to render"),
                });
            };
            let frames = payload.length.max(0) as usize;
            let from = (payload.start.max(0) as usize).saturating_mul(channels);
            let to = from.saturating_add(frames.saturating_mul(channels));
            let mut rendered = vec![0.0_f32; frames.saturating_mul(channels)];
            let available_from = from.min(signal.len());
            let available_to = to.min(signal.len());
            if available_from < available_to {
                rendered[..available_to - available_from]
                    .copy_from_slice(&signal[available_from..available_to]);
            }
            // The **file**: the sound of the clip as it is played, written
            // into the directory.
            let name = format!("{}_gain", node.name);
            let path = crate::a_stem_path(&directory, &name);
            let bytes = craftkit_wav::write(mix.channels, mix.rate, &rendered);
            crate::write_file(&path, &bytes)?;
            // The **source** of the file, and the **asset** that carries it.
            let source_payload = crate::SourcePayload {
                path: path.clone(),
                channels: mix.channels as u32,
                frames: payload.length,
                sample_rate: mix.rate,
                peaks: Vec::new(),
            };
            let source = session
                .document_mut()?
                .add_node_with(path.clone(), "sound.source", None, source_payload.to_json());
            session.document_mut()?.add_asset(craftkit_sdk::Asset::new(path.clone(), "audio", None));
            // The clip plays the new source at **unity**.
            let mut rendered_payload = payload.clone();
            rendered_payload.source = Some(source);
            rendered_payload.offset = 0;
            rendered_payload.gain_db = 0.0;
            rendered_payload.gain_bypassed = false;
            rendered_payload.stretch = 1.0;
            rendered_payload.pitch_semitones = 0.0;
            rendered_payload.processes = Vec::new();
            if let Some(node) = session.document_mut()?.node_mut(clip) {
                node.data = rendered_payload.to_json();
            }
            // The clip's own **volume lane** is in the audio now.
            let mut removed = Vec::new();
            for (lane_id, lane) in crate::mixer::lanes_of(&document, clip) {
                if lane.param == "volume" {
                    session.document_mut()?.remove_node(lane_id);
                    removed.push(lane_id);
                }
            }
            Ok(Outcome::changed(format!("rendered the gain of the clip `{clip}` into `{path}`"))
                .with_data(serde_json::json!({
                    "clip": clip,
                    "source": source,
                    "path": path,
                    "frames": payload.length,
                    "channels": mix.channels,
                    "rate": mix.rate,
                    "removed": removed,
                })))

        }
    }
}
