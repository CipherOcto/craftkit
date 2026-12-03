//! The **numbering of the lines** of a page.
//!
//! A document may have its lines numbered down the page: a number in
//! the margin beside every line, or beside every *n*th line.
//!
//! # The rules
//!
//! - The numbering has a **mode**: `none`, which turns it off, `page`,
//!   which starts the count again on every page, or `continuous`, which
//!   lets the count run on down the document. A mode that is not one of
//!   the tree's is refused by name.
//! - The numbering has a **start**: the number the first line has. It
//!   is from **one** to **thirty-two thousand seven hundred and
//!   sixty-seven**, and a number outside that is refused.
//! - The numbering has a **count by**: how many lines go between one
//!   number and the next. It is from **one** to **a hundred**, and a
//!   number outside that is refused.
//! - The numbering has a **distance**: how far the number stands from
//!   the text, in points, from **zero** to a yard and a half. Zero is
//!   the tree's own distance.
//! - A part that is **not named** keeps what it was.
//! - There is no **section** here, so the upstream's "the count starts
//!   again at the section" is the same as the count running on: a
//!   document here is one section, and the tree says so rather than
//!   naming a thing it does not have.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Text};

/// The **most** a **start** of the line numbering may be.
pub const MAX_LINE_START: u64 = 32_767;

/// The **most** lines may go between one number and the next.
pub const MAX_LINE_COUNT_BY: u64 = 100;

/// The **most** the number may stand from the text, in points.
pub const MAX_LINE_DISTANCE: f64 = 1584.0;

/// The **modes** the numbering may have: the tree's own.
pub const MODES: [&str; 3] = ["none", "page", "continuous"];

/// The **numbering of the lines**, as it is kept.
pub fn numbering_of(node: &Node) -> Option<Json> {
    let numbering = node.data.get("line_numbers")?;
    let mode = numbering.get("mode").and_then(|mode| mode.as_str())?;
    if mode == "none" {
        return None;
    }
    Some(numbering.clone())
}

/// The **numbering of the lines**, as it is read: the mode, the start,
/// the count by and the distance, with the tree's own for the parts
/// that are not there.
pub fn read_of(node: &Node) -> Json {
    let numbering = numbering_of(node);
    match numbering {
        Some(numbering) => json!({
            "mode": numbering.get("mode").and_then(|mode| mode.as_str()).unwrap_or("continuous"),
            "start": numbering.get("start").and_then(|start| start.as_u64()).unwrap_or(1),
            "count_by": numbering.get("count_by").and_then(|count| count.as_u64()).unwrap_or(1),
            "distance": numbering.get("distance").and_then(|distance| distance.as_f64()).unwrap_or(0.0),
        }),
        None => json!({
            "mode": "none",
            "start": 1,
            "count_by": 1,
            "distance": 0.0,
        }),
    }
}

/// The **mode** a name says, if it is one of the tree's.
fn mode_of(name: &str, id: &str) -> Result<&'static str, EngineError> {
    MODES.iter().find(|mode| mode.eq_ignore_ascii_case(name.trim())).copied().ok_or_else(|| {
        EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no mode `{name}`: the modes are {}", MODES.join(", ")),
        }
    })
}

/// The **document** a numbering belongs to.
fn the_document(session: &craftkit_sdk::Session, id: &str, document: u64) -> Result<(), EngineError> {
    let Some(node) = session.document().node(document) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no document `{document}`"),
        });
    };
    if node.kind != "prose.document" {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{document}` is a `{}` and not a document", node.kind),
        });
    }
    Ok(())
}

commands! {
    /// **Set** the **numbering of the lines** of a document.
    ///
    /// The **mode** says whether the lines are numbered at all (`none`),
    /// whether the count starts again on every page (`page`) or runs on
    /// down the document (`continuous`). The **start** is the number the
    /// first line has, the **count by** is how many lines go between one
    /// number and the next, and the **distance** is how far the number
    /// stands from the text.
    ///
    /// A part that is not named keeps what it was, and a mode of `none`
    /// turns the numbering off.
    prose.page.linenumber {
        area: "prose",
        layer: "prose",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// The mode of the numbering: `none`, `page` or `continuous`.
            mode: Option<Text>,
            /// The number the first line has.
            ///
            /// It is from one to thirty-two thousand seven hundred and
            /// sixty-seven.
            start: Option<Number>,
            /// How many lines go between one number and the next.
            ///
            /// It is from one to a hundred.
            count_by: Option<Number>,
            /// How far the number stands from the text, in points.
            ///
            /// It is from zero to a yard and a half.
            distance: Option<Number>,
        },
        run: {
            let id = "prose.page.linenumber".to_string();
            let document = self.document.0;
            the_document(session, &id, document)?;
            // The **mode**: a mode of `none` turns the numbering off.
            let mode = match &self.mode {
                Some(mode) => Some(mode_of(&mode.0, &id)?),
                None => None,
            };
            if mode == Some("none") {
                let Some(node) = session.document_mut()?.node_mut(document) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("there is no document `{document}`"),
                    });
                };
                node.data.as_object_mut().map(|map| map.remove("line_numbers"));
                return Ok(Outcome::changed(format!("the lines of the document `{document}` are not numbered"))
                    .with_data(json!({ "document": document, "line_numbers": read_of(node) })));
            }
            // The **numbering** as it is now: a part that is not named
            // keeps what it was, and a numbering that is made without a
            // mode runs on down the document.
            let mut numbering = session
                .document()
                .node(document)
                .and_then(numbering_of)
                .unwrap_or_else(|| json!({ "mode": "continuous" }));
            if let Some(mode) = mode {
                numbering["mode"] = json!(mode);
            }
            if let Some(start) = &self.start {
                let value = start.0;
                if !value.is_finite() || value.fract() != 0.0 || value < 1.0 || value > MAX_LINE_START as f64 {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("a start is from one to {MAX_LINE_START}, and {value} is not one of them"),
                    });
                }
                numbering["start"] = json!(value as u64);
            }
            if let Some(count) = &self.count_by {
                let value = count.0;
                if !value.is_finite() || value.fract() != 0.0 || value < 1.0 || value > MAX_LINE_COUNT_BY as f64 {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "a count by is from one to {MAX_LINE_COUNT_BY}, and {value} is not one of them"
                        ),
                    });
                }
                numbering["count_by"] = json!(value as u64);
            }
            if let Some(distance) = &self.distance {
                let value = distance.0;
                if !value.is_finite() || !(0.0..=MAX_LINE_DISTANCE).contains(&value) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "a distance is from zero to {MAX_LINE_DISTANCE} points, and {value} is not one of them"
                        ),
                    });
                }
                numbering["distance"] = json!(value);
            }
            let Some(node) = session.document_mut()?.node_mut(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            node.data["line_numbers"] = numbering.clone();
            Ok(Outcome::changed(format!("the lines of the document `{document}` are numbered"))
                .with_data(json!({ "document": document, "line_numbers": read_of(node) })))

        }
    }

    /// **Read** the **numbering of the lines** of a document.
    ///
    /// The numbering is read back as it was written: the mode, the
    /// number the first line has, how many lines go between one number
    /// and the next, and how far the number stands from the text.
    prose.page.linenumber.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The document.
            document: NodeRef,
        },
        run: {
            let id = "prose.page.linenumber.read".to_string();
            let document = self.document.0;
            the_document(session, &id, document)?;
            let Some(node) = session.document().node(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            let numbering = read_of(node);
            let mode = numbering.get("mode").and_then(|mode| mode.as_str()).unwrap_or("none");
            Ok(Outcome::new(format!("the lines of the document `{document}` are numbered {mode}"))
                .with_data(json!({ "document": document, "line_numbers": numbering })))

        }
    }
}
