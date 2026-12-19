//! The **notes** of a document: the footnotes and the endnotes.
//!
//! A note is a note at the foot of the page or at the end of the
//! document, and the tree converts one into the other: a footnote
//! becomes an endnote, an endnote becomes a footnote, and the two
//! swap.
//!
//! # The rules
//!
//! - The tree's own rules are the rules:
//!   - `endnote`: the **footnotes** become endnotes;
//!   - `footnote`: the **endnotes** become footnotes;
//!   - `swap`: the footnotes become endnotes and the endnotes become
//!     footnotes.
//! - A note that changes is **the same note**: it keeps its text and
//!   its place, and only its kind changes.
//! - The **reference** to a note changes with it: a run that points at
//!   a footnote that became an endnote points at an endnote.
//! - A way that is **not one of the tree's three** is refused by name.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Session, Text};

/// The **ways** the tree converts the notes.
pub const WAYS: [&str; 3] = ["endnote", "footnote", "swap"];

/// The kind a note takes when it is converted.
fn kind_of(was: &str, way: &str) -> Option<&'static str> {
    match (was, way) {
        ("prose.footnote", "endnote") | ("prose.footnote", "swap") => Some("prose.endnote"),
        ("prose.endnote", "footnote") | ("prose.endnote", "swap") => Some("prose.footnote"),
        _ => None,
    }
}

commands! {
    /// **Convert** the **notes** of a document.
    ///
    /// The footnotes and the endnotes change as the tree changes them, and
    /// the references to them change with them.
    prose.notes.convert {
        area: "prose",
        layer: "prose",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The document whose notes are converted.
            document: NodeRef,
            /// What the notes become: `endnote`, `footnote` or `swap`.
            to: craftkit_sdk::Text,
        },
        run: {
            let id = "prose.notes.convert".to_string();
            let document = self.document.0;
            let way = self.to.0.trim().to_lowercase();
            if !WAYS.contains(&way.as_str()) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the way `{way}` is not one of the tree's three"),
                });
            }
            let Some(node) = session.document().node(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{document}`"),
                });
            };
            if node.kind != "prose.document" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            // The **notes** that change, and the **blocks** that may point
            // at them.
            let mut flipped: Vec<(u64, &'static str)> = Vec::new();
            let mut blocks: Vec<u64> = Vec::new();
            {
                let document_node = session.document().node(document);
                let Some(document_node) = document_node else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("there is no node `{document}`"),
                    });
                };
                for child in document_node.children.iter() {
                    if let Some(kind) = kind_of(&child.kind, &way) {
                        flipped.push((child.id, kind));
                        continue;
                    }
                    if child.kind.starts_with("prose.block.") {
                        blocks.push(child.id);
                    }
                }
            }
            if flipped.is_empty() {
                return Ok(Outcome::new(format!("the document `{document}` has no note to convert"))
                    .with_data(json!({ "document": document, "notes": 0, "references": 0 })));
            }
            // The **notes** change their kind.
            let mut notes = 0usize;
            for (note, kind) in &flipped {
                if let Some(node) = session.document_mut()?.node_mut(*note) {
                    node.kind = kind.to_string();
                    notes += 1;
                }
            }
            // The **references** change with them.
            let mut references = 0usize;
            for block in blocks {
                let Some(node) = session.document().node(block) else { continue };
                let runs = node.data.get("runs").and_then(|runs| runs.as_array()).cloned().unwrap_or_default();
                let mut changed = false;
                let mut new_runs: Vec<Json> = Vec::with_capacity(runs.len());
                for run in runs {
                    let mut run = run.clone();
                    // The note this run points at, and the key it holds.
                    let pointed = run
                        .get("footnote")
                        .and_then(|held| held.as_u64())
                        .map(|held| ("footnote", held))
                        .or_else(|| {
                            run.get("endnote").and_then(|held| held.as_u64()).map(|held| ("endnote", held))
                        });
                    if let Some((was, held)) = pointed
                        && let Some((_, kind)) = flipped.iter().find(|(note, _)| *note == held)
                    {
                        let now = kind.strip_prefix("prose.").unwrap_or(was);
                        if now != was {
                            let mut map = run.as_object().cloned().unwrap_or_default();
                            map.remove(was);
                            map.insert(now.to_string(), Json::Number(held.into()));
                            run = Json::Object(map);
                            changed = true;
                        }
                    }
                    new_runs.push(run);
                }
                if changed && let Some(node) = session.document_mut()?.node_mut(block) {
                    node.data["runs"] = Json::Array(new_runs);
                    references += 1;
                }
            }
            Ok(Outcome::changed(format!("{notes} note(s) converted")).with_data(json!({
                "document": document,
                "way": way,
                "notes": notes,
                "references": references,
            })))

        }
    }

    /// **Add** an annotation note to a document.
    ///
    /// A note is a note on the document: its text and, when it is said, its
    /// author. A note with no text is refused.
    prose.note.add {
        area: "prose",
        layer: "prose",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The document it goes in.
            document: NodeRef,
            /// The text of the note.
            text: Text,
            /// Who wrote the note.
            author: Option<Text>,
        },
        run: {
            let id = "prose.note.add".to_string();
            let document = self.document.0;
            let Some(node) = session.document().node(document) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no document `{document}`"),
                });
            };
            if node.kind != "prose.document" {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            let text = self.text.0.trim().to_string();
            if text.is_empty() {
                return Err(EngineError::Failed { id, message: "a note has text".to_string() });
            }
            let author = self
                .author
                .as_ref()
                .map(|author| author.0.trim().to_string())
                .filter(|author| !author.is_empty());
            let mut data = json!({ "text": text.clone() });
            if let Some(author) = &author {
                data["author"] = json!(author);
            }
            let note = session.document_mut()?.add_node_with_under(
                Some(document),
                "note",
                "prose.note",
                None,
                data,
            );
            Ok(Outcome::changed(format!("added a note to the document `{document}`")).with_data(
                json!({
                    "document": document,
                    "note": note,
                    "text": text,
                    "author": author,
                    "parts": [text],
                }),
            ))

        }
    }

    /// **Split** a note into parts.
    ///
    /// The note's text is divided into the parts asked for, of nearly equal
    /// length counted in characters, and the parts are kept on the note. A
    /// split into one part changes nothing and is refused, and so is a note
    /// with fewer characters than the parts asked for.
    prose.note.split {
        area: "prose",
        layer: "prose",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The note.
            note: NodeRef,
            /// How many parts to split it into; at least two.
            parts: Number,
        },
        run: {
            let id = "prose.note.split".to_string();
            let note = self.note.0;
            let node = note_of(session, &id, note)?;
            let count = self.parts.0;
            if !count.is_finite() || count.fract() != 0.0 || count < 1.0 {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "{count} is not a number of parts: a number of parts is a whole number and at least one"
                    ),
                });
            }
            let count = count as usize;
            if count == 1 {
                return Err(EngineError::Failed {
                    id,
                    message: "splitting a note that has one part is refused".to_string(),
                });
            }
            let text = note_text(&node);
            let characters = text.chars().count();
            if characters < count {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the note `{note}` has {characters} characters and cannot be split into {count} parts"
                    ),
                });
            }
            let parts = split_text(&text, count);
            if let Some(node) = session.document_mut()?.node_mut(note) {
                node.data["parts"] = json!(parts);
            }
            Ok(Outcome::changed(format!("the note `{note}` is split into {count} parts"))
                .with_data(json!({ "note": note, "parts": parts })))

        }
    }
}

/// The **note** a command is about.
fn note_of(session: &Session, command: &str, note: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(note) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no note `{note}`"),
        });
    };
    if node.kind != "prose.note" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{note}` is a `{}` and not a note", node.kind),
        });
    }
    Ok(node.clone())
}

/// The **text** of a note.
fn note_text(node: &Node) -> String {
    node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_string()
}

/// The **author** of a note, or none.
fn author_of(node: &Node) -> Json {
    match node.data.get("author").and_then(|author| author.as_str()) {
        Some(author) if !author.trim().is_empty() => json!(author),
        _ => Json::Null,
    }
}

/// The **parts** of a note, as they are reported: the parts it was split
/// into, or its whole text as one part.
fn parts_of(node: &Node) -> Json {
    if let Some(parts) = node.data.get("parts").and_then(|parts| parts.as_array()) {
        return Json::Array(parts.clone());
    }
    let text = note_text(node);
    if text.is_empty() { json!([]) } else { json!([text]) }
}

/// The **facts** of a note, as the note kind reports them.
pub fn note_facts(node: &Node) -> Json {
    json!({
        "text": note_text(node),
        "author": author_of(node),
        "parts": parts_of(node),
    })
}

/// Split a text into `parts` parts of nearly equal length, counted in
/// characters.
fn split_text(text: &str, parts: usize) -> Vec<String> {
    let characters: Vec<char> = text.chars().collect();
    let total = characters.len();
    let base = total / parts;
    let extra = total % parts;
    let mut out: Vec<String> = Vec::with_capacity(parts);
    let mut at = 0usize;
    for index in 0..parts {
        let take = base + usize::from(index < extra);
        let part: String = characters.iter().skip(at).take(take).collect();
        at = at.saturating_add(take);
        out.push(part);
    }
    out
}
