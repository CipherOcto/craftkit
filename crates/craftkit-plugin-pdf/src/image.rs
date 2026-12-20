//! The **images of a page**, and the **pixels of an image** under a
//! redaction region.
//!
//! The rule that says what the XObjects of a page are, and which of
//! them are images, is written **here**: it is the rule about images,
//! and the redaction and the export both read it.
//!
//! This is the tree's own rule for an image the region only hits: the
//! image is decoded, every pixel whose centre maps into the region is
//! set to zero — no ink, and for an image mask the other way round —
//! and the result is written as a **new** image. The object the file
//! had is untouched, because other pages may use it.
//!
//! # The rules
//!
//! - **An image the region covers is gone**, and an image the region
//!   only hits has its covered pixels cleared. That is the tree's own
//!   rule, and it is the rule of the drawing that is taken away.
//! - **An image the kit cannot decode is taken away whole.** The tree's
//!   own rule, and it is fail-closed: an image that cannot be read is
//!   not left on the page with the text under it still in it.
//! - **The pixels are bounded.** An image with more pixels than
//!   [`MAX_PDF_IMAGE_PIXELS`] has is not read: it is not cleared, and it is
//!   taken away instead, and the reader says that the bound was hit.
//!
//! # What it does not do
//!
//! - **The image is not re-encoded.** The tree writes the new image as
//!   a Flate stream; this tree has no encoder for one, and the new
//!   image is written without a filter, which a file may hold.

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::{Document, Node};

use crate::content::Matrix;

/// The most **pixels** an image may have to be read: the samples of a
/// file whose image is larger than this are not read, and the reader
/// says that the bound was hit.
pub const MAX_PDF_IMAGE_PIXELS: u64 = 64 << 20;

/// Why the **samples** of an image could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unreadable {
    /// The image has more pixels than [`MAX_PDF_IMAGE_PIXELS`].
    TooManyPixels {
        /// How many pixels the image claims.
        pixels: u64,
    },
    /// Some other part of the image cannot be read.
    Other,
}

impl Unreadable {
    /// What the reader says about it.
    pub(crate) fn message(&self) -> String {
        match self {
            Unreadable::TooManyPixels { pixels } => {
                format!("the image has {pixels} pixels, and the limit is {MAX_PDF_IMAGE_PIXELS} pixels")
            }
            Unreadable::Other => "the samples of the image cannot be read".to_string(),
        }
    }
}

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.redact.drawings";

/// The **colour space** of an image: the colours its samples hold.
///
/// The tree's own rule: the name of the space says what the samples
/// are, and the profile of an ICC-based space says how many there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Space {
    /// One component: a gray.
    Gray,
    /// Three components: red, green and blue.
    Rgb,
    /// Four components: cyan, magenta, yellow and black.
    Cmyk,
    /// The samples are **not colours**: an index into a palette, a
    /// separation, or a colour the tree does not paint in.
    Other,
}

/// The **space** of an image and how many **components** a sample of it
/// has.
///
/// The tree's own rule: the name of the space says how many components
/// a sample has, and the profile of an ICC-based space says it in its
/// own dictionary.
pub(crate) fn space_of(document: &Document, entries: &[(String, Json)]) -> Option<(Space, usize)> {
    let (_, value) = entries.iter().find(|(key, _)| key == "ColorSpace")?;
    let name = match value {
        Json::String(name) => name.clone(),
        Json::Array(list) => list.first()?.as_str()?.to_string(),
        _ => return None,
    };
    Some(match name.as_str() {
        "DeviceGray" | "G" | "CalGray" => (Space::Gray, 1),
        "DeviceRGB" | "RGB" | "CalRGB" => (Space::Rgb, 3),
        "DeviceCMYK" | "CMYK" => (Space::Cmyk, 4),
        "Lab" => (Space::Other, 3),
        "Indexed" | "I" | "Separation" => (Space::Other, 1),
        "ICCBased" => {
            // The number of components lives in the profile.
            let Json::Array(list) = value else { return None };
            let profile = list.get(1)?;
            let node = crate::preflight::node_of(document, profile)?;
            let held = crate::entries_of(&node.data);
            let (_, number) = held.iter().find(|(key, _)| key == "N")?;
            let number = number.as_f64()?;
            if !number.is_finite() || number.fract() != 0.0 || number <= 0.0 {
                return None;
            }
            let number = number as usize;
            let space = match number {
                1 => Space::Gray,
                3 => Space::Rgb,
                4 => Space::Cmyk,
                _ => Space::Other,
            };
            (space, number)
        }
        _ => return None,
    })
}

/// The **components** of the colour space of an image.
fn components(document: &Document, entries: &[(String, Json)]) -> Option<usize> {
    space_of(document, entries).map(|(_, count)| count)
}

/// The **samples** of an image, as eight bits a component.
///
/// The tree's own rule: a sample of fewer than eight bits is scaled to
/// the whole range, and a sample of sixteen is read from its high byte.
pub(crate) fn expanded_samples(
    bytes: &[u8],
    width: usize,
    height: usize,
    row: usize,
    bits: usize,
    components: usize,
) -> Option<Vec<u8>> {
    let count = width.checked_mul(height)?.checked_mul(components)?;
    let mut out: Vec<u8> = Vec::with_capacity(count);
    for line in 0..height {
        let slice = bytes.get(line * row..line * row + row)?;
        match bits {
            8 => out.extend_from_slice(slice.get(..count / height.max(1))?),
            16 => {
                for at in 0..width * components {
                    out.push(*slice.get(at * 2)?);
                }
            }
            1 | 2 | 4 => {
                let per = 8 / bits;
                let top = (1u16 << bits) - 1;
                for at in 0..width * components {
                    let byte = *slice.get(at / per)?;
                    let shift = 8 - bits * ((at % per) + 1);
                    let value = ((byte >> shift) as u16) & top;
                    out.push(((value as u32 * 255) / top as u32) as u8);
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The **XObjects** of a page: the name each has and the node of it.
///
/// The tree's own rule: the XObjects are in the resources of the
/// page, and a resource may be written where it is used or named by a
/// reference.
pub(crate) fn xobjects_of(document: &Document, page: u64) -> Vec<(String, u64)> {
    let Some(node) = document.node(page) else { return Vec::new() };
    let entries = crate::entries_of(&node.data);
    let Some(resources) = entries.iter().find(|(key, _)| key == "Resources").map(|(_, value)| value.clone())
    else {
        return Vec::new();
    };
    let Some(resources) = crate::entries_of_value(document, &resources) else { return Vec::new() };
    let Some(xobjects) = resources.iter().find(|(key, _)| key == "XObject").map(|(_, value)| value.clone())
    else {
        return Vec::new();
    };
    let Some(xobjects) = crate::entries_of_value(document, &xobjects) else { return Vec::new() };
    let mut out: Vec<(String, u64)> = Vec::new();
    for (name, value) in xobjects {
        let Some(number) = crate::number_of(&value) else { continue };
        let Some(node) = document.walk().find(|node| crate::the_number_of(node) == Some(number)) else {
            continue;
        };
        out.push((name, node.id));
    }
    out
}

/// The **resources** of a node: the dictionaries a page or a form may
/// draw from.
///
/// The tree's own rule: the resources of a form are its own, and the
/// resources of the page are used when the form has none.
pub(crate) fn resources_of(document: &Document, node: &Node) -> Vec<(String, Json)> {
    let entries = crate::entries_of(&node.data);
    let Some(value) = entries.iter().find(|(key, _)| key == "Resources").map(|(_, value)| value.clone())
    else {
        return Vec::new();
    };
    crate::entries_of_value(document, &value).unwrap_or_default()
}

/// The **XObjects** of a set of resources: the name each has and the
/// node of it.
pub(crate) fn xobjects_of_resources(document: &Document, resources: &[(String, Json)]) -> Vec<(String, u64)> {
    let Some(value) = resources.iter().find(|(key, _)| key == "XObject").map(|(_, value)| value.clone())
    else {
        return Vec::new();
    };
    let Some(xobjects) = crate::entries_of_value(document, &value) else { return Vec::new() };
    let mut out: Vec<(String, u64)> = Vec::new();
    for (name, value) in xobjects {
        let Some(number) = crate::number_of(&value) else { continue };
        let Some(node) = document.walk().find(|node| crate::the_number_of(node) == Some(number)) else {
            continue;
        };
        out.push((name, node.id));
    }
    out
}

/// Whether an XObject is an **image**: the tree's own rule, the
/// `/Subtype` of the object.
pub(crate) fn is_an_image(document: &Document, xobject: u64) -> bool {
    document
        .node(xobject)
        .map(|node| {
            crate::entries_of(&node.data)
                .iter()
                .any(|(key, value)| key == "Subtype" && value.as_str() == Some("Image"))
        })
        .unwrap_or(false)
}

/// Whether an XObject is a **form**: the tree's own rule, the
/// `/Subtype` of the object.
pub(crate) fn is_a_form(document: &Document, xobject: u64) -> bool {
    document
        .node(xobject)
        .map(|node| {
            crate::entries_of(&node.data)
                .iter()
                .any(|(key, value)| key == "Subtype" && value.as_str() == Some("Form"))
        })
        .unwrap_or(false)
}

/// The **samples** of an image: the bytes of them, and the shape they
/// have — width, height, a row, the bits a pixel, and whether it is a
/// mask.
pub(crate) type Samples = (Vec<u8>, usize, usize, usize, usize, bool);

/// The **samples** of an image: the bytes of them, and the shape they
/// have.
///
/// `Err` says why the image cannot be read — and the tree's own rule
/// for an image it cannot read is to take it away.
pub(crate) fn samples_of(document: &Document, node: &Node) -> Result<Samples, Unreadable> {
    let entries = crate::entries_of(&node.data);
    // The **codec** of the image: the ones the kit cannot undo are not
    // undone.
    if let Some(names) = crate::filters::filter_of(&entries) {
        for name in &names {
            crate::filters::Filter::by_name(name).ok_or(Unreadable::Other)?;
        }
    }
    // The numbers of the file are held as they were written, and a
    // number that is not a whole one is not a number of an image.
    let number = |key: &str| {
        entries
            .iter()
            .find(|(name, _)| name == key)
            .and_then(|(_, value)| value.as_f64())
            .filter(|value| value.is_finite() && value.fract() == 0.0)
            .map(|value| value as i64)
    };
    let width = number("Width").ok_or(Unreadable::Other)?;
    let height = number("Height").ok_or(Unreadable::Other)?;
    if width <= 0 || height <= 0 {
        return Err(Unreadable::Other);
    }
    let pixels = (width as u64).saturating_mul(height as u64);
    if pixels > MAX_PDF_IMAGE_PIXELS {
        return Err(Unreadable::TooManyPixels { pixels });
    }
    let mask = entries.iter().any(|(key, value)| key == "ImageMask" && value.as_bool() == Some(true));
    let (components, bits) = if mask {
        (1usize, 1usize)
    } else {
        (
            components(document, &entries).ok_or(Unreadable::Other)?,
            number("BitsPerComponent").ok_or(Unreadable::Other)? as usize,
        )
    };
    if !matches!(bits, 1 | 2 | 4 | 8 | 16) {
        return Err(Unreadable::Other);
    }
    // The **bytes** of the samples: the filter and the predictor are
    // undone.
    let decoded = crate::decoded_bytes(node, None, None, false, COMMAND).map_err(|_| Unreadable::Other)?;
    let row = (width as usize * components * bits).div_ceil(8);
    if decoded.bytes.len() < row * height as usize {
        return Err(Unreadable::Other);
    }
    let mut bytes = decoded.bytes;
    bytes.truncate(row * height as usize);
    Ok((bytes, width as usize, height as usize, row, components * bits, mask))
}

/// The **covered pixels** of an image are cleared.
///
/// - `Err` when the image cannot be read: it is taken away, and the
///   error says why.
/// - `Ok(None)` when no pixel of it is covered: it is left as it is.
/// - `Ok(Some(bytes))` when the samples are cleared.
pub fn clear(
    document: &Document,
    node: &Node,
    ctm: &Matrix,
    rects: &[[f64; 4]],
) -> Result<Option<Vec<u8>>, Unreadable> {
    let (mut data, width, height, row, bits_per_pixel, mask) = samples_of(document, node)?;
    let entries = crate::entries_of(&node.data);
    // An image mask paints with the sample **zero**, unless the decode
    // says the other way round: a cleared sample must not paint.
    let inverted = entries
        .iter()
        .find(|(key, _)| key == "Decode")
        .and_then(|(_, value)| value.as_array())
        .and_then(|list| list.first())
        .and_then(|first| first.as_f64())
        == Some(1.0);
    let clear_bit = mask && !inverted;
    let mut cleared = 0usize;
    for line in 0..height {
        // The image space: the origin is the bottom left of the unit
        // square, and the first row of the samples is the top one.
        let v = 1.0 - (line as f64 + 0.5) / height as f64;
        let (ax, ay) = ctm.apply(0.0, v);
        let (bx, by) = ctm.apply(1.0, v);
        let bounds = [ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)];
        // The **row** is not under the region: nothing of it is
        // cleared, and the row is not looked at again.
        let under = rects.iter().any(|rect| {
            crate::redact::overlaps(*rect, [bounds[0], bounds[1] - 0.01, bounds[2], bounds[3] + 0.01])
        });
        if !under {
            continue;
        }
        for column in 0..width {
            let u = (column as f64 + 0.5) / width as f64;
            let (x, y) = ctm.apply(u, v);
            let covered =
                rects.iter().any(|rect| x >= rect[0] && x <= rect[2] && y >= rect[1] && y <= rect[3]);
            if !covered {
                continue;
            }
            cleared += 1;
            let start = line * row * 8 + column * bits_per_pixel;
            for bit in start..start + bits_per_pixel {
                let (byte, shift) = (bit / 8, 7 - bit % 8);
                if clear_bit {
                    data[byte] |= 1 << shift;
                } else {
                    data[byte] &= !(1 << shift);
                }
            }
        }
    }
    if cleared == 0 {
        return Ok(None);
    }
    Ok(Some(data))
}

/// The **entries** of the dictionary of an image, without the ones that
/// say how its bytes are encoded.
///
/// The tree's own rule: the new image carries the dictionary of the old
/// one, and the length and the filter of the old bytes are not its own.
pub fn entries_of_an_image(node: &Node) -> Vec<(String, Json)> {
    crate::entries_of(&node.data)
        .into_iter()
        .filter(|(key, _)| key != "Filter" && key != "Length" && key != "DecodeParms")
        .collect()
}
