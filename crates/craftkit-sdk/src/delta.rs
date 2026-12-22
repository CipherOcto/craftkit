//! The **snapshot** and the **patch**: the state a consumer diffs against,
//! and what changed since.
//!
//! # Why a version on the state
//!
//! A consumer that shows the design holds a copy of the document. When the
//! document changes it wants to learn **what** changed rather than read the
//! whole thing again — and a change is only meaningful against a base it
//! already holds. So the base is named:
//!
//! > **The state a consumer diffs against is a snapshot with a version on
//! > it, and the snapshot is the only thing a patch applies to.**
//!
//! A [`Snapshot`] is the document at the version [`Session::revision`]
//! stood at when the snapshot was taken. Every change to the document
//! advances the version, so a snapshot says which state it is.
//!
//! # The patch is a report
//!
//! A [`Patch`] says what changed between the snapshot the session last
//! gave a consumer and the document now: nodes added, removed, moved and
//! changed, relations and assets added and removed, and the document's own
//! fields changed. It is computed **in the SDK**, over the typed document
//! and its typed nodes — never in a door and never in a front end, because
//! a door that held the diff would hold a derived value the kit owns.
//!
//! **Nothing applies a patch.** The document is changed by a command and by
//! nothing else; a patch is what a consumer is told, and applying it to a
//! copy is the consumer's own business. There is no command that takes a
//! patch and writes it into a document, and this module does not offer one.
//!
//! # The refusal
//!
//! The session remembers the snapshot it last gave out. A patch is emitted
//! **only** against that snapshot: a consumer that hands back an older
//! snapshot, or a version the session never gave, is refused with a message
//! that names both versions. That is what keeps a patch honest — it is
//! always a diff from the base that was actually served, and a base the
//! session did not serve is a resync, not a delta.
//!
//! # The commands
//!
//! - `session.snapshot` — the document now, with the version on it;
//! - `session.patch` — what changed since the snapshot the session last
//!   gave, for the version that snapshot carried.
//!
//! Both are queries: they change nothing and leave no undo entry.

use std::collections::BTreeMap;

use craftkit_derive::Command;

use crate::document::{Document, Node, Relation};
use crate::error::{EngineError, Outcome};
use crate::format::FormatValue;
use crate::serde_json::{Value as Json, json};
use crate::session::Session;

/// The document at one version, as a consumer holds it.
///
/// It is made only by [`Session::snapshot`]: the fields are private, so a
/// snapshot a session sees is always one it gave.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    version: u64,
    document: Document,
}

impl Snapshot {
    /// A snapshot of a document at a version.
    pub(crate) fn new(version: u64, document: Document) -> Self {
        Snapshot { version, document }
    }

    /// The version the document stood at.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The document itself.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The snapshot, as it is written: the version and the document.
    pub fn to_json(&self) -> Json {
        json!({
            "version": self.version,
            "document": self.document.to_json(),
        })
    }
}

/// One change in a patch.
///
/// The changes are about the **typed** document: a node is named by its
/// id, a changed field is named by the field of [`Node`], and the value is
/// the value that field holds now. The whole node is carried when a node is
/// added, its children left out because every node under it is an addition
/// of its own.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A node that was not in the snapshot is in the document now.
    NodeAdded {
        /// Its id.
        id: u64,
        /// The node it is under, or `None` at the top level.
        parent: Option<u64>,
        /// Where it sits among its brothers.
        index: usize,
        /// The node's own fields, without its children.
        node: Json,
    },
    /// A node that was in the snapshot is in the document no longer.
    NodeRemoved {
        /// Its id.
        id: u64,
    },
    /// A node moved to another parent, or to another place among its
    /// brothers.
    NodeMoved {
        /// Its id.
        id: u64,
        /// The parent it was under.
        from: Option<u64>,
        /// The parent it is under now.
        to: Option<u64>,
        /// Where it sits among its brothers now.
        index: usize,
    },
    /// One field of a node changed.
    NodeChanged {
        /// The node's id.
        id: u64,
        /// The field's name, as the document writes it.
        field: &'static str,
        /// The value the field holds now.
        value: Json,
    },
    /// The document gained a relation.
    RelationAdded {
        /// The relation, as the document writes it.
        relation: Json,
    },
    /// The document lost a relation.
    RelationRemoved {
        /// The relation, as the document writes it.
        relation: Json,
    },
    /// The document gained an asset.
    AssetAdded {
        /// The asset, as the document writes it.
        asset: Json,
    },
    /// The document lost an asset.
    AssetRemoved {
        /// The asset, as the document writes it.
        asset: Json,
    },
    /// A field of the document itself changed.
    DocumentChanged {
        /// The field's name: `name`, `data` or `unknown`.
        field: &'static str,
        /// The value the field holds now.
        value: Json,
    },
}

impl Change {
    /// The change, as it is written.
    pub fn to_json(&self) -> Json {
        match self {
            Change::NodeAdded { id, parent, index, node } => json!({
                "kind": "node.added",
                "id": id,
                "parent": parent,
                "index": index,
                "node": node,
            }),
            Change::NodeRemoved { id } => json!({ "kind": "node.removed", "id": id }),
            Change::NodeMoved { id, from, to, index } => json!({
                "kind": "node.moved",
                "id": id,
                "from": from,
                "to": to,
                "index": index,
            }),
            Change::NodeChanged { id, field, value } => json!({
                "kind": "node.changed",
                "id": id,
                "field": field,
                "value": value,
            }),
            Change::RelationAdded { relation } => {
                json!({ "kind": "relation.added", "relation": relation })
            }
            Change::RelationRemoved { relation } => {
                json!({ "kind": "relation.removed", "relation": relation })
            }
            Change::AssetAdded { asset } => json!({ "kind": "asset.added", "asset": asset }),
            Change::AssetRemoved { asset } => json!({ "kind": "asset.removed", "asset": asset }),
            Change::DocumentChanged { field, value } => json!({
                "kind": "document.changed",
                "field": field,
                "value": value,
            }),
        }
    }
}

/// What changed between the snapshot the session last gave and the document
/// now.
#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
    /// The version of the snapshot the patch applies to.
    pub from: u64,
    /// The version of the document now.
    pub to: u64,
    /// The changes, in document order: the document's own fields, then the
    /// nodes, then the relations and the assets.
    pub changes: Vec<Change>,
}

impl Patch {
    /// Whether the patch says nothing: the document is the snapshot.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// The patch, as it is written.
    pub fn to_json(&self) -> Json {
        json!({
            "from": self.from,
            "to": self.to,
            "changes": self.changes.iter().map(Change::to_json).collect::<Vec<_>>(),
        })
    }
}

/// A node in the flattened tree: the node, its parent and its place.
#[derive(Clone, Copy)]
struct Flat<'a> {
    node: &'a Node,
    parent: Option<u64>,
    index: usize,
}

/// Every node of a document, in document order, with its parent and its
/// place among its brothers.
fn flatten(document: &Document) -> Vec<(u64, Flat<'_>)> {
    let mut found = Vec::new();
    let mut stack: Vec<(&Node, Option<u64>, usize)> = Vec::new();
    for (index, node) in document.nodes.iter().enumerate().rev() {
        stack.push((node.as_ref(), None, index));
    }
    while let Some((node, parent, index)) = stack.pop() {
        found.push((node.id, Flat { node, parent, index }));
        for (child_index, child) in node.children.iter().enumerate().rev() {
            stack.push((child.as_ref(), Some(node.id), child_index));
        }
    }
    found
}

/// A node's own fields, without its children.
///
/// The children are additions or moves of their own, so carrying them here
/// would say the same thing twice.
fn own_json(node: &Node) -> Json {
    let mut value = node.to_json();
    if let Some(object) = value.as_object_mut() {
        object.insert("children".to_string(), Json::Array(Vec::new()));
    }
    value
}

/// Push one change for every field of a node that is not the same any more.
fn changed_fields(id: u64, old: &Node, new: &Node, changes: &mut Vec<Change>) {
    let mut push = |field: &'static str, value: Json| {
        changes.push(Change::NodeChanged { id, field, value });
    };
    if old.name != new.name {
        push("name", json!(new.name));
    }
    if old.kind != new.kind {
        push("kind", json!(new.kind));
    }
    if old.rect != new.rect {
        push("rect", new.rect.to_json());
    }
    if old.muted != new.muted {
        push("muted", json!(new.muted));
    }
    if old.hidden != new.hidden {
        push("hidden", json!(new.hidden));
    }
    if old.locked != new.locked {
        push("locked", json!(new.locked));
    }
    if old.appearance != new.appearance {
        push("appearance", new.appearance.to_json());
    }
    if old.appearance_from != new.appearance_from {
        push("appearance_from", json!(new.appearance_from));
    }
    if old.data != new.data {
        push("data", new.data.clone());
    }
    if old.stream != new.stream {
        push("stream", json!(new.stream));
    }
    if old.unknown != new.unknown {
        push("unknown", new.unknown.clone());
    }
}

/// The relations of `old` that are not in `new`, and the ones of `new` that
/// are not in `old`, as a multiset difference.
fn relation_changes(old: &[Relation], new: &[Relation], changes: &mut Vec<Change>) {
    let mut left: Vec<&Relation> = old.iter().collect();
    for relation in new {
        if let Some(position) = left.iter().position(|found| *found == relation) {
            left.remove(position);
        } else {
            changes.push(Change::RelationAdded { relation: relation.to_json() });
        }
    }
    for relation in left {
        changes.push(Change::RelationRemoved { relation: relation.to_json() });
    }
}

/// The patch from one document to another, at two versions.
///
/// The diff is over the typed document: a field is compared as the field's
/// own type and written as the value it holds, not as two JSON trees
/// compared for equality.
pub(crate) fn diff(from: &Document, to: &Document, from_version: u64, to_version: u64) -> Patch {
    let mut changes = Vec::new();
    if from.name != to.name {
        changes.push(Change::DocumentChanged { field: "name", value: json!(to.name) });
    }
    if from.data != to.data {
        changes.push(Change::DocumentChanged { field: "data", value: to.data.clone() });
    }
    if from.unknown != to.unknown {
        changes.push(Change::DocumentChanged { field: "unknown", value: to.unknown.clone() });
    }

    let old_nodes = flatten(from);
    let new_nodes = flatten(to);
    let old_by_id: BTreeMap<u64, Flat<'_>> = old_nodes.iter().map(|(id, flat)| (*id, *flat)).collect();
    let new_ids: std::collections::BTreeSet<u64> = new_nodes.iter().map(|(id, _)| *id).collect();

    for (id, fresh) in &new_nodes {
        match old_by_id.get(id) {
            None => changes.push(Change::NodeAdded {
                id: *id,
                parent: fresh.parent,
                index: fresh.index,
                node: own_json(fresh.node),
            }),
            Some(old) => {
                if old.parent != fresh.parent || old.index != fresh.index {
                    changes.push(Change::NodeMoved {
                        id: *id,
                        from: old.parent,
                        to: fresh.parent,
                        index: fresh.index,
                    });
                }
                changed_fields(*id, old.node, fresh.node, &mut changes);
            }
        }
    }
    for (id, _) in &old_nodes {
        if !new_ids.contains(id) {
            changes.push(Change::NodeRemoved { id: *id });
        }
    }

    relation_changes(&from.relations, &to.relations, &mut changes);

    let mut left_assets: Vec<&crate::document::Asset> = from.assets.iter().collect();
    for asset in &to.assets {
        if let Some(position) = left_assets.iter().position(|found| *found == asset) {
            left_assets.remove(position);
        } else {
            changes.push(Change::AssetAdded { asset: asset.to_json() });
        }
    }
    for asset in left_assets {
        changes.push(Change::AssetRemoved { asset: asset.to_json() });
    }

    Patch { from: from_version, to: to_version, changes }
}

/// **Take a snapshot** of the document, with the version on it.
///
/// The session remembers this snapshot as the one it last gave: a patch is
/// emitted only against it. A query: it changes nothing.
#[derive(Command)]
#[command(id = "session.snapshot", area = "session", icon = "list", no_journal)]
pub struct SessionSnapshot {}

impl SessionSnapshot {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let snapshot = session.snapshot();
        let version = snapshot.version();
        Ok(Outcome::new(format!("snapshot of the document at version {version}"))
            .with_data(snapshot.to_json()))
    }
}

/// **What changed** since the snapshot the session last gave.
///
/// The parameter is the version the snapshot carried. A version that is
/// not the snapshot the session last gave is refused by name. A query: it
/// changes nothing, and nothing applies the patch.
#[derive(Command)]
#[command(id = "session.patch", area = "session", icon = "list", no_journal)]
pub struct SessionPatch {
    /// The version of the snapshot the patch applies to.
    pub version: crate::serde_json::Value,
}

impl SessionPatch {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let version = self.version.as_u64().ok_or_else(|| EngineError::Param {
            id: "session.patch".to_string(),
            source: crate::ParamError::new("version", "a version is a whole number"),
        })?;
        let patch = session.patch_at(version)?;
        let count = patch.changes.len();
        Ok(Outcome::new(format!("{count} change(s) since version {version}")).with_data(patch.to_json()))
    }
}
