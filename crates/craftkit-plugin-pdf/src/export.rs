//! A document can be **exported to another document format**, and what
//! is exported holds the same content.
//!
//! The tree writes the two formats it can write in code — **Markdown**
//! and **HTML** — and it refuses the ones it cannot: a format that
//! cannot hold the content of a document is refused, and the document
//! is not written with the content dropped.
//!
//! # The rules
//!
//! - **The format is what the name of the file says.** The extension
//!   of the path names the format: `md` for Markdown and `html` for
//!   HTML. A format the tree does not name is refused by name.
//! - **What is exported holds the same content.** The text of every
//!   page is read with the tree's own rule, and it is written as the
//!   format says.
//! - **A page that cannot be read stops the export.** The whole export
//!   is refused and **nothing is written**: an export with a page
//!   missing is an export with the content dropped.
//! - **The Markdown** holds the text of the pages, with the line
//!   breaks the pages have, and the pages are separated by a rule.
//! - **The HTML** holds the text of the pages **where the pages put
//!   it**: every piece is placed with the box the page gave it.
//!
//! # What the port found
//!
//! - **The upstream exports to Word, PowerPoint, HTML, RTF and
//!   Markdown**, and it infers tables from the lines a page draws and
//!   puts the pictures inline. Here the tree writes **Markdown** and
//!   **HTML**: the text of the pages, and — in HTML — the place of it.
//!   The tree has no writer for a Word document and it does not fake
//!   one.
//! - **The upstream reads the forms fifty deep** and lists the pages
//!   it left out. Here a page that cannot be read stops the export.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Session, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.export";

/// The **formats** the tree writes.
pub(crate) const FORMATS: [&str; 2] = ["md", "html"];

/// The **format** a path names: the extension of it.
fn format_of(path: &str) -> Option<String> {
    let extension = std::path::Path::new(path).extension()?.to_str()?.trim().to_ascii_lowercase();
    if extension.is_empty() {
        return None;
    }
    Some(extension)
}

/// The **Markdown** of the pages: the text of each page, and the pages
/// separated by a rule.
pub(crate) fn markdown_of(pages: &[(u64, crate::pagetext::PageText)]) -> String {
    let mut out = String::new();
    for (at, (number, text)) in pages.iter().enumerate() {
        if at > 0 {
            out.push_str("\n---\n\n");
        }
        out.push_str(&format!("# Page {number}\n\n"));
        out.push_str(&text.joined());
        if !text.joined().ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

/// The **HTML** of the pages: the text of each page, and every piece
/// placed where the page put it.
///
/// The tree's own rule: the page's own space is the space of the
/// document, and the **top** of a page is its **height** — the way up
/// from the bottom the page is measured from.
pub(crate) fn html_of(pages: &[(u64, crate::pagetext::PageText)], heights: &[f64]) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<title>The document</title>\n<style>\n");
    out.push_str(".page { position: relative; margin: 0 0 1em 0; background: #fff; }\n");
    out.push_str(".page p { position: absolute; margin: 0; white-space: pre; }\n");
    out.push_str("</style>\n</head>\n<body>\n");
    for (at, (number, text)) in pages.iter().enumerate() {
        let height = heights.get(at).copied().unwrap_or(0.0);
        out.push_str(&format!(
            "<div class=\"page\" id=\"page-{number}\" style=\"width: 100%; height: {height}px;\">\n"
        ));
        for piece in &text.pieces {
            if piece.text.is_empty() {
                continue;
            }
            let (left, top, size) = match piece.bounds {
                Some(box_) => (box_[0], height - box_[3], (box_[3] - box_[1]).max(1.0)),
                None => (piece.x.unwrap_or(0.0), height - piece.y.unwrap_or(0.0), 12.0),
            };
            out.push_str(&format!(
                "<p style=\"left: {left}px; top: {top}px; font-size: {size}px;\">{}</p>\n",
                escape_of(&piece.text)
            ));
        }
        out.push_str("</div>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// The **text** of a piece, with the characters that may not be in
/// HTML escaped.
fn escape_of(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

/// The **height** of a page: the top of its media box.
///
/// The tree's own rule: the media box of a page is the one it has, or
/// the one it inherits.
pub(crate) fn height_of(session: &Session, page: u64) -> f64 {
    let Some(value) = crate::pageorder::the_value_of_the_page(session.document(), page, "MediaBox") else {
        return 0.0;
    };
    let Some(rect) = crate::boxes::rect_of(&value) else { return 0.0 };
    if rect[3] > rect[1] {
        return rect[3] - rect[1];
    }
    0.0
}

commands! {
    /// **Export** a document to another document format.
    ///
    /// The format is the **extension** of the path: `md` for Markdown
    /// and `html` for HTML. A format the tree does not name is refused
    /// by name.
    ///
    /// What is exported holds the same content: the text of every
    /// page, read with the tree's own rule. A page that cannot be read
    /// stops the export, and nothing is written.
    pdf.export {
        area: "pdf",
        layer: "pdf",
        icon: "file",
        params: {
            /// Where the export is written. The extension of the path
            /// names the format.
            path: Text,
        },
        run: {
            let id = COMMAND.to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "an export has a path".to_string(),
                });
            }
            let Some(format) = format_of(&path) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the path has no extension, and the extension names the format"
                        .to_string(),
                });
            };
            if !FORMATS.contains(&format.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "`{format}` is not a format the tree writes: the formats are {}",
                        FORMATS.join(", ")
                    ),
                });
            }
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
            // The **text** of every page: a page that cannot be read
            // stops the export, and nothing is written.
            let mut pages: Vec<(u64, crate::pagetext::PageText)> = Vec::with_capacity(tree.pages.len());
            let mut heights: Vec<f64> = Vec::with_capacity(tree.pages.len());
            let mut characters = 0usize;
            for page in &tree.pages {
                let number = crate::pageorder::the_number_of_the_page(session.document(), *page)
                    .unwrap_or(0);
                let text = crate::pagetext::text_of_page(session.document(), *page).map_err(|error| {
                    EngineError::Failed {
                        id: id.clone(),
                        message: format!("the page {number} cannot be read: {error:?}"),
                    }
                })?;
                characters += text.joined().chars().count();
                heights.push(height_of(session, *page));
                pages.push((number, text));
            }
            // The **file** is written.
            let content = match format.as_str() {
                "md" => markdown_of(&pages),
                _ => html_of(&pages, &heights),
            };
            std::fs::write(&path, content.as_bytes()).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the export cannot be written to `{path}`: {error}"),
            })?;
            Ok(Outcome::new(format!("exported {} page(s) to `{path}`", pages.len())).with_data(json!({
                "path": path,
                "format": format,
                "pages": pages.len(),
                "characters": characters,
                "bytes": content.len(),
            })))
        }
    }
}
