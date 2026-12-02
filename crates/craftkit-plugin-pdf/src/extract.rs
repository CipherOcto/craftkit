//! The **pages of a document** can be extracted into files of their own,
//! and each file holds the page it was made from.
//!
//! A file that holds a page is a file of its own: its own catalog, its
//! own tree of pages, and the objects the page needs — its content, its
//! resources, its annotations and what they draw with.
//!
//! # The rules
//!
//! - **A file holds one page.** The extracted file is a new file: its
//!   own catalog, its own tree of pages with the page under it, and the
//!   objects the page reaches.
//! - **The page keeps what it had.** Its own dictionary, its content,
//!   its resources and its annotations are written as they are, and the
//!   values it **inherited** from a node of the tree above it are
//!   written on the page, because that node is not in the file any
//!   more.
//! - **A range past the end of the document is refused.** The pages
//!   are the pages the tree of pages holds, and a number that is not
//!   one of them is an error and not a clamped number.
//! - **The name of a file is derived**: the number the page had in the
//!   document it came from.
//!
//! # What the port found
//!
//! - **The upstream extracts the pages by rendering them**, and the
//!   file it writes is a picture of the page. Here the file is a PDF
//!   that **holds the page**: the objects of the page are written, and
//!   a reader sees the same page.
//! - **The upstream writes the page as it was**, with the tree of pages
//!   around it. Here the extracted file is a **new** file with a tree
//!   of pages of its own, holding the one page.

use std::collections::{HashMap, HashSet};

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Number, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.pages.extract";

/// The **references** a value holds: the object numbers it names.
///
/// The tree's own rule: a reference is a pair of numbers, and it may
/// be written inside a dictionary or inside a list of them.
fn references_in(value: &Json, out: &mut Vec<u64>) {
    match value {
        Json::Object(map) => {
            if let Some(Json::Array(pair)) = map.get("ref") {
                if let Some(number) = pair.first().and_then(|number| number.as_f64())
                    && number.is_finite()
                    && number >= 0.0
                    && number.fract() == 0.0
                {
                    out.push(number as u64);
                }
                return;
            }
            for (_name, value) in map {
                references_in(value, out);
            }
        }
        Json::Array(list) => {
            for value in list {
                references_in(value, out);
            }
        }
        _ => {}
    }
}

/// The **objects** the pages of a file reach, by their number.
///
/// The tree's own rule: an object is needed when something names it,
/// and a `Parent` is not a need — the page of a file is under the tree
/// of the file, and not under what it was under before.
///
/// The seeds are the **entries as they are written**, and not the
/// entries the document holds: the tree of the file holds one page,
/// and the page under it is the only one that is there.
fn reachable(
    document: &Document,
    by_number: &HashMap<u64, u64>,
    seeds: &[(u64, Vec<(String, Json)>)],
) -> Vec<u64> {
    let mut seen: HashSet<u64> = HashSet::new();
    let mut queue: Vec<u64> = seeds.iter().map(|(number, _)| *number).collect();
    let mut out: Vec<u64> = Vec::new();
    while let Some(number) = queue.pop() {
        if !seen.insert(number) {
            continue;
        }
        out.push(number);
        let Some(id) = by_number.get(&number) else { continue };
        let Some(node) = document.node(*id) else { continue };
        let entries = match seeds.iter().find(|(held, _)| *held == number) {
            Some((_, entries)) => entries.clone(),
            None => crate::entries_of(&node.data),
        };
        for (key, value) in entries {
            if key == "Parent" {
                continue;
            }
            let mut found: Vec<u64> = Vec::new();
            references_in(&value, &mut found);
            queue.extend(found);
        }
    }
    out.sort_unstable();
    out
}

/// The **nodes** of the document, by the number of their object.
fn by_number(document: &Document) -> HashMap<u64, u64> {
    let mut out: HashMap<u64, u64> = HashMap::new();
    for node in document.walk() {
        if let Some(number) = crate::the_number_of(node) {
            out.entry(number).or_insert(node.id);
        }
    }
    out
}

/// The **object** of the document, as the writer writes it.
fn object_of(node: &craftkit_sdk::Node) -> Result<crate::writer::Object, EngineError> {
    let number = crate::the_number_of(node).ok_or_else(|| EngineError::Failed {
        id: COMMAND.to_string(),
        message: "an object of the document has no object number".to_string(),
    })?;
    // The **bytes** of a stream are in the file they came from.
    let stream = match &node.stream {
        Some(path) => {
            let limits = crate::filters::Limits::default();
            let bytes =
                craftkit_sdk::files::read_bounded(std::path::Path::new(path), limits.max_input as u64)
                    .map_err(|message| EngineError::Failed {
                        id: COMMAND.to_string(),
                        message: format!("the stream's bytes cannot be read: {message}"),
                    })?;
            Some(bytes)
        }
        None => None,
    };
    Ok(crate::writer::Object { number, entries: crate::entries_of(&node.data), stream })
}

/// The **file** that holds one page of the document.
///
/// The file is a new file: its own catalog, its own tree of pages with
/// the page under it, and the objects the page reaches.
fn file_of(document: &Document, page: u64) -> Result<Vec<u8>, EngineError> {
    let Some(tree) = crate::pageorder::the_tree(document) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the document has no tree of pages, and there is nothing to extract".to_string(),
        });
    };
    let Some(catalog) = crate::preflight::the_catalog(document) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the document has no catalog to be the root of the file".to_string(),
        });
    };
    let Some(page_node) = document.node(page) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("there is no node `{page}` in the document"),
        });
    };
    let Some(root_node) = document.node(tree.root) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the tree of pages has no root".to_string(),
        });
    };
    let Some(page_number) = crate::the_number_of(page_node) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the page has no object number".to_string(),
        });
    };
    let Some(root_number) = crate::the_number_of(root_node) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the root of the tree of pages has no object number".to_string(),
        });
    };
    let Some(catalog_number) = crate::the_number_of(catalog) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the catalog has no object number".to_string(),
        });
    };
    let numbers = by_number(document);

    // The **page**: its own dictionary, the values it inherited from a
    // node of the tree above it, and the root of the file above it.
    let mut entries = crate::entries_of(&page_node.data);
    for (key, value) in crate::pageorder::inherited_from_above(document, page, tree.root) {
        if !entries.iter().any(|(name, _)| name == &key) {
            entries.push((key, value));
        }
    }
    match entries.iter_mut().find(|(name, _)| name == "Parent") {
        Some(entry) => entry.1 = crate::pageorder::a_reference(root_number),
        None => entries.push(("Parent".to_string(), crate::pageorder::a_reference(root_number))),
    }

    // The **root** of the file's tree of pages: it holds the one page.
    let mut root_entries: Vec<(String, Json)> = crate::entries_of(&root_node.data)
        .into_iter()
        .filter(|(key, _)| key != "Kids" && key != "Count")
        .collect();
    root_entries.push(("Kids".to_string(), json!([crate::pageorder::a_reference(page_number)])));
    root_entries.push(("Count".to_string(), json!(1)));

    // The **catalog** of the file: its own, and it names the tree.
    let catalog_entries = vec![
        ("Type".to_string(), Json::String("Catalog".to_string())),
        ("Pages".to_string(), crate::pageorder::a_reference(root_number)),
    ];

    // The **objects** the page reaches.
    let mut objects: Vec<crate::writer::Object> = Vec::new();
    let seeds = vec![(page_number, entries.clone()), (root_number, root_entries.clone())];
    for number in reachable(document, &numbers, &seeds) {
        if number == page_number || number == root_number || number == catalog_number {
            continue;
        }
        let Some(id) = numbers.get(&number) else { continue };
        let Some(node) = document.node(*id) else { continue };
        objects.push(object_of(node)?);
    }
    objects.push(crate::writer::Object { number: page_number, entries, stream: None });
    objects.push(crate::writer::Object { number: root_number, entries: root_entries, stream: None });
    objects.push(crate::writer::Object { number: catalog_number, entries: catalog_entries, stream: None });

    let trailer =
        crate::writer::Trailer { root: catalog_number, info: None, encrypt: None, identifier: None };
    crate::writer::write(&objects, &[], &trailer).map_err(|error| EngineError::Failed {
        id: COMMAND.to_string(),
        message: format!("the file cannot be written: {error:?}"),
    })
}

commands! {
    /// **Extract** the pages of a document into files of their own.
    ///
    /// Each file holds the page it was made from: its content, its
    /// resources and its annotations, in a file of its own.
    ///
    /// The **range** is the first page and the last page of the pages
    /// that are extracted. Every page of the document is extracted
    /// when the range is not given, and a page number that is not a
    /// page of the document is refused.
    ///
    /// The **directory** is where the files are written. The name of
    /// each file is derived: the number the page had in the document
    /// it came from.
    pdf.pages.extract {
        area: "pdf",
        layer: "pdf",
        icon: "file",
        params: {
            /// The directory the files are written into.
            directory: Text,
            /// The first page of the range that is extracted.
            from: Option<Number>,
            /// The last page of the range that is extracted.
            to: Option<Number>,
        },
        run: {
            let id = COMMAND.to_string();
            let directory = self.directory.0.trim().to_string();
            if directory.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "the directory is empty, and there is nowhere to write to".to_string(),
                });
            }
            std::fs::create_dir_all(&directory).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the directory cannot be made: {error}"),
            })?;
            // The **pages**: the pages of the document, in their order.
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and there is nothing to extract"
                        .to_string(),
                });
            };
            if tree.truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            // The **range**: the pages that are extracted.
            let pages: Vec<u64> = match (self.from, self.to) {
                (None, None) => tree.pages.clone(),
                (Some(_), None) | (None, Some(_)) => {
                    return Err(EngineError::Failed {
                        id,
                        message: "a range is a first page and a last page, and one of them is missing"
                            .to_string(),
                    });
                }
                (Some(from), Some(to)) => {
                    let number = |value: f64| -> Option<u64> {
                        if !value.is_finite() || value.fract() != 0.0 || value < 1.0 {
                            return None;
                        }
                        Some(value as u64)
                    };
                    let Some(first) = number(from.0) else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the first page of the range is not a page of the document"
                                .to_string(),
                        });
                    };
                    let Some(last) = number(to.0) else {
                        return Err(EngineError::Failed {
                            id,
                            message: "the last page of the range is not a page of the document"
                                .to_string(),
                        });
                    };
                    if first > last {
                        return Err(EngineError::Failed {
                            id,
                            message: "the range runs backwards".to_string(),
                        });
                    }
                    if last as usize > tree.pages.len() {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "the document holds {} page(s), and the range asks for {last}",
                                tree.pages.len()
                            ),
                        });
                    }
                    tree.pages[(first - 1) as usize..last as usize].to_vec()
                }
            };
            let mut files: Vec<Json> = Vec::new();
            for page in &pages {
                let number = crate::pageorder::the_number_of_the_page(session.document(), *page)
                    .unwrap_or(0);
                let bytes = file_of(session.document(), *page)?;
                let name = format!("page_{number}.pdf");
                let path = std::path::Path::new(&directory).join(&name);
                std::fs::write(&path, &bytes).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file cannot be written: {error}"),
                })?;
                files.push(json!({
                    "page": number,
                    "file": path.to_string_lossy(),
                    "bytes": bytes.len(),
                }));
            }
            Ok(Outcome::new(format!("extracted {} page(s)", files.len())).with_data(json!({
                "directory": directory,
                "files": files,
            })))
        }
    }
}
