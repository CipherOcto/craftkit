//! The **blank page**: a page with nothing on it, put where it was
//! asked for.
//!
//! A blank page is a page of the document like any other: it is in the
//! **tree of pages**, it has an **object number** of its own, and it is
//! the size it was asked to be.
//!
//! # The rules
//!
//! - **The blank page takes the number it was asked for**, counted from
//!   one: the page that was first and is asked for third is the third
//!   page, and the pages it passed are one place nearer the front.
//! - **The size of the blank page is the size of the page next to it.**
//!   The page before it, or the first page of the document when the
//!   blank page goes first. A size that is asked for is the size the
//!   caller wanted.
//! - **A size that is not a size is refused.** A width or a height
//!   that is not a whole number of points, or that is not there, is
//!   refused by name.
//! - **The tree is written flat afterwards**, as a move writes it: the
//!   pages are under one root, in the order they are in.
//!
//! # What the port found
//!
//! - **The upstream takes the size of the neighbouring page** as well,
//!   and falls back on the size of a **Letter** page when the document
//!   has no page to take it from. Here the fallback is a **refusal**:
//!   a blank page with no size of its own is not a page, and the size
//!   of a Letter page is a guess that is written into the file.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Number, Outcome};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.page.blank.insert";

/// The **smallest** a page may be, in points.
const MIN_SIZE: f64 = 1.0;

/// The **largest** a page may be, in points.
const MAX_SIZE: f64 = 14_400.0;

/// The **size** of a page: its width and its height, in points.
///
/// The box of a page is four numbers — the left, the bottom, the right
/// and the top of it — and the size is how wide and how high it is.
fn size_of(box_value: &Json) -> Option<(f64, f64)> {
    let list = box_value.as_array()?;
    if list.len() != 4 {
        return None;
    }
    let numbers: Vec<f64> = list.iter().map(|value| value.as_f64()).collect::<Option<Vec<f64>>>()?;
    let width = (numbers[2] - numbers[0]).abs();
    let height = (numbers[3] - numbers[1]).abs();
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    Some((width, height))
}

commands! {
    /// **Insert a blank page** into the document.
    ///
    /// The page is put where it was asked for: it takes the **number**
    /// it is given, counted from one, and the pages it passed are one
    /// place nearer the front.
    ///
    /// The **size** of the blank page is the size of the page next to
    /// it — the page before it, or the first page of the document when
    /// the blank page goes first. A size that is asked for is the size
    /// the caller wanted, and a size that is not a size is refused.
    ///
    /// The tree of pages is written **flat** afterwards, as a move
    /// writes it.
    pdf.page.blank.insert {
        area: "pdf",
        layer: "pdf",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The number the blank page takes, counted from one.
            at: Number,
            /// The width of the blank page, in points.
            width: Option<Number>,
            /// The height of the blank page, in points.
            height: Option<Number>,
        },
        run: {
            let id = COMMAND.to_string();
            let at = self.at.0;
            if !at.is_finite() || at.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "the number a page takes is a whole number".to_string(),
                });
            }
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and the order of them is not written"
                        .to_string(),
                });
            };
            if tree.truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            let count = tree.pages.len();
            let at = at as usize;
            if at == 0 || at > count + 1 {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the blank page cannot land at {at}: the document has {count} page(s)"
                    ),
                });
            }
            // The **size**: what the caller asked for, or the size of
            // the page next to the blank one.
            let (width, height) = match (self.width.map(|value| value.0), self.height.map(|value| value.0))
            {
                (Some(width), Some(height)) => (width, height),
                (None, None) => {
                    let neighbour = if at == 1 { 0 } else { at - 2 };
                    let Some(page) = tree.pages.get(neighbour) else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the document has no page to take the size from, and a blank page has no size of its own"
                                .to_string(),
                        });
                    };
                    let Some(box_value) =
                        crate::pageorder::the_value_of_the_page(session.document(), *page, "MediaBox")
                    else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the page next to it has no box, and a blank page has no size of its own"
                                .to_string(),
                        });
                    };
                    let Some((width, height)) = size_of(&box_value) else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the box of the page next to it is not a box".to_string(),
                        });
                    };
                    (width, height)
                }
                _ => {
                    return Err(EngineError::Failed {
                        id,
                        message: "a blank page has a width and a height, or neither".to_string(),
                    });
                }
            };
            if !width.is_finite() || !height.is_finite() {
                return Err(EngineError::Failed {
                    id,
                    message: "the size of a page is a number of points".to_string(),
                });
            }
            if !(MIN_SIZE..=MAX_SIZE).contains(&width) || !(MIN_SIZE..=MAX_SIZE).contains(&height) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the width and the height are between {MIN_SIZE} and {MAX_SIZE} points"
                    ),
                });
            }
            // The **page**: a page of the document, with its own object
            // number, and nothing on it.
            let number = crate::free::the_next_number(session.document(), 0);
            let entries = vec![
                ("Type".to_string(), Json::String("Page".to_string())),
                ("MediaBox".to_string(), json!([0.0, 0.0, width, height])),
                ("Resources".to_string(), json!({ "entries": [] })),
            ];
            let data = json!({ "object": number, "entries": crate::pairs_of(&entries) });
            let name = format!("page {number}");
            let page = session.document_mut()?.add_node_with(name, "pdf.object", None, data);
            // The **place**: the page takes the number it was asked
            // for, and the tree of pages is written flat.
            let mut order = tree.pages.clone();
            order.insert(at - 1, page);
            crate::pageorder::write_the_pages_flat(session, tree.root, &tree.trees, &order)?;
            Ok(Outcome::changed(format!("the blank page is now page {at}")).with_data(json!({
                "page": page,
                "object": number,
                "at": at,
                "number": at,
                "width": width,
                "height": height,
            })))

        }
    }
}
