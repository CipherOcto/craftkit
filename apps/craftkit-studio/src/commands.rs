//! The application's own commands.
//!
//! Nothing here is special. The commands in this module are declared exactly
//! as a plugin declares them — a struct, an attribute, a doc comment and a
//! `run` method — because the macro does not care which crate it is in.

use craftkit_derive::{Command, Panel};
use craftkit_sdk::{
    Bool, CommandSpec, Doc, Either, EngineError, NodeRef, Number, Outcome, ParamDoc, Rect, Session, Text,
};

/// Give the document a name.
///
/// A required parameter, read from a field, and the body never sees the
/// caller's values.
#[derive(Command)]
#[command(id = "doc.rename", area = "doc", icon = "pencil", menu("File"), mutates, undoable)]
pub struct DocRename {
    /// The new name.
    pub name: Text,
}

impl DocRename {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let name = self.name.0.clone();
        let changed = session.document().name != name;
        session.document_mut()?.name = name.clone();
        Ok(Outcome::new(format!("renamed to `{name}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "name": name }))
            .changed_if(changed))
    }
}

/// Add a node to the document.
///
/// The node's **kind** is a parameter, and the command refuses a kind that
/// is not linked in: the kinds are a registry, and the document may only
/// hold kinds the program knows how to draw.
#[derive(Command)]
#[command(id = "node.add", area = "node", icon = "plus", menu("Node"), mutates, undoable)]
pub struct NodeAdd {
    /// The node's name.
    pub name: Text,
    /// The kind of thing it is.
    pub kind: Text,
    /// The node to put it in, if it goes in one.
    pub parent: Option<NodeRef>,
    /// Where the node is, if it is somewhere.
    ///
    /// A rectangle: `{"x": 0, "y": 0, "w": 10, "h": 10}`. A node in a
    /// document that has no space — a clip in a sound document — has none,
    /// and the command does not invent one.
    pub rect: Option<craftkit_sdk::serde_json::Value>,
    /// The kind's own data.
    ///
    /// The payload: what the kind means, in the kind's own shape. The
    /// command does not read it.
    pub data: Option<craftkit_sdk::serde_json::Value>,
}

impl NodeAdd {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let kind = self.kind.0.clone();
        if session.kinds().get(&kind).is_none() {
            return Err(EngineError::Failed {
                id: "node.add".to_string(),
                message: format!("there is no kind called `{kind}`"),
            });
        }
        let name = self.name.0.clone();
        let parent = self.parent.map(|parent| parent.0);
        if let Some(parent) = parent
            && session.document().node(parent).is_none()
        {
            return Err(EngineError::Failed {
                id: "node.add".to_string(),
                message: format!("there is no node `{parent}`"),
            });
        }
        let rect: Option<Rect> = match &self.rect {
            Some(value) => match craftkit_sdk::FormatValue::from_json(value) {
                Ok(rect) => Some(rect),
                Err(message) => {
                    return Err(EngineError::Failed {
                        id: "node.add".to_string(),
                        message: format!("the node's place is not a rectangle: {message}"),
                    });
                }
            },
            None => None,
        };
        let data = self.data.clone().unwrap_or(craftkit_sdk::serde_json::Value::Null);
        let id = session.document_mut()?.add_node_with_under(parent, name.clone(), kind.clone(), rect, data);
        Ok(Outcome::changed(format!("added a {kind} `{name}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id, "kind": kind })))
    }
}

/// **Use** an appearance: a node takes the colours of another node.
///
/// The reference is a **reference** and not a copy: the node points at
/// the appearance, and every node that points at the same one changes
/// when it changes. A document that copied it would have twenty places
/// to change one colour, and one of them would be forgotten.
#[derive(Command)]
#[command(id = "node.appearance", area = "node", icon = "pencil", menu("Node"), mutates, undoable)]
pub struct NodeAppearance {
    /// The node that takes the appearance.
    pub node: NodeRef,
    /// The node whose appearance it takes.
    pub appearance: NodeRef,
}

impl NodeAppearance {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let node = self.node.0;
        let appearance = self.appearance.0;
        if session.document().node(node).is_none() {
            return Err(EngineError::Failed {
                id: "node.appearance".to_string(),
                message: format!("there is no node `{node}`"),
            });
        }
        if session.document().node(appearance).is_none() {
            return Err(EngineError::Failed {
                id: "node.appearance".to_string(),
                message: format!("there is no node `{appearance}`"),
            });
        }
        if let Some(node) = session.document_mut()?.node_mut(node) {
            node.appearance = None;
            node.appearance_from = Some(appearance);
        }
        Ok(Outcome::changed(format!("the node `{node}` uses the appearance `{appearance}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": node, "appearance": appearance })))
    }
}

/// **Rename** a node.
///
/// A node has a name, and the name is what a person calls it by. The
/// name is **trimmed**, and a name that is nothing once it is trimmed
/// is refused: a node with no name cannot be found, and a node that
/// cannot be found is a node nobody can talk about.
///
/// The tree this ports has a rename command for **each** kind of thing
/// — a clip is renamed and a track is renamed — and the kit has one
/// command for **every** node, which is the same thing said once.
#[derive(Command)]
#[command(id = "node.rename", area = "node", icon = "pencil", menu("Node"), mutates, undoable)]
pub struct NodeRename {
    /// The node to rename.
    pub node: NodeRef,
    /// The new name.
    pub name: Text,
}

impl NodeRename {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        let name = self.name.0.trim().to_string();
        if name.is_empty() {
            return Err(EngineError::Failed {
                id: "node.rename".to_string(),
                message: "a node has a name".to_string(),
            });
        }
        let Some(node) = session.document().node(id) else {
            return Err(EngineError::Failed {
                id: "node.rename".to_string(),
                message: format!("there is no node `{id}`"),
            });
        };
        let changed = node.name != name;
        if let Some(node) = session.document_mut()?.node_mut(id) {
            node.name = name.clone();
        }
        Ok(Outcome::new(format!("renamed the node `{id}` to `{name}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id, "name": name }))
            .changed_if(changed))
    }
}

/// **Duplicate** a node: a copy of it and of everything under it.
///
/// The copy is a **new thing** with new ids: it is not the node and it
/// is not a reference to it. Everything under it is copied too, so a
/// track is copied with its playlists and its clips, and a group is
/// copied with what is in it.
///
/// The **edges** are copied as well, and an edge that joins two copied
/// things joins the **copies**: the copy of a clip still plays the same
/// source, and the copy of a track is still on the same layer. An edge
/// that comes from outside the copy is left where it was — the copy is
/// a new thing and nothing outside points at it yet.
#[derive(Command)]
#[command(id = "node.duplicate", area = "node", icon = "copy", menu("Node"), mutates, undoable)]
pub struct NodeDuplicate {
    /// The node to copy.
    pub node: NodeRef,
    /// The name of the copy.
    ///
    /// Without it, the copy is the node's own name with `.dup` on the
    /// end.
    pub name: Option<Text>,
}

impl NodeDuplicate {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "node.duplicate".to_string();
        let root = self.node.0;
        let Some(node) = session.document().node(root) else {
            return Err(EngineError::Failed {
                id: id.clone(),
                message: format!("there is no node `{root}`"),
            });
        };
        let name = match &self.name {
            Some(name) => name.0.trim().to_string(),
            None => format!("{}.dup", node.name),
        };
        if name.is_empty() {
            return Err(EngineError::Failed { id: id.clone(), message: "a node has a name".to_string() });
        }
        // The **tree** that is copied: the node and everything under
        // it, parents before children.
        let tree = subtree_of(session.document(), root);
        let mut copies: Vec<(u64, u64)> = Vec::with_capacity(tree.len());
        for old in &tree {
            let Some(node) = session.document().node(*old) else { continue };
            let kind = node.kind.clone();
            let rect = node.rect;
            let data = node.data.clone();
            let muted = node.muted;
            let hidden = node.hidden;
            let locked = node.locked;
            let appearance = node.appearance.clone();
            let appearance_from = node.appearance_from;
            // The copy goes where the node was: it is its **sibling**.
            // And when the parent is copied too, the copy is under the
            // **copy** — a copied child does not stay in the thing it
            // was copied from.
            let parent = session
                .document()
                .walk()
                .find(|parent| parent.children.iter().any(|child| child.id == *old))
                .map(|parent| parent.id);
            let parent = parent.map(|parent| {
                copies.iter().find(|(old, _)| *old == parent).map(|(_, new)| *new).unwrap_or(parent)
            });
            let copy_name = if *old == root { name.clone() } else { node.name.clone() };
            let new = session.document_mut()?.add_node_with_under(parent, copy_name, kind, rect, data);
            if let Some(copy) = session.document_mut()?.node_mut(new) {
                copy.muted = muted;
                copy.hidden = hidden;
                copy.locked = locked;
                copy.appearance = appearance;
                copy.appearance_from = appearance_from;
            }
            copies.push((*old, new));
        }
        // The **edges**: the ones that come from a copied thing. An edge
        // that joins two copied things joins the copies.
        let copied: Vec<u64> = copies.iter().map(|(old, _)| *old).collect();
        let edges: Vec<(u64, u64, String, craftkit_sdk::serde_json::Value)> = session
            .document()
            .relations
            .iter()
            .filter(|relation| copied.contains(&relation.from))
            .map(|relation| (relation.from, relation.to, relation.kind.clone(), relation.payload.clone()))
            .collect();
        for (from, to, kind, payload) in edges {
            let from = copies.iter().find(|(old, _)| *old == from).map(|(_, new)| *new).unwrap_or(from);
            let to = copies.iter().find(|(old, _)| *old == to).map(|(_, new)| *new).unwrap_or(to);
            session
                .document_mut()?
                .add_relation(craftkit_sdk::Relation::with_payload(from, to, kind, payload));
        }
        let new_root = copies.iter().find(|(old, _)| *old == root).map(|(_, new)| *new).unwrap_or(root);
        Ok(Outcome::changed(format!("copied the node `{root}` as `{name}`")).with_data(
            craftkit_sdk::serde_json::json!({ "id": new_root, "name": name, "copied": copies.len() }),
        ))
    }
}

/// The node and everything **under** it, parents before children.
fn subtree_of(document: &craftkit_sdk::Document, root: u64) -> Vec<u64> {
    let Some(node) = document.node(root) else { return Vec::new() };
    let mut tree = vec![root];
    let mut stack: Vec<u64> = node.children.iter().map(|child| child.id).collect();
    while let Some(id) = stack.pop() {
        tree.push(id);
        if let Some(node) = document.node(id) {
            stack.extend(node.children.iter().map(|child| child.id));
        }
    }
    tree
}

/// **Move** a node.
///
/// A node that has **no place** cannot be moved: a clip in a sound
/// document is at a time and not at a place, and the command does not
/// invent one.
///
/// The node keeps its size: a move is a move, and a command that
/// changed the size as well would be two commands wearing one name.
#[derive(Command)]
#[command(id = "node.move", area = "node", icon = "move", menu("Node"), mutates, undoable)]
pub struct NodeMove {
    /// The node to move.
    pub node: NodeRef,
    /// Where it goes, across.
    pub x: Number,
    /// Where it goes, up.
    pub y: Number,
}

impl NodeMove {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        let Some(node) = session.document().node(id) else {
            return Err(EngineError::Failed {
                id: "node.move".to_string(),
                message: format!("there is no node `{id}`"),
            });
        };
        let Some(rect) = node.rect else {
            return Err(EngineError::Failed {
                id: "node.move".to_string(),
                message: format!("the node `{id}` has no place to be moved to"),
            });
        };
        if session.document().is_locked(node) {
            return Err(EngineError::Failed {
                id: "node.move".to_string(),
                message: format!("the node `{id}` is locked"),
            });
        }
        let x = self.x.0;
        let y = self.y.0;
        if !x.is_finite() || !y.is_finite() {
            return Err(EngineError::Failed {
                id: "node.move".to_string(),
                message: "a place is two numbers".to_string(),
            });
        }
        let moved = Rect::new(x, y, rect.w, rect.h);
        if let Some(node) = session.document_mut()?.node_mut(id) {
            node.rect = Some(moved);
        }
        Ok(Outcome::changed(format!("moved the node `{id}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id, "x": x, "y": y })))
    }
}

/// **Resize** a node.
///
/// The node keeps its **place**: a resize changes the size and not
/// where the node is, and the handle that a front end drags is the
/// corner opposite the anchor.
///
/// A node that has **no place** has no size either, and cannot be
/// resized: the command does not invent one.
///
/// A size must be **more than nothing**: a node with no area cannot be
/// drawn and cannot be picked, so the command refuses it rather than
/// making a node that is nothing.
#[derive(Command)]
#[command(id = "node.resize", area = "node", icon = "resize", menu("Node"), mutates, undoable)]
pub struct NodeResize {
    /// The node to resize.
    pub node: NodeRef,
    /// How wide it becomes.
    pub w: Number,
    /// How tall it becomes.
    pub h: Number,
}

impl NodeResize {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        let Some(node) = session.document().node(id) else {
            return Err(EngineError::Failed {
                id: "node.resize".to_string(),
                message: format!("there is no node `{id}`"),
            });
        };
        let Some(rect) = node.rect else {
            return Err(EngineError::Failed {
                id: "node.resize".to_string(),
                message: format!("the node `{id}` has no size to change"),
            });
        };
        if session.document().is_locked(node) {
            return Err(EngineError::Failed {
                id: "node.resize".to_string(),
                message: format!("the node `{id}` is locked"),
            });
        }
        let w = self.w.0;
        let h = self.h.0;
        if !w.is_finite() || !h.is_finite() {
            return Err(EngineError::Failed {
                id: "node.resize".to_string(),
                message: "a size is two numbers".to_string(),
            });
        }
        if w <= 0.0 || h <= 0.0 {
            return Err(EngineError::Failed {
                id: "node.resize".to_string(),
                message: "a node with no area cannot be drawn".to_string(),
            });
        }
        let resized = Rect::new(rect.x, rect.y, w, h);
        if let Some(node) = session.document_mut()?.node_mut(id) {
            node.rect = Some(resized);
        }
        Ok(Outcome::changed(format!("resized the node `{id}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id, "w": w, "h": h })))
    }
}

/// **Delete** a node.
///
/// The node goes out of the document and its **edges** go with it: an
/// edge to a node that is not there is an edge to nothing, and a
/// document that keeps them says a clip plays a source that is gone.
///
/// The undo brings it back, edges and all: the history keeps the
/// document as it was.
#[derive(Command)]
#[command(id = "node.delete", area = "node", icon = "minus", menu("Node"), mutates, undoable)]
pub struct NodeDelete {
    /// The node.
    pub node: NodeRef,
}

impl NodeDelete {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        let Some(node) = session.document().node(id) else {
            return Err(EngineError::Failed {
                id: "node.delete".to_string(),
                message: format!("there is no node `{id}`"),
            });
        };
        if session.document().is_locked(node) {
            return Err(EngineError::Failed {
                id: "node.delete".to_string(),
                message: format!("the node `{id}` is locked"),
            });
        }
        let removed = session.document_mut()?.remove_node(id);
        Ok(Outcome::changed(format!("deleted the node `{id}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id, "removed": removed })))
    }
}

/// **Delete** the selection.
///
/// One command and so **one** undo step: a person who deletes twenty
/// nodes and undoes it expects the twenty nodes to come back, and not
/// twenty undos.
#[derive(Command)]
#[command(id = "select.delete", area = "select", icon = "minus", menu("Select"), mutates, undoable)]
pub struct DeleteSelection {}

impl DeleteSelection {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let selected = session.selected_ids();
        if selected.is_empty() {
            return Err(EngineError::Failed {
                id: "select.delete".to_string(),
                message: "nothing is selected".to_string(),
            });
        }
        let mut deleted = 0usize;
        for id in selected {
            if session.document_mut()?.remove_node(id) {
                deleted += 1;
            }
        }
        Ok(Outcome::changed(format!("deleted {deleted} of the selected nodes"))
            .with_data(craftkit_sdk::serde_json::json!({ "deleted": deleted })))
    }
}

/// **Move** the selection.
///
/// The selection is the session's state, and a person means "the things
/// I picked" when they say "move these". So the command takes no node:
/// it takes the selection, and moves every node in it that has a
/// place.
///
/// It is **one** command and so **one** undo step: a person who moves
/// twenty nodes and undoes it expects the twenty nodes to come back,
/// and not twenty undos.
///
/// A node with **no place** is left alone: a clip in a sound document
/// is at a time and not at a place, and the command does not invent
/// one.
#[derive(Command)]
#[command(id = "select.move", area = "select", icon = "move", menu("Select"), mutates, undoable)]
pub struct MoveSelection {
    /// How far it goes, across.
    pub x: Number,
    /// How far it goes, up.
    pub y: Number,
}

impl MoveSelection {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let x = self.x.0;
        let y = self.y.0;
        if !x.is_finite() || !y.is_finite() {
            return Err(EngineError::Failed {
                id: "select.move".to_string(),
                message: "a place is two numbers".to_string(),
            });
        }
        // The places are read first and the document is changed after:
        // the document cannot be borrowed and written at the same time,
        // and a list of places is a list of places.
        let places: Vec<(u64, Rect)> = session
            .selected_nodes()
            .iter()
            .filter_map(|node| node.rect.map(|rect| (node.id, rect)))
            .collect();
        // One locked node refuses the whole move: a move that left the
        // locked ones behind would be a move the person did not ask
        // for.
        if let Some(locked) =
            session.selected_nodes().into_iter().find(|node| session.document().is_locked(node))
        {
            return Err(EngineError::Failed {
                id: "select.move".to_string(),
                message: format!("the node `{}` is locked", locked.id),
            });
        }
        let selected = session.selected_ids().len();
        if selected == 0 {
            return Err(EngineError::Failed {
                id: "select.move".to_string(),
                message: "nothing is selected".to_string(),
            });
        }
        let mut moved = 0usize;
        for (id, rect) in places {
            let place = Rect::new(rect.x + x, rect.y + y, rect.w, rect.h);
            if let Some(node) = session.document_mut()?.node_mut(id) {
                node.rect = Some(place);
            }
            moved += 1;
        }
        let still = selected - moved;
        Ok(Outcome::changed(format!("moved {moved} of the selected nodes"))
            .with_data(craftkit_sdk::serde_json::json!({ "moved": moved, "without_place": still })))
    }
}

/// **Bring** a node to the front.
///
/// The **order of the tree is the order of the drawing**: a node that
/// is drawn later is on top. So bringing a node to the front is moving
/// it to the end of the list of its brothers, and the command says so.
///
/// The command does not say "it was already at the front": it says what
/// it did, and a command that did nothing in silence is a command a
/// person cannot trust.
#[derive(Command)]
#[command(id = "node.front", area = "node", icon = "front", menu("Node"), mutates, undoable)]
pub struct NodeFront {
    /// The node.
    pub node: NodeRef,
}

impl NodeFront {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        if session.document().node(id).is_none() {
            return Err(EngineError::Failed {
                id: "node.front".to_string(),
                message: format!("there is no node `{id}`"),
            });
        }
        session.document_mut()?.bring_to_front(id);
        Ok(Outcome::changed(format!("the node `{id}` is at the front"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id })))
    }
}

/// **Send** a node to the back.
///
/// The other end of the same order: a node that is drawn first is
/// behind everything that is drawn after it.
#[derive(Command)]
#[command(id = "node.back", area = "node", icon = "back", menu("Node"), mutates, undoable)]
pub struct NodeBack {
    /// The node.
    pub node: NodeRef,
}

impl NodeBack {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        if session.document().node(id).is_none() {
            return Err(EngineError::Failed {
                id: "node.back".to_string(),
                message: format!("there is no node `{id}`"),
            });
        }
        session.document_mut()?.send_to_back(id);
        Ok(Outcome::changed(format!("the node `{id}` is at the back"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id })))
    }
}

/// **Hide** a node.
///
/// A hidden node is in the document and not on the screen: it is not
/// drawn and it is not picked. Hiding a group hides what is in it.
///
/// Before this, the only way to have a thing that was in the document
/// and not on the screen was to take it **out** of the document, and
/// taking it out loses it.
#[derive(Command)]
#[command(id = "node.hide", area = "node", icon = "eye", menu("Node"), mutates, undoable)]
pub struct NodeHide {
    /// The node to hide.
    pub node: NodeRef,
}

impl NodeHide {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        if session.document().node(id).is_none() {
            return Err(EngineError::Failed {
                id: "node.hide".to_string(),
                message: format!("there is no node `{id}`"),
            });
        }
        if let Some(node) = session.document_mut()?.node_mut(id) {
            node.hidden = true;
        }
        Ok(Outcome::changed(format!("hid the node `{id}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id })))
    }
}

/// **Lock** a node.
///
/// A locked node is in the document and cannot be changed: it cannot
/// be moved, resized or deleted. Locking a **layer** locks everything
/// on it, because the layer is the thing that is locked.
///
/// It is not the same as hiding: a hidden node cannot be seen and a
/// locked node cannot be touched, and a node can be one without being
/// the other.
#[derive(Command)]
#[command(id = "node.lock", area = "node", icon = "lock", menu("Node"), mutates, undoable)]
pub struct NodeLock {
    /// The node.
    pub node: NodeRef,
}

impl NodeLock {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        if session.document().node(id).is_none() {
            return Err(EngineError::Failed {
                id: "node.lock".to_string(),
                message: format!("there is no node `{id}`"),
            });
        }
        if let Some(node) = session.document_mut()?.node_mut(id) {
            node.locked = true;
        }
        Ok(Outcome::changed(format!("locked the node `{id}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id })))
    }
}

/// **Unlock** a node.
///
/// The opposite of locking, and a command of its own: a boolean says
/// "yes" or "no" instead of saying what to do.
#[derive(Command)]
#[command(id = "node.unlock", area = "node", icon = "unlock", menu("Node"), mutates, undoable)]
pub struct NodeUnlock {
    /// The node.
    pub node: NodeRef,
}

impl NodeUnlock {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        if session.document().node(id).is_none() {
            return Err(EngineError::Failed {
                id: "node.unlock".to_string(),
                message: format!("there is no node `{id}`"),
            });
        }
        if let Some(node) = session.document_mut()?.node_mut(id) {
            node.locked = false;
        }
        Ok(Outcome::changed(format!("unlocked the node `{id}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id })))
    }
}

/// **Show** a node again.
///
/// The opposite of hiding, and a command of its own: a command that hid
/// and showed in one would need a parameter to say which, and a
/// parameter that is a boolean is a parameter that says "yes" or "no"
/// instead of saying what to do.
#[derive(Command)]
#[command(id = "node.show", area = "node", icon = "eye", menu("Node"), mutates, undoable)]
pub struct NodeShow {
    /// The node to show.
    pub node: NodeRef,
}

impl NodeShow {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.node.0;
        if session.document().node(id).is_none() {
            return Err(EngineError::Failed {
                id: "node.show".to_string(),
                message: format!("there is no node `{id}`"),
            });
        }
        if let Some(node) = session.document_mut()?.node_mut(id) {
            node.hidden = false;
        }
        Ok(Outcome::changed(format!("showed the node `{id}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": id })))
    }
}

/// Mute or unmute a node.
///
/// The node may be given as an **id** or as a **name**: one parameter, two
/// spellings, and the type says so. The field is an `Either`, the
/// declaration says the pair is required and neither half is, and the body
/// is handed whichever one arrived.
#[derive(Command)]
#[command(
    id = "node.mute",
    area = "node",
    icon = "mute",
    menu("Node"),
    mutates,
    undoable,
    enabled = has_nodes
)]
pub struct NodeMute {
    /// The node's id, or its name.
    #[param(or = "node_name")]
    pub node: Either<NodeRef, Text>,
    /// True to mute, false to unmute. The opposite of the node's own state
    /// when it is not given.
    pub muted: Option<Bool>,
}

impl NodeMute {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = match &self.node {
            Either::Left(NodeRef(id)) => *id,
            Either::Right(Text(name)) => match session.document().node_by_name(name) {
                Some(node) => node.id,
                None => {
                    return Err(EngineError::Failed {
                        id: "node.mute".to_string(),
                        message: format!("there is no node called `{name}`"),
                    });
                }
            },
        };
        let muted = match self.muted {
            Some(Bool(muted)) => muted,
            None => match session.document().node(id) {
                Some(node) => !node.muted,
                None => {
                    return Err(EngineError::Failed {
                        id: "node.mute".to_string(),
                        message: format!("there is no node with id {id}"),
                    });
                }
            },
        };
        let Some(node) = session.document_mut()?.node_mut(id) else {
            return Err(EngineError::Failed {
                id: "node.mute".to_string(),
                message: format!("there is no node with id {id}"),
            });
        };
        node.muted = muted;
        let message = if muted { "muted" } else { "unmuted" };
        Ok(Outcome::changed(message).with_data(craftkit_sdk::serde_json::json!({ "id": id })))
    }
}

/// Whether there is anything to mute.
fn has_nodes(session: &Session) -> bool {
    !session.document().nodes.is_empty()
}

/// A command that exists only while the program runs.
///
/// There is no macro here: a command made at run time has no struct to
/// derive from. It is **declared** all the same — the SDK writes the
/// fields, and the body reads its parameter with the SDK's reader, so
/// the kind and the bound are the SDK's and not this program's.
///
/// What is left for the caller is what is its own: the icon, and the
/// fact that this command does not go in the journal.
pub fn runtime_echo() -> CommandSpec {
    let mut command = CommandSpec::dynamic(
        "runtime.echo",
        "Echo",
        "runtime",
        "Say the text back.",
        vec![ParamDoc::dynamic("text", Doc::Text, true, "What to say.")],
        |_session, params| {
            let text = params.param::<Text>("text", "runtime.echo")?;
            match text.0.trim() {
                "" => Err(EngineError::Failed {
                    id: "runtime.echo".to_string(),
                    message: "there was no text".to_string(),
                }),
                text => Ok(Outcome::new(text.to_string())),
            }
        },
    );
    command.icon = "echo";
    command.journal = false;
    command
}

/// Put the selected nodes in a group.
///
/// The **selection** is the session's state, and this is what a person
/// does with it: pick two things, and put them in a box. The group is a
/// node, and the nodes go into it.
#[derive(Command)]
#[command(id = "node.group", area = "node", icon = "group", menu("Node"), mutates, undoable)]
pub struct NodeGroup {}

impl NodeGroup {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let selected = session.selected_ids();
        if selected.len() < 2 {
            return Err(EngineError::Failed {
                id: "node.group".to_string(),
                message: "select two nodes or more, and then group them".to_string(),
            });
        }
        // The group's box is the box of what is in it — and a node that
        // has no place contributes nothing to it. A group of sound clips
        // is a group with no box, and that is right: a clip is at a time.
        let mut bounds: Option<Rect> = None;
        for id in &selected {
            let Some(node) = session.document().node(*id) else { continue };
            let Some(rect) = node.rect else { continue };
            bounds = Some(match bounds {
                None => rect,
                Some(bounds) => Rect::new(
                    bounds.x.min(rect.x),
                    bounds.y.min(rect.y),
                    (bounds.w + bounds.x).max(rect.x + rect.w) - bounds.x,
                    (bounds.h + bounds.y).max(rect.y + rect.h) - bounds.y,
                ),
            });
        }
        let rect = bounds;
        let group = session.document_mut()?.add_node("group", "core.group", rect);
        let mut moved = 0;
        for id in selected {
            let Some(node) = session.document_mut()?.take_node(id) else { continue };
            if let Some(parent) = session.document_mut()?.node_mut(group) {
                parent.add_child(node);
                moved += 1;
            }
        }
        Ok(Outcome::changed(format!("grouped {moved} node(s)"))
            .with_data(craftkit_sdk::serde_json::json!({ "id": group, "grouped": moved })))
    }
}

/// The panel that shows the document's nodes.
///
/// A panel is **data**: an id, a label and the commands it shows. The
/// ecosystem checks that every command it names is there, so a panel cannot
/// point at a command that does not exist.
#[derive(Panel)]
#[panel(id = "panel.nodes", label = "Nodes", layer = "core", commands("node.add", "node.mute", "node.group"))]
pub struct NodesPanel;

/// Save the document to a file.
///
/// The **newest** format writes it, and the file says which format wrote
/// it, so a program that only knows an older one can still read it — after
/// the steps.
#[derive(Command)]
#[command(id = "doc.save", area = "doc", icon = "save", menu("File"), mutates, undoable)]
pub struct DocSave {
    /// Where to write it.
    pub path: Text,
}

impl DocSave {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let path = self.path.0.clone();
        let Some(format) = craftkit_sdk::format::newest_format(session.formats(), "craftkit") else {
            return Err(EngineError::Failed {
                id: "doc.save".to_string(),
                message: "this program has no format to write".to_string(),
            });
        };
        // The document is checked against the kit's own bounds: a file
        // that cannot be read back is not a file.
        session
            .document()
            .check_bounds()
            .map_err(|message| EngineError::Failed { id: "doc.save".to_string(), message })?;
        let value = craftkit_sdk::format::write_document(session.document(), format);
        let text =
            craftkit_sdk::serde_json::to_string_pretty(&value).map_err(|error| EngineError::Failed {
                id: "doc.save".to_string(),
                message: format!("the document could not be written: {error}"),
            })?;
        std::fs::write(&path, text).map_err(|error| EngineError::Failed {
            id: "doc.save".to_string(),
            message: format!("`{path}` could not be written: {error}"),
        })?;
        Ok(Outcome::changed(format!("wrote `{path}`"))
            .with_data(craftkit_sdk::serde_json::json!({ "path": path, "format": format.tag })))
    }
}

/// Open a document from a file.
///
/// The file says which format wrote it. If this program knows that version,
/// the file is read as it is; if it knows an older one, the file is
/// **migrated forward** first; if the file is from a **newer** program,
/// it is read with the newest reader here, the fields this program does
/// not understand are **kept**, and the program says so out loud.
/// The most bytes a **document** file may hold.
///
/// A document is a tree of nodes with payloads, and this is more than
/// any document needs: it is this program's number, and another program
/// may have another one.
const MAX_DOCUMENT_FILE_BYTES: craftkit_sdk::files::ByteLimit = 16 * 1024 * 1024;

/// The most bytes a **bundle** may hold.
///
/// A bundle carries the document and the files it needs — a sound, a
/// picture — so its limit is bigger than a document's.
const MAX_BUNDLE_FILE_BYTES: craftkit_sdk::files::ByteLimit = 256 * 1024 * 1024;

#[derive(Command)]
#[command(id = "doc.open", area = "doc", icon = "open", menu("File"), mutates, undoable)]
pub struct DocOpen {
    /// Where to read it from.
    pub path: Text,
}

impl DocOpen {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let path = self.path.0.clone();
        // The file is read **within a limit**: the limit is this
        // program's, and it is checked before the read.
        let text =
            craftkit_sdk::files::read_text_bounded(std::path::Path::new(&path), MAX_DOCUMENT_FILE_BYTES)
                .map_err(|message| EngineError::Failed { id: "doc.open".to_string(), message })?;
        let value: craftkit_sdk::serde_json::Value =
            craftkit_sdk::serde_json::from_str(&text).map_err(|error| EngineError::Failed {
                id: "doc.open".to_string(),
                message: format!("`{path}` is not a document: {error}"),
            })?;
        let (document, forward) =
            craftkit_sdk::format::read_document_noting(&value, session.formats(), session.migrations())
                .map_err(|message| EngineError::Failed {
                    id: "doc.open".to_string(),
                    message: format!("`{path}` was refused: {message}"),
                })?;
        let name = document.name.clone();
        let nodes = document.nodes.len();
        *session.document_mut()? = document;
        let message = match forward {
            Some(version) => format!(
                "opened `{path}` (written by a newer program, version {version}; the parts this \
                 program does not understand were kept)"
            ),
            None => format!("opened `{path}`"),
        };
        Ok(Outcome::changed(message)
            .with_data(craftkit_sdk::serde_json::json!({ "path": path, "name": name, "nodes": nodes })))
    }
}

/// Write the document and the files it needs into a **bundle**.
///
/// The bundle is the document and its files in one file: the assets the
/// document names, and the streams of its nodes. The files are read from
/// the directory they are relative to, and a file that is not there is
/// refused by name — a bundle that is missing a file is not a bundle.
#[derive(Command)]
#[command(id = "doc.save.bundle", area = "doc", icon = "save", menu("File"), mutates, undoable)]
pub struct DocSaveBundle {
    /// Where to write the bundle.
    pub path: Text,
    /// The directory the files are relative to.
    pub from: Text,
}

impl DocSaveBundle {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let path = self.path.0.clone();
        let from = self.from.0.clone();
        let mut files: Vec<craftkit_sdk::bundle::File> = Vec::new();
        let mut wanted: Vec<String> =
            session.document().assets.iter().map(|asset| asset.path.clone()).collect();
        for node in session.document().walk() {
            match node.stream.clone() {
                Some(stream) if !wanted.contains(&stream) => wanted.push(stream),
                _ => {}
            }
        }
        for name in wanted {
            let source = std::path::Path::new(&from).join(&name);
            // The file is read **within a limit**, like every other file
            // this program reads.
            let bytes = craftkit_sdk::files::read_bounded(&source, MAX_BUNDLE_FILE_BYTES)
                .map_err(|message| EngineError::Failed { id: "doc.save.bundle".to_string(), message })?;
            files.push(craftkit_sdk::bundle::File::new(name, bytes));
        }
        let bytes =
            craftkit_sdk::bundle::write(session.document(), files, session.formats(), session.migrations())
                .map_err(|message| EngineError::Failed {
                id: "doc.save.bundle".to_string(),
                message: format!("the bundle could not be written: {message}"),
            })?;
        std::fs::write(&path, bytes).map_err(|error| EngineError::Failed {
            id: "doc.save.bundle".to_string(),
            message: format!("`{path}` could not be written: {error}"),
        })?;
        let count = session.document().assets.len();
        Ok(Outcome::changed(format!("wrote `{path}` ({count} file(s))"))
            .with_data(craftkit_sdk::serde_json::json!({ "path": path, "assets": count })))
    }
}

/// Open a **bundle**: the document and the files it needs.
///
/// The files are written into the directory they are relative to, so that
/// the document's paths mean something on this machine as well.
#[derive(Command)]
#[command(id = "doc.open.bundle", area = "doc", icon = "open", menu("File"), mutates, undoable)]
pub struct DocOpenBundle {
    /// Where to read the bundle from.
    pub path: Text,
    /// The directory the files are relative to.
    pub into: Text,
}

impl DocOpenBundle {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let path = self.path.0.clone();
        let into = self.into.0.clone();
        // The bundle is read **within a limit**: a bundle may hold
        // media, so its limit is bigger than a document's, and it is
        // this program's number.
        let bytes = craftkit_sdk::files::read_bounded(std::path::Path::new(&path), MAX_BUNDLE_FILE_BYTES)
            .map_err(|message| EngineError::Failed { id: "doc.open.bundle".to_string(), message })?;
        let bundle = craftkit_sdk::bundle::read(&bytes, session.formats(), session.migrations()).map_err(
            |message| EngineError::Failed {
                id: "doc.open.bundle".to_string(),
                message: format!("`{path}` was refused: {message}"),
            },
        )?;
        for file in &bundle.files {
            let target = std::path::Path::new(&into).join(&file.path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|error| EngineError::Failed {
                    id: "doc.open.bundle".to_string(),
                    message: format!("`{}` could not be made: {error}", parent.display()),
                })?;
            }
            std::fs::write(&target, &file.bytes).map_err(|error| EngineError::Failed {
                id: "doc.open.bundle".to_string(),
                message: format!("`{}` could not be written: {error}", target.display()),
            })?;
        }
        let name = bundle.document.name.clone();
        let nodes = bundle.document.nodes.len();
        let files = bundle.files.len();
        *session.document_mut()? = bundle.document;
        Ok(Outcome::changed(format!("opened `{path}` ({files} file(s))")).with_data(
            craftkit_sdk::serde_json::json!({
                "path": path,
                "name": name,
                "nodes": nodes,
                "files": files,
            }),
        ))
    }
}

/// Take a picture of the document.
///
/// This is the kit's **painting seam** at work: every kind of node draws
/// itself, and the picture is what it drew. Nothing here knows what a
/// rectangle is — the canvas is given the drawing, and the drawing comes
/// from the kind.
///
/// There is **no font** in this kit: it has the metrics of a typeface
/// and not its glyphs, so text is drawn as the boxes it would occupy.
/// The picture says *there is text here*, and not what it says.
#[derive(Command)]
#[command(id = "doc.snapshot", area = "doc", icon = "camera", menu("File"))]
pub struct DocSnapshot {
    /// Where to write the picture.
    pub path: Text,
    /// How wide the picture is, in pixels.
    pub width: Option<craftkit_sdk::Number>,
    /// How tall the picture is, in pixels.
    pub height: Option<craftkit_sdk::Number>,
    /// The directory the files are relative to.
    ///
    /// A node's **stream** is a name, and the name is relative to
    /// something: the folder the document was opened from, or the folder
    /// the bundle was written beside.
    pub from: Option<Text>,
}

impl DocSnapshot {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let path = self.path.0.clone();
        let width = self.width.map_or(800.0, |width| width.0);
        let height = self.height.map_or(600.0, |height| height.0);
        if !width.is_finite() || !height.is_finite() || width < 1.0 || height < 1.0 {
            return Err(EngineError::Failed {
                id: "doc.snapshot".to_string(),
                message: "the picture has no size".to_string(),
            });
        }
        let width = width as usize;
        let height = height as usize;
        // The picture shows **all** of the document: the camera is
        // worked out from the bounds of the document and the size that
        // was asked for. The session's own camera is not moved — a
        // picture made for somebody else must not move what somebody
        // else is looking through — but it is not the camera the
        // picture is seen through either, because a document that is
        // a thousand units from the origin is not in a picture of the
        // origin.
        // The bounds ask the **kinds** where their nodes are, so that a
        // document whose geometry is derived — a timeline, a diagram —
        // is framed by what is really there.
        let camera = match session.bounds() {
            Some(bounds) => craftkit_sdk::Camera::framing(bounds, width as f64, height as f64),
            None => *session.camera(),
        };
        let mut raster = craftkit_raster::Raster::new(width, height, camera)
            .map_err(|message| EngineError::Failed { id: "doc.snapshot".to_string(), message })?;
        // The **kit** draws: a node that is hidden is not drawn, and a
        // node whose kind is not linked in is not drawn.
        session.paint(&mut raster);
        // The pictures are drawn too: the bytes are in the files, and the
        // decoder is the family's own.
        let mut skipped: Vec<String> = Vec::new();
        let mut drawn = 0;
        for node in session.document().walk() {
            let Some(stream) = node.stream.clone() else { continue };
            let Some(format) = node.data.get("format").and_then(|format| format.as_str()) else { continue };
            let Some(rect) = node.rect else { continue };
            let file = match &self.from {
                Some(from) => std::path::Path::new(&from.0).join(&stream),
                None => std::path::Path::new(&stream).to_path_buf(),
            };
            match draw_picture(&mut raster, &file, format, rect) {
                Ok(()) => drawn += 1,
                Err(message) => skipped.push(message),
            }
        }
        let png = raster.image().to_png();
        std::fs::write(&path, png).map_err(|error| EngineError::Failed {
            id: "doc.snapshot".to_string(),
            message: format!("`{path}` could not be written: {error}"),
        })?;
        Ok(Outcome::new(format!("wrote `{path}`")).with_data(craftkit_sdk::serde_json::json!({
            "path": path,
            "width": width,
            "height": height,
            "pictures": drawn,
            "skipped": skipped,
        })))
    }
}

/// Draw a picture into the picture.
///
/// The bytes are in the file, the pixels are in the decoder, and the
/// place is the node's own rectangle. A picture that cannot be decoded
/// is **reported** and not drawn: the snapshot is of the document, and a
/// broken picture is not a reason to refuse the whole of it.
fn draw_picture(
    raster: &mut craftkit_raster::Raster,
    file: &std::path::Path,
    format: &str,
    rect: craftkit_sdk::Rect,
) -> Result<(), String> {
    use craftkit_sdk::picture::{MAX_PICTURE_BYTES, MAX_PICTURE_DECODE_BYTES, MAX_PICTURE_PIXELS};
    // The file is read within a bound, and the picture is decoded within
    // the **kit's** bounds: the canvas cannot draw a picture larger than
    // the raster's own, and a decoder's default limit is a limit on one
    // call and not on the program's memory.
    let bytes = craftkit_sdk::files::read_bounded(file, MAX_PICTURE_BYTES)?;
    match format {
        "jpeg" => {
            let mut limits = craftkit_jpeg::Limits::default();
            limits.max_pixels = MAX_PICTURE_PIXELS;
            limits.max_alloc = MAX_PICTURE_DECODE_BYTES;
            let decoded = craftkit_jpeg::decode(&bytes, &limits, None)
                .map_err(|error| format!("`{}` could not be decoded: {error}", file.display()))?;
            let samples: Vec<u8> = match &decoded.samples {
                craftkit_jpeg::Samples::U8(samples) => samples.clone(),
                craftkit_jpeg::Samples::U16(samples) => {
                    samples.iter().map(|sample| (sample >> 8) as u8).collect()
                }
            };
            raster.blit(&samples, decoded.width, decoded.height, decoded.components, rect);
            Ok(())
        }
        "png" => {
            let limits = craftkit_png::Limits { max_output: MAX_PICTURE_BYTES as usize };
            let picture = craftkit_png::read(&bytes, &limits)
                .map_err(|error| format!("`{}` could not be decoded: {error}", file.display()))?;
            // The **pixels** are the bound too: a picture of one sample a
            // pixel is fewer bytes than a picture of four, and the canvas
            // holds four a pixel.
            let pixels = u64::from(picture.width) * u64::from(picture.height);
            if pixels == 0 || pixels > MAX_PICTURE_PIXELS {
                return Err(format!(
                    "`{}` holds {pixels} pixels, and the limit is {MAX_PICTURE_PIXELS}",
                    file.display()
                ));
            }
            raster.blit(&picture.samples, picture.width, picture.height, picture.channels, rect);
            Ok(())
        }
        other => Err(format!("`{}` is a `{other}`, and this snapshot reads JPEG and PNG", file.display())),
    }
}
