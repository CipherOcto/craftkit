//! The **text of a document** can be replaced across its pages, and the
//! replacement is written into the document.
//!
//! The text of a page is in the **content** of the page: the strings
//! the operators show. The replacement reads the content, changes the
//! strings that hold what was looked for, and writes the content again.
//!
//! # The rules
//!
//! - **The replacement is written into the document.** The content of
//!   the page is read, the strings in it are changed, and the content is
//!   written again.
//! - **The text is the text of the page**: the strings the operators
//!   show — `Tj`, `TJ`, `'` and `"`. A word that is split across two
//!   strings of a `TJ` is not one word, and it is not replaced.
//! - **The case is the case, unless the caller says otherwise.** A
//!   replacement that ignores the case says so in its answer.
//! - **A term that is nowhere is reported as no matches.** It is not a
//!   failure and it is not a silent success: the answer says that no
//!   page holds the term.
//! - **A document the replacement would break is refused, and nothing
//!   is written.** A content stream that cannot be read, or one that is
//!   filtered — its bytes are not the content — stops the command
//!   before a single byte is written.
//! - **The text is a byte string.** A character the tree cannot write
//!   in a string is refused by name.
//!
//! # What the port found
//!
//! - **The upstream replaces the text of the whole document** and
//!   re-encodes the pages it touched. Here the **content** is changed
//!   and written again, and the pages that are not touched are not
//!   written at all.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, NodeRef, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.text.replace";

/// Whether a **character** can be written in the string of a content
/// stream.
fn writable(text: &str) -> bool {
    text.chars().all(|character| (character as u32) <= 255)
}

/// The **text** with every occurrence of the needle replaced.
///
/// The tree's own rule: the case is the case, unless the caller says
/// otherwise — and a character that lowercases into more than one
/// character is not a character that matches.
fn replace_in(text: &str, needle: &str, to: &str, ignore_case: bool) -> Option<String> {
    if needle.is_empty() {
        return None;
    }
    let hay: Vec<char> = text.chars().collect();
    let pin: Vec<char> = needle.chars().collect();
    let mut out = String::new();
    let mut at = 0usize;
    let mut changed = false;
    while at < hay.len() {
        let mut matched = at + pin.len() <= hay.len();
        if matched {
            for (offset, letter) in pin.iter().enumerate() {
                let held = hay[at + offset];
                let same = if ignore_case {
                    let mut lower = held.to_lowercase();
                    match (lower.next(), lower.next()) {
                        (Some(one), None) => one == *letter,
                        _ => false,
                    }
                } else {
                    held == *letter
                };
                if !same {
                    matched = false;
                    break;
                }
            }
        }
        if matched {
            out.push_str(to);
            at += pin.len();
            changed = true;
        } else {
            out.push(hay[at]);
            at += 1;
        }
    }
    changed.then_some(out)
}

/// The **string** of an operand, and the text it holds.
fn text_of(value: &Json) -> Option<String> {
    value.get("string").and_then(|text| text.as_str()).map(|text| text.to_string())
}

/// Replace the needle in one **operand**, and say how many were
/// replaced.
fn replace_in_operand(value: &mut Json, needle: &str, to: &str, ignore_case: bool) -> usize {
    match value {
        Json::Object(_) => {
            let Some(text) = text_of(value) else { return 0 };
            let Some(replaced) = replace_in(&text, needle, to, ignore_case) else { return 0 };
            *value = json!({ "string": replaced });
            1
        }
        Json::Array(list) => {
            let mut count = 0usize;
            for item in list {
                count += replace_in_operand(item, needle, to, ignore_case);
            }
            count
        }
        _ => 0,
    }
}

/// Replace the needle in the **text** an operation shows.
fn replace_in_operation(
    operation: &mut crate::content::Operation,
    needle: &str,
    to: &str,
    ignore_case: bool,
) -> usize {
    match operation.operator.as_str() {
        // A **string** that is shown: `Tj`, `'` and `"`.
        "Tj" | "'" | "\"" => {
            let Some(last) = operation.operands.len().checked_sub(1) else { return 0 };
            let Some(operand) = operation.operands.get_mut(last) else { return 0 };
            replace_in_operand(operand, needle, to, ignore_case)
        }
        // A **list** of strings and of the spaces between them: `TJ`.
        "TJ" => {
            let Some(first) = operation.operands.first_mut() else { return 0 };
            replace_in_operand(first, needle, to, ignore_case)
        }
        _ => 0,
    }
}

commands! {
    /// **Replace** the text of the pages of a document.
    ///
    /// The replacement is **written into the document**: the content of
    /// the page is read, the strings in it are changed, and the content
    /// is written again.
    ///
    /// The **text** is what is looked for, and the **to** is what is
    /// written in its place. A term that is nowhere is reported as no
    /// matches.
    ///
    /// The **page** is the page the text is replaced in; every page of
    /// the document when it is not named.
    pdf.text.replace {
        area: "pdf",
        layer: "pdf",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The text that is found.
            text: Text,
            /// The text that is written in its place.
            to: Text,
            /// The page the text is replaced in; every page of the
            /// document when it is not named.
            page: Option<NodeRef>,
            /// Whether the **case** is ignored. It is not, by default.
            ignore_case: Option<Bool>,
        },
        run: {
            let id = COMMAND.to_string();
            let needle = self.text.0.clone();
            let to = self.to.0.clone();
            if needle.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a replacement of nothing is not a replacement".to_string(),
                });
            }
            if !writable(&needle) || !writable(&to) {
                return Err(EngineError::Failed {
                    id,
                    message: "the text has a character the tree cannot write in a string".to_string(),
                });
            }
            let ignore_case = self.ignore_case.map(|ignore| ignore.0).unwrap_or(false);
            // The **pages**: the pages of the document, in their order.
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and there is nothing to replace"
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
            // The **streams** that are changed, and the bytes they are
            // changed into. Nothing is written until every page has
            // been read: a document the replacement would break is
            // refused, and nothing is written.
            let mut written: Vec<(String, Vec<u8>)> = Vec::new();
            let mut changed_pages: Vec<Json> = Vec::new();
            let mut replaced = 0usize;
            for page in &pages {
                let number = crate::pageorder::the_number_of_the_page(session.document(), *page)
                    .unwrap_or(0);
                let node = session.document().node(*page).ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{page}` in the document"),
                })?;
                let mut on_this_page = 0usize;
                for stream in crate::headerfooter::content_streams(session.document(), node) {
                    let node = session.document().node(stream).ok_or_else(|| EngineError::Failed {
                        id: id.clone(),
                        message: format!("there is no node `{stream}` in the document"),
                    })?;
                    let entries = crate::entries_of(&node.data);
                    if let Some(names) = crate::filters::filter_of(&entries) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the stream is filtered by {names:?}, and its bytes are not the content"
                            ),
                        });
                    }
                    let Some(path) = node.stream.clone() else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the stream `{stream}` has no file"),
                        });
                    };
                    let limits = crate::filters::Limits::default();
                    let bytes = craftkit_sdk::files::read_bounded(
                        std::path::Path::new(&path),
                        limits.max_input as u64,
                    )
                    .map_err(|message| EngineError::Failed {
                        id: id.clone(),
                        message: format!("the content cannot be read: {message}"),
                    })?;
                    let operations = crate::content::operations(&bytes).map_err(|error| {
                        EngineError::Failed {
                            id: id.clone(),
                            message: format!("the content cannot be read: {error:?}"),
                        }
                    })?;
                    let mut count = 0usize;
                    let mut rewritten: Vec<crate::content::Operation> =
                        Vec::with_capacity(operations.len());
                    for mut operation in operations {
                        count += replace_in_operation(&mut operation, &needle, &to, ignore_case);
                        rewritten.push(operation);
                    }
                    if count == 0 {
                        continue;
                    }
                    replaced += count;
                    on_this_page += count;
                    written.push((path, crate::content::write_operations(&rewritten)));
                }
                if on_this_page > 0 {
                    changed_pages.push(json!({ "page": number, "replaced": on_this_page }));
                }
            }
            // The **content** is written, and the document is changed.
            for (path, bytes) in &written {
                std::fs::write(path, bytes).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the content cannot be written: {error}"),
                })?;
            }
            let message = if replaced == 0 {
                format!("no page holds `{needle}`")
            } else {
                format!("replaced {replaced} occurrence(s) of `{needle}`")
            };
            Ok(Outcome::changed(message).with_data(json!({
                "text": needle,
                "to": to,
                "ignore_case": ignore_case,
                "replaced": replaced,
                "pages": changed_pages,
            })))
        }
    }
}
