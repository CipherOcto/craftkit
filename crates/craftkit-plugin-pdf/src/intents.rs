//! The **rendering intents** a document names: what PDF/A-2 and -3 §6.2.6
//! requires to be one of the four of ISO 32000-1 Table 70.
//!
//! A rendering intent is named in four places:
//!
//! - a graphics state's `/RI`, in the page's `/ExtGState` resources;
//! - an image's `/Intent`, in an image XObject's dictionary;
//! - the `ri` operator of a content stream, with a name;
//! - an inline image's `/Intent`, in the `BI` dictionary.
//!
//! # The rules
//!
//! - **The four intents are the only ones.** `AbsoluteColorimetric`,
//!   `RelativeColorimetric`, `Saturation` and `Perceptual`, nothing else.
//! - **A value that is not a name is a finding of its own.** The check
//!   names the names it did not recognise and says whether a value that
//!   was not a name was found.
//! - **The check is a report and changes nothing.** The document's
//!   revision is the same after it as before it.
//! - **The walk is bounded.** The names reported and the content read are
//!   capped, and the answer says whether a cap was hit.

use std::collections::BTreeSet;

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, Outcome};

/// The four rendering intents of ISO 32000-1 Table 70.
const INTENTS: [&str; 4] = ["AbsoluteColorimetric", "RelativeColorimetric", "Saturation", "Perceptual"];

/// The most different names of each kind reported.
const INTENT_MAX_NAMES: usize = 64;

/// The most content bytes read over the document.
const INTENT_MAX_CONTENT: usize = 64 << 20;

/// What the check found.
#[derive(Default)]
struct Findings {
    content: BTreeSet<String>,
    content_not_name: bool,
    image: BTreeSet<String>,
    image_not_name: bool,
    gstate: BTreeSet<String>,
    gstate_not_name: bool,
    complete: bool,
}

impl Findings {
    /// Note a name of one kind; returns false when the cap was hit.
    fn name(set: &mut BTreeSet<String>, name: &str) -> bool {
        if INTENTS.contains(&name) {
            return true;
        }
        if set.len() >= INTENT_MAX_NAMES {
            return false;
        }
        set.insert(name.to_string());
        true
    }

    /// The name a value holds, without its slash, when it is a name.
    fn name_of(value: &Json) -> Option<&str> {
        let text = value.as_str()?;
        let text = text.strip_prefix('/').unwrap_or(text);
        (!text.is_empty()).then_some(text)
    }
}

/// The entries of a dictionary value, inline or by reference.
fn entries_of_value(document: &Document, value: &Json) -> Option<Vec<(String, Json)>> {
    if let Some(node) = crate::preflight::node_of(document, value) {
        return Some(crate::entries_of(&node.data));
    }
    let list = value.get("entries")?.as_array()?;
    Some(
        list.iter()
            .filter_map(|entry| {
                let pair = entry.as_array()?;
                let key = pair.first()?.as_str()?.to_string();
                Some((key, pair.get(1)?.clone()))
            })
            .collect(),
    )
}

/// The `ri` operators and inline images of one content stream.
fn read_content(operations: &[crate::content::Operation], found: &mut Findings) {
    for operation in operations {
        if operation.operator == "ri" {
            match operation.operands.last().and_then(Findings::name_of) {
                Some(name) => {
                    if !Findings::name(&mut found.content, name) {
                        found.complete = false;
                    }
                }
                None => found.content_not_name = true,
            }
        }
        if operation.operator == "BI" && operation.inline.is_some() {
            let mut index = 0usize;
            while index + 1 < operation.operands.len() {
                let key = operation.operands[index].as_str();
                let value = &operation.operands[index + 1];
                if key == Some("/Intent") || key == Some("Intent") {
                    match Findings::name_of(value) {
                        Some(name) => {
                            if !Findings::name(&mut found.image, name) {
                                found.complete = false;
                            }
                        }
                        None => {
                            if !matches!(value, Json::Null) {
                                found.image_not_name = true;
                            }
                        }
                    }
                }
                index += 2;
            }
        }
    }
}

/// The **findings** of the rendering-intent check.
fn check(session: &craftkit_sdk::Session) -> Findings {
    let document = session.document();
    let mut found = Findings { complete: true, ..Findings::default() };
    // The **pages**: their content streams and their graphics states.
    let (pages, cut) = crate::pageorder::pages_in_order(document);
    if cut {
        found.complete = false;
    }
    let mut read = 0usize;
    for page in &pages {
        if let Ok(operations) = crate::pagetext::operations_of_page(document, *page) {
            let bytes: usize = operations.iter().map(|operation| operation.operator.len() + 16).sum();
            if read.saturating_add(bytes) > INTENT_MAX_CONTENT {
                found.complete = false;
                break;
            }
            read = read.saturating_add(bytes);
            read_content(&operations, &mut found);
        }
        // The page's **ExtGState** resources, inherited when the page
        // does not name its own.
        if let Some(resources) = crate::pageorder::the_value_of_the_page(document, *page, "Resources")
            && let Some(resources) = entries_of_value(document, &resources)
            && let Some((_, states)) = resources.into_iter().find(|(key, _)| key == "ExtGState")
            && let Some(states) = entries_of_value(document, &states)
        {
            for (_, state) in states {
                let Some(state) = entries_of_value(document, &state) else { continue };
                let Some((_, value)) = state.into_iter().find(|(key, _)| key == "RI") else { continue };
                match Findings::name_of(&value) {
                    Some(name) => {
                        if !Findings::name(&mut found.gstate, name) {
                            found.complete = false;
                        }
                    }
                    None => {
                        if !matches!(value, Json::Null) {
                            found.gstate_not_name = true;
                        }
                    }
                }
            }
        }
    }
    // The **Form XObjects**: content streams of their own.
    for node in document.walk() {
        if node.kind != "pdf.stream" {
            continue;
        }
        let entries = crate::entries_of(&node.data);
        let subtype = entries.iter().find(|(key, _)| key == "Subtype").and_then(|(_, value)| value.as_str());
        if subtype == Some("Form")
            && let Ok(decoded) = crate::decoded_bytes(node, None, None, false, "pdf.preflight.intents")
            && let Ok(operations) = crate::content::operations(&decoded.bytes)
        {
            read_content(&operations, &mut found);
        }
        // An **image** XObject's `/Intent`.
        if subtype == Some("Image")
            && let Some((_, value)) = entries.iter().find(|(key, _)| key == "Intent")
        {
            match Findings::name_of(value) {
                Some(name) => {
                    if !Findings::name(&mut found.image, name) {
                        found.complete = false;
                    }
                }
                None => {
                    if !matches!(value, Json::Null) {
                        found.image_not_name = true;
                    }
                }
            }
        }
    }
    found
}

commands! {
    /// **Check the rendering intents** a document names.
    ///
    /// Every rendering intent — a graphics state's `/RI`, an image's
    /// `/Intent`, a content stream's `ri` operator and an inline image's
    /// `/Intent` — is checked against the four of ISO 32000-1 Table 70.
    ///
    /// The command is a **report**: it changes nothing, and it names the
    /// intents it did not recognise.
    pdf.preflight.intents {
        area: "pdf",
        layer: "pdf",
        icon: "check",
        params: {
        },
        run: {
            let found = check(session);
            let valid = found.content.is_empty()
                && found.image.is_empty()
                && found.gstate.is_empty()
                && !found.content_not_name
                && !found.image_not_name
                && !found.gstate_not_name;
            let count = found.content.len() + found.image.len() + found.gstate.len();
            let message = if valid {
                "the rendering intents are the four the specification names".to_string()
            } else {
                format!("{} rendering intent finding(s)", count)
            };
            Ok(Outcome::new(message).with_data(json!({
                "valid": valid,
                "intents": {
                    "content": found.content.iter().collect::<Vec<_>>(),
                    "content_not_name": found.content_not_name,
                    "image": found.image.iter().collect::<Vec<_>>(),
                    "image_not_name": found.image_not_name,
                    "gstate": found.gstate.iter().collect::<Vec<_>>(),
                    "gstate_not_name": found.gstate_not_name,
                },
                "complete": found.complete,
            })))
        }
    }
}
