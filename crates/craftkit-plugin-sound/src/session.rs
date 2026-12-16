//! The **session read from outside**: importing an audio file as a
//! source, writing the session out as text, checking that the media is
//! still there and inspecting what the document holds.
//!
//! Four commands of one module, because all four read or register the
//! session rather than edit it: the import registers a file the battery
//! read, the text and the inspect answer with what the document holds,
//! and the health check looks at the files the document names. Only the
//! import changes the document; the other three leave it as it was.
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

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{Bool, EngineError, Outcome, Session, Text};

use crate::{SourcePayload, session_of};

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
