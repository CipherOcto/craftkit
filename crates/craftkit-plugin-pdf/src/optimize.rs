//! A document can be **optimized**, and it is smaller afterwards
//! without losing its content.
//!
//! The optimized file is the document with what it does not need taken
//! away: the objects nothing reaches, and the free numbers. An image
//! stream that is stored unfiltered is stored with **Flate** and, when
//! its layout is known, with **PNG prediction** first.
//!
//! # The rules
//!
//! - **The optimized file holds what the document needs.** The objects
//!   the **catalog** reaches are written — the pages, the outline, the
//!   metadata and what they hold — and the objects nothing reaches are
//!   not.
//! - **The free numbers are not written.** A free number is a number
//!   something had; the optimized file has no such number, because it
//!   has no object that is gone.
//! - **The content is not lost.** The pages of the optimized file are
//!   the pages of the document, and their text is the text they had,
//!   and an image's samples decode to the samples it had.
//! - **A presented predictor is written.** An image whose width,
//!   height, bits per component and colour components are known is
//!   predicted row by row with the PNG filters (`/Predictor 15`) before
//!   it is stored with Flate; `off` stores it plain and `auto` keeps
//!   whichever stored form is shorter.
//! - **A document that cannot be optimized is refused.** A document
//!   with no catalog has no root, and there is nothing to write.
//!
//! # What the port found
//!
//! - **The upstream compresses objects into object streams too.** The
//!   tree writes objects one by one, and it does not write object
//!   streams.
//! - **The tree has an inflate and no entropy-coder.** The Flate stream
//!   this command writes is a valid zlib stream of **stored blocks**,
//!   with the checksum the tree already has; the prediction and the
//!   filter choice are the port's, and the bytes are what the reader
//!   decodes back.
//! - **Only an unfiltered image stream is re-encoded.** A stream that is
//!   already filtered, or has no image layout, is written as it was.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.optimize";

/// The largest image sample buffer predicted, in bytes.
const OPTIMIZE_MAX_SAMPLES: usize = 64 << 20;

/// Whether image samples stored with Flate are PNG-predicted first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Predictor {
    /// Plain Flate.
    Off,
    /// `/Predictor 15` whenever the samples' layout allows it.
    Png,
    /// Both, keeping whichever is shorter as stored (plain on a tie).
    Auto,
}

impl Predictor {
    /// The predictor a name says, when it is one.
    fn of(name: &str) -> Option<Predictor> {
        match name.trim().to_ascii_lowercase().as_str() {
            "off" => Some(Predictor::Off),
            "png" => Some(Predictor::Png),
            "auto" => Some(Predictor::Auto),
            _ => None,
        }
    }
}

/// A **zlib** stream of stored DEFLATE blocks: a valid Flate stream that
/// carries the bytes as they are, with the Adler-32 checksum at the end.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = vec![0x78, 0x01];
    if data.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xff, 0xff]);
    } else {
        let chunks: Vec<&[u8]> = data.chunks(65_535).collect();
        let last = chunks.len().saturating_sub(1);
        for (index, chunk) in chunks.iter().enumerate() {
            let final_flag: u8 = if index == last { 1 } else { 0 };
            let length = chunk.len() as u16;
            out.push(final_flag);
            out.extend_from_slice(&length.to_le_bytes());
            out.extend_from_slice(&(!length).to_le_bytes());
            out.extend_from_slice(chunk);
        }
    }
    out.extend_from_slice(&craftkit_deflate::adler32(data).to_be_bytes());
    out
}

/// The Paeth predictor of PNG.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let a = i16::from(a);
    let b = i16::from(b);
    let c = i16::from(c);
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// The **PNG-predicted** bytes of `samples`: `rows` rows of `row_len`
/// bytes, each row prefixed by the filter that leaves the smallest sum of
/// absolute signed differences.
fn predict(samples: &[u8], row_len: usize, bytes_per_pixel: usize, rows: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity((row_len + 1) * rows);
    let mut previous = vec![0_u8; row_len];
    for row_index in 0..rows {
        let Some(row) = samples.get(row_index * row_len..(row_index + 1) * row_len) else { break };
        let mut best_filter: u8 = 0;
        let mut best: Vec<u8> = Vec::with_capacity(row_len);
        let mut best_score = u64::MAX;
        for filter in 0..5_u8 {
            let mut candidate: Vec<u8> = Vec::with_capacity(row_len);
            for (index, &raw) in row.iter().enumerate() {
                let a = if index >= bytes_per_pixel { row[index - bytes_per_pixel] } else { 0 };
                let b = previous[index];
                let c = if index >= bytes_per_pixel { previous[index - bytes_per_pixel] } else { 0 };
                let predicted = match filter {
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    4 => paeth(a, b, c),
                    _ => 0,
                };
                candidate.push(raw.wrapping_sub(predicted));
            }
            let score: u64 = candidate.iter().map(|&value| u64::from((value as i8).unsigned_abs())).sum();
            if score < best_score {
                best_filter = filter;
                best = candidate;
                best_score = score;
            }
        }
        out.push(best_filter);
        out.extend_from_slice(&best);
        previous.copy_from_slice(row);
    }
    out
}

/// The **layout** of an image object: its columns, rows, components and
/// bits per component, when its entries say.
struct Layout {
    columns: usize,
    rows: usize,
    colors: usize,
    bpc: usize,
}

impl Layout {
    /// The bytes of one row, each row starting on a new byte.
    fn row_len(&self) -> usize {
        (self.columns * self.colors * self.bpc).div_ceil(8)
    }

    /// The bytes of one pixel, for the PNG filters (at least one).
    fn bytes_per_pixel(&self) -> usize {
        ((self.colors * self.bpc).div_ceil(8)).max(1)
    }

    /// Whether `samples` are exactly this layout's rows.
    fn holds(&self, samples: &[u8]) -> bool {
        matches!(self.bpc, 1 | 2 | 4 | 8 | 16)
            && (1..=255).contains(&self.colors)
            && self.columns > 0
            && self.rows > 0
            && self.row_len().checked_mul(self.rows).is_some_and(|total| total == samples.len())
    }
}

/// The **layout** an image object's entries give, when the component
/// count is known.
fn layout_of(entries: &[(String, Json)]) -> Option<Layout> {
    let side = |key: &str| -> Option<usize> {
        let value = entries.iter().find(|(name, _)| name == key).map(|(_, value)| value)?;
        let number = value.as_f64()?;
        if !number.is_finite() || number < 0.0 || number.fract() != 0.0 {
            return None;
        }
        usize::try_from(number as u64).ok()
    };
    let columns = side("Width")?;
    let rows = side("Height")?;
    let mask = entries
        .iter()
        .find(|(name, _)| name == "ImageMask")
        .map(|(_, value)| value == &Json::Bool(true))
        .unwrap_or(false);
    if mask {
        return Some(Layout { columns, rows, colors: 1, bpc: 1 });
    }
    let bpc = side("BitsPerComponent")?;
    let space = entries.iter().find(|(name, _)| name == "ColorSpace").map(|(_, value)| value)?;
    let colors = match space {
        Json::String(name) => match name.as_str() {
            "DeviceGray" | "G" => Some(1),
            "DeviceRGB" | "RGB" => Some(3),
            "DeviceCMYK" | "CMYK" => Some(4),
            _ => None,
        },
        Json::Array(list) => match list.first().and_then(Json::as_str) {
            Some("Indexed") | Some("I") => Some(1),
            Some("Separation") => Some(1),
            Some("DeviceN") => list.get(1).and_then(Json::as_array).map(Vec::len).filter(|count| *count > 0),
            _ => None,
        },
        _ => None,
    }?;
    Some(Layout { columns, rows, colors, bpc })
}

/// A **dictionary** value, from pairs.
fn dictionary(pairs: &[(&str, Json)]) -> Json {
    json!({
        "entries": pairs.iter().map(|(key, value)| json!([key, value])).collect::<Vec<Json>>(),
    })
}

/// Set or replace an entry of an object's dictionary.
fn set_entry(entries: &mut Vec<(String, Json)>, key: &str, value: Json) {
    match entries.iter_mut().find(|(name, _)| name == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key.to_string(), value)),
    }
}

/// Encode an **image object** with Flate and the predictor; returns
/// whether the predicted form was used, or `None` when the object was
/// not rewritten.
fn encode_image(
    entries: &mut Vec<(String, Json)>,
    stream: &mut Vec<u8>,
    predictor: Predictor,
) -> Option<bool> {
    let subtype = entries.iter().find(|(name, _)| name == "Subtype").and_then(|(_, value)| value.as_str());
    if subtype != Some("Image") {
        return None;
    }
    if entries.iter().any(|(name, _)| name == "Filter" || name == "DecodeParms") {
        return None;
    }
    if stream.len() > OPTIMIZE_MAX_SAMPLES {
        return Some(false);
    }
    let plain = zlib_stored(stream);
    let predicted = layout_of(entries)
        .filter(|layout| layout.holds(stream))
        .filter(|_| predictor != Predictor::Off)
        .map(|layout| {
            let predicted_bytes = predict(stream, layout.row_len(), layout.bytes_per_pixel(), layout.rows);
            let encoded = zlib_stored(&predicted_bytes);
            let parms = dictionary(&[
                ("Predictor", json!(15)),
                ("Colors", json!(layout.colors)),
                ("BitsPerComponent", json!(layout.bpc)),
                ("Columns", json!(layout.columns)),
            ]);
            (encoded, parms)
        });
    let chosen = match (predictor, predicted) {
        (Predictor::Off, _) | (_, None) => None,
        (Predictor::Png, Some((encoded, parms))) => Some((encoded, parms)),
        (Predictor::Auto, Some((encoded, parms))) => {
            if encoded.len() < plain.len() {
                Some((encoded, parms))
            } else {
                None
            }
        }
    };
    match chosen {
        Some((encoded, parms)) => {
            *stream = encoded;
            set_entry(entries, "Filter", Json::String("FlateDecode".to_string()));
            entries.retain(|(name, _)| name != "DL");
            set_entry(entries, "DecodeParms", parms);
            Some(true)
        }
        None => {
            *stream = plain;
            set_entry(entries, "Filter", Json::String("FlateDecode".to_string()));
            entries.retain(|(name, _)| name != "DL");
            Some(false)
        }
    }
}

commands! {
    /// **Optimize** a document, and write the optimized file.
    ///
    /// The optimized file holds what the document needs: the objects
    /// the catalog reaches, and no free numbers. An image stream stored
    /// unfiltered is stored with Flate; with `png` or `auto` prediction
    /// it is predicted row by row first and its `/DecodeParms` says so.
    /// It is written to the **path** that is given.
    ///
    /// The document is not changed: the optimized file is a file of its
    /// own.
    pdf.optimize {
        area: "pdf",
        layer: "pdf",
        icon: "file",
        params: {
            /// Where the optimized file is written.
            path: Text,
            /// The predictor for image samples: `off`, `png` or `auto`; `png`
            /// when it is not named.
            predictor: Option<Text>,
        },
        run: {
            let id = COMMAND.to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a file has a path".to_string(),
                });
            }
            let predictor = match &self.predictor {
                Some(text) => Predictor::of(&text.0).ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "`{}` is not a predictor: the predictors are off, png and auto",
                        text.0.trim()
                    ),
                })?,
                None => Predictor::Png,
            };
            // The **catalog**: the root of the document, and the seed
            // of what the document needs.
            let Some(catalog) = crate::preflight::the_catalog(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no catalog, and there is nothing to optimize"
                        .to_string(),
                });
            };
            let Some(catalog_number) = crate::the_number_of(catalog) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the catalog has no object number".to_string(),
                });
            };
            let entries = crate::entries_of(&catalog.data);
            let seeds = vec![(catalog_number, entries)];
            // The **objects** the document reaches.
            let mut objects: Vec<crate::writer::Object> = Vec::new();
            let mut kept = 0usize;
            let mut images = 0usize;
            let mut predicted = 0usize;
            for number in crate::reachable(session.document(), &seeds) {
                let Some(node) = session
                    .document()
                    .walk()
                    .find(|node| crate::the_number_of(node) == Some(number))
                else {
                    continue;
                };
                let mut object = crate::object_of_document(node)?;
                if let Some(stream) = object.stream.as_mut()
                    && let Some(rewritten) = encode_image(&mut object.entries, stream, predictor)
                {
                    images += 1;
                    if rewritten {
                        predicted += 1;
                    }
                }
                objects.push(object);
                kept += 1;
            }
            // The **free numbers** are not written: the optimized file
            // has no object that is gone.
            let trailer = crate::writer::Trailer {
                root: catalog_number,
                info: None,
                encrypt: None,
                identifier: None,
            };
            let file = crate::writer::write(&objects, &[], &trailer).map_err(|error| {
                EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file cannot be written: {error:?}"),
                }
            })?;
            std::fs::write(&path, &file).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the file cannot be written to `{path}`: {error}"),
            })?;
            Ok(Outcome::new(format!("wrote {kept} object(s) to `{path}`")).with_data(json!({
                "path": path,
                "objects": kept,
                "bytes": file.len(),
                "images": images,
                "predicted": predicted,
            })))
        }
    }
}
