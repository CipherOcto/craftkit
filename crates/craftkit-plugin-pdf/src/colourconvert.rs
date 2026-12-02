//! The **colours of a page**: they can be converted, and the conversion
//! is written into the document.
//!
//! A page paints in the colour its content says: the operators `rg`
//! and `RG` paint in red, green and blue, `g` and `G` paint in gray,
//! and `k` and `K` paint in CMYK.
//!
//! # The rules
//!
//! - **The conversion is written into the document.** The content of
//!   the page is read, the colours in it are changed, and the content is
//!   written again.
//! - **The targets are the three the tree names**: `gray`, `rgb` and
//!   `cmyk`. A target that is not one of them is refused by name.
//! - **The luma of a colour is the luma of the standard**: a third of
//!   the red, a little over half of the green and a ninth of the blue.
//! - **Black stays black.** A colour that is black becomes a black of
//!   the target, and not a mix of its inks.
//! - **A stream that is filtered is refused.** Its bytes are not the
//!   content, and writing them back would change what the file says.
//!
//! # What the port found
//!
//! - **The upstream converts the whole page**: the content, the
//!   pictures, the forms of the resources and the appearances of the
//!   annotations, and it makes a copy of what another page draws. Here
//!   the **content** is converted: the colours the page paints in are
//!   the colours of its operators.
//! - **The upstream converts from red, green and blue**, and it leaves
//!   the colours that are already in the target alone. Here every
//!   colour of the content is converted into the target.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, NodeRef, Outcome, Session, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.colour.convert";

/// The **targets** the tree names.
pub const TARGETS: [&str; 3] = ["gray", "rgb", "cmyk"];

/// The **luma** of a colour: a third of the red, a little over half of
/// the green and a ninth of the blue.
fn luma(colour: [f64; 3]) -> f64 {
    (0.299 * colour[0] + 0.587 * colour[1] + 0.114 * colour[2]).clamp(0.0, 1.0)
}

/// The **gray** of a colour in CMYK: the two inks laid over each other.
fn gray_of_cmyk(colour: [f64; 4]) -> f64 {
    ((1.0 - colour[0]) * (1.0 - colour[3])).clamp(0.0, 1.0)
}

/// The **red, green and blue** of a colour in CMYK: the three inks
/// under the black.
fn rgb_of_cmyk(colour: [f64; 4]) -> [f64; 3] {
    [
        ((1.0 - colour[0]) * (1.0 - colour[3])).clamp(0.0, 1.0),
        ((1.0 - colour[1]) * (1.0 - colour[3])).clamp(0.0, 1.0),
        ((1.0 - colour[2]) * (1.0 - colour[3])).clamp(0.0, 1.0),
    ]
}

/// The **CMYK** of a colour in red, green and blue.
fn cmyk_of_rgb(colour: [f64; 3]) -> [f64; 4] {
    let black = 1.0 - colour[0].max(colour[1]).max(colour[2]);
    if black >= 0.999 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let ink = |value: f64| (((1.0 - value - black) / (1.0 - black)).clamp(0.0, 1.0), black);
    let (c, k) = ink(colour[0]);
    let (m, _) = ink(colour[1]);
    let (y, _) = ink(colour[2]);
    [c, m, y, k]
}

/// The **operands** of an operation, as the numbers they hold.
fn numbers(operation: &crate::content::Operation, count: usize) -> Option<Vec<f64>> {
    if operation.operands.len() < count {
        return None;
    }
    operation.operands.iter().take(count).map(|value| value.as_f64()).collect()
}

/// Convert one **colour operator** of a content stream.
///
/// The answer is the operator and the operands the colour becomes, and
/// nothing when the operation is not a colour.
fn converted(operation: &crate::content::Operation, target: &str) -> Option<(String, Vec<Json>)> {
    if !matches!(operation.operator.as_str(), "rg" | "RG" | "g" | "G" | "k" | "K") {
        return None;
    }
    // The **stroke** colours are the capital ones.
    let is_stroke = matches!(operation.operator.as_str(), "RG" | "G" | "K");
    match operation.operator.as_str() {
        "rg" | "RG" => {
            let numbers = numbers(operation, 3)?;
            let colour = [numbers[0], numbers[1], numbers[2]];
            let (operator, values) = match target {
                "gray" => ("g", vec![luma(colour)]),
                "cmyk" => {
                    let cmyk = cmyk_of_rgb(colour);
                    ("k", vec![cmyk[0], cmyk[1], cmyk[2], cmyk[3]])
                }
                _ => return None,
            };
            let operator = if is_stroke { operator.to_uppercase() } else { operator.to_string() };
            Some((operator, values.into_iter().map(|value| json!(value)).collect()))
        }
        "g" | "G" => {
            let value = numbers(operation, 1)?[0];
            let (operator, values) = match target {
                "rgb" => ("rg", vec![value, value, value]),
                "cmyk" => ("k", vec![0.0, 0.0, 0.0, 1.0 - value]),
                _ => return None,
            };
            let operator = if is_stroke { operator.to_uppercase() } else { operator.to_string() };
            Some((operator, values.into_iter().map(|value| json!(value)).collect()))
        }
        "k" | "K" => {
            let numbers = numbers(operation, 4)?;
            let colour = [numbers[0], numbers[1], numbers[2], numbers[3]];
            let (operator, values) = match target {
                "gray" => ("g", vec![gray_of_cmyk(colour)]),
                "rgb" => {
                    let rgb = rgb_of_cmyk(colour);
                    ("rg", vec![rgb[0], rgb[1], rgb[2]])
                }
                _ => return None,
            };
            let operator = if is_stroke { operator.to_uppercase() } else { operator.to_string() };
            Some((operator, values.into_iter().map(|value| json!(value)).collect()))
        }
        _ => None,
    }
}

/// The **content streams** of a page: the nodes of them.
fn streams_of(document: &Document, page: u64) -> Vec<u64> {
    let Some(node) = document.node(page) else { return Vec::new() };
    crate::headerfooter::content_streams(document, node)
}

/// Convert the **colours** of the content of a page.
///
/// The answer is how many colours were converted.
fn convert_page(session: &mut Session, page: u64, target: &str) -> Result<usize, EngineError> {
    let id = COMMAND.to_string();
    let mut converted_colours = 0usize;
    for stream in streams_of(session.document(), page) {
        let node = session.document().node(stream).ok_or_else(|| EngineError::Failed {
            id: id.clone(),
            message: format!("there is no node `{stream}` in the document"),
        })?;
        let entries = crate::entries_of(&node.data);
        if let Some(names) = crate::filters::filter_of(&entries) {
            return Err(EngineError::Failed {
                id: id.clone(),
                message: format!("the stream is filtered by {names:?}, and its bytes are not the content"),
            });
        }
        let Some(path) = node.stream.clone() else {
            return Err(EngineError::Failed {
                id: id.clone(),
                message: format!("the stream `{stream}` has no file"),
            });
        };
        let limits = crate::filters::Limits::default();
        let bytes = craftkit_sdk::files::read_bounded(std::path::Path::new(&path), limits.max_input as u64)
            .map_err(|message| EngineError::Failed {
            id: id.clone(),
            message: format!("the content cannot be read: {message}"),
        })?;
        let operations = crate::content::operations(&bytes).map_err(|error| EngineError::Failed {
            id: id.clone(),
            message: format!("the content cannot be read: {error:?}"),
        })?;
        let mut changed = false;
        let mut written: Vec<crate::content::Operation> = Vec::with_capacity(operations.len());
        for operation in operations {
            match converted(&operation, target) {
                Some((operator, operands)) => {
                    changed = true;
                    converted_colours += 1;
                    written.push(crate::content::Operation { operator, operands, inline: operation.inline });
                }
                None => written.push(operation),
            }
        }
        if !changed {
            continue;
        }
        let bytes = crate::content::write_operations(&written);
        std::fs::write(&path, &bytes).map_err(|error| EngineError::Failed {
            id: id.clone(),
            message: format!("the content cannot be written: {error}"),
        })?;
    }
    Ok(converted_colours)
}

commands! {
    /// **Convert** the colours of the pages of a document.
    ///
    /// The conversion is **written into the document**: the content of
    /// the page is read, the colours in it are changed, and the content
    /// is written again.
    ///
    /// The **target** is one of the three the tree names: `gray`, `rgb`
    /// or `cmyk`. A target that is not one of them is refused by name.
    ///
    /// The colours of the **content** are converted: the operators that
    /// paint in red, green and blue, in gray and in CMYK. The pictures
    /// of the page are left as they are.
    pdf.colour.convert {
        area: "pdf",
        layer: "pdf",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The page that is converted; every page of the document
            /// when it is not named.
            page: Option<NodeRef>,
            /// The colour the page paints in afterwards: `gray`, `rgb`
            /// or `cmyk`.
            to: Text,
        },
        run: {
            let id = COMMAND.to_string();
            let wanted = self.to.0.trim().to_ascii_lowercase();
            let Some(target) = TARGETS.iter().find(|name| **name == wanted) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "`{wanted}` is not a colour the tree names: the targets are {}",
                        TARGETS.join(", ")
                    ),
                });
            };
            let target = (*target).to_string();
            // The **pages**: the pages of the document, in their order.
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and there is nothing to convert"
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
            let mut colours = 0usize;
            let mut converted_pages = 0usize;
            for page in pages {
                let count = convert_page(session, page, &target)?;
                if count > 0 {
                    converted_pages += 1;
                    colours += count;
                }
            }
            Ok(Outcome::changed(format!("{colours} colour(s) converted")).with_data(json!({
                "to": target,
                "colours": colours,
                "pages": converted_pages,
            })))

        }
    }
}
