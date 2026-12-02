//! A document can be **optimized**, and it is smaller afterwards
//! without losing its content.
//!
//! The optimized file is the document with what it does not need taken
//! away: the objects nothing reaches, and the free numbers.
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
//!   the pages of the document, and their text is the text they had.
//! - **A document that cannot be optimized is refused.** A document
//!   with no catalog has no root, and there is nothing to write.
//!
//! # What the port found
//!
//! - **The upstream compresses**: it writes the objects in a compressed
//!   **object stream**, it re-encodes the images, and it drops what it
//!   can. The tree has an **inflate** and no deflater, and it does not
//!   fake one: the optimized file is the document without what it does
//!   not need, and it is not compressed.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.optimize";

commands! {
    /// **Optimize** a document, and write the optimized file.
    ///
    /// The optimized file holds what the document needs: the objects
    /// the catalog reaches, and no free numbers. It is written to the
    /// **path** that is given.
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
            for number in crate::reachable(session.document(), &seeds) {
                let Some(node) = session.document().walk().find(|node| {
                    crate::the_number_of(node) == Some(number)
                }) else {
                    continue;
                };
                objects.push(crate::object_of_document(node)?);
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
            })))
        }
    }
}
