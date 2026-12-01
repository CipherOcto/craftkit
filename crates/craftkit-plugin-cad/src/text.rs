//! The **text** of a drawing: what it says, and the **paragraphs** it
//! says it in.
//!
//! A text is not one line: it is a **paragraphs**, and each paragraph
//! may be several lines. The lines are worked out at the newlines, and
//! they are not stored: the text carries what it says, and the drawing
//! of it is worked out every time.
//!
//! # The rules
//!
//! - **A text carries paragraphs.** A text that says one thing is a
//!   text with one paragraph, and the text is not a second way of
//!   saying it.
//! - **A text says its paragraphs or its text, and not both.** A
//!   command that says two things about the same text is refused.
//! - **A paragraph that says nothing is not a paragraph**, and is
//!   refused.
//! - **The lines step down by the text's own height.** The height is
//!   the **em** — the height of the capitals — and the leading is a
//!   part of it: the tree's own number, and not a fact of the text.
//! - **A paragraph is followed by a blank line.** A text that is two
//!   paragraphs is two blocks of lines and a line between them, and
//!   that is how a document reads.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Canvas, Colour, EngineError, NodeRef, Number, Outcome, Point, Text};

/// The **leading** of a text: the part of the em that one line steps
/// down by.
const LEADING: f64 = 1.5;

/// The **paragraphs** of a text, as its geometry holds them.
///
/// A text made before this arc held one line of `text`, and it is
/// read as one paragraph: the tree reads what it wrote.
pub(crate) fn paragraphs_of(geometry: &Json) -> Vec<String> {
    if let Some(list) = geometry.get("paragraphs").and_then(|paragraphs| paragraphs.as_array()) {
        return list
            .iter()
            .map(|paragraph| paragraph.as_str().map(|text| text.to_string()).unwrap_or_default())
            .collect();
    }
    match geometry.get("text").and_then(|text| text.as_str()) {
        Some(text) => vec![text.to_string()],
        None => Vec::new(),
    }
}

/// The **lines** of a text: each paragraph's lines, and a blank line
/// after every paragraph but the last.
pub(crate) fn lines_of(paragraphs: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for (index, paragraph) in paragraphs.iter().enumerate() {
        for line in paragraph.split('\n') {
            lines.push(line.to_string());
        }
        if index + 1 < paragraphs.len() {
            lines.push(String::new());
        }
    }
    lines
}

/// Draw a **text**: its lines, one under the other.
pub(crate) fn draw_text(geometry: &Json, colour: Colour, canvas: &mut dyn Canvas) {
    let Some(at) = point_in(geometry, "at") else { return };
    let height = geometry.get("height").and_then(|height| height.as_f64()).unwrap_or(1.0);
    let paragraphs = paragraphs_of(geometry);
    let mut y = at.1;
    for line in lines_of(&paragraphs) {
        if !line.is_empty() {
            canvas.text(Point::new(at.0, y), &line, colour, height);
        }
        y -= height * LEADING;
    }
}

/// The **point** of a geometry, if it has one there.
fn point_in(geometry: &Json, key: &str) -> Option<(f64, f64)> {
    let value = geometry.get(key)?;
    let x = value.get("x")?.as_f64()?;
    let y = value.get("y")?.as_f64()?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

/// The **paragraphs** of a caller's JSON.
fn paragraphs_of_call(value: &Json, id: &str) -> Result<Vec<String>, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the paragraphs of a text are a list of paragraphs".to_string(),
        });
    };
    let mut paragraphs: Vec<String> = Vec::with_capacity(list.len());
    for one in list {
        let Some(text) = one.as_str() else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a paragraph is text".to_string(),
            });
        };
        if text.trim().is_empty() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a paragraph that says nothing is not a paragraph".to_string(),
            });
        }
        paragraphs.push(text.to_string());
    }
    if paragraphs.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a text says its paragraphs or its text, and not neither".to_string(),
        });
    }
    Ok(paragraphs)
}

commands! {
    /// **Add** a **text** to a block.
    ///
    /// The text says **paragraphs**: a list of paragraphs, and each
    /// paragraph may be several lines. A text that says one thing is a
    /// text with one paragraph, and it is said with `text`.
    cad.entity.text.add {
        area: "cad",
        layer: "cad",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The block it goes in.
            block: NodeRef,
            /// What to call it.
            name: Text,
            /// What it says, when it is one paragraph.
            text: Option<Text>,
            /// The **paragraphs** it says: a list of paragraphs, and
            /// each one may be several lines.
            paragraphs: Option<Json>,
            /// Where it is written.
            at: Json,
            /// How big it is.
            height: Option<Number>,
        },
        run: {
            let id = "cad.entity.text.add".to_string();
            let (x, y) = point_of(&self.at, &id, "the insertion point")?;
            let height = match &self.height {
                Some(height) if height.0.is_finite() && height.0 > 0.0 => height.0,
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a height is a number above zero".to_string(),
                    });
                }
                None => 1.0,
            };
            // The **paragraphs**: the text says them or it says its
            // text, and not both.
            let paragraphs = match (&self.text, &self.paragraphs) {
                (Some(_), Some(_)) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a text says its paragraphs or its text, and not both".to_string(),
                    });
                }
                (None, Some(paragraphs)) => paragraphs_of_call(paragraphs, &id)?,
                (Some(text), None) => {
                    if text.0.trim().is_empty() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a text that says nothing is not a text".to_string(),
                        });
                    }
                    vec![text.0.clone()]
                }
                (None, None) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a text says its paragraphs or its text".to_string(),
                    });
                }
            };
            let geometry = json!({
                "at": { "x": x, "y": y },
                "height": height,
                "paragraphs": paragraphs,
            });
            let entity = crate::add_entity(
                session,
                self.block.0,
                &self.name.0,
                "cad.entity.text",
                geometry,
                "cad.entity.text.add",
            )?;
            Ok(Outcome::changed(format!("added the text `{}`", self.name.0))
                .with_data(json!({
                    "id": entity,
                    "name": self.name.0,
                    "paragraphs": paragraphs.len(),
                })))

        }
    }
}

/// A **point**, read from the caller's JSON.
fn point_of(value: &Json, id: &str, what: &str) -> Result<(f64, f64), EngineError> {
    let x = value.get("x").and_then(|x| x.as_f64());
    let y = value.get("y").and_then(|y| y.as_f64());
    match (x, y) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok((x, y)),
        _ => Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a point in the world's units"),
        }),
    }
}
