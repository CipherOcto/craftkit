//! The **symbol**: a reusable instance, and the instance is what is on
//! the canvas.
//!
//! A symbol is **art that is not on the canvas** and a **node that is**.
//! The art is the **definition** — a node of the kind `vector.symbol`,
//! which has no place and is not drawn — and the instance is the node
//! of the kind `vector.symbol.instance` that is drawn, that is picked,
//! and that carries the transform that says where the art is put.
//!
//! # The instance is the thing
//!
//! The upstream keeps a **registry** of symbols beside the document and
//! a node kind that names one of them. Here the definition is a **node
//! of the document**: the art is in the document, it is named, and an
//! instance **refers** to it. Nothing is copied into the instance: the
//! art is looked up when the instance is drawn, so a change to the
//! definition is a change to every instance of it.
//!
//! And the art of a definition is **not drawn**: a definition is a node
//! with no place, and the tree's rule says that a node with no place is
//! not on a canvas.
//!
//! # The names
//!
//! A symbol is named, and the name is **unique**: an instance names a
//! symbol, and a name that is not known is **refused by name**.
//!
//! # The rules
//!
//! - A **path** becomes a symbol by `vector.symbol.define`: the node
//!   becomes the definition, it is named, and it loses its place.
//! - An **instance** is put on the canvas by `vector.symbol.instance`,
//!   and the art's **centre** goes to the point that is named.
//! - A symbol that is **not there** is refused by name, and so is a
//!   name that is **already taken**.
//! - An instance whose symbol has gone **draws nothing** and is **not
//!   picked**: it says so in the plan rather than pretending.
//!
//! # What the port found
//!
//! - **The upstream keeps the symbols beside the document**, in a
//!   registry the document holds, and it has commands for **renaming**
//!   a symbol, for its **registration**, its **export type**, its
//!   **nine-slice** guides and whether it is **dynamic**. Here a symbol
//!   is a node, and it is named and nothing else.
//! - **The upstream's symbol.new takes the selection** and replaces it
//!   with an instance, unless the art is kept. Here the definition and
//!   the instance are **two commands**, and the art that becomes a
//!   definition leaves the canvas.
//! - **The upstream measures a missing instance** as the square about
//!   the origin. Here an instance whose symbol is gone has **no
//!   place**, and the plan says so.
//!
//! # What it does not do
//!
//! - **There is no registration, no export type, no nine-slice and no
//!   dynamic symbol**: a symbol here is art and a name.
//! - **There is no editing of the instance's art**: the art belongs to
//!   the definition, and changing it changes every instance.
//! - **An instance inside a clipping mask is not clipped**: the mask
//!   clips paths, and an instance is not a path.

use craftkit_derive::NodeKind;
use craftkit_derive::commands;

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{
    BlendMode, Canvas, Document, EngineError, Fill, FormatValue, Node, NodeRef, Number, Outcome, Path, Point,
    Session, Stroke, Text,
};

use crate::VectorNode;
use crate::geom;

/// The kind of a **symbol**: the definition, which is not on the canvas.
#[derive(NodeKind)]
#[node_kind(kind = "vector.symbol", label = "Symbol", layer = "vector", evaluates)]
pub struct VectorSymbolKind;

impl VectorSymbolKind {
    /// How a symbol is drawn: it is not drawn. A definition is a node
    /// with no place, and what is on the canvas is the **instance**.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn Canvas) {}

    /// Whether a point is inside a symbol: it is not, because a symbol
    /// is not on the canvas.
    fn hit(_node: &Node, _document: &Document, _point: Point) -> bool {
        false
    }

    /// What a symbol **means**: the art it holds.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let vector = VectorNode::from_json(&node.data).ok()?;
        let segments: usize = vector.path.subpaths.iter().map(|subpath| subpath.segments.len()).sum();
        Some(json!({
            "area": geom::area(&vector.placed()),
            "segments": segments,
            "contours": vector.path.subpaths.len(),
        }))
    }
}

/// The kind of a symbol **instance**: what is on the canvas.
#[derive(NodeKind)]
#[node_kind(kind = "vector.symbol.instance", label = "Symbol instance", layer = "vector", evaluates, place)]
pub struct VectorSymbolInstanceKind;

impl VectorSymbolInstanceKind {
    /// How an instance is drawn: the art of the symbol it names, put
    /// where the instance says.
    fn paint(node: &Node, document: &Document, canvas: &mut dyn Canvas) {
        let Ok(instance) = Instance::from_json(&node.data) else { return };
        let Some((path, fill, stroke, world)) = art_of(document, &instance) else { return };
        // The **appearance** wins over the art's own colours, as it does
        // for a path: an appearance is the kit's own and it is shared.
        let (fill, stroke, blend) = match document.appearance_of(node) {
            Some(appearance) => (appearance.fill, appearance.stroke, appearance.blend),
            None => (fill, stroke, BlendMode::Normal),
        };
        canvas.path(&world.transform_path(&path), fill, blend, stroke);
    }

    /// Whether a point is inside an instance: inside the art it shows.
    fn hit(node: &Node, document: &Document, point: Point) -> bool {
        let Ok(instance) = Instance::from_json(&node.data) else { return false };
        let Some((path, _fill, _stroke, world)) = art_of(document, &instance) else { return false };
        // The point is in the **world**, and the art is in its own
        // place: the point is moved back before it is tested.
        let Some(inverse) = world.inverse() else { return false };
        let local = inverse.apply(point);
        path.subpaths.iter().any(|subpath| crate::polygon_contains(&geom::flatten(subpath, 0.05), local))
    }

    /// Where an instance **is**: the box of the art it shows.
    ///
    /// The box is **derived** and not the one the document holds: the
    /// art belongs to the symbol, and a change to the symbol is a
    /// change to every instance of it — so the place the document gave
    /// the instance would go stale the moment the symbol moved.
    fn place(node: &Node, document: &Document) -> Option<craftkit_sdk::Rect> {
        let instance = Instance::from_json(&node.data).ok()?;
        let (path, _fill, _stroke, world) = art_of(document, &instance)?;
        Some(geom::bounds(&world.transform_path(&path)))
    }

    /// What an instance **means**: the art it shows, and the symbol it
    /// is missing, if it is missing one.
    fn evaluate(node: &Node, document: &Document) -> Option<Json> {
        let instance = Instance::from_json(&node.data).ok()?;
        let found = art_of(document, &instance);
        let (area, segments, contours) = match &found {
            Some((path, _fill, _stroke, world)) => {
                let placed = world.transform_path(path);
                let segments: usize = placed.subpaths.iter().map(|subpath| subpath.segments.len()).sum();
                (geom::area(&placed), segments, placed.subpaths.len())
            }
            None => (0.0, 0, 0),
        };
        Some(json!({
            "symbol": instance.symbol,
            "missing": found.is_none(),
            "area": area,
            "segments": segments,
            "contours": contours,
        }))
    }
}

/// The payload of a symbol **instance**.
#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    /// The **name** of the symbol the instance shows.
    pub symbol: String,
    /// Where the instance puts the art.
    pub transform: geom::Matrix,
}

impl FormatValue for Instance {
    fn to_json(&self) -> Json {
        json!({
            "symbol": self.symbol,
            "transform": self.transform.to_json(),
        })
    }

    fn from_json(value: &Json) -> Result<Self, String> {
        let symbol = value
            .get("symbol")
            .and_then(|symbol| symbol.as_str())
            .ok_or_else(|| "an instance names a symbol".to_string())?
            .to_string();
        // An instance written before the **transform** was in the
        // payload has none, and an instance with no transform puts the
        // art where the symbol drew it.
        let transform = match value.get("transform") {
            Some(transform) if !transform.is_null() => geom::Matrix::from_json(transform)?,
            _ => geom::Matrix::identity(),
        };
        Ok(Instance { symbol, transform })
    }
}

/// The **definition** a name names, if the document has one.
fn symbol_node<'a>(document: &'a Document, name: &str) -> Option<&'a Node> {
    document.walk().find(|node| node.kind == "vector.symbol" && node.name == name)
}

/// The **art** of the symbol an instance names: its path, its paint and
/// the **world** the instance puts it in.
///
/// The world is the definition's own transform and then the instance's:
/// the art is where the definition drew it, and the instance says where
/// that is.
fn art_of(document: &Document, instance: &Instance) -> Option<(Path, Fill, Option<Stroke>, geom::Matrix)> {
    let node = symbol_node(document, &instance.symbol)?;
    let vector = VectorNode::from_json(&node.data).ok()?;
    let path = crate::paths::modified(&vector.path, &vector.modifiers);
    let world = vector.transform.then(&instance.transform);
    Some((path, vector.fill, vector.stroke, world))
}

/// The **symbols** the document holds, and the **instances** of them.
fn the_symbols(session: &Session) -> (Vec<Json>, Vec<Json>) {
    let document = session.document();
    let mut symbols = Vec::new();
    let mut instances = Vec::new();
    for node in document.walk() {
        match node.kind.as_str() {
            "vector.symbol" => {
                let vector = VectorNode::from_json(&node.data).ok();
                let area = vector.as_ref().map(|vector| geom::area(&vector.placed())).unwrap_or(0.0);
                let count = document
                    .walk()
                    .filter(|other| {
                        other.kind == "vector.symbol.instance"
                            && Instance::from_json(&other.data)
                                .map(|instance| instance.symbol == node.name)
                                .unwrap_or(false)
                    })
                    .count();
                symbols.push(json!({
                    "id": node.id,
                    "name": node.name,
                    "area": area,
                    "instances": count,
                }));
            }
            "vector.symbol.instance" => {
                let instance = Instance::from_json(&node.data).ok();
                let name = instance.as_ref().map(|instance| instance.symbol.clone()).unwrap_or_default();
                let missing = symbol_node(document, &name).is_none();
                instances.push(json!({
                    "id": node.id,
                    "symbol": name,
                    "missing": missing,
                    "box": instance.as_ref()
                        .and_then(|instance| art_of(document, instance))
                        .map(|(path, _fill, _stroke, world)| {
                            let rect = geom::bounds(&world.transform_path(&path));
                            json!({ "x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h })
                        })
                        .unwrap_or(Json::Null),
                }));
            }
            _ => {}
        }
    }
    (symbols, instances)
}

commands! {
    /// **Define** a symbol from a path.
    ///
    /// The path becomes the **definition**: it is named, it is of the
    /// kind `vector.symbol`, and it loses its place — it is not on the
    /// canvas any more. What is on the canvas is the **instance**, and
    /// `vector.symbol.instance` puts one there.
    ///
    /// The name must be **unique**: a name that is taken is refused.
    vector.symbol.define {
        area: "vector",
        layer: "vector",
        icon: "symbol",
        mutates,
        undoable,
        menu: ("Arrange", "Symbol"),
        params: {
            /// The path that becomes the symbol.
            path: NodeRef,
            /// The name of the symbol.
            name: Text,
        },
        run: {
            let id = "vector.symbol.define".to_string();
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a symbol is named".to_string(),
                });
            }
            // The path must be a path: a symbol is not one, and the
            // path commands do not touch a symbol.
            let vector = crate::vector_of(session, self.path.0)?;
            if symbol_node(session.document(), &name).is_some() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is already a symbol called `{name}`"),
                });
            }
            // The node **becomes** the definition: it is named, it is of
            // the kind `vector.symbol`, and it has no place — it is not
            // on the canvas.
            {
                let document = session.document_mut()?;
                let Some(node) = document.node_mut(self.path.0) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("there is no node `{}`", self.path.0),
                    });
                };
                node.kind = "vector.symbol".to_string();
                node.name = name.clone();
                node.rect = None;
                node.data = vector.to_json();
            }
            Ok(Outcome::changed(format!("the path `{}` is the symbol `{name}`", self.path.0))
                .with_data(json!({ "symbol": name, "id": self.path.0 })))
        }
    }

    /// **Put an instance** of a symbol on the canvas.
    ///
    /// The art of the symbol is **not copied** into the instance: the
    /// instance names the symbol, and the art is looked up when the
    /// instance is drawn. The **centre** of the art goes to the point
    /// that is named.
    ///
    /// A symbol that is not there is **refused by name**.
    vector.symbol.instance {
        area: "vector",
        layer: "vector",
        icon: "symbol",
        mutates,
        undoable,
        menu: ("Arrange", "Symbol"),
        params: {
            /// The name of the symbol.
            symbol: Text,
            /// Where the centre of the art goes, across.
            x: Number,
            /// Where the centre of the art goes, down.
            y: Number,
        },
        run: {
            let id = "vector.symbol.instance".to_string();
            let name = self.symbol.0.trim().to_string();
            let (x, y) = (self.x.0, self.y.0);
            if !x.is_finite() || !y.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a point says where the instance goes, across and down".to_string(),
                });
            }
            let Some(node) = symbol_node(session.document(), &name) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no symbol called `{name}`"),
                });
            };
            let Ok(vector) = VectorNode::from_json(&node.data) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the symbol `{name}` has no art"),
                });
            };
            // The **centre** of the art is where it goes: the instance
            // says how far the art is moved to put it there.
            let box_ = geom::bounds(&vector.placed());
            let transform = geom::Matrix::translate(x - (box_.x + box_.w / 2.0), y - (box_.y + box_.h / 2.0));
            let instance = Instance { symbol: name.clone(), transform };
            let world = vector.transform.then(&instance.transform);
            let placed = world.transform_path(&crate::paths::modified(&vector.path, &vector.modifiers));
            let rect = geom::bounds(&placed);
            let node_id = session.document_mut()?.add_node_with(
                format!("{name} instance"),
                "vector.symbol.instance",
                Some(rect),
                instance.to_json(),
            );
            Ok(Outcome::changed(format!("an instance of `{name}` is at ({x}, {y})"))
                .with_data(json!({ "id": node_id, "symbol": name })))
        }
    }

    /// **Read** the symbols of the document, and the instances of them.
    ///
    /// The reader beside the setter: what a symbol is, and where its
    /// instances are.
    vector.symbol.list {
        area: "vector",
        layer: "vector",
        icon: "symbol",
        params: {
        },
        run: {
            let (symbols, instances) = the_symbols(session);
            Ok(Outcome::new(format!("{} symbol(s), {} instance(s)", symbols.len(), instances.len()))
                .with_data(json!({ "symbols": symbols, "instances": instances })))
        }
    }
}
