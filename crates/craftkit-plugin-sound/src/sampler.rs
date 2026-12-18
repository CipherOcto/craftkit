//! The **sampler**: a source that plays a sample.
//!
//! A sampler is a source: it plays the sample it was loaded with, and the
//! sample it plays is named by the source — its path, its channels, its
//! length and the rate it was recorded at. Loading a sample reads the file
//! to prove it is audio the kit reads and measures it, so a sample that is
//! not there is **refused** by name.
//!
//! # What the port found
//!
//! - **The tree's sampler is an instrument on a track; here it is a source.**
//!   The tree's `mix.sampler_load` decodes a file into a session source and
//!   makes it the sample of an instrument track's built-in Sampler
//!   instrument. The plan's rule is that a sampler is a **source** that
//!   plays a sample, and the sample it plays is named by the source, so here
//!   the sampler is a `sound.source` node whose path is the sample, and a
//!   clip that plays the source plays the sample.
//! - **The tree decodes every audio format; here the kit reads WAV.** The
//!   tree's reader takes WAV, AIFF, FLAC, MP3 and OGG. The kit's own reader
//!   reads WAV (`craftkit_wav`), and a file the kit cannot read is refused
//!   by name: a sample is a file the kit reads.
//! - **A sample that is not there is refused.** The tree fails before
//!   touching the session when the file cannot be read; so does this.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Text};

use crate::SourcePayload;

commands! {
    /// **Load a sample** into a sampler: a source that plays the sample.
    ///
    /// The file is read and measured — its channels, its frames and the
    /// rate it was recorded at — and a source node is made with the
    /// sample's name on it, so that the source says which sample it plays
    /// and a clip that plays the source plays the sample. A path that is
    /// empty, a sample that is not there, a file that is not a sound the
    /// kit reads and a sound with no audio in it are all **refused** by
    /// name, and nothing is written before the sample is read.
    sound.sampler.load {
        area: "sound",
        layer: "sound",
        icon: "plus",
        mutates,
        undoable,
        menu: ("File", "Sampler"),
        params: {
            /// Where the sample is.
            path: Text,
        },
        run: {
            let id = "sound.sampler.load".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a sampler says which sample it plays".to_string(),
                });
            }
            let sound = crate::read_sound(&id, &path)?;
            if sound.frames == 0 || sound.channels == 0 {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the sample `{path}` has no audio in it"),
                });
            }
            let payload = SourcePayload {
                path: path.clone(),
                channels: sound.channels as u32,
                frames: sound.frames as i64,
                sample_rate: sound.rate,
                peaks: Vec::new(),
            };
            let source = session.document_mut()?.add_node_with(
                path.clone(),
                "sound.source",
                None,
                payload.to_json(),
            );
            session.document_mut()?.add_asset(craftkit_sdk::Asset::new(path.clone(), "audio", None));
            Ok(Outcome::changed(format!("the sampler plays the sample `{path}`")).with_data(json!({
                "id": source,
                "path": path,
                "channels": sound.channels,
                "frames": sound.frames,
                "sample_rate": sound.rate,
            })))

        }
    }
}
