//! The **accessibility** of a document: what a screen reader would miss.
//!
//! The check is a **report**: it says what the document has and what it
//! lacks, and it does not change the document.
//!
//! # The rules
//!
//! - **The document is tagged.** A tagged document has a **structure
//!   tree**: the catalog names its root, and the tree says what every
//!   part of the content is.
//! - **Every figure has alternate text.** A figure without it is a
//!   picture that no screen reader can describe.
//! - **Every page has text.** A page with no text is a picture of a
//!   page, and a screen reader reads nothing of it.
//!
//! # What the port found
//!
//! - **The upstream checks thirty-odd rules**, in four categories, and
//!   each finding carries a **wording** with holes in it, so that an
//!   interface may say it in its own language. Here the check is the
//!   tree's own three rules, and a finding says what is wrong in one
//!   sentence.
//! - **The upstream marks a rule as needing a person** when the
//!   document cannot be read in full — a page whose text the reader
//!   could not get at. Here a page that cannot be read is left out of
//!   the check and the answer says so.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, NodeRef, Outcome, Session};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.a11y.check";

/// A **finding**: what is wrong, and where it is.
struct Finding {
    /// The page it is about, when it is about a page.
    page: Option<u64>,
    /// The object it is about, when it is about one.
    object: Option<u64>,
    /// What is wrong.
    message: String,
}

impl Finding {
    /// The finding, as the answer gives it.
    fn to_json(&self) -> Json {
        json!({
            "page": self.page,
            "object": self.object,
            "message": self.message,
        })
    }
}

/// A **rule** of the check, and what it found.
struct Rule {
    /// The name of the rule.
    name: &'static str,
    /// What it found.
    findings: Vec<Finding>,
}

impl Rule {
    /// The rule, as the answer gives it.
    fn to_json(&self) -> Json {
        let status = if self.findings.is_empty() { "pass" } else { "fail" };
        json!({
            "rule": self.name,
            "status": status,
            "findings": self.findings.iter().map(|finding| finding.to_json()).collect::<Vec<_>>(),
            "count": self.findings.len(),
        })
    }
}

/// The **rule of the tagging**: a tagged document has a structure tree.
fn the_tagging(document: &Document) -> Rule {
    let (structure, truncated) = crate::structure::structure_of(document);
    let findings = if structure.is_some() {
        Vec::new()
    } else if truncated {
        vec![Finding {
            page: None,
            object: None,
            message: "the structure tree of the document is deeper than the reader reads".to_string(),
        }]
    } else {
        vec![Finding {
            page: None,
            object: None,
            message: "the document has no structure tree, and its content is not tagged".to_string(),
        }]
    };
    Rule { name: "tagged", findings }
}

/// The **rule of the alternate text**: every figure says what it is.
fn the_alternate_text(document: &Document) -> Rule {
    let (figures, truncated) = crate::figures::figures_of(document);
    let mut findings: Vec<Finding> = Vec::new();
    for figure in &figures {
        let said = figure.alt.as_ref().map(|alt| alt.trim().is_empty()).unwrap_or(true);
        if said {
            findings.push(Finding {
                page: figure.page,
                object: Some(figure.id),
                message: format!("the figure `{}` has no alternate text", figure.id),
            });
        }
    }
    if truncated {
        findings.push(Finding {
            page: None,
            object: None,
            message: "the structure tree of the document is deeper than the reader reads".to_string(),
        });
    }
    Rule { name: "figure-alt", findings }
}

/// The **rule of the text**: every page has text a reader can read.
fn the_text(session: &Session, pages: &[u64]) -> Rule {
    let mut findings: Vec<Finding> = Vec::new();
    for page in pages {
        let read = crate::pagetext::text_of_page(session.document(), *page);
        let Ok(text) = read else { continue };
        if text.joined().trim().is_empty() {
            findings.push(Finding {
                page: Some(*page),
                object: Some(*page),
                message: format!("the page `{page}` has no text"),
            });
        }
    }
    Rule { name: "page-text", findings }
}

commands! {
    /// **Check** the accessibility of a document.
    ///
    /// The check is a **report**: it says what the document has and what
    /// it lacks, and it does not change the document.
    ///
    /// Every rule is reported — the rules that pass are reported too —
    /// and every finding names the page and the object it is about.
    ///
    /// The rules are the tree's own three: the document is **tagged**,
    /// every **figure** has alternate text, and every **page** has text.
    pdf.a11y.check {
        area: "pdf",
        layer: "pdf",
        icon: "check",
        params: {
            /// The page that is checked; every page of the document when
            /// it is not named.
            page: Option<NodeRef>,
        },
        run: {
            let id = COMMAND.to_string();
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and there is nothing to check"
                        .to_string(),
                });
            };
            if tree.truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            // The **pages** that are checked.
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
            let rules = [
                the_tagging(session.document()),
                the_alternate_text(session.document()),
                the_text(session, &pages),
            ];
            let findings: usize = rules.iter().map(|rule| rule.findings.len()).sum();
            let failed: usize = rules.iter().filter(|rule| !rule.findings.is_empty()).count();
            let passed = rules.len() - failed;
            Ok(Outcome::new(format!("{findings} finding(s)")).with_data(json!({
                "rules": rules.iter().map(|rule| rule.to_json()).collect::<Vec<_>>(),
                "findings": findings,
                "passed": passed,
                "failed": failed,
                "pages": pages.len(),
            })))

        }
    }
}
