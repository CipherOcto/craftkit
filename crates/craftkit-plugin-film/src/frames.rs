//! **Extracting a frame** out of a video, and the frame is a picture.
//!
//! A video the tree can read is a **movie the tree's own container wrote**:
//! an MP4 of uncompressed frames, the file `film.export.video` writes and
//! `craftkit-video` reads back. A frame is taken out of it by its number,
//! and the frame is written where the caller says, as a **PNG** picture.
//!
//! # What the port found
//!
//! - **The frame is a picture of its own size.** The movie says how wide
//!   and how tall every frame is, and the picture is that size; the
//!   picture's pixels are the frame's, red, green, blue and alpha in a
//!   row, as the container carries them.
//! - **A frame that is not there is refused by name.** A movie of ten
//!   frames has frames 0 to 9, and there is no frame 10 and no frame
//!   before 0; asking for one is a refusal and not an empty picture.
//! - **A file that is not a movie the tree reads is refused by name**,
//!   with what the container says: the tree decodes no compressed video,
//!   and a file of another codec is not a frame the tree can take out.
//! - **The picture goes where the caller says**, the way a burnt-in
//!   caption's does: the command writes a file and says how many bytes it
//!   wrote.
//!
//! # What it does not do
//!
//! - **There is no video decoder.** The tree's container carries frames
//!   uncompressed; a movie of another codec is refused by name.
//! - **There is no command that puts the frame in the document**: the
//!   picture is a file, and an `image.picture` belongs to the image
//!   battery, which a plugin may not depend on.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Number, Outcome, Text};

commands! {
    /// **Extract** a frame from a video, and write the frame as a picture.
    ///
    /// The video is a movie the tree's own container wrote — an MP4 of
    /// uncompressed frames. The frame is taken by its number, from zero,
    /// and the picture is a PNG written where the caller says.
    film.frame.extract {
        area: "film",
        layer: "film",
        icon: "image",
        params: {
            /// The video file.
            path: Text,
            /// Which frame, from zero.
            frame: Number,
            /// Where the picture is written.
            to: Text,
        },
        run: {
            let command = "film.frame.extract";
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "the video is a file, and this path is empty".to_string(),
                });
            }
            // The **number** of the frame: a whole number from zero.
            let number = self.frame.0;
            if !number.is_finite() || number < 0.0 || number.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("a frame is a whole number from zero, and this is {number}"),
                });
            }
            let number = number as u64;
            // The **video**: a movie the tree's own container reads.
            let bytes = std::fs::read(&path).map_err(|error| EngineError::Failed {
                id: command.to_string(),
                message: format!("the video cannot be read: {error}"),
            })?;
            let movie = craftkit_video::read(&bytes).map_err(|error| EngineError::Failed {
                id: command.to_string(),
                message: format!("the video is not a movie the tree reads: {error}"),
            })?;
            let count = movie.frames.len();
            let index = usize::try_from(number).unwrap_or(usize::MAX);
            let Some(pixels) = movie.frames.get(index) else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the movie has {count} frame(s), and there is no frame {number}"),
                });
            };
            // The **picture**: the frame's pixels, written as a PNG.
            let width = movie.width as usize;
            let height = movie.height as usize;
            let Some(image) = craftkit_raster::Image::from_pixels(width, height, pixels.clone()) else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!(
                        "the frame {number} is not {width} by {height} pixels of four bytes each"
                    ),
                });
            };
            let png = image.to_png();
            let to = self.to.0.trim().to_string();
            if to.is_empty() {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "the picture goes somewhere".to_string(),
                });
            }
            std::fs::write(&to, &png).map_err(|error| EngineError::Failed {
                id: command.to_string(),
                message: format!("the picture cannot be written: {error}"),
            })?;
            Ok(Outcome::new(format!("took frame {number} out of `{path}`")).with_data(json!({
                "path": path,
                "frame": number,
                "frames": count,
                "width": movie.width,
                "height": movie.height,
                "fps": movie.fps,
                "to": to,
                "bytes": png.len(),
            })))
        }
    }
}
