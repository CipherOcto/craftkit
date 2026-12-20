//! A page can be **enhanced** — deskewed, denoised, binarized — and
//! the enhanced page is what is written.
//!
//! The tree has no renderer: it cannot draw a page and look at it. What
//! it enhances is the **picture** of the page — the image the page
//! draws — and the picture is written back into the document, so the
//! page shows the enhanced picture.
//!
//! # The rules
//!
//! - **The picture of the page is what is enhanced.** Every image the
//!   page holds is read, enhanced and written again; the page draws
//!   the picture it drew before, and the picture is the enhanced one.
//! - **The colours of a picture are gray before they are enhanced.**
//!   The tree enhances gray: a picture in red, green and blue, or in
//!   cyan, magenta, yellow and black, is turned into gray first, and
//!   the picture is written back as a gray one.
//! - **The picture is written without a filter.** The tree has an
//!   inflate and no deflater, and it does not fake one: the bytes of
//!   the enhanced picture are the samples themselves.
//! - **The deskew is the angle the tree finds.** The angle is reported,
//!   and it is the one that makes the lines of the picture straightest.
//! - **A page with no picture cannot be enhanced**, and it is refused
//!   by name.
//!
//! # What the port found
//!
//! - **The upstream renders the page** and enhances the picture of the
//!   rendering. Here the picture the page **holds** is enhanced: the
//!   tree has no renderer and it does not fake one.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, NodeRef, Number, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.page.enhance";

/// The **enhancements** the tree does.
const ENHANCEMENTS: [&str; 3] = ["deskew", "denoise", "binarize"];

/// The **level** a picture is binarized at, when the caller does not
/// say.
const DEFAULT_LEVEL: f64 = 128.0;

/// The most **angles** the deskew looks at, on each side.
const MAX_SKEW: f64 = 5.0;

/// The **step** between two angles.
const SKEW_STEP: f64 = 0.5;

/// The **size** of the picture the deskew looks at: the longest side.
const SKEW_SIZE: usize = 256;

/// The **gray** of a sample: the picture is gray before it is
/// enhanced.
///
/// The tree's own rule: a gray is the gray of the picture; a red,
/// green and blue is the luma of the standard; and a cyan, magenta,
/// yellow and black is the two inks laid over each other.
fn gray_of(space: crate::image::Space, samples: &[u8], components: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(samples.len() / components.max(1));
    let mut at = 0usize;
    while at + components <= samples.len() {
        let value = match space {
            crate::image::Space::Gray => f64::from(samples[at]),
            crate::image::Space::Rgb => {
                0.299 * f64::from(samples[at])
                    + 0.587 * f64::from(samples[at + 1])
                    + 0.114 * f64::from(samples[at + 2])
            }
            crate::image::Space::Cmyk => {
                let ink = |offset: usize| f64::from(samples[at + offset]) / 255.0;
                let black = ink(3);
                (((1.0 - ink(0)) * (1.0 - black)) * 255.0).round()
            }
            crate::image::Space::Other => f64::from(samples[at]),
        };
        out.push(value.round().clamp(0.0, 255.0) as u8);
        at += components;
    }
    out
}

/// The **median** of a list of numbers.
fn median(mut values: Vec<u8>) -> u8 {
    values.sort_unstable();
    values.get(values.len() / 2).copied().unwrap_or(0)
}

/// The **denoised** picture: every pixel is the median of the pixels
/// around it.
///
/// The tree's own rule: the median of nine pixels — the pixel itself
/// and its eight neighbours — is the value that is least moved by one
/// speck of noise.
fn denoised(gray: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(gray.len());
    for y in 0..height {
        for x in 0..width {
            let mut around: Vec<u8> = Vec::with_capacity(9);
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let nx = x as i64 + dx;
                    let ny = y as i64 + dy;
                    if nx < 0 || ny < 0 || nx >= width as i64 || ny >= height as i64 {
                        continue;
                    }
                    let at = ny as usize * width + nx as usize;
                    if let Some(value) = gray.get(at) {
                        around.push(*value);
                    }
                }
            }
            out.push(median(around));
        }
    }
    out
}

/// The **binarized** picture: two tones and nothing else.
///
/// The tree's own rule: a pixel above the level is white, and a pixel
/// below it is black.
fn binarized(gray: &[u8], level: f64) -> Vec<u8> {
    gray.iter().map(|value| if f64::from(*value) >= level { 0xff } else { 0x00 }).collect()
}

/// The **score** of an angle: how straight the lines of the picture are
/// at that angle.
///
/// The tree's own rule: the picture is turned by the angle, and the
/// score is the spread of the rows of the picture — the straighter the
/// lines, the more some rows hold and the fewer hold nothing.
fn score_of(gray: &[u8], width: usize, height: usize, angle: f64) -> f64 {
    let (sin, cos) = angle.to_radians().sin_cos();
    let middle_x = width as f64 / 2.0;
    let middle_y = height as f64 / 2.0;
    let step = (width.max(height) / SKEW_SIZE).max(1);
    let mut rows: Vec<f64> = vec![0.0; height + width + 2];
    let mut y = 0usize;
    while y < height {
        for x in 0..width {
            if x % step != 0 {
                continue;
            }
            let at = y * width + x;
            let Some(value) = gray.get(at) else { continue };
            if *value >= 128 {
                continue;
            }
            let turned = (x as f64 - middle_x) * sin + (y as f64 - middle_y) * cos;
            let row = (turned + middle_y).round();
            if row >= 0.0 && (row as usize) < rows.len() {
                rows[row as usize] += 1.0;
            }
        }
        y += step;
    }
    let count = rows.len() as f64;
    let mean: f64 = rows.iter().sum::<f64>() / count;
    rows.iter().map(|row| (row - mean) * (row - mean)).sum::<f64>() / count
}

/// The **angle** the picture is turned by: the one that makes its
/// lines straightest.
fn angle_of(gray: &[u8], width: usize, height: usize) -> f64 {
    let mut best = 0.0f64;
    let mut best_score = f64::MIN;
    let mut angle = -MAX_SKEW;
    while angle <= MAX_SKEW {
        let score = score_of(gray, width, height, angle);
        if score > best_score {
            best_score = score;
            best = angle;
        }
        angle += SKEW_STEP;
    }
    best
}

/// The **deskewed** picture: it is turned by the angle, and every pixel
/// takes the gray of the pixel it comes from.
///
/// The tree's own rule: the turn is about the middle of the picture,
/// and a pixel that comes from outside the picture is white.
fn deskewed(gray: &[u8], width: usize, height: usize, angle: f64) -> Vec<u8> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let middle_x = width as f64 / 2.0;
    let middle_y = height as f64 / 2.0;
    let mut out: Vec<u8> = vec![0xff; width * height];
    for y in 0..height {
        for x in 0..width {
            let dx = x as f64 - middle_x;
            let dy = y as f64 - middle_y;
            let source_x = (dx * cos + dy * sin + middle_x).round() as i64;
            let source_y = (-dx * sin + dy * cos + middle_y).round() as i64;
            if source_x < 0 || source_y < 0 || source_x >= width as i64 || source_y >= height as i64 {
                continue;
            }
            let at = source_y as usize * width + source_x as usize;
            out[y * width + x] = gray.get(at).copied().unwrap_or(0xff);
        }
    }
    out
}

/// The **gray** samples of a picture, and its size.
///
/// `Err` when the picture cannot be read: the tree does not enhance a
/// picture it has not read, and the error says why.
fn gray_picture(document: &Document, id: u64) -> Result<(Vec<u8>, usize, usize), crate::image::Unreadable> {
    use crate::image::Unreadable;
    let node = document.node(id).ok_or(Unreadable::Other)?;
    let (bytes, width, height, row, total, mask) = crate::image::samples_of(document, node)?;
    let entries = crate::entries_of(&node.data);
    let (space, components) = if mask {
        (crate::image::Space::Gray, 1usize)
    } else {
        let (space, components) = crate::image::space_of(document, &entries).ok_or(Unreadable::Other)?;
        if space == crate::image::Space::Other {
            return Err(Unreadable::Other);
        }
        (space, components)
    };
    let bits = total.checked_div(components).ok_or(Unreadable::Other)?;
    let samples = crate::image::expanded_samples(&bytes, width, height, row, bits, components)
        .ok_or(Unreadable::Other)?;
    Ok((gray_of(space, &samples, components), width, height))
}

commands! {
    /// **Enhance** a page: deskewed, denoised or binarized.
    ///
    /// The picture of the page is what is enhanced, and it is written
    /// back into the document: the page shows the enhanced picture.
    ///
    /// The **what** is the enhancement: `deskew`, `denoise` or
    /// `binarize`. The **level** is where a picture is binarized, when
    /// the caller says; it is the middle of the range by default.
    pdf.page.enhance {
        area: "pdf",
        layer: "pdf",
        icon: "paint",
        mutates,
        undoable,
        params: {
            /// The page that is enhanced.
            page: NodeRef,
            /// The enhancement: `deskew`, `denoise` or `binarize`.
            what: Text,
            /// The level a picture is binarized at, between zero and
            /// two hundred and fifty-five.
            level: Option<Number>,
        },
        run: {
            let id = COMMAND.to_string();
            let wanted = self.what.0.trim().to_ascii_lowercase();
            let Some(what) = ENHANCEMENTS.iter().find(|name| **name == wanted) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "`{wanted}` is not an enhancement the tree does: they are {}",
                        ENHANCEMENTS.join(", ")
                    ),
                });
            };
            let what = (*what).to_string();
            let level = match self.level {
                Some(level) => {
                    if !level.0.is_finite() || !(0.0..=255.0).contains(&level.0) {
                        return Err(EngineError::Failed {
                            id,
                            message: "the level is between zero and two hundred and fifty-five"
                                .to_string(),
                        });
                    }
                    level.0
                }
                None => DEFAULT_LEVEL,
            };
            // The **pictures** of the page.
            let pictures: Vec<u64> = crate::image::xobjects_of(session.document(), self.page.0)
                .into_iter()
                .filter(|(_, xobject)| crate::image::is_an_image(session.document(), *xobject))
                .map(|(_, xobject)| xobject)
                .collect();
            if pictures.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "the page has no picture to enhance".to_string(),
                });
            }
            let mut changed = 0usize;
            let mut angles: Vec<f64> = Vec::new();
            for picture in &pictures {
                let (gray, width, height) = match gray_picture(session.document(), *picture) {
                    Ok(picture) => picture,
                    Err(why) => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "a picture of the page cannot be read: {}",
                                why.message()
                            ),
                        });
                    }
                };
                let enhanced = match what.as_str() {
                    "deskew" => {
                        let angle = angle_of(&gray, width, height);
                        angles.push(angle);
                        deskewed(&gray, width, height, angle)
                    }
                    "denoise" => denoised(&gray, width, height),
                    _ => binarized(&gray, level),
                };
                // The **picture** is written again: gray, eight bits a
                // sample, and without a filter.
                let Some(node) = session.document().node(*picture) else { continue };
                let Some(path) = node.stream.clone() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a picture of the page has no file".to_string(),
                    });
                };
                std::fs::write(&path, &enhanced).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the picture cannot be written: {error}"),
                })?;
                let mut entries = crate::entries_of(&node.data);
                entries.retain(|(key, _)| key != "Filter" && key != "Decode" && key != "DecodeParms");
                for (key, value) in [
                    ("ColorSpace", Json::String("DeviceGray".to_string())),
                    ("BitsPerComponent", Json::Number(8u64.into())),
                ] {
                    match entries.iter_mut().find(|(name, _)| name == key) {
                        Some(entry) => entry.1 = value,
                        None => entries.push((key.to_string(), value)),
                    }
                }
                let data = json!({
                    "object": node.data.get("object").cloned().unwrap_or(Json::Null),
                    "entries": entries.iter().map(|(key, value)| json!([key, value])).collect::<Vec<Json>>(),
                });
                if let Some(node) = session.document_mut()?.node_mut(*picture) {
                    node.data = data;
                }
                changed += 1;
            }
            Ok(Outcome::changed(format!("enhanced {changed} picture(s) of the page")).with_data(json!({
                "page": self.page.0,
                "what": what,
                "pictures": pictures.len(),
                "changed": changed,
                "level": level,
                "angles": angles,
            })))
        }
    }
}
