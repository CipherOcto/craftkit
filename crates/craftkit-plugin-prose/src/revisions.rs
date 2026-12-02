//! The **revisions** of a block.
//!
//! A run may be marked as a **revision**: it was **inserted**, it was
//! **deleted**, or its **format** was changed — and by whom.
//!
//! The tree's kinds are the tree's own: an insertion, a deletion and a
//! format change. A revision has an **author**, and the tree has a
//! **date** for it as well; the date here is the text the caller
//! gives, because this tree has no clock of its own.
//!
//! And the words of a revision are **derived**: they are the words the
//! run covers.
//!
//! And the **recording** of the changes of a document is a fact of the
//! document: it is off until a document says it is on, and the changes
//! made to a document are recorded as revisions while it is on.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Outcome, Session};

/// The kinds of revision the tree has.
pub const KINDS: [&str; 3] = ["insert", "delete", "format"];

/// The most characters the **author of a revision** may have.
pub const MAX_REVISION_AUTHOR: usize = 255;

/// The most characters a date may have.
pub const MAX_DATE: usize = 64;

/// The **recording** of a document: whether the changes made to it are
/// recorded as revisions, and who makes them.
///
/// The recording is **off** until a document says it is on, and the
/// **author** of a recorded change is the document's own author — the
/// tree has no clock and no user of its own, and a change is made by
/// somebody.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    /// Whether the changes are recorded.
    pub record: bool,
    /// The **author** the changes are recorded as.
    pub author: Option<String>,
}

impl Recording {
    /// The recording of a document, as it is kept.
    pub fn of(node: &Node) -> Recording {
        let record = node.data.get("record_revisions").and_then(|value| value.as_bool()).unwrap_or(false);
        let author = crate::properties::properties_of(node)
            .get("author")
            .and_then(|author| author.as_str())
            .map(|author| author.trim().to_string())
            .filter(|author| !author.is_empty());
        Recording { record, author }
    }

    /// The recording of the document a block is in, if it is in one.
    pub fn of_block(session: &Session, block: u64) -> Option<Recording> {
        let document = document_of(session, block)?;
        let node = session.document().node(document)?;
        Some(Recording::of(node))
    }
}

/// The **document** a block is in.
///
/// The blocks of a document are its children, and a table's cells are
/// in it too, so the way up is walked and the way out is bounded.
fn document_of(session: &Session, block: u64) -> Option<u64> {
    let document = session.document();
    let mut current = block;
    for _ in 0..64 {
        let parent = document.walk().find(|node| node.children.iter().any(|child| child.id == current))?;
        if parent.kind == "prose.document" {
            return Some(parent.id);
        }
        current = parent.id;
    }
    None
}

/// The **revision** a change is recorded as.
fn revision_of(kind: &str, author: &str, id: &str) -> Result<Json, EngineError> {
    let revision = json!({ "kind": kind, "author": author });
    check(&revision, id)?;
    Ok(revision)
}

/// The change a paragraph's text makes, **recorded**.
///
/// The **old text** is a deletion and the **new text** is an insertion:
/// the words that were there are marked deleted and the words that are
/// there now are marked inserted, and the paragraph says both until the
/// change is resolved.
///
/// The old runs keep their formatting and are marked deleted, and the
/// text they do not cover is marked deleted as well — a run of its own.
/// The new text is a run of its own, marked inserted.
///
/// A paragraph that **holds a revision** is not touched: the tree's own
/// rule, and the reason a change is recorded one at a time.
pub fn recorded(
    old_text: &str,
    old_runs: &[Json],
    new_text: &str,
    author: &str,
    id: &str,
) -> Result<(String, Vec<Json>), EngineError> {
    if old_runs.iter().any(|run| run.get("revision").is_some()) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the paragraph holds a revision, and a paragraph with a revision in it is not touched"
                .to_string(),
        });
    }
    let characters = old_text.chars().count();
    let deleted = revision_of("delete", author, id)?;
    let mut runs: Vec<Json> = Vec::with_capacity(old_runs.len() + 2);
    let mut covered = 0usize;
    for run in old_runs {
        let length = run.get("len").and_then(|len| len.as_u64()).unwrap_or(0) as usize;
        let length = length.min(characters.saturating_sub(covered));
        if length == 0 {
            continue;
        }
        covered += length;
        let mut marked = run.clone();
        if let Some(map) = marked.as_object_mut() {
            map.insert("len".to_string(), Json::from(length as u64));
            map.insert("revision".to_string(), deleted.clone());
        }
        runs.push(marked);
    }
    if covered < characters {
        // The text the runs did not cover is plain, and it is deleted too.
        runs.push(json!({ "len": characters - covered, "revision": deleted }));
    }
    let new_characters = new_text.chars().count();
    if new_characters > 0 {
        runs.push(json!({ "len": new_characters, "revision": revision_of("insert", author, id)? }));
    }
    let mut text = old_text.to_string();
    text.push_str(new_text);
    Ok((text, runs))
}

/// The kind a name says, if it says one this tree has.
pub fn kind_of(name: &str) -> Option<&'static str> {
    KINDS.iter().find(|kind| kind.eq_ignore_ascii_case(name.trim())).copied()
}

/// Check the **revision** of a run, and say what is wrong with it if
/// something is.
///
/// A revision is an object with a **kind** — one of the three — and an
/// **author**: a revision nobody made is not a revision. The **date**
/// is optional.
pub fn check(revision: &Json, id: &str) -> Result<(), EngineError> {
    let Some(kind) = revision.get("kind").and_then(|kind| kind.as_str()) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a revision says what kind it is".to_string(),
        });
    };
    if kind_of(kind).is_none() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no revision `{kind}`: the revisions are {}", KINDS.join(", ")),
        });
    }
    let Some(author) = revision.get("author").and_then(|author| author.as_str()) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a revision has an author".to_string(),
        });
    };
    if author.trim().is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a revision has an author".to_string(),
        });
    }
    if author.chars().count() > MAX_REVISION_AUTHOR {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("an author is at most {MAX_REVISION_AUTHOR} characters long"),
        });
    }
    if let Some(date) = revision.get("date") {
        let Some(date) = date.as_str() else {
            return Err(EngineError::Failed { id: id.to_string(), message: "a date is a text".to_string() });
        };
        if date.chars().count() > MAX_DATE {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("a date is at most {MAX_DATE} characters long"),
            });
        }
    }
    Ok(())
}

commands! {
    /// The **revisions** of a block.
    ///
    /// The answer is every run that carries a revision, with its kind, its
    /// author, its date and the **words** it covers.
    prose.block.revisions {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The block.
            block: NodeRef,
        },
        run: {
            let id = "prose.block.revisions".to_string();
            let block = self.block.0;
            let Some(node) = session.document().node(block) else {
                return Err(EngineError::Failed { id, message: format!("there is no block `{block}`") });
            };
            if !node.kind.starts_with("prose.block.") {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{block}` is a `{}` and not a block", node.kind),
                });
            }
            let text = node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_string();
            let characters: Vec<char> = text.chars().collect();
            let mut revisions: Vec<Json> = Vec::new();
            let mut at = 0usize;
            let runs = node.data.get("runs").and_then(|runs| runs.as_array()).cloned().unwrap_or_default();
            for (index, run) in runs.iter().enumerate() {
                let length = run.get("len").and_then(|len| len.as_u64()).unwrap_or(0) as usize;
                let end = at.saturating_add(length).min(characters.len());
                let covered: String = characters[at.min(characters.len())..end].iter().collect();
                at = end;
                let Some(revision) = run.get("revision") else { continue };
                revisions.push(json!({
                    "run": index,
                    "kind": revision.get("kind").cloned().unwrap_or(Json::Null),
                    "author": revision.get("author").cloned().unwrap_or(Json::Null),
                    "date": revision.get("date").cloned().unwrap_or(Json::Null),
                    "len": length,
                    "text": covered,
                }));
            }
            Ok(Outcome::new(format!("the block `{block}` has {} revision(s)", revisions.len())).with_data(
                json!({
                    "block": block,
                    "revisions": revisions,
                }),
            ))

        }
    }

    /// **Switch the recording** of the changes of a document on and off.
    ///
    /// The changes made to a document are recorded as **revisions** while
    /// the document records them, and they are not recorded while it does
    /// not: the recording is a fact of the document, and it is **off**
    /// until a document says it is on.
    ///
    /// The recording is **read** when nothing is said.
    prose.revision.record {
        area: "prose",
        layer: "prose",
        icon: "check",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// Whether the changes are recorded. The recording is read when
            /// it is not said.
            record: Option<Bool>,
        },
        run: {
            let id = "prose.revision.record".to_string();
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
            let recording = Recording::of(node);
            let Some(record) = self.record.map(|record| record.0) else {
                // The recording is **read**, and a document that is read is
                // not changed.
                return Ok(Outcome::new(format!(
                    "the document `{document}` {} its changes",
                    if recording.record { "records" } else { "does not record" }
                ))
                .with_data(json!({ "document": document, "record": recording.record })));
            };
            let Some(node) = session.document_mut()?.node_mut(document) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no document `{document}`"),
                });
            };
            node.data["record_revisions"] = Json::Bool(record);
            Ok(Outcome::changed(format!(
                "the document `{document}` {} its changes",
                if record { "records" } else { "does not record" }
            ))
            .with_data(json!({ "document": document, "record": record })))

        }
    }
}
