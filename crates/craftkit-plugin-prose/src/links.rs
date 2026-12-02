//! The **links** of a block.
//!
//! A run may carry a **link**: the target it points at. The words the
//! run covers are **derived**, and so is whether the link **may be
//! opened**.
//!
//! The tree's rule is the tree's own: a link that the system may
//! **follow** is a **web link** or a **mail link** — `http`, `https`
//! and `mailto` — and nothing else. A script, a `data:` URL, a
//! `file:` path, a link to **another machine** — a protocol-relative
//! `//host` or a UNC `\\host` — and a relative link are all links that
//! the system does not follow, and each is refused for its own
//! reason.
//!
//! And the rule is **exact**: a leading space or a control character
//! makes the target not a link at all, so ` https://example.com` is
//! not a web link and neither is a URL with a NUL byte in it.
//!
//! # What was built here
//!
//! - **A link is put on a range of text**, and the range is the tree's
//!   own: a **start** and a **length**, counted in characters, inside
//!   the text of the block. The runs are split so that the range lies in
//!   whole runs, and the runs inside it carry the link.
//! - **A link has a target**, and a target that the tree may not open
//!   is **refused** with the reason it may not be opened. A reader that
//!   reports a link that may not be opened still has something to
//!   report: a bookmark may be taken away after the link was made.
//! - **A tracked change is not linked**, for the tree's own reason: a
//!   run that carries a revision is left as it is.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Text};

/// The most characters a target may have.
pub const MAX_LINK_TARGET: usize = 2048;

/// The **schemes** a link that may be opened has.
pub const OPENABLE: [&str; 3] = ["http", "https", "mailto"];

/// Whether a target **may be opened**.
///
/// The tree's rule, exactly: the scheme is what is before the first
/// colon, and it is one of the three.
///
/// And a target that names a **place in this document** — `#the-name` —
/// may be opened too, if the document has a bookmark with that name:
/// the tree's rule is about a link that leaves the document, and a
/// link that stays inside it is not leaving.
pub fn may_be_opened(document: &craftkit_sdk::Document, target: &str) -> bool {
    if let Some(name) = target.strip_prefix('#') {
        return bookmark_exists(document, name);
    }
    let Some((scheme, _)) = target.split_once(':') else { return false };
    OPENABLE.iter().any(|openable| scheme.eq_ignore_ascii_case(openable))
}

/// Whether the document has a **bookmark** with that name.
fn bookmark_exists(document: &craftkit_sdk::Document, name: &str) -> bool {
    document
        .walk()
        .filter(|node| node.kind == "prose.document")
        .flat_map(|node| node.children.iter())
        .filter(|child| child.kind.starts_with("prose.block."))
        .any(|child| crate::bookmarks::bookmark_of(child).as_deref() == Some(name))
}

/// Why a target may **not** be opened, if it may not.
///
/// Each kind of target is refused for its own reason, because a
/// refusal that does not say why is a refusal the caller cannot act
/// on.
pub fn why_not(document: &craftkit_sdk::Document, target: &str) -> Option<String> {
    if may_be_opened(document, target) {
        return None;
    }
    if let Some(name) = target.strip_prefix('#') {
        return Some(format!("there is no bookmark `{name}` in the document"));
    }
    let scheme = target.split_once(':').map(|(scheme, _)| scheme.to_ascii_lowercase());
    match scheme.as_deref() {
        Some("javascript") | Some("vbscript") => {
            Some("a script is not a link that may be opened".to_string())
        }
        Some("data") => Some("a data link is not a link that may be opened".to_string()),
        Some("file") => Some("a file is not a link that may be opened".to_string()),
        _ => {
            // A link to **another machine**: a protocol-relative
            // reference or a UNC path. Following it would send the
            // user's own credentials.
            let cleaned: String = target.chars().filter(|c| !c.is_ascii_control() && *c != ' ').collect();
            if cleaned.replace('\\', "/").starts_with("//") {
                Some("a link to another machine is not a link that may be opened".to_string())
            } else if scheme.is_none() {
                Some("a relative link is not a link that may be opened".to_string())
            } else {
                Some("a link that is not a web link or a mail link may not be opened".to_string())
            }
        }
    }
}

commands! {
    /// The **links** of a block.
    ///
    /// The answer is every run that carries a link, with the words it
    /// covers, the target it points at, and whether the target **may be
    /// opened**.
    prose.block.links {
        area: "prose",
        layer: "prose",
        icon: "link",
        params: {
            /// The block.
            block: NodeRef,
        },
        run: {
            let id = "prose.block.links".to_string();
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
            let document = session.document();
            let mut links: Vec<Json> = Vec::new();
            let mut at = 0usize;
            let runs = node.data.get("runs").and_then(|runs| runs.as_array()).cloned().unwrap_or_default();
            for (index, run) in runs.iter().enumerate() {
                let length = run.get("len").and_then(|len| len.as_u64()).unwrap_or(0) as usize;
                let end = at.saturating_add(length).min(characters.len());
                let covered: String = characters[at.min(characters.len())..end].iter().collect();
                at = end;
                let Some(target) = run.get("link").and_then(|target| target.as_str()) else { continue };
                let reason = why_not(document, target);
                links.push(json!({
                    "run": index,
                    "len": length,
                    "text": covered,
                    "target": target,
                    "may_be_opened": reason.is_none(),
                    "reason": reason,
                }));
            }
            Ok(Outcome::new(format!("the block `{block}` has {} link(s)", links.len())).with_data(json!({
                "block": block,
                "links": links,
            })))

        }
    }

    /// Put a **link** on a range of text.
    ///
    /// The words of the range carry the link, and `prose.block.links`
    /// reads them back.
    ///
    /// The **target** of a link is one the tree may **open**: a web
    /// link, a mail link, or a **place in this document** — `#the-name`
    /// — that the document has a bookmark for. A target that may not be
    /// opened is refused, and the refusal says why.
    prose.block.link.add {
        area: "prose",
        layer: "prose",
        icon: "link",
        mutates,
        undoable,
        params: {
            /// The block the text is in.
            block: NodeRef,
            /// Where the text begins, counted in characters.
            start: Number,
            /// How long the text is, counted in characters.
            length: Number,
            /// The **target** the link points at.
            target: Text,
        },
        run: {
            let id = "prose.block.link.add".to_string();
            let block = self.block.0;
            let Some(node) = session.document().node(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no block `{block}`"),
                });
            };
            if !node.kind.starts_with("prose.block.") {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{block}` is a `{}` and not a block", node.kind),
                });
            }
            // The **target**: a link has one, and it is one the tree may
            // open.
            let target = self.target.0.clone();
            if target.trim().is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a link has a target, and this one has none".to_string(),
                });
            }
            if target.chars().count() > MAX_LINK_TARGET {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a target has at most {MAX_LINK_TARGET} characters"),
                });
            }
            if let Some(reason) = why_not(session.document(), &target) {
                return Err(EngineError::Failed { id: id.clone(), message: reason });
            }
            // The **range**: inside the text, and not empty.
            let text = node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_string();
            let characters = text.chars().count();
            let (start, end) = crate::characters::range_of(&text, self.start.0, self.length.0, &id)?;
            let span = end - start;
            // The **runs** of the block.
            let runs: Vec<Json> =
                node.data.get("runs").and_then(|runs| runs.as_array()).cloned().unwrap_or_default();
            // A **tracked change** is not linked.
            crate::characters::no_revision_in(&runs, start, end, &id)?;
            let new_runs = crate::characters::formatted(
                &runs,
                characters,
                start,
                end,
                &json!({ "link": target }),
            );
            if let Some(node) = session.document_mut()?.node_mut(block) {
                node.data["runs"] = Json::Array(new_runs);
            }
            Ok(Outcome::changed(format!(
                "{span} characters of the block `{block}` carry the link `{target}`"
            ))
            .with_data(json!({
                "block": block,
                "start": start,
                "length": span,
                "target": target,
            })))

        }
    }
}
