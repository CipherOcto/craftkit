//! **Exporting a composition to a video file.**
//!
//! An **export** is the composition's frames packed into one file: the
//! file's **format** and its **quality** are asked for, and the frames
//! are the pictures the tree's own rasteriser draws of the document.
//!
//! # What the port found
//!
//! - **The tree writes one format: MP4.** The upstream's two formats are
//!   `mp4` and `webm`; a WebM track is VP8, VP9 or AV1, and the tree
//!   compresses no picture, so `webm` is refused by name and `mp4` is
//!   the format the tree writes.
//! - **The frames are uncompressed.** The container is the tree's own
//!   `craftkit-video` library, which carries frames into an MP4 and
//!   reads them back, and does not encode them. The four **quality
//!   presets** of the upstream are accepted and are four names; with no
//!   compression in the track, the four write the same pixels.
//! - **The tree carries no sound.** The upstream's export may include
//!   the audio; here a movie is a picture track, and asking for the
//!   sound is refused by name rather than silently writing a silent
//!   movie.
//! - **The tree draws what it draws.** Each frame is the document as
//!   the rasteriser paints it: the tree evaluates no time into pixels
//!   yet, and a clip's media is not drawn, so every frame of an export
//!   is the same picture. A composition of no length has no frames to
//!   write and is refused by name.
//! - **A frame is the tree's own bound.** The picture's side and its
//!   pixels are the rasteriser's bounds, and the movie's frames and
//!   bytes are the container's bounds; a request outside them is refused
//!   by name, not made smaller.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Bool, Camera, EngineError, NodeRef, Number, Outcome, Text};

use crate::rates::{length_in_frames, sequence_rate};

/// The **formats** the tree writes.
const FORMATS: [&str; 1] = ["mp4"];

/// The **formats** the upstream asks for that the tree does not write,
/// and refuses by name.
const REFUSED_FORMATS: [&str; 1] = ["webm"];

/// The **quality** presets of the upstream.
const QUALITIES: [&str; 4] = ["low", "medium", "high", "very_high"];

/// A whole number of pixels above zero, or a refusal.
fn pixels(value: Number, what: &str, id: &str) -> Result<usize, EngineError> {
    if !value.0.is_finite() || value.0 <= 0.0 || value.0.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a whole number of pixels above zero, and this is {}", value.0),
        });
    }
    let side = value.0 as u64;
    if side > u64::from(craftkit_video::MAX_VIDEO_SIDE) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "a picture is at most {} pixels a side, and {what} is {side}",
                craftkit_video::MAX_VIDEO_SIDE
            ),
        });
    }
    Ok(side as usize)
}

commands! {
    /// **Export** a composition to a video file.
    ///
    /// The file's **format** and its **quality** are asked for, and the
    /// frames are the pictures the rasteriser draws of the document.
    film.export.video {
        area: "film",
        layer: "film",
        icon: "film",
        params: {
            /// The composition: a sequence, which is an item.
            sequence: NodeRef,
            /// The format of the file: `mp4`.
            format: Text,
            /// The quality: `low`, `medium`, `high` or `very_high`.
            quality: Text,
            /// The width of the pictures, in pixels.
            width: Number,
            /// The height of the pictures, in pixels.
            height: Number,
            /// How many frames there are in a second. Without it, the rate
            /// of the sequence.
            fps: Option<Number>,
            /// Whether the sound is included. The tree carries no sound
            /// into a movie, and asking for it is refused by name.
            include_audio: Option<Bool>,
            /// Where the file is written.
            to: Text,
        },
        run: {
            let command = "film.export.video";
            let sequence_id = self.sequence.0;
            let Some(sequence) = session.document().node(sequence_id) else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("there is no sequence `{sequence_id}`"),
                });
            };
            if sequence.kind != "film.item" {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!(
                        "the node `{sequence_id}` is a `{}`, and a sequence is an item",
                        sequence.kind
                    ),
                });
            }
            // The **format**: the tree writes MP4 and no other.
            let format = self.format.0.trim().to_lowercase();
            if !FORMATS.contains(&format.as_str()) {
                let message = if REFUSED_FORMATS.contains(&format.as_str()) {
                    "the tree writes no WebM: a WebM track is VP8, VP9 or AV1, and the tree compresses no picture; the format the tree writes is mp4".to_string()
                } else {
                    format!("there is no video format `{format}`: the tree writes mp4")
                };
                return Err(EngineError::Failed { id: command.to_string(), message });
            }
            // The **quality**: the four presets of the upstream.
            let quality = self.quality.0.trim().to_string();
            if !QUALITIES.contains(&quality.as_str()) {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!(
                        "there is no quality `{quality}`: quality is low, medium, high or very_high"
                    ),
                });
            }
            // The **sound**: a movie of the tree is a picture track.
            if self.include_audio.map(|include| include.0).unwrap_or(false) {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "the tree carries no sound into a movie: a movie here is a picture track, and no sound track is written".to_string(),
                });
            }
            // The **size** of the pictures.
            let width = pixels(self.width, "a width", command)?;
            let height = pixels(self.height, "a height", command)?;
            // The **rate**: the caller's, or the sequence's own.
            let (num, den) = sequence_rate(sequence);
            let fps = match &self.fps {
                Some(fps) => {
                    let count = fps.0;
                    if !count.is_finite() || count <= 0.0 || count.fract() != 0.0 {
                        return Err(EngineError::Failed {
                            id: command.to_string(),
                            message: format!(
                                "the frames of a second is a whole number above zero, and this is {count}"
                            ),
                        });
                    }
                    if count > 1000.0 {
                        return Err(EngineError::Failed {
                            id: command.to_string(),
                            message: format!("the frames of a second is at most 1000, and this is {count}"),
                        });
                    }
                    count as u32
                }
                None => (((num as f64) / (den as f64)).round() as u32).max(1),
            };
            // The **frames**: the length of the composition, in seconds,
            // times the frames of a second.
            let length = length_in_frames(sequence);
            if length == 0 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "the composition has no length: there is no frame to write".to_string(),
                });
            }
            let count = (length as u128) * (den as u128) * (fps as u128) / (num as u128);
            let count = usize::try_from(count).unwrap_or(usize::MAX);
            if count == 0 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!(
                        "the composition is shorter than one frame at {fps} frames a second"
                    ),
                });
            }
            if count > craftkit_video::MAX_VIDEO_FRAMES {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!(
                        "a movie holds at most {} frames, and this one is {count}",
                        craftkit_video::MAX_VIDEO_FRAMES
                    ),
                });
            }
            let frame_bytes = width.saturating_mul(height).saturating_mul(4);
            let total = count.saturating_mul(frame_bytes);
            if total > craftkit_video::MAX_VIDEO_BYTES {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!(
                        "the movie would hold {total} bytes of frames, and a movie holds at most {} bytes",
                        craftkit_video::MAX_VIDEO_BYTES
                    ),
                });
            }
            // The **picture**: the document as the rasteriser paints it.
            let mut raster = craftkit_raster::Raster::new(width, height, Camera::new()).map_err(|message| {
                EngineError::Failed { id: command.to_string(), message }
            })?;
            session.paint(&mut raster);
            let picture = raster.image().pixels().to_vec();
            let frames = vec![picture; count];
            let movie = craftkit_video::Movie { width: width as u32, height: height as u32, fps, frames };
            let bytes = craftkit_video::write(&movie).map_err(|error| EngineError::Failed {
                id: command.to_string(),
                message: format!("the movie cannot be written: {error}"),
            })?;
            // The **file** goes where the caller says.
            let path = self.to.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "the movie goes somewhere".to_string(),
                });
            }
            std::fs::write(&path, &bytes).map_err(|error| EngineError::Failed {
                id: command.to_string(),
                message: format!("the movie cannot be written: {error}"),
            })?;
            Ok(Outcome::new(format!("the composition is exported as an {format} movie")).with_data(json!({
                "sequence": sequence_id,
                "format": format,
                "quality": quality,
                "path": path,
                "bytes": bytes.len(),
                "frames": count,
                "width": width as u32,
                "height": height as u32,
                "fps": fps,
            })))
        }
    }
}
