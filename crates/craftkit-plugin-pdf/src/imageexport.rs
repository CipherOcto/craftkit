//! The **images of a page**: they can be exported, and what is exported
//! is what the page holds.
//!
//! A page carries its pictures as **image XObjects**: the bytes of them
//! are in the file, and the page's resources name them. The tree's
//! export reads those bytes and writes them out as files of their own.
//!
//! # The rules
//!
//! - **The images of a page are the images it holds**: the image
//!   XObjects of its resources, and the images of the forms it draws.
//!   Each one is exported **once**, and the forms are followed no
//!   deeper than twelve.
//! - **What is exported is what the page holds.** An image whose bytes
//!   are a JPEG is written as it is, byte for byte, because that is
//!   what the file holds. Every other image is **decoded** and written
//!   as a PNG, with the tree's own writer.
//! - **An image the kit cannot read is not exported**, and the report
//!   says which one it was and why. The tree does not write a picture
//!   it has not read.
//! - **The samples of an image are the colours they hold**: a gray, a
//!   red-green-blue or a cyan-magenta-yellow-black. An image whose
//!   samples are not colours — an index into a palette, a separation —
//!   is not exported, because the tree cannot paint it and will not
//!   guess.
//! - **The name of a file is derived**: the page it came from and the
//!   number of the image on that page.
//!
//! # What the port found
//!
//! - **The upstream writes the images of the page and of the forms it
//!   draws**, and skips the small ones. Here every image the page holds
//!   is exported, and none is skipped for being small: a small picture
//!   is a picture.
//! - **The upstream keeps the JPEG and re-encodes the rest**. Here the
//!   JPEG is written as it is, and the rest is decoded and written as
//!   a PNG by the tree's own writer.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, NodeRef, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.images.export";

/// How deep the **forms** of a page are followed.
const MAX_FORM_DEPTH: usize = 12;

/// The **format** a file is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    /// The bytes are a JPEG, and they are written as they are.
    Jpeg,
    /// The samples were decoded, and they are written as a PNG.
    Png,
}

impl Format {
    /// The **extension** of a file of this format.
    fn extension(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
        }
    }
}

/// An **image** of a page: the node that holds it, and the name the
/// page gives it.
struct Image {
    /// The node of the image.
    id: u64,
    /// The name the resources give it.
    name: String,
}

/// The **images of a page**: the ones of its resources, and the ones of
/// the forms it draws.
///
/// The tree's own rule: the resources of a form are its own, and the
/// resources of the page are used when the form has none. An image is
/// exported **once**, and the forms are followed no deeper than
/// [`MAX_FORM_DEPTH`].
fn images_of_page(document: &Document, page: u64) -> Vec<Image> {
    let Some(node) = document.node(page) else { return Vec::new() };
    let resources = crate::image::resources_of(document, node);
    let mut images: Vec<Image> = Vec::new();
    let mut forms: Vec<u64> = Vec::new();
    collected(document, &resources, &resources, &mut images, &mut forms, 0);
    images
}

/// The **images** of a set of resources, and of the forms it draws.
fn collected(
    document: &Document,
    resources: &[(String, Json)],
    fallback: &[(String, Json)],
    images: &mut Vec<Image>,
    forms: &mut Vec<u64>,
    depth: usize,
) {
    if depth > MAX_FORM_DEPTH {
        return;
    }
    for (name, id) in crate::image::xobjects_of_resources(document, resources) {
        if crate::image::is_an_image(document, id) {
            if images.iter().any(|image| image.id == id) {
                continue;
            }
            images.push(Image { id, name });
            continue;
        }
        if !crate::image::is_a_form(document, id) || forms.contains(&id) {
            continue;
        }
        forms.push(id);
        let Some(form) = document.node(id) else { continue };
        let own = crate::image::resources_of(document, form);
        let resources = if own.is_empty() { fallback } else { &own };
        collected(document, resources, fallback, images, forms, depth + 1);
    }
}

/// The **format** of an image: the bytes of it are a JPEG, or they are
/// samples the tree can decode.
///
/// The tree's own rule: a stream that names no filter holds its bytes
/// as they are, and they are the samples of the image.
fn format_of(entries: &[(String, Json)]) -> Format {
    let jpeg = crate::filters::filter_of(entries)
        .and_then(|names| names.last().cloned())
        .is_some_and(|last| last == "DCTDecode");
    if jpeg { Format::Jpeg } else { Format::Png }
}

/// The **samples** of an image, as eight bits a component.
///
/// The tree's own rule: a sample of fewer than eight bits is scaled to
/// the whole range, and a sample of sixteen is read from its high byte.
fn samples_of(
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

/// The **decode** of an image: the range of every component, and
/// whether it is the other way round.
///
/// The tree's own rule: a decode whose first number is the greater one
/// says the samples are the other way round, and they are turned.
fn decode_of(entries: &[(String, Json)], components: usize) -> Vec<(f64, f64)> {
    let numbers: Vec<f64> = entries
        .iter()
        .find(|(key, _)| key == "Decode")
        .and_then(|(_, value)| value.as_array())
        .map(|list| list.iter().filter_map(|item| item.as_f64()).collect())
        .unwrap_or_default();
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(components);
    for at in 0..components {
        let low = numbers.get(at * 2).copied().unwrap_or(0.0);
        let high = numbers.get(at * 2 + 1).copied().unwrap_or(1.0);
        out.push((low, high));
    }
    out
}

/// The **pixels** of an image: red, green, blue and an alpha, four
/// bytes a pixel.
///
/// The tree's own rule: a gray is the same colour three times, a
/// cyan-magenta-yellow-black is turned into red, green and blue by the
/// two inks laid over each other, and an image mask paints with the
/// sample zero and is transparent with the sample one.
fn pixels_of(
    samples: &[u8],
    width: usize,
    height: usize,
    space: crate::image::Space,
    components: usize,
    mask: bool,
    decode: &[(f64, f64)],
) -> Option<Vec<u8>> {
    let count = width.checked_mul(height)?;
    if samples.len() < count * components {
        return None;
    }
    let mut out: Vec<u8> = Vec::with_capacity(count * 4);
    for at in 0..count {
        // The **value** of every component, turned by the decode.
        let mut values: Vec<u8> = Vec::with_capacity(components);
        for component in 0..components {
            let raw = samples[at * components + component];
            let (low, high) = decode.get(component).copied().unwrap_or((0.0, 1.0));
            let value = raw as f64 / 255.0;
            let turned = if low > high { high + (low - high) * value } else { low + (high - low) * value };
            values.push((turned.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        let (r, g, b, a) = if mask {
            // An image mask **paints** with the sample zero.
            let painted = values.first().copied().unwrap_or(0) == 0;
            if painted { (0, 0, 0, 255) } else { (0, 0, 0, 0) }
        } else {
            match space {
                crate::image::Space::Gray => {
                    let gray = values.first().copied().unwrap_or(0);
                    (gray, gray, gray, 255)
                }
                crate::image::Space::Rgb => (
                    values.first().copied().unwrap_or(0),
                    values.get(1).copied().unwrap_or(0),
                    values.get(2).copied().unwrap_or(0),
                    255,
                ),
                crate::image::Space::Cmyk => {
                    let ink = |at: usize| f64::from(values.get(at).copied().unwrap_or(0)) / 255.0;
                    let black = ink(3);
                    let channel = |at: usize| (((1.0 - ink(at)) * (1.0 - black)) * 255.0).round() as u8;
                    (channel(0), channel(1), channel(2), 255)
                }
                crate::image::Space::Other => return None,
            }
        };
        out.extend_from_slice(&[r, g, b, a]);
    }
    Some(out)
}

/// The **file** an image is written as: the bytes of it and the format
/// they are in.
///
/// `Err` says why the image cannot be exported.
fn file_of(document: &Document, id: u64) -> Result<(Format, Vec<u8>), String> {
    let Some(node) = document.node(id) else {
        return Err("the image is not in the document".to_string());
    };
    let entries = crate::entries_of(&node.data);
    let format = format_of(&entries);
    let Some(path) = node.stream.clone() else {
        return Err("the image has no file".to_string());
    };
    let limits = crate::filters::Limits::default();
    let bytes = craftkit_sdk::files::read_bounded(std::path::Path::new(&path), limits.max_input as u64)
        .map_err(|message| format!("the image cannot be read: {message}"))?;
    if format == Format::Jpeg {
        // The bytes are a JPEG, and they are written as they are.
        return Ok((format, bytes));
    }
    // The **samples**: the tree's own rule for reading them.
    let Some((raw, width, height, row, total, mask)) = crate::image::samples_of(document, node) else {
        return Err("the samples of the image cannot be read".to_string());
    };
    let (space, components) = if mask {
        (crate::image::Space::Gray, 1usize)
    } else {
        let Some(space) = crate::image::space_of(document, &entries) else {
            return Err("the image has no colour space".to_string());
        };
        space
    };
    if space == crate::image::Space::Other {
        return Err("the samples of the image are not colours".to_string());
    }
    let Some(bits) = total.checked_div(components) else {
        return Err("the samples of the image have no width".to_string());
    };
    let Some(samples) = samples_of(&raw, width, height, row, bits, components) else {
        return Err("the samples of the image cannot be laid out".to_string());
    };
    let decode = decode_of(&entries, components);
    let Some(pixels) = pixels_of(&samples, width, height, space, components, mask, &decode) else {
        return Err("the samples of the image cannot be painted".to_string());
    };
    let Some(picture) = craftkit_raster::Image::from_pixels(width, height, pixels) else {
        return Err("the pixels of the image do not fit its size".to_string());
    };
    Ok((format, craftkit_raster::png::write(&picture)))
}

commands! {
    /// **Export** the images of the pages of a document.
    ///
    /// The images are written as files of their own: a JPEG as it is,
    /// and every other image as a PNG.
    ///
    /// The **page** is the page whose images are exported; every page
    /// of the document when it is not named.
    ///
    /// The **directory** is where the files are written. The name of
    /// each file is derived: the page it came from, and the number of
    /// the image on that page.
    pdf.images.export {
        area: "pdf",
        layer: "pdf",
        icon: "file",
        params: {
            /// The page whose images are exported; every page of the
            /// document when it is not named.
            page: Option<NodeRef>,
            /// The directory the files are written into.
            directory: Text,
        },
        run: {
            let id = COMMAND.to_string();
            let directory = self.directory.0.trim().to_string();
            if directory.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "the directory is empty, and there is nowhere to write to".to_string(),
                });
            }
            std::fs::create_dir_all(&directory).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the directory cannot be made: {error}"),
            })?;
            // The **pages**: the pages of the document, in their order.
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and there is nothing to export"
                        .to_string(),
                });
            };
            if tree.truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            let pages: Vec<u64> = match self.page {
                Some(page) => {
                    if !tree.pages.contains(&page.0) {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("the node `{}` is not a page of the document", page.0),
                        });
                    }
                    vec![page.0]
                }
                None => tree.pages.clone(),
            };
            let mut exported: Vec<Json> = Vec::new();
            let mut skipped: Vec<Json> = Vec::new();
            for page in &pages {
                let number = crate::pageorder::the_number_of_the_page(session.document(), *page)
                    .unwrap_or(0);
                let images = images_of_page(session.document(), *page);
                for (at, image) in images.iter().enumerate() {
                    match file_of(session.document(), image.id) {
                        Ok((format, bytes)) => {
                            let name = format!("page_{number}_image_{}.{}", at + 1, format.extension());
                            let path = std::path::Path::new(&directory).join(&name);
                            std::fs::write(&path, &bytes).map_err(|error| EngineError::Failed {
                                id: id.clone(),
                                message: format!("the image cannot be written: {error}"),
                            })?;
                            exported.push(json!({
                                "page": number,
                                "image": at + 1,
                                "name": image.name,
                                "file": path.to_string_lossy(),
                                "format": format.extension(),
                                "bytes": bytes.len(),
                            }));
                        }
                        Err(reason) => skipped.push(json!({
                            "page": number,
                            "image": at + 1,
                            "name": image.name,
                            "reason": reason,
                        })),
                    }
                }
            }
            let message = format!(
                "exported {} of the images, and {} were not exported",
                exported.len(),
                skipped.len()
            );
            Ok(Outcome::new(message).with_data(json!({
                "directory": directory,
                "exported": exported,
                "skipped": skipped,
            })))
        }
    }
}
