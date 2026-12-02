//! The **text of a page** can be read as characters, and what is read
//! is the characters on the page.
//!
//! The tree has **no recognition model**: it cannot read the characters
//! that are drawn in a picture, and it does not guess. What it reads is
//! the characters the page **carries** — and it says how sure it is of
//! each of them.
//!
//! # The rules
//!
//! - **The characters read are the characters of the page.** The text of
//!   the page is read with the tree's own rule — the pieces the
//!   operators show — and every piece is a piece of the answer.
//! - **A character the tree cannot map is uncertain.** A piece read
//!   with the font's own codes — the codes are not the characters — is
//!   reported as **uncertain**, and not as a fact.
//! - **The characters drawn in a picture are not read.** The tree has
//!   no recognition model, and the answer says how many pictures the
//!   page holds and that their characters are not read.
//! - **A page with nothing to read says so.** It is not a page of empty
//!   text: it is a page with nothing to read.
//!
//! # What the port found
//!
//! - **The upstream reads the pages with an engine** — a model of its
//!   own, or Tesseract — and it reads the characters of a **picture** of
//!   the page. Here the characters of the page's own text are read, and
//!   the characters of a picture are not read at all: the tree has no
//!   model, and an answer that said what was in a picture would be a
//!   guess.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.text.ocr";

/// Whether a piece of text is **certain**: the tree knows what the
/// codes of the font stand for.
fn certain(piece: &crate::pagetext::Piece) -> bool {
    piece.encoding == "unicode"
}

commands! {
    /// **Read** the characters of a page.
    ///
    /// The characters read are the characters the page carries: the
    /// pieces its operators show, with the place of each one.
    ///
    /// A character the tree cannot map is reported as **uncertain**,
    /// and the characters drawn in a **picture** are not read at all:
    /// the tree has no recognition model, and it does not guess.
    pdf.text.ocr {
        area: "pdf",
        layer: "pdf",
        icon: "text",
        params: {
            /// The page whose characters are read.
            page: NodeRef,
        },
        run: {
            let id = COMMAND.to_string();
            let page = self.page.0;
            if session.document().node(page).is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no node `{page}` in the document"),
                });
            }
            // The **text** of the page: the pieces its operators show.
            let text = crate::pagetext::text_of_page(session.document(), page).map_err(|error| {
                EngineError::Failed { id: id.clone(), message: format!("{error:?}") }
            })?;
            // The **pictures** of the page: the characters in them are
            // not read.
            let pictures = crate::image::xobjects_of(session.document(), page)
                .into_iter()
                .filter(|(_, xobject)| crate::image::is_an_image(session.document(), *xobject))
                .count();
            let mut certain_pieces = 0usize;
            let mut uncertain_pieces = 0usize;
            let mut characters = 0usize;
            let mut pieces: Vec<Json> = Vec::with_capacity(text.pieces.len());
            for piece in &text.pieces {
                let sure = certain(piece);
                if sure {
                    certain_pieces += 1;
                } else {
                    uncertain_pieces += 1;
                }
                characters += piece.text.chars().count();
                pieces.push(json!({
                    "text": piece.text.clone(),
                    "certain": sure,
                    "encoding": piece.encoding.clone(),
                    "x": piece.x.map(|x| json!(x)).unwrap_or(Json::Null),
                    "y": piece.y.map(|y| json!(y)).unwrap_or(Json::Null),
                    "box": piece.bounds.map(|box_| json!(box_)).unwrap_or(Json::Null),
                }));
            }
            let read = certain_pieces + uncertain_pieces + pictures > 0;
            let message = if !read {
                format!("the page `{page}` has nothing to read")
            } else {
                format!("the page `{page}` shows {characters} character(s)")
            };
            Ok(Outcome::new(message).with_data(json!({
                "page": page,
                "characters": characters,
                "certain": certain_pieces,
                "uncertain": uncertain_pieces,
                "pieces": pieces,
                "pictures": pictures,
                "read": read,
            })))
        }
    }
}
