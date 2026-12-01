//! The **search** of a document: the pages that hold what was looked
//! for.
//!
//! A search is a **query**: it does not change the document. It reads
//! the text of every page and answers with the pages the text was
//! found on.
//!
//! # The rules
//!
//! - **The search answers with the pages it matched on.** The pages
//!   are named by their own node and by the **number** they have in the
//!   document — the number is derived from the order the pages are in,
//!   and it is not written down.
//! - **The case is the case, unless the caller says otherwise.** A
//!   search that ignores the case says so in its answer.
//! - **An empty search is refused.** What is looked for is looked for;
//!   a search for nothing is not a search.
//! - **A page with no text is not a match.** It says so in the answer:
//!   the pages that were read and the pages that matched are two
//!   numbers.
//!
//! # What the port found
//!
//! - **The upstream's search is a whole subsystem**: a cross-reference
//!   of every word in the document, a search that follows the page's
//!   own links, a search that reads the words inside the images of a
//!   page, and a search that answers with the places the words are at.
//!   Here the search is the **text of the pages**: what is on the page
//!   as text is what is searched.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, Document, EngineError, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.find.text";

/// The **pages** of the document, in the order they are in.
///
/// A page is a node of the document whose `/Type` is `Page`, and the
/// order of the walk is the order of the document.
fn pages_of(document: &Document) -> Vec<u64> {
    document
        .walk()
        .filter(|node| {
            (node.kind == "pdf.object" || node.kind == "pdf.stream")
                && crate::entries_of(&node.data)
                    .iter()
                    .any(|(key, value)| key == "Type" && value.as_str() == Some("Page"))
        })
        .map(|node| node.id)
        .collect()
}

/// Whether a page's text holds what was looked for.
fn holds(text: &str, needle: &str, ignore_case: bool) -> bool {
    if ignore_case { text.to_lowercase().contains(&needle.to_lowercase()) } else { text.contains(needle) }
}

commands! {
    /// **Search** the document's text, and answer with the pages that
    /// matched.
    ///
    /// A query: it does not change the document. The pages that matched
    /// are named by their own node and by the number they have in the
    /// document.
    pdf.find.text {
        area: "pdf",
        layer: "pdf",
        icon: "search",
        params: {
            /// What to look for.
            text: Text,
            /// Whether the **case** is ignored. It is not, by default.
            ignore_case: Option<Bool>,
        },
        run: {
            let needle = self.text.0.clone();
            if needle.is_empty() {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: "a search for nothing is not a search".to_string(),
                });
            }
            let ignore_case = self.ignore_case.map(|ignore| ignore.0).unwrap_or(false);
            let pages = pages_of(session.document());
            let mut matched: Vec<Json> = Vec::new();
            let mut read = 0usize;
            for (index, page) in pages.iter().enumerate() {
                let Ok(text) = crate::pagetext::text_of_page(session.document(), *page) else {
                    continue;
                };
                read += 1;
                if !holds(&text.joined(), &needle, ignore_case) {
                    continue;
                }
                matched.push(json!({
                    "page": page,
                    "number": index + 1,
                }));
            }
            let count = matched.len();
            Ok(Outcome::new(format!("{count} page(s) hold `{needle}`"))
                .with_data(json!({
                    "text": needle,
                    "ignore_case": ignore_case,
                    "read": read,
                    "pages": pages.len(),
                    "matched": matched,
                    "count": count,
                })))

        }
    }
}
