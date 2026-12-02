//! The **order of the pages** of a document, and moving a page in it.
//!
//! A file holds its pages in a **tree of pages**: the catalog names the
//! root of it, and every node of the tree names the pages below it, in
//! its `/Kids`. The order the pages are in — the order a reader sees
//! them in — is the order of those lists.
//!
//! # The rules
//!
//! - **The order of the pages is the order of the tree.** The pages are
//!   the pages the tree holds, in the order its `/Kids` lists give.
//! - **The tree is written flat.** A move writes the pages under one
//!   root, in the new order: the tree of pages is one list, and a page
//!   that was under a node of the tree keeps what it inherited from
//!   that node — the value is written on the page, because the node
//!   that held it is no longer above it.
//! - **A page cannot land outside the pages.** The place a page lands
//!   at is a number in the pages, and a number that is not one of them
//!   is refused.
//!
//! # What the port found
//!
//! - **The upstream flattens the tree as well**, and copies the
//!   attributes a page inherited onto the page before the tree goes —
//!   and takes them off the root, because a root that still holds them
//!   is misleading. Here the **root keeps** its own attributes: a page
//!   under it still inherits them, and the value is not written twice.
//! - **The upstream moves several pages at once** and keeps their order
//!   among themselves, and the place they land at is the place the
//!   first of them starts at. Here one page moves, and it lands **at**
//!   the number it takes afterwards; the rule of the tree is that a
//!   command does one thing.

use std::collections::HashSet;

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Number, Outcome, Session};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.pages.move";

/// How deep the tree of pages may be walked.
const MAX_DEPTH: usize = 64;

/// The most pages a tree may hold.
const MAX_PAGES: usize = 1_000_000;

/// The **root of the tree of pages**: the object the catalog names in
/// its `Pages`.
///
/// A document with no catalog, or a catalog that names no tree of
/// pages, has no root — and its pages are in the order the document
/// holds them.
pub(crate) fn tree_root(document: &Document) -> Option<u64> {
    let catalog = crate::preflight::the_catalog(document)?;
    let entries = crate::entries_of(&catalog.data);
    let pages = entries.iter().find(|(key, _)| key == "Pages").map(|(_, value)| value)?;
    let number = crate::number_of(pages)?;
    document.walk().find(|node| crate::the_number_of(node) == Some(number)).map(|node| node.id)
}

/// The **pages** of a document that has no tree of pages: the pages the
/// document holds, in the order it holds them.
pub(crate) fn pages_in_hold_order(document: &Document) -> Vec<u64> {
    document.walk().filter(|node| is_a_page(node)).map(|node| node.id).collect()
}

/// The **tree of pages** of a document.
///
/// The tree is one rule: the **root** the catalog names, the **pages**
/// in the order its `/Kids` lists give, and the **nodes below the
/// root** — the trees that were in it.
pub(crate) struct Tree {
    /// The root of the tree of pages.
    pub root: u64,
    /// The pages of the tree, in order.
    pub pages: Vec<u64>,
    /// The nodes of the tree that are not pages.
    pub trees: Vec<u64>,
    /// Whether the walk of the tree was **cut**: a tree deeper than
    /// the reader reads has pages in it that are not in the answer.
    pub truncated: bool,
}

/// The **tree of pages** of a document.
///
/// A document with no catalog, or a catalog that names no tree of
/// pages, has no tree — and its pages are in the order the document
/// holds them.
pub(crate) fn the_tree(document: &Document) -> Option<Tree> {
    let root = tree_root(document)?;
    let mut walk = Walk::new(document, root);
    let pages = walk.pages();
    Some(Tree { root, pages, trees: walk.trees.clone(), truncated: walk.truncated })
}

/// The **pages** of a document, in the order they are in.
///
/// The order is the order of the tree of pages, and the answer says
/// whether the walk of the tree was **cut**: a tree deeper than the
/// reader reads has pages in it that are not in the answer.
pub(crate) fn pages_in_order(document: &Document) -> (Vec<u64>, bool) {
    match the_tree(document) {
        Some(tree) => (tree.pages, tree.truncated),
        None => (pages_in_hold_order(document), false),
    }
}

/// The **value** a page has for a key: the page's own, or the one it
/// **inherits** from the nearest ancestor that has it.
///
/// The root is an ancestor like any other, and the value it holds is
/// the value the page has.
pub(crate) fn the_value_of_the_page(document: &Document, page: u64, key: &str) -> Option<Json> {
    let own = document.node(page).and_then(|node| {
        crate::entries_of(&node.data).into_iter().find(|(name, _)| name == key).map(|(_, value)| value)
    });
    if own.is_some() {
        return own;
    }
    for ancestor in ancestors(document, page) {
        let Some(node) = document.node(ancestor) else { break };
        let found =
            crate::entries_of(&node.data).into_iter().find(|(name, _)| name == key).map(|(_, value)| value);
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The **number** a page has in the document: the place it is in,
/// counted from one.
///
/// The number is **derived** from the order of the tree of pages, and
/// it is not written down. A page that is not in the tree has no
/// number.
pub(crate) fn the_number_of_the_page(document: &Document, page: u64) -> Option<u64> {
    let (pages, truncated) = pages_in_order(document);
    if truncated {
        return None;
    }
    pages.iter().position(|held| *held == page).map(|at| at as u64 + 1)
}

/// The walk of a **tree of pages**.
struct Walk<'a> {
    /// The document the tree is in.
    document: &'a Document,
    /// The root the walk starts at.
    first_root: u64,
    /// The nodes the walk has been in, so that a broken tree that
    /// holds itself does not walk for ever.
    seen: HashSet<u64>,
    /// The pages the walk has found.
    pages: Vec<u64>,
    /// The nodes of the tree that are not pages: the trees below the
    /// root.
    trees: Vec<u64>,
    /// Whether the walk was cut.
    truncated: bool,
}

impl<'a> Walk<'a> {
    /// The walk of a tree, from its root.
    fn new(document: &'a Document, root: u64) -> Self {
        Walk {
            document,
            first_root: root,
            seen: HashSet::new(),
            pages: Vec::new(),
            trees: Vec::new(),
            truncated: false,
        }
    }

    /// The pages of the tree, in order.
    fn pages(&mut self) -> Vec<u64> {
        self.walk(self.first_root, 0);
        std::mem::take(&mut self.pages)
    }

    /// The walk of a node, and of what is below it.
    fn walk(&mut self, node: u64, depth: usize) {
        if depth >= MAX_DEPTH {
            // The tree is deeper than the reader reads: the pages below
            // are in the file and not in the answer, and the answer says
            // so.
            self.truncated = true;
            return;
        }
        if self.pages.len() >= MAX_PAGES {
            self.truncated = true;
            return;
        }
        if !self.seen.insert(node) {
            return;
        }
        let Some(current) = self.document.node(node) else { return };
        let entries = crate::entries_of(&current.data);
        if is_a_page(current) {
            self.pages.push(node);
            return;
        }
        if node != self.first_root {
            self.trees.push(node);
        }
        for kid in kids_of(&entries) {
            let Some(kid_node) = node_of_number(self.document, kid) else { continue };
            self.walk(kid_node, depth + 1);
        }
    }
}

/// Whether a node is a **page**: an object whose type is `Page`.
fn is_a_page(node: &Node) -> bool {
    (node.kind == "pdf.object" || node.kind == "pdf.stream")
        && crate::entries_of(&node.data)
            .iter()
            .any(|(key, value)| key == "Type" && value.as_str() == Some("Page"))
}

/// The **object numbers** a `/Kids` list holds.
fn kids_of(entries: &[(String, Json)]) -> Vec<u64> {
    entries
        .iter()
        .find(|(key, _)| key == "Kids")
        .and_then(|(_, value)| value.as_array())
        .map(|kids| kids.iter().filter_map(crate::number_of).collect())
        .unwrap_or_default()
}

/// The **node** an object number names.
fn node_of_number(document: &Document, number: u64) -> Option<u64> {
    document.walk().find(|node| crate::the_number_of(node) == Some(number)).map(|node| node.id)
}

/// The entries of a node, with one **entry** set.
fn set_entry(entries: &mut Vec<(String, Json)>, key: &str, value: Json) {
    match entries.iter_mut().find(|(name, _)| name == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key.to_string(), value)),
    }
}

/// The entries of a node, with one **entry** taken away.
fn take_entry(entries: &mut Vec<(String, Json)>, key: &str) {
    entries.retain(|(name, _)| name != key);
}

/// The **payload** of a node, with its entries changed.
fn with_entries(data: &Json, entries: &[(String, Json)]) -> Json {
    let mut map = data.as_object().cloned().unwrap_or_default();
    map.insert("entries".to_string(), crate::pairs_of(entries));
    Json::Object(map)
}

/// A **reference** to an object.
pub(crate) fn a_reference(number: u64) -> Json {
    json!({ "ref": [number, 0] })
}

/// The **parent** of a node: the node its `Parent` names.
fn parent_of(document: &Document, node: u64) -> Option<u64> {
    let current = document.node(node)?;
    let entries = crate::entries_of(&current.data);
    let parent = entries.iter().find(|(key, _)| key == "Parent").map(|(_, value)| value)?;
    node_of_number(document, crate::number_of(parent)?)
}

/// The **ancestors** of a page: the nodes above it, nearest first.
///
/// The walk is **cut** at the bound, and a node that is its own
/// ancestor ends the walk.
fn ancestors(document: &Document, page: u64) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    let mut seen: HashSet<u64> = HashSet::new();
    let mut current = parent_of(document, page);
    let mut steps = 0_usize;
    while let Some(node) = current {
        steps += 1;
        if steps > MAX_DEPTH {
            break;
        }
        if !seen.insert(node) {
            break;
        }
        out.push(node);
        current = parent_of(document, node);
    }
    out
}

/// The **value** a node inherits from the tree above it, for the keys
/// a page may leave out.
///
/// The nearest node that has the key wins, and the **root** is not
/// counted: the root keeps its attributes, and a page under it still
/// inherits them.
pub(crate) fn inherited_from_above(document: &Document, page: u64, root: u64) -> Vec<(String, Json)> {
    let mut out: Vec<(String, Json)> = Vec::new();
    for ancestor in ancestors(document, page) {
        if ancestor == root {
            break;
        }
        let Some(node) = document.node(ancestor) else { break };
        let entries = crate::entries_of(&node.data);
        for key in crate::INHERITED {
            if out.iter().any(|(name, _)| name == key) {
                continue;
            }
            if let Some((_, value)) = entries.iter().find(|(name, _)| name == key) {
                out.push((key.to_string(), value.clone()));
            }
        }
    }
    out
}

/// The **object number** of a node.
fn number_of_node(document: &Document, node: u64) -> u64 {
    document.node(node).and_then(crate::the_number_of).unwrap_or(0)
}

/// The **tree of pages**, written flat: the pages under one root, in
/// the order given.
///
/// The pages that were under a node of the tree keep what they
/// inherited from that node: the value is written on the page, because
/// the node that held it is no longer above it.
///
/// The nodes that were in the tree and are not pages are **emptied**:
/// they are not in the tree any more, and a node that is not in the
/// tree names no pages.
fn write_flat(session: &mut Session, root: u64, trees: &[u64], order: &[u64]) -> Result<(), EngineError> {
    // The **inherited** values of the pages, read before the tree
    // changes: the pages that are written under the root inherit from
    // the root, and from nothing else.
    let mut inherited: Vec<(u64, Vec<(String, Json)>)> = Vec::with_capacity(order.len());
    for page in order {
        inherited.push((*page, inherited_from_above(session.document(), *page, root)));
    }
    // The **pages**: their `Parent` is the root, and the values they
    // inherited from a node that is gone are written on them.
    let root_number = number_of_node(session.document(), root);
    for (page, values) in &inherited {
        let Some(node) = session.document().node(*page) else { continue };
        let mut entries = crate::entries_of(&node.data);
        set_entry(&mut entries, "Parent", a_reference(root_number));
        for (key, value) in values {
            if entries.iter().any(|(name, _)| name == key) {
                continue;
            }
            set_entry(&mut entries, key, value.clone());
        }
        let data = with_entries(&node.data, &entries);
        if let Some(node) = session.document_mut()?.node_mut(*page) {
            node.data = data;
        }
    }
    // The **root**: its kids are the pages, in the order given, and
    // its count is how many there are. Its own attributes stay where
    // they are: a page under it still inherits them.
    let Some(node) = session.document().node(root) else { return Ok(()) };
    let mut entries = crate::entries_of(&node.data);
    let kids: Vec<Json> =
        order.iter().map(|page| a_reference(number_of_node(session.document(), *page))).collect();
    set_entry(&mut entries, "Type", Json::String("Pages".to_string()));
    set_entry(&mut entries, "Kids", Json::Array(kids));
    set_entry(&mut entries, "Count", json!(order.len()));
    take_entry(&mut entries, "Parent");
    let data = with_entries(&node.data, &entries);
    if let Some(node) = session.document_mut()?.node_mut(root) {
        node.data = data;
    }
    // The **trees that are gone**: they name no pages, and they are
    // not in the tree.
    for tree in trees {
        let Some(node) = session.document().node(*tree) else { continue };
        let mut entries = crate::entries_of(&node.data);
        set_entry(&mut entries, "Kids", Json::Array(Vec::new()));
        take_entry(&mut entries, "Parent");
        let data = with_entries(&node.data, &entries);
        if let Some(node) = session.document_mut()?.node_mut(*tree) {
            node.data = data;
        }
    }
    Ok(())
}

/// The **tree of pages**, written flat: the pages under one root, in
/// the order given.
///
/// The dictionaries and the **edges** are written together: the file is
/// written from the dictionaries, and the document says what the
/// dictionary says.
pub(crate) fn write_the_pages_flat(
    session: &mut Session,
    root: u64,
    trees: &[u64],
    order: &[u64],
) -> Result<(), EngineError> {
    write_flat(session, root, trees, order)?;
    write_flat_relations(session, root, trees, order)
}

/// The **relations** of the tree of pages, written flat.
///
/// The edges of the tree are the `Kids` and `Parent` references: the
/// root holds every page, and every page names the root. The nodes
/// that were in the tree are no longer in it, and their edges go with
/// them.
fn write_flat_relations(
    session: &mut Session,
    root: u64,
    trees: &[u64],
    order: &[u64],
) -> Result<(), EngineError> {
    let mut in_tree: HashSet<u64> = HashSet::new();
    in_tree.insert(root);
    for tree in trees {
        in_tree.insert(*tree);
    }
    for page in order {
        in_tree.insert(*page);
    }
    session.document_mut()?.remove_relations(|relation| {
        relation.kind == "ref"
            && (in_tree.contains(&relation.from) || in_tree.contains(&relation.to))
            && relation
                .payload
                .get("key")
                .and_then(|key| key.as_str())
                .map(|key| key == "Kids" || key == "Parent")
                .unwrap_or(false)
    });
    for page in order {
        for (from, to, key) in [(*page, root, "Parent"), (root, *page, "Kids")] {
            let payload = json!({ "key": key, "generation": 0 });
            let relation = craftkit_sdk::Relation::with_payload(from, to, "ref", payload);
            session.document_mut()?.add_relation(relation);
        }
    }
    Ok(())
}

/// The **order** of the pages, as the answer gives it.
fn answer_order(session: &Session, order: &[u64]) -> Json {
    let pages: Vec<Json> = order
        .iter()
        .enumerate()
        .map(|(index, page)| {
            let number = session.document().node(*page).and_then(crate::the_number_of);
            json!({ "page": page, "number": index + 1, "object": number })
        })
        .collect();
    Json::Array(pages)
}

commands! {
    /// Move a **page** to another place in the order of the pages.
    ///
    /// The place is the **number** the page takes afterwards, counted
    /// from one: the page that was first and goes to the third is now
    /// the third page, and the pages it passed are one place nearer the
    /// front.
    ///
    /// A number that is not one of the pages is refused: a page cannot
    /// land outside the pages.
    ///
    /// The tree of pages is written **flat** afterwards: the pages are
    /// under one root, in the new order, and a page that was under a
    /// node of the tree keeps what it inherited from that node.
    pdf.pages.move {
        area: "pdf",
        layer: "pdf",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The page that is moved.
            page: NodeRef,
            /// The number the page takes afterwards, counted from one.
            to: Number,
        },
        run: {
            let id = COMMAND.to_string();
            let page = self.page.0;
            let to = self.to.0;
            if !to.is_finite() || to.fract() != 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "the number a page takes is a whole number".to_string(),
                });
            }
            let Some(root) = tree_root(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and the order of them is not written"
                        .to_string(),
                });
            };
            let mut walk = Walk::new(session.document(), root);
            let pages = walk.pages();
            let trees = walk.trees.clone();
            if walk.truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            let Some(from) = pages.iter().position(|held| *held == page) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{page}` is not a page of the document"),
                });
            };
            let to = to as usize;
            if to == 0 || to > pages.len() {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the page cannot land at {to}: the document has {} page(s)",
                        pages.len()
                    ),
                });
            }
            let mut order = pages.clone();
            order.remove(from);
            order.insert(to - 1, page);
            write_flat(session, root, &trees, &order)?;
            write_flat_relations(session, root, &trees, &order)?;
            Ok(Outcome::changed(format!("the page `{page}` is now page {to}")).with_data(json!({
                "page": page,
                "from": from + 1,
                "to": to,
                "order": answer_order(session, &order),
            })))

        }
    }

    /// Reverse the order of the **pages**.
    ///
    /// The pages that are named are reversed **among the places they
    /// hold**: the first of them goes to the last of their places, and
    /// the pages that were not named stay where they are.
    ///
    /// Every page is reversed when none is named.
    ///
    /// Reversing one page changes nothing, and is refused.
    pdf.pages.reverse {
        area: "pdf",
        layer: "pdf",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The pages to reverse among the places they hold, by their
            /// node ids.
            pages: Option<Json>,
        },
        run: {
            let id = "pdf.pages.reverse".to_string();
            let Some(root) = tree_root(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and the order of them is not written"
                        .to_string(),
                });
            };
            let mut walk = Walk::new(session.document(), root);
            let pages = walk.pages();
            let trees = walk.trees.clone();
            if walk.truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            // The **pages that are named**: every page of the document
            // when none is named.
            let named: Vec<u64> = match &self.pages {
                Some(Json::Array(list)) => list
                    .iter()
                    .filter_map(|value| value.as_f64())
                    .filter(|number| number.is_finite() && *number >= 0.0 && number.fract() == 0.0)
                    .map(|number| number as u64)
                    .filter(|page| pages.contains(page))
                    .collect(),
                Some(_) => {
                    return Err(EngineError::Failed {
                        id,
                        message: "the pages to reverse are a list of node ids".to_string(),
                    });
                }
                None => pages.clone(),
            };
            let mut held: Vec<usize> = named
                .iter()
                .filter_map(|page| pages.iter().position(|held| held == page))
                .collect();
            held.sort_unstable();
            held.dedup();
            if held.len() < 2 {
                return Err(EngineError::Failed {
                    id,
                    message: "reversing needs at least two pages".to_string(),
                });
            }
            let mut order = pages.clone();
            let reversed: Vec<u64> = held.iter().rev().map(|at| pages[*at]).collect();
            for (at, page) in held.iter().zip(reversed.iter()) {
                order[*at] = *page;
            }
            write_flat(session, root, &trees, &order)?;
            write_flat_relations(session, root, &trees, &order)?;
            Ok(Outcome::changed(format!("{} page(s) reversed", held.len())).with_data(json!({
                "pages": held.len(),
                "order": answer_order(session, &order),
            })))

        }
    }
}
