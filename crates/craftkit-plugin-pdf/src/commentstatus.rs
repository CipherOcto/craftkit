//! The **status** of a comment, its **lock**, and the **replies** that
//! answer it.
//!
//! A comment is a note, and a note can be **answered**: the answer is
//! another annotation — a **reply** — that names the comment it answers
//! in its `/IRT`.
//!
//! # The rules
//!
//! - **A reply is hidden.** It is a note in the thread and not a mark
//!   on the page: it is put on the page of the comment it answers, with
//!   the comment's own rectangle, and it is not drawn.
//! - **A status is a reply.** The status of a comment is the state of
//!   its **latest** status reply: it is derived, and it is not written
//!   on the comment itself.
//! - **The statuses are the five the format names**: `None`,
//!   `Accepted`, `Rejected`, `Cancelled` and `Completed`. A status that
//!   is not one of them is refused by name.
//! - **A locked comment refuses every change.** A reply and a status
//!   are refused; the lock itself may be taken off.
//!
//! # What the port found
//!
//! - **The upstream gives every reviewer a status of their own**: the
//!   status reply answers the reviewer's last one, and the reviewer's
//!   latest is their status. Here the status of a comment is the
//!   latest of its status replies, whoever wrote them.
//! - **The upstream writes the name of the status in the text of the
//!   reply** — "Accepted set by …". Here the status is in the `/State`
//!   of the reply, and the text says what it says.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, Document, EngineError, NodeRef, Outcome, Session, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.comment.status";

/// The **statuses** the format names.
pub const STATUSES: [&str; 5] = ["None", "Accepted", "Rejected", "Cancelled", "Completed"];

/// The **flags** of a reply: it is hidden, and it prints.
const HIDDEN_AND_PRINTS: i64 = crate::annot::HIDDEN | crate::annot::PRINT;

/// The **entry** of a dictionary, by its key.
fn entry<'a>(entries: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
    entries.iter().find(|(name, _)| name == key).map(|(_, value)| value)
}

/// The **number** a node holds: its number in the file.
fn number_of_node(document: &Document, node: u64) -> Option<u64> {
    document
        .node(node)
        .and_then(|node| node.data.get("object"))
        .and_then(crate::whole_number_of)
        .and_then(|number| u64::try_from(number).ok())
}

/// The **annotations** of a page: the objects they name.
fn annots_of(document: &Document, page: u64) -> Vec<u64> {
    let Some(node) = document.node(page) else { return Vec::new() };
    let entries = crate::entries_of(&node.data);
    entry(&entries, "Annots")
        .and_then(|annots| annots.as_array())
        .map(|list| list.iter().filter_map(crate::number_of).collect())
        .unwrap_or_default()
}

/// The **page** a comment is on: the page that names it.
fn the_page_of(document: &Document, comment: u64) -> Option<u64> {
    let number = number_of_node(document, comment)?;
    let tree = crate::pageorder::the_tree(document)?;
    tree.pages.into_iter().find(|page| annots_of(document, *page).contains(&number))
}

/// The **replies** of a comment: the annotations that name it.
///
/// The replies are in the order of the page's `/Annots`, which is the
/// order the file holds them in.
pub fn the_replies_of(document: &Document, comment: u64) -> Vec<u64> {
    let Some(page) = the_page_of(document, comment) else { return Vec::new() };
    let mut out: Vec<u64> = Vec::new();
    for annot in annots_of(document, page) {
        let Some(node) = document.walk().find(|held| crate::the_number_of(held) == Some(annot)) else {
            continue;
        };
        let entries = crate::entries_of(&node.data);
        let Some(irt) = entry(&entries, "IRT") else { continue };
        let Some(parent) = crate::preflight::node_of(document, irt) else { continue };
        if parent.id == comment {
            out.push(node.id);
        }
    }
    out
}

/// The **status** of a comment: the state of its latest status reply.
pub fn the_status_of(document: &Document, comment: u64) -> Option<String> {
    the_replies_of(document, comment)
        .into_iter()
        .filter_map(|reply| {
            let node = document.node(reply)?;
            let entries = crate::entries_of(&node.data);
            if entry(&entries, "StateModel").and_then(|model| model.as_str()) != Some("Review") {
                return None;
            }
            entry(&entries, "State").and_then(|state| state.as_str()).map(String::from)
        })
        .next_back()
}

/// The **comment** a command is about, and the page it is on.
fn the_comment(session: &Session, comment: u64) -> Result<(Json, u64), EngineError> {
    let node = session.document().node(comment).ok_or_else(|| EngineError::Failed {
        id: COMMAND.to_string(),
        message: format!("there is no node `{comment}` in the document"),
    })?;
    let data = node.data.clone();
    let entries = crate::entries_of(&data);
    if !crate::comments::is_a_comment(&entries) {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("the node `{comment}` is not a comment"),
        });
    }
    let Some(page) = the_page_of(session.document(), comment) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("the comment `{comment}` is on no page of the document"),
        });
    };
    Ok((data, page))
}

/// The **flags** of a comment: the number the file holds.
fn flags_of(entries: &[(String, Json)]) -> i64 {
    entry(entries, "F")
        .and_then(|flags| flags.as_f64())
        .filter(|flags| flags.is_finite() && *flags > 0.0)
        .map(|flags| flags as i64)
        .unwrap_or(0)
}

/// The **entries** of a node, with one **entry** set.
fn set_entry(entries: &mut Vec<(String, Json)>, key: &str, value: Json) {
    match entries.iter_mut().find(|(name, _)| name == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key.to_string(), value)),
    }
}

/// The **payload** of a node, with its entries changed.
fn with_entries(data: &Json, entries: &[(String, Json)]) -> Json {
    let mut map = data.as_object().cloned().unwrap_or_default();
    map.insert("entries".to_string(), crate::pairs_of(entries));
    Json::Object(map)
}

/// A **reply** to a comment: an annotation that names it, and that is
/// hidden.
///
/// The reply is on the page of the comment, with the comment's own
/// rectangle, and it says what it says.
fn a_reply(
    session: &mut Session,
    comment: u64,
    page: u64,
    text: &str,
    author: Option<&str>,
    day: Option<&str>,
    state: Option<&str>,
) -> Result<u64, EngineError> {
    let comment_number = number_of_node(session.document(), comment).unwrap_or(0);
    let page_number = number_of_node(session.document(), page).unwrap_or(0);
    let rectangle = session
        .document()
        .node(comment)
        .and_then(|node| {
            crate::entries_of(&node.data).into_iter().find(|(key, _)| key == "Rect").map(|(_, value)| value)
        })
        .unwrap_or_else(|| json!([0.0, 0.0, 0.0, 0.0]));
    let number = crate::free::the_next_number(session.document(), 0);
    let mut entries: Vec<(String, Json)> = vec![
        ("Type".to_string(), json!("Annot")),
        ("Subtype".to_string(), json!("Text")),
        ("Rect".to_string(), rectangle),
        ("P".to_string(), json!({ "ref": [page_number, 0] })),
        ("F".to_string(), json!(HIDDEN_AND_PRINTS)),
        ("Name".to_string(), json!("Comment")),
        ("IRT".to_string(), json!({ "ref": [comment_number, 0] })),
        ("Contents".to_string(), json!({ "string": text })),
    ];
    if let Some(author) = author {
        entries.push(("T".to_string(), json!({ "string": author })));
    }
    if let Some(day) = day {
        entries.push(("M".to_string(), json!({ "string": day })));
    }
    if let Some(state) = state {
        // The **state** is a name, and the **model** is a name: the
        // format says so. The subject is a text.
        entries.push(("State".to_string(), json!(state)));
        entries.push(("StateModel".to_string(), json!("Review")));
        entries.push(("Subj".to_string(), json!({ "string": "Status" })));
    }
    let data = json!({ "object": number, "entries": crate::pairs_of(&entries) });
    let name = format!("annotation {number}");
    let reply = session.document_mut()?.add_node_with(name, "pdf.object", None, data);
    // The page **names** the reply: the `/Annots` grows.
    let mut annots = annots_of(session.document(), page);
    annots.push(number);
    let value = Json::Array(annots.into_iter().map(|number| json!({ "ref": [number, 0] })).collect());
    if let Some(node) = session.document_mut()?.node_mut(page) {
        node.data = crate::with_entry(&node.data, "Annots", value);
    }
    // And the **edges**: the page names the reply, and the reply names
    // the comment it answers.
    for (from, to, key) in [(page, reply, "Annots"), (reply, comment, "IRT")] {
        let payload = json!({ "key": key, "generation": 0 });
        let relation = craftkit_sdk::Relation::with_payload(from, to, "ref", payload);
        session.document_mut()?.add_relation(relation);
    }
    Ok(reply)
}

commands! {
    /// **Give** a comment a **status**.
    ///
    /// The status is one of the five the format names: `None`,
    /// `Accepted`, `Rejected`, `Cancelled` or `Completed`. A status that
    /// is not one of them is refused by name.
    ///
    /// The status is written as a **reply**: a hidden annotation that
    /// names the comment it answers. The status of a comment is the
    /// latest of its status replies — it is derived, and it is not
    /// written on the comment itself.
    ///
    /// A comment that is **locked** refuses every change.
    pdf.comment.status {
        area: "pdf",
        layer: "pdf",
        icon: "check",
        mutates,
        undoable,
        params: {
            /// The comment that is given the status.
            comment: NodeRef,
            /// The status: `None`, `Accepted`, `Rejected`, `Cancelled` or
            /// `Completed`.
            status: Text,
            /// The author of the status.
            author: Option<Text>,
            /// The day the status was written: `D:YYYYMMDDHHmmSS`.
            day: Option<Text>,
        },
        run: {
            let id = "pdf.comment.status".to_string();
            let comment = self.comment.0;
            let (data, page) = the_comment(session, comment)?;
            let entries = crate::entries_of(&data);
            if flags_of(&entries) & crate::annot::LOCKED != 0 {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the comment `{comment}` is locked"),
                });
            }
            let wanted = self.status.0.trim();
            let Some(status) = STATUSES.iter().find(|name| name.eq_ignore_ascii_case(wanted)) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the status `{wanted}` is not one of the five the format names"
                    ),
                });
            };
            let status = (*status).to_string();
            let author = self.author.as_ref().map(|author| author.0.clone());
            let day = self.day.as_ref().map(|day| day.0.clone());
            let reply = a_reply(
                session,
                comment,
                page,
                &status,
                author.as_deref(),
                day.as_deref(),
                Some(&status),
            )?;
            Ok(Outcome::changed(format!("the comment `{comment}` is {status}")).with_data(json!({
                "comment": comment,
                "status": status,
                "reply": reply,
                "page": page,
            })))

        }
    }

    /// **Lock** a comment, or **unlock** it.
    ///
    /// A locked comment refuses every change: a reply and a status are
    /// refused. The lock itself may be taken off.
    pdf.comment.lock {
        area: "pdf",
        layer: "pdf",
        icon: "lock",
        mutates,
        undoable,
        params: {
            /// The comment that is locked or unlocked.
            comment: NodeRef,
            /// Whether the comment is locked.
            locked: Bool,
        },
        run: {
            let comment = self.comment.0;
            let (data, _page) = the_comment(session, comment)?;
            let mut entries = crate::entries_of(&data);
            let flags = flags_of(&entries);
            let locked = self.locked.0;
            let written = if locked {
                flags | crate::annot::LOCKED
            } else {
                flags & !crate::annot::LOCKED
            };
            set_entry(&mut entries, "F", json!(written));
            let payload = with_entries(&data, &entries);
            if let Some(node) = session.document_mut()?.node_mut(comment) {
                node.data = payload;
            }
            Ok(Outcome::changed(format!("the comment `{comment}` is {}", if locked { "locked" } else { "unlocked" }))
                .with_data(json!({
                    "comment": comment,
                    "locked": locked,
                    "flags": written,
                })))

        }
    }

    /// **Answer** a comment.
    ///
    /// The answer is a **reply**: an annotation that names the comment
    /// it answers, and that is hidden — a reply is a note in the thread
    /// and not a mark on the page.
    ///
    /// A comment that is **locked** refuses every change.
    pdf.comment.reply {
        area: "pdf",
        layer: "pdf",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The comment that is answered.
            comment: NodeRef,
            /// The text of the answer.
            text: Text,
            /// The author of the answer.
            author: Option<Text>,
            /// The day the answer was written: `D:YYYYMMDDHHmmSS`.
            day: Option<Text>,
        },
        run: {
            let id = "pdf.comment.reply".to_string();
            let comment = self.comment.0;
            let (data, page) = the_comment(session, comment)?;
            let entries = crate::entries_of(&data);
            if flags_of(&entries) & crate::annot::LOCKED != 0 {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the comment `{comment}` is locked"),
                });
            }
            let text = self.text.0.clone();
            if text.trim().is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "an answer says something".to_string(),
                });
            }
            let author = self.author.as_ref().map(|author| author.0.clone());
            let day = self.day.as_ref().map(|day| day.0.clone());
            let reply =
                a_reply(session, comment, page, &text, author.as_deref(), day.as_deref(), None)?;
            Ok(Outcome::changed(format!("the comment `{comment}` is answered")).with_data(json!({
                "comment": comment,
                "reply": reply,
                "page": page,
                "text": text,
            })))

        }
    }
}
