//! The **reading** of an EPS file.
//!
//! An EPS file is a **program** in PostScript, and this module reads
//! the drawing in it: the paths, the fills, the strokes and the place
//! they are put.
//!
//! The rules:
//!
//! - the file is read by the tree's own **PostScript** reader, and the
//!   operators it does not know are **counted**;
//! - the file is in **points**, and the tree counts in points, so the
//!   drawing is read where it stands;
//! - a file with **no path** in it is refused, and the answer says what
//!   it skipped;
//! - the **text** of a file is not read: a file that draws text says so.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Colour, EngineError, Fill, FormatValue, Outcome, Text};

use crate::postscript;

/// The name of the command, in the messages.
const COMMAND: &str = "vector.eps.import";

/// The most bytes an EPS file may hold.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

commands! {
    /// **Read** an **EPS file** into the document.
    ///
    /// The paths of the file become paths of the document, in the
    /// tree's own points, with the fills and the strokes the file gave
    /// them.
    vector.eps.import {
        area: "vector",
        layer: "vector",
        icon: "file",
        mutates,
        undoable,
        params: {
            /// The file to read.
            path: Text,
            /// The name to give the paths.
            name: Option<Text>,
        },
        run: {
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: "a file has a path".to_string(),
                });
            }
            let text = craftkit_sdk::files::read_text_bounded(std::path::Path::new(&path), MAX_BYTES).map_err(
                |message| EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: format!("the file cannot be read: {message}"),
                },
            )?;
            let drawing = postscript::read(&text).map_err(|reason| EngineError::Failed {
                id: COMMAND.to_string(),
                message: format!("the file is not an EPS file this tree can read: {reason}"),
            })?;
            if drawing.paths.is_empty() {
                let reason = if drawing.skipped.is_empty() {
                    String::new()
                } else {
                    format!(": {}", drawing.skipped.join("; "))
                };
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: format!("the file holds no path to read{reason}"),
                });
            }
            let mut ids: Vec<u64> = Vec::with_capacity(drawing.paths.len());
            for (at, painted) in drawing.paths.iter().enumerate() {
                let name = match &self.name {
                    Some(name) => format!("{} {}", name.0, at + 1),
                    None => format!("path {}", at + 1),
                };
                let fill = match painted.fill {
                    Some(colour) => Fill::Solid(colour),
                    None => Fill::Solid(Colour::NONE),
                };
                let stroke = painted.stroke.map(|(colour, width)| craftkit_sdk::Stroke {
                    colour,
                    width,
                    join: craftkit_sdk::Join::Miter,
                    cap: craftkit_sdk::Cap::Butt,
                });
                let vector = crate::VectorNode {
                    path: painted.path.clone(),
                    fill,
                    stroke,
                    blend: craftkit_sdk::BlendMode::Normal,
                    transform: craftkit_vector_geom::Matrix::identity(),
                    opacity: 1.0,
                    dash: None,
                    modifiers: Vec::new(),
                    arrows: None,
                    faces: Vec::new(),
                    pattern: None,
                };
                let rect = craftkit_vector_geom::bounds(&vector.placed());
                let id = session.document_mut()?.add_node_with(name, "vector.path", Some(rect), vector.to_json());
                ids.push(id);
            }
            let count = ids.len();
            Ok(Outcome::changed(format!("read {count} path(s)")).with_data(json!({
                "ids": ids,
                "paths": count,
                "skipped": drawing.skipped,
                "box": drawing.box_,
            })))
        }
    }
}
