//! The **number of a page**, stamped on the page.
//!
//! A page that carries its number is a page a reader can find: the
//! number is **drawn** into the content of the page, and it is the
//! number the page has in the document.
//!
//! # The rules
//!
//! - **The number of a page is derived.** It is the place the page has
//!   in the order of the pages, counted from one, and it is not stored.
//! - **The number is a mark.** It is written into the content of the
//!   page, in the tree's own Helvetica, and the page's resources are
//!   given the font: a mark that names a font the page does not have is
//!   a mark the reader cannot draw.
//! - **The number is stamped at the foot of the page**, in the middle,
//!   unless the caller says where it goes.
//! - **The first number may be chosen**, and the pages after it keep
//!   their order: the number of the first page is the number the
//!   caller says, and each page after it is one more.
//!
//! # What the port found
//!
//! - **The upstream numbers the pages with a template** — "A-1", "i" —
//!   and the template may hold the count of the pages and the date.
//!   Here the number is the number of the page, and the templates of
//!   the tree's header and footer carry the rest.
//! - **The upstream writes the number into the page's content** as
//!   well, and it marks it as an artefact, so that the number is not
//!   read as the text of the page. Here the mark is an artefact too.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.marks.number";

/// The **size** of the number, in points: the tree's own.
const SIZE: f64 = 8.0;

/// The **distance** of the number from the foot of the page: the tree's
/// own margin.
const MARGIN: f64 = 36.0;

use crate::watermark::{helvetica_width, literal, number};

/// The **content** of the number: the tree's own operators.
fn content_of(text: &str, x: f64, y: f64, size: f64) -> String {
    let mut out = String::new();
    out.push_str("q\n/Artifact <</Type /Pagination /Subtype /Header /PCMark /HeaderFooter>> BDC\n");
    out.push_str(&format!("BT\n/PCHelv {} Tf\n0 0 0 rg\n", number(size)));
    out.push_str(&format!("1 0 0 1 {} {} Tm {} Tj\n", number(x), number(y), literal(text)));
    out.push_str("ET\nEMC\nQ\n");
    out
}

commands! {
    /// **Number** the pages of a document: the number is stamped on the
    /// page.
    ///
    /// The number of a page is the **place it has** in the order of the
    /// pages, counted from one, and it is not stored: it is drawn into
    /// the content of the page.
    ///
    /// The number is stamped at the **foot of the page**, in the middle,
    /// unless the caller says where it goes, and the **first number**
    /// may be chosen: each page after it is one more.
    pdf.marks.number {
        area: "pdf",
        layer: "pdf",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The page that is numbered; every page of the document
            /// when it is not named.
            page: Option<NodeRef>,
            /// The number the first page takes.
            start: Option<Number>,
            /// Where the number is stamped: two numbers, the left and
            /// the bottom of it.
            at: Option<Json>,
            /// The size of the number, in points.
            size: Option<Number>,
        },
        run: {
            let id = COMMAND.to_string();
            let start = self.start.map(|start| start.0).unwrap_or(1.0);
            if !start.is_finite() || start.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "the number the first page takes is a whole number".to_string(),
                });
            }
            let size = self.size.map(|size| size.0).unwrap_or(SIZE);
            if !size.is_finite() || size <= 0.0 || size > 200.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "the size of the number is a number between zero and two hundred".to_string(),
                });
            }
            let at = match &self.at {
                Some(at) => {
                    let Some(list) = at.as_array() else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the place of the number is two numbers".to_string(),
                        });
                    };
                    if list.len() != 2 {
                        return Err(EngineError::Failed {
                            id,
                            message: "the place of the number is two numbers".to_string(),
                        });
                    }
                    let Some(numbers) = list.iter().map(|value| value.as_f64()).collect::<Option<Vec<f64>>>() else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the place of the number is two numbers".to_string(),
                        });
                    };
                    if !numbers.iter().all(|value| value.is_finite()) {
                        return Err(EngineError::Failed {
                            id,
                            message: "the place of the number is two numbers".to_string(),
                        });
                    }
                    Some((numbers[0], numbers[1]))
                }
                None => None,
            };
            // The **pages**: the pages of the document, in their order.
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and there is nothing to number".to_string(),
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
            let mut numbered: Vec<Json> = Vec::new();
            for page in pages {
                // The **number** of the page: the place it has in the
                // order of the pages.
                let Some(place) = crate::pageorder::the_number_of_the_page(session.document(), page) else {
                    continue;
                };
                let text = format!("{}", start as i64 + place as i64 - 1);
                // The **place** of the number on the page: the foot of
                // it, in the middle, unless the caller says where.
                let (x, y) = match at {
                    Some(at) => at,
                    None => {
                        let width = session
                            .document()
                            .node(page)
                            .map(|node| {
                                let box_ = crate::watermark::box_of(node);
                                box_[2] - box_[0]
                            })
                            .unwrap_or(595.0);
                        ((width - helvetica_width(&text, size)) / 2.0, MARGIN)
                    }
                };
                let content = content_of(&text, x, y, size);
                crate::headerfooter::draw_on(session, page, &content)?;
                numbered.push(json!({ "page": page, "number": text }));
            }
            let count = numbered.len();
            Ok(Outcome::changed(format!("{count} page(s) numbered")).with_data(json!({
                "pages": numbered,
                "count": count,
                "start": start as i64,
            })))

        }
    }
}
