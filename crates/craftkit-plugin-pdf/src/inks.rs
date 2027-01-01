//! The **inks** a document names: every colorant of a `Separation` or
//! `DeviceN` colour space, and the pages that draw from it.
//!
//! A PDF file names a spot ink and a set of spot inks in two colour
//! spaces: `[/Separation /name /alternate tint]` names one ink, and
//! `[/DeviceN [/name …] /alternate tint attributes]` names a list of
//! them. The alternate space says how the ink is shown where there is
//! no plate of its own.
//!
//! # The rules
//!
//! - **The inks are the ones the document names.** The arrays are read
//!   everywhere they appear in the document, at a depth that is bounded.
//!   `All` and `None` are not inks.
//! - **A process ink is named as one.** `Cyan`, `Magenta`, `Yellow` and
//!   `Black` print on the process plates; they are listed first, in
//!   plate order, and the spot inks after them by name.
//! - **The alternates are the spaces the ink is defined with.** An ink
//!   named in two colour spaces with two different alternates says so.
//! - **The pages are the pages whose resources name it.** A page's
//!   resources, the forms, patterns and appearances they hold, and its
//!   annotations' appearances are followed within a bound; a reference
//!   that leads to another page is not followed.
//! - **The command is a report and changes nothing.** The document's
//!   revision is the same after it as before it.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, Outcome};

/// The **process colorants**, in plate order.
const PROCESS: [&str; 4] = ["Cyan", "Magenta", "Yellow", "Black"];

/// One ink the document names.
struct Ink {
    /// The colorant name.
    name: String,
    /// Whether it is a process colorant.
    process: bool,
    /// The alternate spaces it is defined with, in order.
    alternates: BTreeSet<String>,
    /// The object numbers of the pages whose resources name it.
    pages: BTreeSet<u64>,
}

/// The ink names an array names, and the alternate space of each.
///
/// The array is a colour space when its first element is `Separation` or
/// `DeviceN`; anything else names no ink.
fn inks_in_array(array: &[Json]) -> Vec<(String, Option<String>)> {
    let Some(kind) = array.first().and_then(|value| value.as_str()) else { return Vec::new() };
    let alternate = |value: Option<&Json>| -> Option<String> {
        match value? {
            Json::String(name) => Some(name.clone()),
            Json::Array(list) => list.first().and_then(|first| first.as_str()).map(String::from),
            _ => None,
        }
    };
    match kind {
        "Separation" => {
            let Some(name) = array.get(1).and_then(|value| value.as_str()) else { return Vec::new() };
            if name == "All" || name == "None" {
                return Vec::new();
            }
            vec![(name.to_string(), alternate(array.get(2)))]
        }
        "DeviceN" => {
            let Some(names) = array.get(1).and_then(|value| value.as_array()) else { return Vec::new() };
            let alternate = alternate(array.get(2));
            names
                .iter()
                .filter_map(|value| value.as_str())
                .filter(|name| *name != "All" && *name != "None")
                .map(|name| (name.to_string(), alternate.clone()))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Walk every **value** of a JSON tree, and give each colour space the
/// callback finds to it.
fn walk_value<F: FnMut(&str, Option<&str>)>(value: &Json, depth: usize, found: &mut F) -> bool {
    if depth > crate::MAX_ANCESTORS {
        return false;
    }
    let mut complete = true;
    match value {
        Json::Array(list) => {
            for (name, alternate) in inks_in_array(list) {
                found(&name, alternate.as_deref());
            }
            for item in list {
                complete &= walk_value(item, depth + 1, found);
            }
        }
        Json::Object(map) => {
            for item in map.values() {
                complete &= walk_value(item, depth + 1, found);
            }
        }
        _ => {}
    }
    complete
}

/// Every ink the document names, wherever its colour spaces are.
fn inks_of_document(document: &Document) -> (BTreeMap<String, Ink>, bool) {
    let mut found: BTreeMap<String, Ink> = BTreeMap::new();
    let mut complete = true;
    for node in document.walk() {
        if node.kind != "pdf.object" && node.kind != "pdf.stream" {
            continue;
        }
        let mut note = |name: &str, alternate: Option<&str>| {
            let ink = found.entry(name.to_string()).or_insert_with(|| Ink {
                name: name.to_string(),
                process: PROCESS.contains(&name),
                alternates: BTreeSet::new(),
                pages: BTreeSet::new(),
            });
            if let Some(alternate) = alternate {
                ink.alternates.insert(alternate.to_string());
            }
        };
        complete &= walk_value(&node.data, 0, &mut note);
    }
    (found, complete)
}

/// The **pages** whose resources name an ink: each page's object number
/// and the inks it names.
fn page_inks(document: &Document) -> (BTreeMap<String, BTreeSet<u64>>, bool) {
    let (pages, truncated) = crate::pageorder::pages_in_order(document);
    let mut complete = !truncated;
    let page_ids: HashSet<u64> = pages.iter().copied().collect();
    let mut by_ink: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    let number_of = |id: u64| -> Option<u64> { document.node(id).and_then(crate::the_number_of) };
    for page in &pages {
        let Some(page_number) = number_of(*page) else { continue };
        let mut found: Vec<String> = Vec::new();
        let mut seen: HashSet<u64> = HashSet::new();
        // The page's **resources** and its annotations' appearances.
        let entries = document.node(*page).map(|node| crate::entries_of(&node.data)).unwrap_or_default();
        let resources = crate::pageorder::the_value_of_the_page(document, *page, "Resources");
        let annots = entries.iter().find(|(key, _)| key == "Annots").map(|(_, value)| value.clone());
        for start in resources.into_iter().chain(annots) {
            if !follow(document, &start, 0, &page_ids, &mut seen, &mut found) {
                complete = false;
            }
        }
        for name in found {
            by_ink.entry(name).or_default().insert(page_number);
        }
    }
    (by_ink, complete)
}

/// Follow a page's **resources** and everything they refer to, within a
/// bound; a reference to a page is not followed, and a node is looked at
/// once.
fn follow(
    document: &Document,
    value: &Json,
    depth: usize,
    pages: &HashSet<u64>,
    seen: &mut HashSet<u64>,
    out: &mut Vec<String>,
) -> bool {
    if depth > crate::MAX_ANCESTORS {
        return false;
    }
    let mut complete = true;
    match value {
        Json::Array(list) => {
            for (name, _) in inks_in_array(list) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
            for item in list {
                complete &= follow(document, item, depth + 1, pages, seen, out);
            }
        }
        Json::Object(map) => {
            // A **reference**: follow the node it names, unless that node
            // is a page or has been seen already.
            if let Some(number) = crate::number_of(value) {
                let Some(node) = document.walk().find(|node| crate::the_number_of(node) == Some(number))
                else {
                    return true;
                };
                if pages.contains(&node.id) || !seen.insert(node.id) {
                    return true;
                }
                return follow(document, &node.data, depth + 1, pages, seen, out);
            }
            for item in map.values() {
                complete &= follow(document, item, depth + 1, pages, seen, out);
            }
        }
        _ => {}
    }
    complete
}

commands! {
    /// **List the inks** a document names: every separation and `DeviceN`
    /// colorant, whether it is a process ink, the alternate spaces it is
    /// defined with, and the pages that draw from it.
    ///
    /// The command is a **report**: it changes nothing.
    pdf.preflight.inks {
        area: "pdf",
        layer: "pdf",
        icon: "list",
        params: {
        },
        run: {
            let (mut inks, complete_document) = inks_of_document(session.document());
            let (by_page, complete_pages) = page_inks(session.document());
            for (name, pages) in by_page {
                if let Some(ink) = inks.get_mut(&name) {
                    ink.pages.extend(pages);
                }
            }
            let mut list: Vec<&Ink> = inks.values().collect();
            list.sort_by_key(|ink| {
                let plate = PROCESS.iter().position(|name| *name == ink.name);
                (!ink.process, plate.unwrap_or(usize::MAX), ink.name.clone())
            });
            let listed: Vec<Json> = list
                .iter()
                .map(|ink| {
                    json!({
                        "name": ink.name,
                        "process": ink.process,
                        "alternates": ink.alternates.iter().collect::<Vec<_>>(),
                        "pages": ink.pages.iter().collect::<Vec<_>>(),
                    })
                })
                .collect();
            let count = listed.len();
            let complete = complete_document && complete_pages;
            Ok(Outcome::new(format!("the document names {count} ink(s)")).with_data(json!({
                "inks": listed,
                "count": count,
                "complete": complete,
            })))
        }
    }
}
