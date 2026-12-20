//! `craftkit-plugin-image` — the document model of a **picture**.
//!
//! # What is ported
//!
//! The family has pictures everywhere — an artist's stage, a publishing
//! application's placed objects, a spreadsheet's cell pictures — and in
//! every one of them a picture is **a file beside the document** and a
//! **size** inside it. The pixels are never in the document, and the
//! kit's own **stream** (§25) is what says so.
//!
//! - a **picture** — a node whose **payload** holds the size and the
//!   format, and whose **stream** is the file;
//! - the **size** — read from the picture's header, and never from the
//!   pixels;
//! - the **aspect ratio** and the **pixel count** — derived;
//! - an **ink drawing** — a node whose payload holds the points of a
//!   stroke and the width of the line that joins them;
//! - a **render scene** — a node whose payload holds the bodies and the
//!   lights of a scene, and the picture the image battery exports from it.
//!
//! # The three things the port found
//!
//! - **A picture is a size and a file, and never the pixels.** The
//!   family keeps the bytes beside the document and writes them into the
//!   package on save — so the document that an application edits holds
//!   two numbers and a name, and the file holds the rest.
//! - **The header is the only part of the picture the document needs.**
//!   So the reader reads the **head** of the file and stops: a picture
//!   of forty megabytes is measured by reading a few kilobytes of it,
//!   and the rest of it is never in memory.
//! - **A picture is an *open* kind.** The family has a vector of
//!   picture kinds — raster, vector, PDF — and every new one is a
//!   change in the model, the reader, the writer and the panel. Here
//!   the **format is data**: the payload says which format it is, and
//!   the kit says nothing about what a raster is.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod edit;
mod ink;
mod render;
mod separations;

pub use edit::{REMOVE_BACKGROUND, REMOVE_WATERMARK, RemoveBackground, RemoveWatermark};
pub use ink::{INK_DRAW, INK_KIND, InkDraw, InkKind, InkNode, MAX_INK_POINTS, MAX_INK_WIDTH};
pub use render::{AddScene, RENDER_SCENE_KIND, RenderExport, RenderSceneKind};
pub use separations::{INK_SEPARATE, InkSeparate, SEPARATION_KIND, SeparationKind};

use craftkit_derive::{Command, Layer, NodeKind, Panel};
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, Outcome, Session, Text};

/// The image layer.
///
/// It needs the core and the size reader, and it says so.
#[derive(Layer)]
#[layer(id = "image", name = "Image", requires("core"))]
pub struct ImageLayer;

/// A **picture**: a size, a format, and a file.
///
/// The payload holds the two numbers a layout needs, and the stream holds
/// the name of the file the bytes are in. The pixels are in neither.
#[derive(NodeKind)]
#[node_kind(kind = "image.picture", label = "Picture", layer = "image", evaluates)]
pub struct PictureKind;

impl PictureKind {
    /// Not drawn.
    ///
    /// A picture is a file, and the kit cannot draw a file: what it can
    /// do is say how big it is.
    /// How a picture is drawn: its **pixels**, in its place.
    ///
    /// The pixels are in the **file** and not in the document, so they
    /// are read when the picture is drawn: the file is read, decoded
    /// and put on the canvas. That is a cost every frame, and it is the
    /// honest one — a document that held the pixels would be a
    /// document of a different kind.
    fn paint(node: &Node, _document: &craftkit_sdk::Document, canvas: &mut dyn craftkit_sdk::Canvas) {
        let Some(picture) = picture_of(node) else { return };
        let Some(rect) = node.rect else { return };
        canvas.picture(rect, &picture);
    }

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a picture **means**: its size, and what follows from it.
    ///
    /// The aspect ratio and the pixel count are **derived**: they are
    /// worked out from the two numbers, and they are never stored.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let width = node.data.get("width").and_then(|width| width.as_u64()).unwrap_or(0);
        let height = node.data.get("height").and_then(|height| height.as_u64()).unwrap_or(0);
        let aspect = if height == 0 { None } else { Some(width as f64 / height as f64) };
        Some(json!({
            "width": width,
            "height": height,
            "pixels": width * height,
            "aspect": aspect,
            "format": node.data.get("format").cloned().unwrap_or(Json::Null),
            "stream": node.stream.clone(),
        }))
    }
}

/// Put a picture in the document.
///
/// The file is read **within a limit**, and only its **head** is read:
/// the size is in the header, and the pixels are in the file.
#[derive(Command)]
#[command(id = "image.add", area = "image", layer = "image", icon = "image", mutates, undoable)]
pub struct AddPicture {
    /// The picture file.
    pub path: Text,
    /// What to call it.
    pub name: Option<Text>,
    /// Where it goes, if it goes somewhere: `{"x": 0, "y": 0, "w": 10, "h": 10}`.
    ///
    /// A picture without a place is a picture that is not in the
    /// document's space, and one that is cannot be drawn.
    pub rect: Option<craftkit_sdk::serde_json::Value>,
}

impl AddPicture {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let path = self.path.0.clone();
        let (size, stopped) = measure(&path)?;
        let name = match &self.name {
            Some(name) => name.0.clone(),
            None => file_name(&path),
        };
        let id = session.document_mut()?.add_node(name.clone(), "image.picture", None);
        let rect = read_rect(self.rect.as_ref())?;
        if let Some(node) = session.document_mut()?.node_mut(id) {
            node.data = json!({
                "width": size.width,
                "height": size.height,
                "format": size.format,
            });
            // The bytes are in the file, and the document says where.
            node.stream = Some(path.clone());
            node.rect = rect;
        }
        Ok(Outcome::changed(format!("added a picture `{name}`")).with_data(json!({
            "id": id,
            "kind": "image.picture",
            "width": size.width,
            "height": size.height,
            "format": size.format,
            "head_truncated": stopped,
            "path": path,
        })))
    }
}

/// Read the place a picture goes.
///
/// The shape is the core's own: four numbers, and every one of them
/// finite. A place with a number that is not a number is not a place.
fn read_rect(value: Option<&Json>) -> Result<Option<craftkit_sdk::Rect>, EngineError> {
    let Some(value) = value else { return Ok(None) };
    let Some(object) = value.as_object() else {
        return Err(EngineError::Failed {
            id: "image.add".to_string(),
            message: "a place is four numbers".to_string(),
        });
    };
    let mut numbers = [0.0f64; 4];
    for (index, key) in ["x", "y", "w", "h"].into_iter().enumerate() {
        let Some(number) = object.get(key).and_then(|number| number.as_f64()) else {
            return Err(EngineError::Failed {
                id: "image.add".to_string(),
                message: format!("a place has a `{key}`"),
            });
        };
        if !number.is_finite() {
            return Err(EngineError::Failed {
                id: "image.add".to_string(),
                message: format!("the `{key}` of a place is a number"),
            });
        }
        numbers[index] = number;
    }
    Ok(Some(craftkit_sdk::Rect { x: numbers[0], y: numbers[1], w: numbers[2], h: numbers[3] }))
}

/// How big a picture is, and the format it is in.
///
/// The size is the two numbers a layout needs, and the format is the
/// name the file is in: `png`, `jpeg` or `tiff`.
struct Measured {
    /// How wide it is.
    width: u64,
    /// How tall it is.
    height: u64,
    /// The format it is in.
    format: &'static str,
}

impl Measured {
    /// How many **pixels** it has.
    fn pixels(&self) -> u64 {
        self.width * self.height
    }

    /// The **aspect ratio** of the picture: its width over its height.
    fn aspect(&self) -> Option<f64> {
        if self.height == 0 { None } else { Some(self.width as f64 / self.height as f64) }
    }
}

/// How big a picture is.
///
/// It changes nothing, so it is not an undo step: a measurement is not
/// an edit.
#[derive(Command)]
#[command(id = "image.measure", area = "image", layer = "image", icon = "image", no_journal)]
pub struct MeasurePicture {
    /// The picture file.
    pub path: Text,
}

impl MeasurePicture {
    fn run(&self, _session: &mut Session) -> Result<Outcome, EngineError> {
        let path = self.path.0.clone();
        let (size, stopped) = measure(&path)?;
        Ok(Outcome::new(format!("{} by {}", size.width, size.height)).with_data(json!({
            "width": size.width,
            "height": size.height,
            "pixels": size.pixels(),
            "aspect": size.aspect(),
            "format": size.format,
            "path": path,
            "head_truncated": stopped,
        })))
    }
}

/// The panel that shows the pictures.
#[derive(Panel)]
#[panel(
    id = "panel.image",
    label = "Image",
    layer = "image",
    commands("image.add", "image.measure", "image.ink.draw")
)]
pub struct ImagePanel;

/// The most bytes of a picture's **head** that are read.
///
/// The header is at the front of the file, and a megabyte of it is more
/// than any picture needs. The limit is this program's, and the kit's
/// own number is beside it.
///
/// The reader says when it **stopped** at this bound: the answer carries
/// `head_truncated`, and a refusal names the bound.
pub const MAX_IMAGE_HEAD_BYTES: u64 = 1024 * 1024;

/// The size of the picture in that file.
///
/// Only the **head** of the file is read: the size is in the header, and
/// the pixels are not needed to know how big the picture is.
///
/// The second value says whether the reader **stopped** at the bound: the
/// file is longer than the head that was read.
fn measure(path: &str) -> Result<(Measured, bool), EngineError> {
    let (head, stopped) =
        craftkit_sdk::files::read_prefix_bounded(std::path::Path::new(path), MAX_IMAGE_HEAD_BYTES)
            .map_err(|message| EngineError::Failed { id: "image".to_string(), message })?;
    // A **TIFF** file is a container of directories, and the size of
    // the picture is in the first of them: the tree's own TIFF reader
    // is asked for it.
    if craftkit_tiff::Tiff::is_tiff(&head) {
        let tiff = craftkit_tiff::Tiff::read(&head).map_err(|message| EngineError::Failed {
            id: "image".to_string(),
            message: message.to_string(),
        })?;
        let directory = tiff.directories.first().ok_or_else(|| EngineError::Failed {
            id: "image".to_string(),
            message: "the file has no directory".to_string(),
        })?;
        let (width, height) = directory.size().map_err(|message| EngineError::Failed {
            id: "image".to_string(),
            message: message.to_string(),
        })?;
        return Ok((
            Measured { width: u64::from(width), height: u64::from(height), format: "tiff" },
            stopped,
        ));
    }
    match craftkit_image::size(&head) {
        Ok(size) => Ok((
            Measured {
                width: u64::from(size.width),
                height: u64::from(size.height),
                format: size.format.name(),
            },
            stopped,
        )),
        Err(message) => Err(EngineError::Failed {
            id: "image".to_string(),
            message: if stopped {
                format!("{message}: the head of the file was cut at {MAX_IMAGE_HEAD_BYTES} bytes")
            } else {
                message
            },
        }),
    }
}

/// The **pixels** of a picture, read from its file.
///
/// The file is read whole and decoded: the PNG reader and the JPEG
/// decoder are the tree's own (§ the picture's own section), and the
/// picture comes back as four bytes a pixel.
///
/// The reading is **within the kit's own bounds**, and not within the
/// decoders' own: a decoder's default limit is a limit on one call, and
/// a picture is memory before anybody knows how big it is. So the file
/// is read under a bound, and the decoders are given limits that keep
/// the tree's bound.
fn picture_of(node: &Node) -> Option<craftkit_sdk::picture::Picture> {
    use craftkit_sdk::picture::{MAX_PICTURE_BYTES, MAX_PICTURE_DECODE_BYTES, MAX_PICTURE_PIXELS};
    let path = node.stream.clone()?;
    let format = node.data.get("format").and_then(|format| format.as_str())?;
    // The file is read **within a bound**: its length is checked first,
    // so a file that is too big is refused without being read. The bound
    // is the kit's own: a file that cannot hold the picture is refused
    // before it is read into memory.
    let bytes = craftkit_sdk::files::read_bounded(std::path::Path::new(&path), MAX_PICTURE_BYTES).ok()?;
    match format {
        "png" => {
            let limits = craftkit_png::Limits { max_output: MAX_PICTURE_BYTES as usize };
            let picture = craftkit_png::read(&bytes, &limits).ok()?;
            // The **pixels** are the bound too: a picture of one sample a
            // pixel inflates to fewer bytes than a picture of four, and
            // the samples are made into four a pixel afterwards.
            let pixels = u64::from(picture.width) * u64::from(picture.height);
            if pixels == 0 || pixels > MAX_PICTURE_PIXELS {
                return None;
            }
            Some(craftkit_sdk::picture::Picture::from_samples(
                picture.width,
                picture.height,
                picture.channels,
                picture.samples,
            ))
        }
        "jpeg" => {
            let mut limits = craftkit_jpeg::Limits::default();
            limits.max_pixels = MAX_PICTURE_PIXELS;
            limits.max_alloc = MAX_PICTURE_DECODE_BYTES;
            let decoded = craftkit_jpeg::decode(&bytes, &limits, None).ok()?;
            let pixels = u64::from(decoded.width) * u64::from(decoded.height);
            if pixels == 0 || pixels > MAX_PICTURE_PIXELS {
                return None;
            }
            // A JPEG may be eight or twelve bits a sample, and a
            // canvas wants eight.
            let samples = match decoded.samples {
                craftkit_jpeg::Samples::U8(samples) => samples,
                craftkit_jpeg::Samples::U16(samples) => {
                    samples.into_iter().map(|sample| (sample >> 8) as u8).collect()
                }
            };
            Some(craftkit_sdk::picture::Picture::from_samples(
                decoded.width,
                decoded.height,
                decoded.components,
                samples,
            ))
        }
        // A **TIFF** file is a container of directories, and the
        // picture is in the first of them: the tree's own TIFF reader
        // reads the pixels out of the pieces the file is made of.
        "tiff" => {
            let tiff = craftkit_tiff::Tiff::read(&bytes).ok()?;
            let image = tiff.image(0).ok()?;
            let raster = image.decode(&bytes).ok()?;
            Some(craftkit_sdk::picture::Picture::from_samples(
                raster.width,
                raster.height,
                raster.channels,
                raster.samples,
            ))
        }
        _ => None,
    }
}

/// The name of a file, without the folders it is in.
fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

// The whole of the battery, on every target.
craftkit_sdk::plugin_anchor!(
    ImageLayer,
    PictureKind,
    AddPicture,
    MeasurePicture,
    ImagePanel,
    InkKind,
    InkDraw,
    SeparationKind,
    InkSeparate,
    RemoveBackground,
    RemoveWatermark,
    RenderSceneKind,
    AddScene,
    RenderExport
);
