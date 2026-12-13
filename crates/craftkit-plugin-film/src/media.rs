//! The **media** of an item: footage, an image sequence, or audio.
//!
//! An item may be **footage** — a file that moves — an **image
//! sequence** — a run of files that together are one moving picture —
//! or **audio** — a file that is heard and not seen.
//!
//! # What is stored and what is derived
//!
//! The **facts** of a media item are stored on the item itself: its
//! **kind**, its **path**, its **size**, its **rate**, its **duration**
//! and the rest. The **sequence**'s frame count, its **gaps** and its
//! duration are **derived** from the files of the run, and they change
//! when the files do.
//!
//! # The sequence
//!
//! An image sequence is **a run of files beside one another**: the
//! folder of the file that is named, the files whose name begins with
//! the same prefix, and the same extension. The frame number of a file
//! is the **digits at the end of its name**, and the prefix is the name
//! without them — so `plate_0001.png` and `plate_0002.png` are one run
//! of two, and `plate_0001.png` and `shot_0001.png` are two runs of
//! one.
//!
//! And the frame count of a sequence is **the span of its numbering**,
//! and not the number of its files: a run of `0001`, `0002` and `0005`
//! is five frames long, and the two in between are **gaps** — frames
//! that are not there and are shown as nothing.
//!
//! # What the port found
//!
//! - **The upstream reads the size, the duration and the rate out of
//!   the file.** Here they are **given**: the tree decodes no video and
//!   no audio, and it does not pretend to have looked.
//! - **The upstream clamps the bounds** — the size, the rate, the pixel
//!   aspect, the loop count — where the tree **refuses** them.
//! - **The upstream's sequence count is the span of the numbering** and
//!   is clamped to ten million frames. Here the span is the same and
//!   the count above the bound is **refused**.
//! - **The upstream keeps the gaps** as placeholders in the picture.
//!   Here the gaps are **reported**: the tree draws no picture, and a
//!   frame that is not there is said and not hidden.
//! - **The upstream's sample rate is not kept in the project**: it is an
//!   argument of the decoder. Here it is a **fact of the item**, because
//!   the tree's sound battery has a rate of its own.
//!
//! # What it does not do
//!
//! - **Nothing is decoded**: the tree holds the facts and not the
//!   frames.
//! - **There is no alpha mode, no colour profile and no field order**:
//!   they are facts about a bitstream and the tree holds no bitstream.
//! - **There is no proxy and no conform**: a proxy is another file and
//!   a conform is another rate.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Session, Text};

use crate::rates::rate_of;

/// The **kinds** of media an item may hold.
const KINDS: [&str; 3] = ["footage", "sequence", "audio"];

/// The **most** a side of a picture may be, in pixels.
const MAX_SIZE: u32 = 30_000;

/// The **most** the **frames per second** of a media file may be.
const MAX_FPS: f64 = 999.0;

/// The **least** the **pixel aspect** may be.
const MIN_PIXEL_ASPECT: f64 = 0.1;

/// The **most** the **pixel aspect** may be.
const MAX_PIXEL_ASPECT: f64 = 10.0;

/// The **least** the **loop count** may be.
const MIN_LOOPS: f64 = 1.0;

/// The **most** the **loop count** may be.
const MAX_LOOPS: f64 = 9999.0;

/// The **least** a **sample rate** may be, in hertz.
const MIN_SAMPLE_RATE: f64 = 1000.0;

/// The **most** a **sample rate** may be, in hertz.
const MAX_SAMPLE_RATE: f64 = 768_000.0;

/// The **sample rate** an audio file has when the caller names none.
const DEFAULT_SAMPLE_RATE: f64 = 48_000.0;

/// The **most** a sequence may be **long**, in frames.
const MAX_SEQUENCE_FRAMES: u64 = 10_000_000;

/// The **frame number** of a name: the digits at its end.
///
/// The last fifteen digits are the ones that count: a name may not
/// make a number that cannot be held.
fn number_of(stem: &str) -> Option<u64> {
    let digits: String = stem
        .chars()
        .rev()
        .take_while(|character| character.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if digits.is_empty() {
        return None;
    }
    let digits = if digits.len() > 15 { &digits[digits.len() - 15..] } else { digits.as_str() };
    digits.parse::<u64>().ok()
}

/// The **prefix** of a name: the name without its frame number.
fn prefix_of(stem: &str) -> &str {
    let digits = stem.chars().rev().take_while(|character| character.is_ascii_digit()).count();
    &stem[..stem.len() - digits]
}

/// The **item** a node is, if it is one.
fn the_item<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no item `{node}`"),
        });
    };
    if found.kind != "film.item" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not an item", found.kind),
        });
    }
    Ok(found)
}

/// A **number of frames**: a whole number and not less than nothing.
fn frames(value: Number, id: &str) -> Result<u64, EngineError> {
    if !value.0.is_finite() || value.0 < 0.0 || value.0.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a number of frames is a whole number".to_string(),
        });
    }
    Ok(value.0 as u64)
}

/// The **rate** a text says, if it says one this tree has.
///
/// The tree's own rates, and the upstream's cap of nine hundred and
/// ninety-nine frames a second.
fn rate_of_media(text: &str, id: &str) -> Result<(i64, i64), EngineError> {
    let (num, den) = rate_of(text).map_err(|message| EngineError::Failed { id: id.to_string(), message })?;
    let fps = num as f64 / den as f64;
    if fps > MAX_FPS {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "the frames per second of a media file are at most {MAX_FPS}, and `{text}` is not"
            ),
        });
    }
    Ok((num, den))
}

/// A **file** of a run: its frame number and its path.
struct Frame {
    /// The frame number: the digits at the end of its name.
    number: u64,
    /// The path of the file.
    path: String,
}

/// The **run** of files beside a file: the folder of it, the files
/// whose name begins with the same prefix, and the same extension.
///
/// The files come back **in the order of their numbers**, and a file
/// whose name carries no number is **refused**: a frame of a sequence
/// is numbered.
fn run_of(path: &str, alphabetical: bool) -> Result<Vec<Frame>, String> {
    let file = std::path::Path::new(path);
    let Some(folder) = file.parent() else {
        return Err(format!("`{path}` has no folder beside it"));
    };
    let Some(stem) = file.file_stem().and_then(|stem| stem.to_str()) else {
        return Err(format!("`{path}` has no name"));
    };
    let extension = file.extension().and_then(|extension| extension.to_str()).unwrap_or("").to_lowercase();
    let prefix = prefix_of(stem).to_string();
    if number_of(stem).is_none() {
        return Err(format!("the frame `{stem}` is not numbered"));
    }
    let entries = std::fs::read_dir(folder)
        .map_err(|error| format!("the folder `{}` cannot be read: {error}", folder.display()))?;
    let mut found: Vec<Frame> = Vec::new();
    for entry in entries.flatten() {
        let other = entry.path();
        if !other.is_file() {
            continue;
        }
        let Some(other_stem) = other.file_stem().and_then(|stem| stem.to_str()) else { continue };
        if prefix_of(other_stem) != prefix {
            continue;
        }
        let other_extension =
            other.extension().and_then(|extension| extension.to_str()).unwrap_or("").to_lowercase();
        if other_extension != extension {
            continue;
        }
        let Some(number) = number_of(other_stem) else {
            return Err(format!("the frame `{other_stem}` is not numbered"));
        };
        found.push(Frame { number, path: other.to_string_lossy().to_string() });
    }
    if found.len() < 2 {
        return Err(format!("`{path}` is a file and not a run of frames"));
    }
    if alphabetical {
        found.sort_by(|one, other| one.path.cmp(&other.path));
    } else {
        found.sort_by_key(|frame| frame.number);
    }
    Ok(found)
}

/// The **gaps** of a run: the frames that are not there.
fn gaps_of(run: &[Frame]) -> Vec<u64> {
    let Some(first) = run.first().map(|frame| frame.number) else { return Vec::new() };
    let Some(last) = run.last().map(|frame| frame.number) else { return Vec::new() };
    let mut gaps: Vec<u64> = Vec::new();
    for number in first..=last {
        if !run.iter().any(|frame| frame.number == number) {
            gaps.push(number);
        }
    }
    gaps
}

/// The **gaps**, as the upstream says them: `3–4, 6`.
fn gaps_text(gaps: &[u64]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut at = 0usize;
    while at < gaps.len() {
        let start = gaps[at];
        let mut end = start;
        while at + 1 < gaps.len() && gaps[at + 1] == end + 1 {
            at += 1;
            end = gaps[at];
        }
        if start == end {
            parts.push(format!("{start}"));
        } else {
            parts.push(format!("{start}–{end}"));
        }
        at += 1;
    }
    parts.join(", ")
}

/// The **media** of an item, as the item holds it.
fn media_of(node: &craftkit_sdk::Node) -> Option<Json> {
    node.data.get("media").cloned()
}

/// The **media** of an item, written back.
fn write_media(session: &mut Session, item: u64, media: Json, id: &str) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(item) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no item `{item}`"),
        });
    };
    node.data["media"] = media;
    Ok(())
}

commands! {
    /// Make an item **footage**: a file that moves.
    ///
    /// The **size** is the size of the picture in pixels, and a side
    /// outside the bound is **refused**. The **rate** is the tree's own
    /// — `25`, `23.976`, `30000/1001` — and the **duration** is in
    /// frames.
    ///
    /// The tree reads no video, so the facts of the file are **given**:
    /// it does not pretend to have looked inside it.
    film.media.footage {
        area: "film",
        layer: "film",
        icon: "file",
        mutates,
        undoable,
        params: {
            /// The item that is the footage.
            item: NodeRef,
            /// The path of the file.
            path: Option<Text>,
            /// How wide it is, in pixels.
            width: Number,
            /// How tall it is, in pixels.
            height: Number,
            /// The frames per second of the file: `25`, `23.976` or
            /// `30000/1001`.
            frame_rate: Option<Text>,
            /// How long it is, in frames.
            duration: Option<Number>,
            /// Whether it has a sound.
            has_audio: Option<Bool>,
            /// The pixel aspect: one is square.
            pixel_aspect: Option<Number>,
            /// How many times it plays.
            loops: Option<Number>,
        },
        run: {
            let id = "film.media.footage".to_string();
            let item = self.item.0;
            the_item(session, &id, item)?;
            // The **size**: refused outside the bound.
            let width = self.width.0;
            let height = self.height.0;
            for side in [width, height] {
                if !side.is_finite() || side < 1.0 || side > MAX_SIZE as f64 {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("a side of a picture is between 1 and {MAX_SIZE} pixels"),
                    });
                }
            }
            // The **rate**: the tree's own.
            let rate = match &self.frame_rate {
                Some(rate) => {
                    let (num, den) = rate_of_media(&rate.0, &id)?;
                    json!({ "num": num, "den": den })
                }
                None => json!({ "num": 30, "den": 1 }),
            };
            let duration = match &self.duration {
                Some(duration) => frames(*duration, &id)?,
                None => 0,
            };
            // The **pixel aspect**: refused outside the bound.
            let pixel_aspect = match &self.pixel_aspect {
                Some(aspect) => {
                    let aspect = aspect.0;
                    if !aspect.is_finite() || aspect < MIN_PIXEL_ASPECT || aspect > MAX_PIXEL_ASPECT {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the pixel aspect is between {MIN_PIXEL_ASPECT} and {MAX_PIXEL_ASPECT}, and it is not"
                            ),
                        });
                    }
                    aspect
                }
                None => 1.0,
            };
            // The **loop count**: refused outside the bound.
            let loops = match &self.loops {
                Some(loops) => {
                    let loops = loops.0;
                    if !loops.is_finite() || loops < MIN_LOOPS || loops > MAX_LOOPS {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the loop count is between {MIN_LOOPS} and {MAX_LOOPS}, and it is not"),
                        });
                    }
                    loops.round() as u64
                }
                None => 1,
            };
            let media = json!({
                "kind": "footage",
                "path": match &self.path {
                    Some(path) => Json::String(path.0.clone()),
                    None => Json::Null,
                },
                "width": width,
                "height": height,
                "frame_rate": rate,
                "duration": duration,
                "has_audio": self.has_audio.map(|audio| audio.0).unwrap_or(false),
                "pixel_aspect": pixel_aspect,
                "loops": loops,
            });
            write_media(session, item, media.clone(), &id)?;
            Ok(Outcome::changed(format!("the item `{item}` is footage")).with_data(json!({
                "item": item,
                "media": media,
            })))

        }
    }

    /// Make an item an **image sequence**: a run of files that together
    /// are one moving picture.
    ///
    /// The **path** names one frame, and the run is the files beside it
    /// whose name begins with the same prefix and has the same
    /// extension. The frames are in the order of their numbers, or in
    /// the order of their names when the sequence is **alphabetical**.
    ///
    /// The **frame count** is the span of the numbering and not the
    /// number of the files, and the frames that are not there are
    /// **gaps** — and they are said.
    film.media.sequence {
        area: "film",
        layer: "film",
        icon: "file",
        mutates,
        undoable,
        params: {
            /// The item that is the sequence.
            item: NodeRef,
            /// The path of one frame of the sequence.
            path: Text,
            /// The frames per second of the sequence: `25`, `23.976` or
            /// `30000/1001`.
            frame_rate: Option<Text>,
            /// Whether the frames are in the order of their names.
            alphabetical: Option<Bool>,
        },
        run: {
            let id = "film.media.sequence".to_string();
            let item = self.item.0;
            the_item(session, &id, item)?;
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a frame has a path".to_string(),
                });
            }
            if !std::path::Path::new(&path).is_file() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no file at `{path}`"),
                });
            }
            let alphabetical = self.alphabetical.map(|alphabetical| alphabetical.0).unwrap_or(false);
            let run = run_of(&path, alphabetical).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            // The **frame count** is the span of the numbering.
            let first = run.first().map(|frame| frame.number).unwrap_or(0);
            let last = run.last().map(|frame| frame.number).unwrap_or(first);
            let count = last.saturating_sub(first).saturating_add(1);
            if count > MAX_SEQUENCE_FRAMES {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a sequence is at most {MAX_SEQUENCE_FRAMES} frames long, and this one is {count}"),
                });
            }
            let rate = match &self.frame_rate {
                Some(rate) => {
                    let (num, den) = rate_of_media(&rate.0, &id)?;
                    json!({ "num": num, "den": den })
                }
                None => json!({ "num": 30, "den": 1 }),
            };
            let gaps = gaps_of(&run);
            let media = json!({
                "kind": "sequence",
                "path": run.first().map(|frame| frame.path.clone()),
                "files": run.iter().map(|frame| frame.path.clone()).collect::<Vec<String>>(),
                "numbers": run.iter().map(|frame| frame.number).collect::<Vec<u64>>(),
                "frame_rate": rate,
                "frames": count,
                "duration": count,
                "gaps": gaps.clone(),
                "missing": gaps_text(&gaps),
                "alphabetical": alphabetical,
            });
            write_media(session, item, media.clone(), &id)?;
            Ok(Outcome::changed(format!("the item `{item}` is a sequence of {count} frames"))
                .with_data(json!({ "item": item, "media": media })))

        }
    }

    /// Make an item **audio**: a file that is heard and not seen.
    ///
    /// The **sample rate** is the samples a second of the file, and
    /// outside the bound it is **refused**. The **duration** is in
    /// frames, as everything else in this battery is.
    film.media.audio {
        area: "film",
        layer: "film",
        icon: "file",
        mutates,
        undoable,
        params: {
            /// The item that is the audio.
            item: NodeRef,
            /// The path of the file.
            path: Option<Text>,
            /// The samples a second of the file.
            sample_rate: Option<Number>,
            /// How long it is, in frames.
            duration: Option<Number>,
            /// The frames per second it is counted at: `25`, `23.976`
            /// or `30000/1001`.
            frame_rate: Option<Text>,
        },
        run: {
            let id = "film.media.audio".to_string();
            let item = self.item.0;
            the_item(session, &id, item)?;
            let sample_rate = match &self.sample_rate {
                Some(rate) => {
                    let rate = rate.0;
                    if !rate.is_finite() || rate < MIN_SAMPLE_RATE || rate > MAX_SAMPLE_RATE {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the sample rate is between {MIN_SAMPLE_RATE} and {MAX_SAMPLE_RATE} hertz, and it is not"
                            ),
                        });
                    }
                    rate.round() as u64
                }
                None => DEFAULT_SAMPLE_RATE as u64,
            };
            let duration = match &self.duration {
                Some(duration) => frames(*duration, &id)?,
                None => 0,
            };
            let rate = match &self.frame_rate {
                Some(rate) => {
                    let (num, den) = rate_of_media(&rate.0, &id)?;
                    json!({ "num": num, "den": den })
                }
                None => json!({ "num": 30, "den": 1 }),
            };
            let media = json!({
                "kind": "audio",
                "path": match &self.path {
                    Some(path) => Json::String(path.0.clone()),
                    None => Json::Null,
                },
                "sample_rate": sample_rate,
                "frame_rate": rate,
                "duration": duration,
                "has_audio": true,
            });
            write_media(session, item, media.clone(), &id)?;
            Ok(Outcome::changed(format!("the item `{item}` is audio")).with_data(json!({
                "item": item,
                "media": media,
            })))

        }
    }

    /// Read the **media** of an item.
    ///
    /// The facts are the ones the item holds, and the sequence's frame
    /// count, its gaps and its duration are **derived** from the files
    /// of the run.
    film.media.get {
        area: "film",
        layer: "film",
        icon: "list",
        params: {
            /// The item the media is read from.
            item: NodeRef,
        },
        run: {
            let id = "film.media.get".to_string();
            let item = self.item.0;
            let node = the_item(session, &id, item)?;
            let media = media_of(node);
            Ok(Outcome::new(format!("the media of the item `{item}`")).with_data(json!({
                "item": item,
                "media": media,
                "kind": media.as_ref().and_then(|media| media.get("kind").cloned()).unwrap_or(Json::Null),
                "kinds": KINDS,
            })))

        }
    }
}
