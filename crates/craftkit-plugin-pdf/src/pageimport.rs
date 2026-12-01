//! The **pages of another document**: they can be put into this one, and
//! they are pages of this one afterwards.
//!
//! A page of another file is not a page of this document until it has
//! been **copied into** it: every object the page needs is copied, with
//! an **object number** of its own, and the bytes of the streams are
//! copied with them.
//!
//! # The rules
//!
//! - **The imported pages are pages of this document.** They are in the
//!   **tree of pages**, they have object numbers of their own, and the
//!   objects they name are objects of this document.
//! - **The pages of the other file are named by their number**, counted
//!   from one, and every page of it is imported when none is named.
//! - **The imported pages land where they were asked for**, and the
//!   tree of pages is written **flat** afterwards, as a move writes it.
//! - **The copy is bounded.** A file that is deeper or bigger than the
//!   bound is refused by name, and nothing is copied.
//!
//! # What the port found
//!
//! - **The upstream copies the widgets and the fields with the pages**,
//!   and it renames the fields it copies so that the two sets of them
//!   do not share a name. Here the widgets come with the page, but the
//!   form of this document does not know them: a widget of another form
//!   is a widget of this document's pages and not of its form, and the
//!   answer says how many there were.

use std::collections::HashMap;

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Number, Outcome, Session, Text};

use crate::loader::Loaded;

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.pages.import";

/// How deep the tree of pages of the other file may be walked.
const MAX_DEPTH: usize = 64;

/// The most objects one import may copy.
const MAX_OBJECTS: usize = 20_000;

/// The most bytes one file may hold.
const MAX_FILE: u64 = 1 << 28;

/// The **entries** of an object, with one **entry** taken away.
fn without(entries: &[(String, Json)], key: &str) -> Vec<(String, Json)> {
    entries.iter().filter(|(name, _)| name != key).cloned().collect()
}

/// The **object number** a value names.
fn number_in(value: &Json) -> Option<u64> {
    crate::number_of(value)
}

/// The **pages** of the other file, in the order of its tree of pages.
///
/// The answer says whether the walk was **cut**: a tree deeper than the
/// reader reads has pages in it that are not in the answer.
fn pages_of_the_file(source: &HashMap<u64, Loaded>, root: u64) -> (Vec<u64>, bool) {
    let mut seen: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut pages: Vec<u64> = Vec::new();
    let mut truncated = false;
    walk_the_file(source, root, 0, &mut seen, &mut pages, &mut truncated);
    (pages, truncated)
}

/// The walk of the tree of pages of the other file.
fn walk_the_file(
    source: &HashMap<u64, Loaded>,
    node: u64,
    depth: usize,
    seen: &mut std::collections::HashSet<u64>,
    pages: &mut Vec<u64>,
    truncated: &mut bool,
) {
    if depth >= MAX_DEPTH || pages.len() >= MAX_OBJECTS {
        *truncated = true;
        return;
    }
    if !seen.insert(node) {
        return;
    }
    let Some(object) = source.get(&node) else { return };
    let is_page = object.entries.iter().any(|(key, value)| key == "Type" && value.as_str() == Some("Page"));
    if is_page {
        pages.push(node);
        return;
    }
    let kids: Vec<u64> = object
        .entries
        .iter()
        .find(|(key, _)| key == "Kids")
        .and_then(|(_, value)| value.as_array())
        .map(|list| list.iter().filter_map(number_in).collect())
        .unwrap_or_default();
    for kid in kids {
        walk_the_file(source, kid, depth + 1, seen, pages, truncated);
    }
}

/// The **copy** of the objects of the other file.
struct Copier<'a> {
    /// The objects of the other file, by their number.
    source: &'a HashMap<u64, Loaded>,
    /// The number of the other file's object → the number it has here.
    map: HashMap<u64, u64>,
    /// The session the copy is made in.
    session: &'a mut Session,
    /// The directory the copied bytes go into.
    into: String,
    /// How many objects were copied.
    copied: usize,
    /// How many streams were copied.
    streams: usize,
}

impl<'a> Copier<'a> {
    /// The copy of one object of the other file.
    fn copy(&mut self, number: u64, drop_parent: bool) -> Result<u64, EngineError> {
        if let Some(copied) = self.map.get(&number) {
            return Ok(*copied);
        }
        if self.copied >= MAX_OBJECTS {
            return Err(EngineError::Failed {
                id: COMMAND.to_string(),
                message: format!("the file has more than {MAX_OBJECTS} objects to copy"),
            });
        }
        let Some(object) = self.source.get(&number) else {
            return Err(EngineError::Failed {
                id: COMMAND.to_string(),
                message: format!("the file names the object `{number}`, and it is not in it"),
            });
        };
        let new = crate::free::the_next_number(self.session.document(), 0);
        // The **map** is written before the copy is made: an object that
        // refers to itself is copied once.
        self.map.insert(number, new);
        self.copied += 1;
        let entries = if drop_parent { without(&object.entries, "Parent") } else { object.entries.clone() };
        // The **node** is made before its entries are written: the
        // objects the entries name are copied after it, and each of
        // them takes a number of its own.
        let has_stream = object.stream.is_some();
        let name = if has_stream { format!("stream {new}") } else { format!("object {new}") };
        let kind = if has_stream { "pdf.stream" } else { "pdf.object" };
        let data = json!({ "object": new, "generation": 0, "entries": [] });
        let id = self.session.document_mut()?.add_node_with(name, kind, None, data);
        let mut copied_entries: Vec<(String, Json)> = Vec::with_capacity(entries.len());
        for (key, value) in &entries {
            copied_entries.push((key.clone(), self.rewrite(value)?));
        }
        let data = json!({
            "object": new,
            "generation": 0,
            "entries": crate::pairs_of(&copied_entries),
        });
        if let Some(node) = self.session.document_mut()?.node_mut(id) {
            node.data = data;
        }
        if let Some(bytes) = &object.stream {
            // The **bytes** are copied too: the stream of this document
            // holds the bytes of this document.
            let path = format!("{}/{new}.bin", self.into.trim_end_matches('/'));
            std::fs::write(&path, bytes).map_err(|error| EngineError::Failed {
                id: COMMAND.to_string(),
                message: format!("the bytes of the copy cannot be written to `{path}`: {error}"),
            })?;
            if let Some(node) = self.session.document_mut()?.node_mut(id) {
                node.stream = Some(path);
            }
            self.streams += 1;
        }
        Ok(new)
    }

    /// The **value** of the other file, with its references pointing at
    /// the copies here.
    fn rewrite(&mut self, value: &Json) -> Result<Json, EngineError> {
        match value {
            Json::Array(list) => {
                let mut out: Vec<Json> = Vec::with_capacity(list.len());
                for item in list {
                    out.push(self.rewrite(item)?);
                }
                Ok(Json::Array(out))
            }
            Json::Object(map) => {
                if let Some(number) = number_in(value) {
                    let copied = self.copy(number, false)?;
                    return Ok(json!({ "ref": [copied, 0] }));
                }
                let mut out = map.clone();
                for (key, item) in map.iter() {
                    out.insert(key.clone(), self.rewrite(item)?);
                }
                Ok(Json::Object(out))
            }
            _ => Ok(value.clone()),
        }
    }
}

commands! {
    /// **Import** the pages of another PDF file into this document.
    ///
    /// The imported pages are **pages of this document**: every object
    /// they need is copied into it, with an object number of its own,
    /// and the bytes of the streams are copied with them.
    ///
    /// The pages of the other file are named by their **number**,
    /// counted from one, and every page of it is imported when none is
    /// named.
    ///
    /// The imported pages land at the **number** they are given, and the
    /// tree of pages is written flat afterwards, as a move writes it.
    pdf.pages.import {
        area: "pdf",
        layer: "pdf",
        icon: "copy",
        mutates,
        undoable,
        params: {
            /// The file the pages are taken from.
            path: Text,
            /// The directory the imported bytes go into.
            into: Text,
            /// The pages of the file, counted from one. Every page of
            /// it when none is named.
            pages: Option<Json>,
            /// The number the first imported page takes, counted from
            /// one. The end of the document when it is not given.
            at: Option<Number>,
        },
        run: {
            let id = COMMAND.to_string();
            let path = self.path.0.clone();
            let into = self.into.0.clone();
            if path.trim().is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "the file the pages come from has a path".to_string(),
                });
            }
            if into.trim().is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "the imported bytes have somewhere to go".to_string(),
                });
            }
            std::fs::create_dir_all(&into).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the imported bytes have nowhere to go: {error}"),
            })?;
            let bytes = craftkit_sdk::files::read_bounded(std::path::Path::new(&path), MAX_FILE)
                .map_err(|message| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file cannot be read: {message}"),
                })?;
            let file = crate::loader::load(&bytes).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the file cannot be loaded: {error:?}"),
            })?;
            let source: HashMap<u64, Loaded> =
                file.objects.into_iter().map(|object| (object.number, object)).collect();
            // The **catalog** of the other file, and the tree of pages
            // it names.
            let catalog_number = file
                .trailer
                .iter()
                .find(|(key, _)| key == "Root")
                .and_then(|(_, value)| number_in(value));
            let Some(catalog_number) = catalog_number else {
                return Err(EngineError::Failed {
                    id,
                    message: "the file has no catalog, and it has no pages to take".to_string(),
                });
            };
            let Some(catalog) = source.get(&catalog_number) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the file names a catalog that is not in it".to_string(),
                });
            };
            let root_number = catalog
                .entries
                .iter()
                .find(|(key, _)| key == "Pages")
                .and_then(|(_, value)| number_in(value));
            let Some(root_number) = root_number else {
                return Err(EngineError::Failed {
                    id,
                    message: "the file has no tree of pages, and it has no pages to take".to_string(),
                });
            };
            let (pages, truncated) = pages_of_the_file(&source, root_number);
            if truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages of the file is deeper than the reader reads".to_string(),
                });
            }
            if pages.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "the file has no pages to take".to_string(),
                });
            }
            // The **pages that are asked for**: their numbers in the
            // other file, counted from one.
            let asked: Vec<usize> = match &self.pages {
                Some(Json::Array(list)) => {
                    let mut asked: Vec<usize> = Vec::with_capacity(list.len());
                    for value in list {
                        let Some(number) = value.as_f64() else {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "the pages of the file are their numbers".to_string(),
                            });
                        };
                        if !number.is_finite() || number.fract() != 0.0 || number < 1.0 {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "the pages of the file are counted from one".to_string(),
                            });
                        }
                        asked.push(number as usize - 1);
                    }
                    asked
                }
                Some(_) => {
                    return Err(EngineError::Failed {
                        id,
                        message: "the pages of the file are a list of numbers".to_string(),
                    });
                }
                None => (0..pages.len()).collect(),
            };
            for at in &asked {
                if *at >= pages.len() {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the file has no page {}: it has {} page(s)",
                            at + 1,
                            pages.len()
                        ),
                    });
                }
            }
            // The **place**: the number the first imported page takes.
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and the order of them is not written"
                        .to_string(),
                });
            };
            if tree.truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            let at = match self.at.map(|value| value.0) {
                Some(at) => {
                    if !at.is_finite() || at.fract() != 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "the number a page takes is a whole number".to_string(),
                        });
                    }
                    let at = at as usize;
                    if at == 0 || at > tree.pages.len() + 1 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the imported pages cannot land at {at}: the document has {} page(s)",
                                tree.pages.len()
                            ),
                        });
                    }
                    at
                }
                None => tree.pages.len() + 1,
            };
            // The **copy**: the pages of the other file, copied into this
            // document.
            let mut copier = Copier {
                source: &source,
                map: HashMap::new(),
                session,
                into: into.clone(),
                copied: 0,
                streams: 0,
            };
            let mut imported: Vec<u64> = Vec::with_capacity(asked.len());
            for at in &asked {
                let number = copier.copy(pages[*at], true)?;
                imported.push(number);
            }
            let copied = copier.copied;
            let streams = copier.streams;
            let session = copier.session;
            // The **pages**: the copies are pages of this document, and
            // they are in its tree of pages.
            let mut order = tree.pages.clone();
            let mut place = at;
            for number in &imported {
                // The **node** of the copy: the object number is the
                // one the copy has here.
                let node = session
                    .document()
                    .walk()
                    .find(|node| crate::the_number_of(node) == Some(*number))
                    .map(|node| node.id);
                let Some(node) = node else { continue };
                order.insert(place - 1, node);
                place += 1;
            }
            crate::pageorder::write_the_pages_flat(session, tree.root, &tree.trees, &order)?;
            let nodes: Vec<Json> = imported
                .iter()
                .filter_map(|number| {
                    session
                        .document()
                        .walk()
                        .find(|node| crate::the_number_of(node) == Some(*number))
                        .map(|node| json!({ "page": node.id, "object": number }))
                })
                .collect();
            Ok(Outcome::changed(format!("{} page(s) imported", imported.len())).with_data(json!({
                "from": path,
                "into": into,
                "at": at,
                "pages": imported.len(),
                "objects": copied,
                "streams": streams,
                "imported": nodes,
            })))

        }
    }
}
