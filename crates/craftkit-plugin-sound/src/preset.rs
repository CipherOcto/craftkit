//! The **track preset**: a named set of the track's facts, and applying
//! one writes those facts.
//!
//! A preset is a file of JSON — a **name** and the track facts it holds —
//! and applying it writes the facts it holds into a track. The facts are
//! the track's own: its trim, its fader, its pan, its mute, its solo-safe
//! flag, its phase, its comment, its instrument and its timebase. A fact
//! the preset does not hold is left as it was; a preset that is not there
//! is **refused** by name, and so is a file that is not a track preset, a
//! fact it holds that is not a track's fact, and a fact whose value is not
//! one the track may hold.
//!
//! # What the port found
//!
//! - **The tree's preset is a file of its mixer; here it is a file of the
//!   track's facts.** The tree's `track.save_preset` writes a JSON file
//!   with a format marker, and `track.load_preset` applies it, replacing
//!   the track's mixer, inserts, sends and instrument while keeping the
//!   routing. Here a preset holds the track's own facts — the fields of
//!   the track's payload — and applying one writes the facts it holds.
//! - **The tree replaces; here applying overlays.** The tree's preset
//!   replaces the mixer it holds. Here a preset may hold a subset of the
//!   facts, and applying it writes the facts it holds and leaves the rest
//!   of the track as it was.
//! - **The tree clamps nothing here: a value a fact cannot hold is
//!   refused.** A trim outside its range, a fader outside its range, a
//!   pan outside minus one to one, an instrument the tree does not have
//!   and a timebase the battery does not know are refused, and the track
//!   keeps every fact it had.
//! - **A file that is not a preset is refused by the file's name.** A
//!   path that is not there, a file that is not JSON, a file with the
//!   wrong format marker, a preset with no name and a preset with an
//!   unknown field are refused before anything is written.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

use crate::TrackPayload;
use crate::instrument::INSTRUMENTS;
use crate::timebase::TIME_BASES;

/// The **format** marker of a track preset file.
const PRESET_FORMAT: &str = "craftkit-track-preset";

/// The largest track preset file the battery reads, in bytes.
const MAX_PRESET_BYTES: usize = 256 * 1024;

/// The facts a preset holds, in the order a preset is read.
const FACTS: [&str; 9] =
    ["trim_db", "fader_db", "pan", "mute", "solo_safe", "phase_invert", "comment", "instrument", "timebase"];

/// A number of a preset, checked for its range.
fn preset_number(
    id: &str,
    name: &str,
    value: &serde_json::Value,
    low: f64,
    high: f64,
    what: &str,
) -> Result<f64, EngineError> {
    let Some(number) = value.as_f64().filter(|number| number.is_finite()) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the track preset `{name}`'s `{what}` is a number"),
        });
    };
    if !(low..=high).contains(&number) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("a {what} is from {low} to {high}, and the track preset `{name}` says {number}"),
        });
    }
    Ok(number)
}

/// A true-or-false fact of a preset.
fn preset_bool(id: &str, name: &str, value: &serde_json::Value, what: &str) -> Result<bool, EngineError> {
    value.as_bool().ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!("the track preset `{name}`'s `{what}` is a true or false"),
    })
}

commands! {
    /// **Apply a track preset**: a named set of the track's facts.
    ///
    /// The preset is a file of JSON with the format marker
    /// `craftkit-track-preset` and a name; the facts it holds — `trim_db`,
    /// `fader_db`, `pan`, `mute`, `solo_safe`, `phase_invert`, `comment`,
    /// `instrument` and `timebase` — are written into the track, and the
    /// facts it does not hold are left as they were. A preset that is not
    /// there, a file that is not a track preset, a field that is not one
    /// of the track's facts, a value a fact cannot hold, a track that is
    /// not there and a node that is not a track are all **refused** by
    /// name, and nothing is written before every check.
    sound.track.preset.apply {
        area: "sound",
        layer: "sound",
        icon: "plus",
        mutates,
        undoable,
        menu: ("Track", "Presets"),
        params: {
            /// The track the preset is applied to.
            track: NodeRef,
            /// Where the preset file is.
            path: Text,
        },
        run: {
            let id = "sound.track.preset.apply".to_string();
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
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a preset names a file to read".to_string(),
                });
            }
            let metadata = std::fs::metadata(&path).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the preset `{path}` cannot be read: {error}"),
            })?;
            if metadata.len() as usize > MAX_PRESET_BYTES {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the preset `{path}` is larger than {MAX_PRESET_BYTES} bytes"),
                });
            }
            let bytes = std::fs::read(&path).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the preset `{path}` cannot be read: {error}"),
            })?;
            let value: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file `{path}` is not a track preset: {error}"),
                })?;
            let Some(table) = value.as_object() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file `{path}` is not a track preset: a preset is a table"),
                });
            };
            match table.get("format").and_then(|format| format.as_str()) {
                Some(format) if format == PRESET_FORMAT => {}
                other => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the file `{path}` is not a track preset: it says `{}` and a track preset \
                             says `{PRESET_FORMAT}`",
                            other.unwrap_or("nothing")
                        ),
                    });
                }
            }
            let Some(name) = table.get("name").and_then(|name| name.as_str()).map(str::trim) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file `{path}` is not a track preset: a preset has a name"),
                });
            };
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file `{path}` is not a track preset: a preset has a name"),
                });
            }
            for key in table.keys() {
                if key != "format" && key != "version" && key != "name" && !FACTS.contains(&key.as_str()) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the track preset `{name}` has a field `{key}` that is not one of the track's \
                             facts: the facts are {}",
                            FACTS.join(", ")
                        ),
                    });
                }
            }
            let mut payload = TrackPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            let mut written: Vec<String> = Vec::new();
            if let Some(value) = table.get("trim_db") {
                payload.trim_db = preset_number(&id, name, value, -144.0, 24.0, "trim")?;
                written.push("trim_db".to_string());
            }
            if let Some(value) = table.get("fader_db") {
                payload.fader_db = preset_number(&id, name, value, -144.0, 12.0, "fader")?;
                written.push("fader_db".to_string());
            }
            if let Some(value) = table.get("pan") {
                payload.pan = preset_number(&id, name, value, -1.0, 1.0, "pan")?;
                written.push("pan".to_string());
            }
            if let Some(value) = table.get("mute") {
                payload.mute = preset_bool(&id, name, value, "mute")?;
                written.push("mute".to_string());
            }
            if let Some(value) = table.get("solo_safe") {
                payload.solo_safe = preset_bool(&id, name, value, "solo_safe")?;
                written.push("solo_safe".to_string());
            }
            if let Some(value) = table.get("phase_invert") {
                payload.phase_invert = preset_bool(&id, name, value, "phase_invert")?;
                written.push("phase_invert".to_string());
            }
            if let Some(value) = table.get("comment") {
                if value.is_null() {
                    payload.comment = None;
                } else {
                    let Some(comment) = value.as_str() else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the track preset `{name}`'s `comment` is text or nothing"
                            ),
                        });
                    };
                    let comment = comment.trim();
                    payload.comment = if comment.is_empty() { None } else { Some(comment.to_string()) };
                }
                written.push("comment".to_string());
            }
            if let Some(value) = table.get("instrument") {
                if value.is_null() {
                    payload.instrument = None;
                } else {
                    let Some(instrument) = value.as_str() else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the track preset `{name}`'s `instrument` is a name or nothing"
                            ),
                        });
                    };
                    if !INSTRUMENTS.contains(&instrument) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the instrument `{instrument}` is not one the tree has: the instruments are {}",
                                INSTRUMENTS.join(", ")
                            ),
                        });
                    }
                    payload.instrument = Some(instrument.to_string());
                }
                written.push("instrument".to_string());
            }
            if let Some(value) = table.get("timebase") {
                let Some(timebase) = value.as_str() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the track preset `{name}`'s `timebase` is a name"),
                    });
                };
                if !TIME_BASES.contains(&timebase) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the timebase `{timebase}` is not one: a track counts its beats in {}",
                            TIME_BASES.join(" or ")
                        ),
                    });
                }
                payload.timebase = timebase.to_string();
                written.push("timebase".to_string());
            }
            let data = payload.to_json();
            let Some(node) = session.document_mut()?.node_mut(track) else {
                return Err(EngineError::Failed {
                    id: "sound.track.preset.apply".to_string(),
                    message: format!("there is no track `{track}`"),
                });
            };
            node.data = data;
            Ok(Outcome::changed(format!("the track `{track}` takes the preset `{name}`"))
                .with_data(json!({ "track": track, "name": name, "fields": written })))

        }
    }
}
