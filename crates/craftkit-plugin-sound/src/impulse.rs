//! **Impulse responses and convolution**: a sound that answers a track
//! through the IR Reverb insert, a folder of responses that can be
//! stepped through, and the convolution of a sound with one.
//!
//! The IR Reverb is the insert whose plugin is `ir_reverb`. Its response
//! is a `sound.source` node that the insert points at with an `impulse`
//! relation; loading a file reads it to prove it is a response the
//! reverb plays, makes the source and points the insert at it, and
//! clearing removes the relation. `sound.impulse.convolve` reads a clip's
//! sound and the insert's response and writes the convolution to a WAV
//! file.
//!
//! # What the port found
//!
//! - **A response is a source node and a relation.** The tree stores the
//!   response as a source id on the insert; here a source is a node of
//!   its own and the insert reaches it with an `impulse` relation, the
//!   way a clip reaches its source.
//! - **The kit reads WAV.** The tree's reader takes WAV, AIFF, FLAC, MP3
//!   and OGG; the kit's own reader reads WAV, so a library is its WAV
//!   files and a file that is not WAV is refused by name.
//! - **The response is bounded, not cut.** The tree plays the first
//!   thirty seconds of a longer response; here a file longer than thirty
//!   seconds is refused, and a response more than two channels wide is
//!   refused too.
//! - **The response is resampled when it is used.** The tree resamples a
//!   response to the session's rate when it is loaded; here the source
//!   keeps its file's rate and the convolution resamples it to the
//!   sound's rate.
//! - **Each step is one undo step.** The tree joins steps in a row into
//!   one undo step; here a command is one undo step.
//! - **A convolution is bounded.** The convolution is a transform of a
//!   power of two of the output's frames, at most two million frames; a
//!   longer pair is refused by name.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, NodeRef, Number, Outcome, Session, Text};

use crate::mixer::InsertPayload;
use crate::{ClipPayload, SourcePayload};

/// The plugin of the insert that plays an impulse response.
pub const IR_REVERB: &str = "ir_reverb";
/// The relation an insert reaches its impulse response by.
const IMPULSE_RELATION: &str = "impulse";
/// The longest response the reverb plays, in seconds.
pub const MAX_IMPULSE_SECONDS: f64 = 30.0;
/// The most entries a library folder is looked through.
pub const MAX_LOOKED_AT: usize = 50_000;

/// A refusal of the command.
fn failed(id: &str, message: impl Into<String>) -> EngineError {
    EngineError::Failed { id: id.to_string(), message: message.into() }
}

/// One response of a library.
struct Response {
    path: PathBuf,
    /// Its place in the library: the folders it is in, then its name.
    place: Vec<String>,
    /// Why it cannot be loaded, with its name, when that is known
    /// without opening it.
    error: Option<String>,
}

impl Response {
    /// What the session calls it once it is loaded: its folders and its
    /// name, so that two responses of the same name are told apart.
    fn label(&self) -> String {
        self.place.join("/")
    }

    fn json(&self) -> Json {
        let (category, name) = match self.place.as_slice() {
            [category, name @ ..] if !name.is_empty() => (Some(category), name.join("/")),
            _ => (None, self.label()),
        };
        let mut value = json!({ "name": name, "path": self.path.to_string_lossy() });
        if let Some(category) = category {
            value["category"] = json!(category);
        }
        if let Some(error) = &self.error {
            value["error"] = json!(error);
        }
        value
    }
}

/// The names that lead from `root` to `path`.
fn place_in(root: &Path, path: &Path) -> Vec<String> {
    path.strip_prefix(root).unwrap_or(path).iter().map(|part| part.to_string_lossy().into_owned()).collect()
}

/// Hidden files are no responses: a disk leaves a `._Hall.wav` beside
/// each `Hall.wav`.
fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Whether the file is one the kit reads as a sound.
fn is_audio(path: &Path) -> bool {
    path.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("wav")).unwrap_or(false)
}

/// Many libraries keep each response in a folder of its own, beside
/// photos and notes: a folder that holds one response, however deep,
/// gives it its name. No two get the same.
fn name_by_folder(root: &Path, found: &mut [Response]) {
    let mut held: HashMap<Vec<String>, usize> = HashMap::new();
    for response in found.iter() {
        for depth in 1..response.place.len() {
            *held.entry(response.place[..depth].to_vec()).or_default() += 1;
        }
    }
    let mut named: HashMap<Vec<String>, usize> = HashMap::new();
    for response in found.iter_mut() {
        if let Some(depth) =
            (1..response.place.len()).find(|depth| held.get(&response.place[..*depth]) == Some(&1))
        {
            response.place.truncate(depth);
        }
        *named.entry(response.place.clone()).or_default() += 1;
    }
    // `Hall.wav` beside a folder `Hall` with one response: whole file
    // names tell them apart.
    for response in found.iter_mut().filter(|r| named.get(&r.place).is_some_and(|n| *n > 1)) {
        response.place = place_in(root, &response.path);
    }
}

/// The responses in the folder, in order: by name, folder by folder.
fn listing(id: &str, folder: &str) -> Result<Vec<Response>, EngineError> {
    let root = Path::new(folder);
    let metadata = std::fs::metadata(root)
        .map_err(|error| failed(id, format!("`{folder}`: no such folder ({error})")))?;
    if !metadata.is_dir() {
        return Err(failed(id, format!("`{folder}`: no such folder")));
    }
    let mut found: Vec<Response> = Vec::new();
    let mut folders: Vec<PathBuf> = vec![root.to_path_buf()];
    let mut looked_at = 0_usize;
    while let Some(inner) = folders.pop() {
        let entries = match std::fs::read_dir(&inner) {
            Ok(entries) => entries,
            Err(error) if inner != root => {
                found.push(Response {
                    place: place_in(root, &inner),
                    path: inner,
                    error: Some(format!("the folder cannot be read: {error}")),
                });
                continue;
            }
            Err(error) => {
                return Err(failed(id, format!("`{}`: the folder cannot be read: {error}", inner.display())));
            }
        };
        for entry in entries {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if hidden(&name) {
                continue;
            }
            looked_at = looked_at.saturating_add(1);
            if looked_at > MAX_LOOKED_AT {
                return Err(failed(
                    id,
                    format!(
                        "`{}`: more than {MAX_LOOKED_AT} files; choose the folder with the impulse responses",
                        root.display()
                    ),
                ));
            }
            let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
            if is_dir {
                folders.push(path);
                continue;
            }
            if !is_audio(&path) {
                continue;
            }
            let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            let mut place = place_in(root, &path);
            place.pop();
            place.push(stem);
            let error = path.to_str().is_none().then(|| format!("{name}: its path isn't valid Unicode"));
            found.push(Response { path, place, error });
        }
    }
    name_by_folder(root, &mut found);
    found.sort_by_cached_key(|r| {
        (r.place.iter().map(|part| part.to_lowercase()).collect::<Vec<_>>(), r.path.clone())
    });
    Ok(found)
}

/// The insert that must be the IR Reverb.
fn reverb_insert(document: &Document, id: &str, insert: u64) -> Result<(), EngineError> {
    let Some(node) = document.node(insert) else {
        return Err(failed(id, format!("there is no insert `{insert}`")));
    };
    if node.kind != "sound.insert" {
        return Err(failed(id, format!("the node `{insert}` is a `{}` and not an insert", node.kind)));
    }
    let payload = InsertPayload::from_json(&node.data).map_err(|error| failed(id, error))?;
    if payload.plugin != IR_REVERB {
        return Err(failed(id, format!("the insert holds `{}`, not the IR Reverb", payload.plugin)));
    }
    Ok(())
}

/// The source an insert holds as its impulse response.
fn impulse_of(document: &Document, insert: u64) -> Option<u64> {
    document.relations_from(insert, Some(IMPULSE_RELATION)).first().map(|relation| relation.to)
}

/// A sound file read and checked to be an impulse response the reverb
/// plays: mono or stereo, not silent, at most thirty seconds long.
fn checked_sound(id: &str, path: &str) -> Result<craftkit_wav::Sound, EngineError> {
    let sound = crate::read_sound(id, path)?;
    let name = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    if sound.frames == 0 || sound.channels == 0 {
        return Err(failed(id, format!("{name}: no audio")));
    }
    if sound.channels > 2 {
        return Err(failed(
            id,
            format!(
                "{name}: {} channels; the IR Reverb plays a mono or a stereo impulse response",
                sound.channels
            ),
        ));
    }
    let rate = f64::from(sound.rate.max(1));
    if sound.frames as f64 > MAX_IMPULSE_SECONDS * rate {
        return Err(failed(
            id,
            format!(
                "{name}: longer than {MAX_IMPULSE_SECONDS} s, which is the longest response the IR Reverb plays"
            ),
        ));
    }
    let channels = usize::from(sound.channels);
    let silent = sound.samples.chunks(channels).all(|frame| frame.iter().all(|sample| *sample == 0.0));
    if silent {
        return Err(failed(id, format!("{name}: the file is silent, so it is no impulse response")));
    }
    Ok(sound)
}

/// Make a source of the checked sound and point the insert at it, with
/// `called` as its name.
fn store(
    session: &mut Session,
    insert: u64,
    sound: &craftkit_wav::Sound,
    path: &str,
    called: &str,
) -> Result<u64, EngineError> {
    let payload = SourcePayload {
        path: path.to_string(),
        channels: u32::from(sound.channels),
        frames: i64::try_from(sound.frames).unwrap_or(i64::MAX),
        sample_rate: sound.rate,
        peaks: Vec::new(),
    };
    let source =
        session.document_mut()?.add_node_with(called.to_string(), "sound.source", None, payload.to_json());
    session.document_mut()?.add_asset(craftkit_sdk::Asset::new(path.to_string(), "audio", None));
    session
        .document_mut()?
        .remove_relations(|relation| relation.from == insert && relation.kind == IMPULSE_RELATION);
    session.document_mut()?.add_relation(craftkit_sdk::Relation::new(insert, source, IMPULSE_RELATION));
    Ok(source)
}

/// Where in the library the source at `path` is.
fn position_of(library: &[Response], path: &str) -> Option<usize> {
    let file = Path::new(path);
    library.iter().position(|response| response.path == file)
}

/// The answer of a load, and the facts a step reports.
fn answer(insert: u64, source: u64, name: &str, sound: &craftkit_wav::Sound) -> Json {
    json!({
        "insert": insert,
        "source": source,
        "name": name,
        "frames": sound.frames,
        "channels": sound.channels,
        "sample_rate": sound.rate,
    })
}

commands! {
    /// **Load an impulse response** into the IR Reverb insert.
    ///
    /// The insert must hold the plugin `ir_reverb`. The file at `path` is
    /// read and checked: it must be a WAV the kit reads, with one or two
    /// channels, not silent, and at most thirty seconds long. Every check
    /// comes before the session is touched. The response becomes a source
    /// node named after the file and the insert points at it; a response
    /// the insert already held is replaced.
    sound.insert.impulse.load {
        area: "sound",
        layer: "sound",
        icon: "plus",
        mutates,
        undoable,
        menu: ("Track", "Inserts"),
        params: {
            /// The insert that holds the IR Reverb.
            insert: NodeRef,
            /// The audio file that is the response.
            path: Text,
        },
        run: {
            let id = "sound.insert.impulse.load".to_string();
            let insert = self.insert.0;
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(failed(&id, "`path` required"));
            }
            reverb_insert(session.document(), &id, insert)?;
            let sound = checked_sound(&id, &path)?;
            let name = Path::new(&path)
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .filter(|stem| !stem.is_empty())
                .unwrap_or_else(|| "Impulse Response".to_string());
            let source = store(session, insert, &sound, &path, &name)?;
            Ok(Outcome::changed(format!("the insert `{insert}` plays the impulse response `{name}`"))
                .with_data(answer(insert, source, &name, &sound)))
        }
    }

    /// **Clear the impulse response** of the IR Reverb insert.
    ///
    /// The insert plays no response after it. An insert that holds none
    /// is not changed and leaves no undo step; the answer says
    /// `cleared: null`.
    sound.insert.impulse.clear {
        area: "sound",
        layer: "sound",
        icon: "minus",
        mutates,
        undoable,
        menu: ("Track", "Inserts"),
        params: {
            /// The insert that holds the IR Reverb.
            insert: NodeRef,
        },
        run: {
            let id = "sound.insert.impulse.clear".to_string();
            let insert = self.insert.0;
            reverb_insert(session.document(), &id, insert)?;
            let Some(source) = impulse_of(session.document(), insert) else {
                return Ok(Outcome::new(format!("the insert `{insert}` holds no impulse response"))
                    .with_data(json!({ "insert": insert, "cleared": null }))
                    .changed_if(false));
            };
            session
                .document_mut()?
                .remove_relations(|relation| relation.from == insert && relation.kind == IMPULSE_RELATION);
            Ok(Outcome::changed(format!("the insert `{insert}` plays no impulse response"))
                .with_data(json!({ "insert": insert, "cleared": source })))
        }
    }

    /// **List the impulse responses** in a folder.
    ///
    /// The WAV files in the folder and the folders in it, in the order
    /// `sound.insert.impulse.step` goes through them: by name, folder by
    /// folder, hidden files left out. A folder that holds one response
    /// gives it the folder's name, and two responses that would share a
    /// name go by their whole file names. Nothing in the document changes.
    sound.insert.impulse.list {
        area: "sound",
        layer: "sound",
        icon: "list",
        menu: ("Track", "Inserts"),
        params: {
            /// The folder that holds the responses.
            folder: Text,
        },
        run: {
            let id = "sound.insert.impulse.list".to_string();
            let folder = self.folder.0.trim().to_string();
            if folder.is_empty() {
                return Err(failed(&id, "`folder` required"));
            }
            let found = listing(&id, &folder)?;
            let responses: Vec<Json> = found.iter().map(Response::json).collect();
            Ok(Outcome::new(format!("{} impulse responses in `{folder}`", found.len()))
                .with_data(json!({ "responses": responses })))
        }
    }

    /// **Step through the impulse responses** of a folder.
    ///
    /// The IR Reverb insert plays the response `by` places further on in
    /// the folder (negative: back) in the order `sound.insert.impulse.list`
    /// gives, and stops at its ends. Files that cannot be loaded are
    /// passed over and named in `skipped`. A response that is already in
    /// the library is found by its file; one the insert does not play
    /// starts from the end the step goes from. Each step is one undo step.
    sound.insert.impulse.step {
        area: "sound",
        layer: "sound",
        icon: "next",
        mutates,
        undoable,
        menu: ("Track", "Inserts"),
        params: {
            /// The insert that holds the IR Reverb.
            insert: NodeRef,
            /// The folder that holds the responses.
            folder: Text,
            /// How many places to go on; one without it.
            by: Option<Number>,
        },
        run: {
            let id = "sound.insert.impulse.step".to_string();
            let insert = self.insert.0;
            let folder = self.folder.0.trim().to_string();
            if folder.is_empty() {
                return Err(failed(&id, "`folder` required"));
            }
            let by = match self.by {
                None => 1_i64,
                Some(by) => {
                    let value = by.0;
                    if !value.is_finite() || value.fract() != 0.0 || value == 0.0 || value.abs() > 1_000_000.0 {
                        return Err(failed(&id, "`by` must be a whole number other than 0"));
                    }
                    value as i64
                }
            };
            reverb_insert(session.document(), &id, insert)?;
            let library = listing(&id, &folder)?;
            if library.is_empty() {
                return Err(failed(&id, format!("`{folder}`: no audio files")));
            }
            let current = impulse_of(session.document(), insert)
                .and_then(|source| session.document().node(source))
                .and_then(|node| SourcePayload::from_json(&node.data).ok())
                .map(|payload| payload.path);
            let at = current.and_then(|path| position_of(&library, &path));
            // What lies ahead, nearest first. A reverb that plays none of
            // them starts from the end it goes from.
            let numbered: Vec<(usize, &Response)> = library.iter().enumerate().collect();
            let ahead: Vec<(usize, &Response)> = if by > 0 {
                numbered.into_iter().skip(at.map_or(0, |at| at + 1)).collect()
            } else {
                numbered.into_iter().take(at.unwrap_or(library.len())).rev().collect()
            };
            // How many to go past, not counting those already known not to load.
            let loadable = ahead.iter().filter(|(_, response)| response.error.is_none()).count();
            let mut past = usize::try_from(by.unsigned_abs() - 1)
                .unwrap_or(usize::MAX)
                .min(loadable.saturating_sub(1));
            let mut passed: Vec<(usize, &Response)> = Vec::new();
            let mut onward: Vec<(usize, &Response)> = Vec::new();
            for (place, response) in ahead {
                if past > 0 && response.error.is_none() {
                    past -= 1;
                    passed.push((place, response));
                } else {
                    onward.push((place, response));
                }
            }
            let mut skipped: Vec<String> = Vec::new();
            for (place, response) in onward.into_iter().chain(passed.into_iter().rev()) {
                if let Some(error) = &response.error {
                    skipped.push(error.clone());
                    continue;
                }
                let label = response.label();
                let path = match response.path.to_str() {
                    Some(path) => path.to_string(),
                    None => {
                        skipped.push(format!("{label}: its path isn't valid Unicode"));
                        continue;
                    }
                };
                let sound = match checked_sound(&id, &path) {
                    Ok(sound) => sound,
                    Err(why) => {
                        skipped.push(why.to_string());
                        continue;
                    }
                };
                let source = match store(session, insert, &sound, &path, &label) {
                    Ok(source) => source,
                    Err(why) => {
                        skipped.push(why.to_string());
                        continue;
                    }
                };
                let mut loaded = answer(insert, source, &label, &sound);
                loaded["path"] = json!(path);
                loaded["place"] = json!(place + 1);
                loaded["of"] = json!(library.len());
                loaded["skipped"] = json!(skipped);
                return Ok(Outcome::changed(format!("the insert `{insert}` plays the impulse response `{label}`"))
                    .with_data(loaded));
            }
            Ok(Outcome::new(format!("no impulse response in `{folder}` could be loaded"))
                .with_data(json!({ "insert": insert, "source": null, "skipped": skipped }))
                .changed_if(false))
        }
    }

    /// **Convolve a clip's sound** with the impulse response of an insert
    /// and write the result to a WAV file.
    ///
    /// The sound is the clip's window of its source at the clip's own
    /// gain; a clip of notes, a stretched clip and a clip that plays no
    /// audio are refused. The response is resampled to the sound's rate
    /// when the two rates differ. The answer has the sound's channels and
    /// is as long as the sound and the response together less one frame;
    /// a convolution past the two-million-frame bound is refused.
    sound.impulse.convolve {
        area: "sound",
        layer: "sound",
        icon: "sound",
        mutates,
        undoable,
        menu: ("Track", "Convolve"),
        params: {
            /// The audio clip whose sound is convolved.
            clip: NodeRef,
            /// The insert whose impulse response answers it.
            insert: NodeRef,
            /// The WAV file the result is written to.
            path: Text,
        },
        run: {
            let id = "sound.impulse.convolve".to_string();
            let (clip, insert) = (self.clip.0, self.insert.0);
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(failed(&id, "`path` required"));
            }
            reverb_insert(session.document(), &id, insert)?;
            let Some(source) = impulse_of(session.document(), insert) else {
                return Err(failed(&id, "the insert holds no impulse response: load one first"));
            };
            let Some(node) = session.document().node(clip) else {
                return Err(failed(&id, format!("there is no node `{clip}`")));
            };
            if node.kind != "sound.clip" {
                return Err(failed(&id, format!("the node `{clip}` is a `{}` and not a clip", node.kind)));
            }
            let payload = ClipPayload::from_json(&node.data).map_err(|error| failed(&id, error))?;
            if (payload.stretch - 1.0).abs() > f64::EPSILON {
                return Err(failed(&id, format!("the clip `{clip}` is time-stretched; render it first")));
            }
            if !payload.gain_db.is_finite() {
                return Err(failed(&id, format!("the gain of the clip `{clip}` is not a number")));
            }
            let Some(source_node) = session.document().node(source) else {
                return Err(failed(&id, format!("the source `{source}` is not there")));
            };
            if source_node.kind != "sound.source" {
                return Err(failed(&id, format!("the node `{source}` is a `{}` and not a source", source_node.kind)));
            }
            let impulse_payload =
                SourcePayload::from_json(&source_node.data).map_err(|error| failed(&id, error))?;
            let impulse = checked_sound(&id, &impulse_payload.path)?;
            let (mut lanes, rate) = crate::planar_of(&id, session, clip)?;
            let channels = lanes.len();
            let frames = lanes.first().map(Vec::len).unwrap_or(0);
            if channels == 0 || frames == 0 {
                return Err(failed(&id, format!("the clip `{clip}` plays no audio from its file")));
            }
            let gain = craftkit_audio::db_to_linear(payload.gain_db) as f32;
            if gain != 1.0 {
                for lane in lanes.iter_mut() {
                    for sample in lane.iter_mut() {
                        *sample *= gain;
                    }
                }
            }
            let mut sound = vec![0.0_f32; frames * channels];
            for (channel, lane) in lanes.iter().enumerate() {
                for (frame, value) in lane.iter().enumerate() {
                    if let Some(slot) = sound.get_mut(frame * channels + channel) {
                        *slot = *value;
                    }
                }
            }
            let impulse_channels = usize::from(impulse.channels.max(1));
            let response = if impulse.rate == rate {
                impulse.samples.clone()
            } else {
                craftkit_audio::resample(
                    &impulse.samples,
                    impulse_channels,
                    impulse.rate,
                    rate,
                    &craftkit_audio::Limits::default(),
                )
                .map_err(|error| {
                    failed(&id, format!("the impulse response cannot be resampled to {rate} Hz: {error}"))
                })?
            };
            let convolved =
                craftkit_audio::convolve(&sound, channels, &response, impulse_channels)
                    .map_err(|error| failed(&id, error.to_string()))?;
            let out_channels = u16::try_from(channels)
                .map_err(|_| failed(&id, format!("{channels} channels is too many to write")))?;
            let bytes = craftkit_wav::write(out_channels, rate, &convolved);
            crate::write_file(&path, &bytes)?;
            let out_frames = convolved.len() / channels;
            Ok(Outcome::changed(format!("convolved the clip `{clip}` through the insert `{insert}` into `{path}`"))
                .with_data(json!({
                    "path": path,
                    "insert": insert,
                    "clip": clip,
                    "frames": out_frames,
                    "dry_frames": frames,
                    "impulse_frames": impulse.frames,
                    "channels": channels,
                    "sample_rate": rate,
                })))
        }
    }
}
