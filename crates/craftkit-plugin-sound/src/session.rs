//! The **session read from outside**: importing an audio file as a
//! source, writing the session out as text, checking that the media is
//! still there, inspecting what the document holds, and the window's own
//! state — its options and the views that are saved.
//!
//! Four commands read or register the session rather than edit it: the
//! import registers a file the battery read, the text and the inspect
//! answer with what the document holds, and the health check looks at the
//! files the document names. Three more set and read the window's own
//! state: the options are the session's fields, and a saved view is the
//! same facts under a name.
//!
//! # What the port found
//!
//! - **An imported file is a source that was read.** The tree's
//!   `file.import_audio` places the audio on a track at the same time;
//!   the battery's source commands already separate the source from the
//!   place, so an import here reads the file and registers the source it
//!   found — its channels, its frames and its own sample rate — and the
//!   placing is the separate `sound.clip.place` arc.
//! - **The text is the session's facts.** The tree writes the session as
//!   text for a person to read; here the text is the document's own
//!   facts — the date of the session's rate, its files, its tracks and
//!   their clips, its markers — and the same text may be written to a
//!   file when a path is given.
//! - **The health check looks at the files on the disk.** The tree checks
//!   its loaded audio pool for missing sources; here a source names a
//!   path, so the check is whether that path is still there, and it
//!   reports the ones that are not without touching the document.
//! - **The window's state is the session's.** The tree keeps the
//!   scrolling mode, the solo mode, the keyboard focus, the column views
//!   and the clip display options in its edit state beside the ruler and
//!   the counter. Here they are settings of the session beside those, so
//!   that a file says how it was looked at, and the battery owns them
//!   while the front end only reads them and applies them.
//! - **A saved view is those facts under a name.** The tree keeps its
//!   view state as flat flags and has no saved view of its own; here a
//!   view is the five facts the window has, kept in the session's own
//!   settings under the name the caller gave it, so a view that was saved
//!   is read back the same and a name that was never saved is refused.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{Bool, EngineError, Outcome, Session, Text};

use crate::{
    CLIP_DISPLAYS, COLUMN_VIEWS, KEYBOARD_FOCUSES, SCROLLING_MODES, SOLO_MODES, SoundView, SourcePayload,
    session_of, set_session, view_json,
};

commands! {
    /// **Import** an audio file as a source.
    ///
    /// The file is **read** within the battery's limits, and the source
    /// is registered with the channels, the frames and the sample rate
    /// the file itself holds — the same source `sound.source.add` makes,
    /// except that the file is opened and its shape is what it says it
    /// is. A file that is not a sound the kit reads is refused by name,
    /// and the bytes are not left in the document: the document names
    /// the file and carries it as an asset.
    sound.source.import {
        area: "sound",
        layer: "sound",
        icon: "plus",
        mutates,
        undoable,
        menu: ("File", "Import Audio"),
        params: {
            /// Where the audio file is.
            path: Text,
        },
        run: {
            let id = "sound.source.import".to_string();
            let path = self.path.0.clone();
            let sound = crate::read_sound(&id, &path)?;
            let payload = SourcePayload {
                path: path.clone(),
                channels: u32::from(sound.channels),
                frames: i64::try_from(sound.frames).unwrap_or(i64::MAX),
                sample_rate: sound.rate,
                peaks: Vec::new(),
            };
            let source = session.document_mut()?.add_node_with(
                path.clone(),
                "sound.source",
                None,
                payload.to_json(),
            );
            // The document says that it needs this file, the way the
            // source command does.
            session.document_mut()?.add_asset(craftkit_sdk::Asset::new(path.clone(), "audio", None));
            Ok(Outcome::changed(format!("imported `{path}` as a source")).with_data(
                serde_json::json!({
                    "id": source,
                    "path": path,
                    "channels": sound.channels,
                    "frames": sound.frames,
                    "sample_rate": sound.rate,
                }),
            ))

        }
    }

    /// The **session as text**: its facts, written out for a person to
    /// read.
    ///
    /// The text names the session's sample rate, its files, its tracks
    /// and the clips on them, and its markers. When a **path** is given
    /// the text is written into that file too; a file that is already
    /// there is refused unless `replace` says otherwise.
    sound.session.text {
        area: "sound",
        layer: "sound",
        icon: "list",
        params: {
            /// Where the text is written, if a file is wanted.
            path: Option<Text>,
            /// Whether an existing file may be written over.
            replace: Option<Bool>,
        },
        run: {
            let id = "sound.session.text".to_string();
            let text = session_text(session);
            if let Some(path) = &self.path {
                let path = path.0.clone();
                let replace = self.replace.as_ref().map(|replace| replace.0).unwrap_or(false);
                if std::path::Path::new(&path).exists() && !replace {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("the file `{path}` is there already; set replace to write it"),
                    });
                }
                std::fs::write(&path, text.as_bytes()).map_err(|error| EngineError::Failed {
                    id,
                    message: format!("the file `{path}` cannot be written: {error}"),
                })?;
            }
            Ok(Outcome::new(format!("the session is {} bytes of text", text.len()))
                .with_data(serde_json::json!({ "text": text, "bytes": text.len() })))

        }
    }

    /// The **health** of the session's media: whether the files its
    /// sources name are still there.
    ///
    /// A source names a path, and the file may have moved or gone. The
    /// check reports every source whose file is not on the disk and
    /// **changes nothing**: the document is left exactly as it was, and
    /// the answer says whether the media is healthy and why not.
    sound.health.read {
        area: "sound",
        layer: "sound",
        icon: "check",
        params: {
        },
        run: {
            let id = "sound.health.read".to_string();
            let mut sources = 0_usize;
            let mut issues = Vec::new();
            for node in session.document().walk().filter(|node| node.kind == "sound.source") {
                sources += 1;
                let payload = SourcePayload::from_json(&node.data)
                    .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
                if std::fs::metadata(&payload.path).is_err() {
                    issues.push(serde_json::json!({
                        "source": node.id,
                        "path": payload.path,
                        "message": format!("the file `{}` is not on the disk", payload.path),
                    }));
                }
            }
            let healthy = issues.is_empty();
            Ok(Outcome::new(format!("{sources} source(s) checked, {} issue(s)", issues.len()))
                .with_data(serde_json::json!({
                    "healthy": healthy,
                    "sources": sources,
                    "issue_count": issues.len(),
                    "issues": issues,
                })))

        }
    }

    /// **Inspect** the session: what the document holds.
    ///
    /// The summary answers with the counts — the tracks, the clips, the
    /// sources, the markers and the nodes — and the sample rate; the full
    /// detail adds the lists of tracks, clips and sources. A detail that
    /// is neither is **refused** by name.
    sound.session.inspect {
        area: "sound",
        layer: "sound",
        icon: "list",
        params: {
            /// How much to say: `summary` or `full`.
            detail: Option<Text>,
        },
        run: {
            let id = "sound.session.inspect".to_string();
            let full = match self.detail.as_ref().map(|detail| detail.0.trim()) {
                None | Some("summary") | Some("") => false,
                Some("full") => true,
                Some(other) => {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("the detail `{other}` is not one: `summary` or `full`"),
                    });
                }
            };
            let document = session.document();
            let settings = session_of(document);
            let mut nodes = 0_usize;
            let mut tracks = Vec::new();
            let mut clips = Vec::new();
            let mut sources = Vec::new();
            let mut markers = 0_usize;
            for node in document.walk() {
                nodes += 1;
                match node.kind.as_str() {
                    "sound.track" => {
                        tracks.push(serde_json::json!({ "id": node.id, "name": node.name }));
                    }
                    "sound.clip" => {
                        let start =
                            node.data.get("start").and_then(|start| start.as_i64()).unwrap_or(0);
                        let length =
                            node.data.get("length").and_then(|length| length.as_i64()).unwrap_or(0);
                        clips.push(serde_json::json!({
                            "id": node.id,
                            "name": node.name,
                            "start": start,
                            "length": length,
                        }));
                    }
                    "sound.source" => {
                        if let Ok(payload) = SourcePayload::from_json(&node.data) {
                            sources.push(serde_json::json!({
                                "id": node.id,
                                "path": payload.path,
                                "channels": payload.channels,
                                "frames": payload.frames,
                            }));
                        }
                    }
                    "sound.marker" => markers += 1,
                    _ => {}
                }
            }
            let mut data = serde_json::json!({
                "sample_rate": settings.sample_rate,
                "nodes": nodes,
                "tracks": tracks.len(),
                "clips": clips.len(),
                "sources": sources.len(),
                "markers": markers,
            });
            if full {
                data["track_list"] = serde_json::json!(tracks);
                data["clip_list"] = serde_json::json!(clips);
                data["source_list"] = serde_json::json!(sources);
            }
            Ok(Outcome::new(format!(
                "the session holds {} track(s), {} clip(s) and {} source(s)",
                tracks.len(),
                clips.len(),
                sources.len()
            ))
            .with_data(data))

        }
    }

    /// **Set the window's own options**: the scrolling mode, the solo
    /// mode, the keyboard focus, the column views and the clip display
    /// options.
    ///
    /// Every option is a setting of the session, so that a file says how
    /// it was looked at. A mode or a name the battery does not know is
    /// **refused** by name, and a list that holds a name twice or a name
    /// that is not one is refused too: the session keeps what it had.
    sound.session.options.set {
        area: "sound",
        layer: "sound",
        icon: "list",
        mutates,
        undoable,
        menu: ("Options", "Session"),
        params: {
            /// The scrolling mode: `none`, `after_playback`, `page`,
            /// `continuous` or `center`.
            scrolling: Option<Text>,
            /// The solo mode: `sip`, `afl` or `pfl`.
            solo_mode: Option<Text>,
            /// The keyboard focus: `commands`, `clips`, `groups` or `none`.
            keyboard_focus: Option<Text>,
            /// The column views the edit window shows: a list of their names.
            columns: Option<serde_json::Value>,
            /// The clip display options a clip shows: a list of their names.
            clip_display: Option<serde_json::Value>,
        },
        run: {
            let id = "sound.session.options.set".to_string();
            let mut settings = session_of(session.document());
            if let Some(scrolling) = &self.scrolling {
                let scrolling = scrolling.0.trim().to_string();
                if !SCROLLING_MODES.contains(&scrolling.as_str()) {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "the scrolling mode `{scrolling}` is not one: the modes are {}",
                            SCROLLING_MODES.join(", ")
                        ),
                    });
                }
                settings.scrolling = scrolling;
            }
            if let Some(solo_mode) = &self.solo_mode {
                let solo_mode = solo_mode.0.trim().to_string();
                if !SOLO_MODES.contains(&solo_mode.as_str()) {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "the solo mode `{solo_mode}` is not one: the modes are {}",
                            SOLO_MODES.join(", ")
                        ),
                    });
                }
                settings.solo_mode = solo_mode;
            }
            if let Some(keyboard_focus) = &self.keyboard_focus {
                let keyboard_focus = keyboard_focus.0.trim().to_string();
                if !KEYBOARD_FOCUSES.contains(&keyboard_focus.as_str()) {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "the keyboard focus `{keyboard_focus}` is not one: the focuses are {}",
                            KEYBOARD_FOCUSES.join(", ")
                        ),
                    });
                }
                settings.keyboard_focus = keyboard_focus;
            }
            if let Some(columns) = &self.columns {
                settings.columns = chosen_names(&id, columns, &COLUMN_VIEWS, "column")?;
            }
            if let Some(clip_display) = &self.clip_display {
                settings.clip_display =
                    chosen_names(&id, clip_display, &CLIP_DISPLAYS, "clip display option")?;
            }
            set_session(session.document_mut()?, &settings);
            Ok(Outcome::changed("the window's options are set".to_string()).with_data(
                serde_json::json!({
                    "scrolling": settings.scrolling,
                    "solo_mode": settings.solo_mode,
                    "keyboard_focus": settings.keyboard_focus,
                    "columns": settings.columns,
                    "clip_display": settings.clip_display,
                }),
            ))

        }
    }

    /// **Save** the window's own state as a view under a name.
    ///
    /// The five facts the window has now — the scrolling mode, the solo
    /// mode, the keyboard focus, the column views and the clip display
    /// options — are kept in the session under the name given. A view
    /// that was saved under the name is written over, and a name that is
    /// empty is **refused**.
    sound.view.save {
        area: "sound",
        layer: "sound",
        icon: "plus",
        mutates,
        undoable,
        menu: ("View", "Save View"),
        params: {
            /// The name the view is kept under.
            name: Text,
        },
        run: {
            let id = "sound.view.save".to_string();
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a saved view needs a name".to_string(),
                });
            }
            let mut settings = session_of(session.document());
            let view = SoundView {
                scrolling: settings.scrolling.clone(),
                solo_mode: settings.solo_mode.clone(),
                keyboard_focus: settings.keyboard_focus.clone(),
                columns: settings.columns.clone(),
                clip_display: settings.clip_display.clone(),
            };
            settings.views.insert(name.clone(), view.clone());
            set_session(session.document_mut()?, &settings);
            Ok(Outcome::changed(format!("the view `{name}` is saved"))
                .with_data(serde_json::json!({ "name": name, "view": view_json(&view) })))

        }
    }

    /// **List** the saved views, or read one back by its name.
    ///
    /// Without a name the answer is every saved view, in name order; with
    /// a name it is that view alone. A name that was never saved is
    /// **refused**, and the document is left as it was.
    sound.view.list {
        area: "sound",
        layer: "sound",
        icon: "list",
        params: {
            /// The name of one saved view to read back.
            view: Option<Text>,
        },
        run: {
            let id = "sound.view.list".to_string();
            let settings = session_of(session.document());
            if let Some(view) = &self.view {
                let name = view.0.trim();
                if name.is_empty() {
                    return Err(EngineError::Failed {
                        id,
                        message: "a saved view needs a name".to_string(),
                    });
                }
                let Some(saved) = settings.views.get(name) else {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("there is no saved view `{name}`"),
                    });
                };
                return Ok(Outcome::new(format!("the saved view `{name}`"))
                    .with_data(serde_json::json!({ "name": name, "view": view_json(saved) })));
            }
            let views: Vec<serde_json::Value> = settings
                .views
                .iter()
                .map(|(name, view)| {
                    let mut entry = view_json(view);
                    entry["name"] = serde_json::json!(name);
                    entry
                })
                .collect();
            Ok(Outcome::new(format!("{} saved view(s)", views.len())).with_data(
                serde_json::json!({ "count": views.len(), "views": views }),
            ))

        }
    }
}

/// The **names** a caller asked for, in the order they were given.
///
/// A list that is not a list, a name that is not a string, a name the
/// battery does not know and a name given twice are all **refused** by
/// name. The loop cannot run longer than the names there are: every turn
/// either adds a name that is one, or refuses.
fn chosen_names(
    id: &str,
    value: &serde_json::Value,
    allowed: &[&str],
    what: &str,
) -> Result<Vec<String>, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the {what} names are a list of names"),
        });
    };
    let mut names: Vec<String> = Vec::new();
    for item in list {
        let Some(name) = item.as_str() else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("a {what} is named by a string"),
            });
        };
        let name = name.trim();
        if !allowed.contains(&name) {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the {what} `{name}` is not one: the {what}s are {}", allowed.join(", ")),
            });
        }
        if names.iter().any(|kept| kept == name) {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("the {what} `{name}` is named twice"),
            });
        }
        names.push(name.to_string());
    }
    Ok(names)
}

/// The **session as text**: its facts, written out for a person to read.
fn session_text(session: &Session) -> String {
    let document = session.document();
    let settings = session_of(document);
    let name = document.data.get("name").and_then(|name| name.as_str()).unwrap_or("untitled");
    let mut out = String::new();
    out.push_str(&format!("SESSION NAME:\t{name}\n"));
    out.push_str(&format!("SAMPLE RATE:\t{}\n", settings.sample_rate));
    let tracks: Vec<_> = document.walk().filter(|node| node.kind == "sound.track").collect();
    let clips: Vec<_> = document.walk().filter(|node| node.kind == "sound.clip").collect();
    let sources: Vec<_> = document.walk().filter(|node| node.kind == "sound.source").collect();
    let markers: Vec<_> = document.walk().filter(|node| node.kind == "sound.marker").collect();
    out.push_str(&format!("# OF TRACKS:\t{}\n", tracks.len()));
    out.push_str(&format!("# OF CLIPS:\t{}\n", clips.len()));
    out.push_str(&format!("# OF AUDIO FILES:\t{}\n\n", sources.len()));
    out.push_str("F I L E S  I N  S E S S I O N\nFilename\tLocation\tChannels\tFrames\n");
    for node in &sources {
        if let Ok(payload) = SourcePayload::from_json(&node.data) {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                node.name, payload.path, payload.channels, payload.frames
            ));
        }
    }
    out.push_str("\nT R A C K  L I S T I N G\n");
    for track in &tracks {
        out.push_str(&format!("TRACK NAME:\t{}\n", track.name));
        out.push_str("CLIP NAME\tSTART\tLENGTH\n");
        for clip in &clips {
            if crate::timeline::track_of(document, clip).map(|owner| owner.id) != Some(track.id) {
                continue;
            }
            let start = clip.data.get("start").and_then(|start| start.as_i64()).unwrap_or(0);
            let length = clip.data.get("length").and_then(|length| length.as_i64()).unwrap_or(0);
            out.push_str(&format!("{}\t{start}\t{length}\n", clip.name));
        }
        out.push('\n');
    }
    out.push_str("M A R K E R S  L I S T I N G\nNAME\tSTART\n");
    for marker in &markers {
        let start = marker.data.get("start").and_then(|start| start.as_i64()).unwrap_or(0);
        out.push_str(&format!("{}\t{start}\n", marker.name));
    }
    out
}
