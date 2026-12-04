//! The **third dimension**, and the **cameras** and **lights** of a
//! composition.
//!
//! A layer may be **three-dimensional**: it keeps the transform it had
//! and gains a **depth** of its own, and the depth is a fact of the
//! layer's payload — so it is saved with the layer and read back with
//! it.
//!
//! And a composition may carry **cameras** and **lights**: they are
//! **nodes** under the composition, each with a **name** of its own, and
//! a name that is not there is refused. A camera is not a layer and a
//! light is not a layer: the stack of a composition is the stack of its
//! layers, and a camera is not in it.
//!
//! # What the port found
//!
//! - **The upstream's cameras and lights are layers.** They stand in
//!   the stack with everything else, and they are removed like any
//!   other layer. Here they are **nodes of their own kinds**, so that
//!   the stack stays the stack of layers.
//! - **The upstream's camera is a bundle of settings** — a type, a
//!   preset, a focal length, a depth of field, a zoom. Here a camera
//!   carries a **zoom**, a **position** and a **point of interest**,
//!   and the tree draws nothing and so it needs no more.
//! - **The upstream's light is a bundle of settings** too, and one of
//!   them is a **colour**. Here a light carries its **kind**, an
//!   **intensity**, a position and a point of interest: the tree's
//!   facts are numbers, yes-or-nos and lists, and a colour is not one.
//! - **The upstream switches a whole composition between classic and
//!   advanced three dimensions.** Here a layer is three-dimensional or
//!   it is not, and the composition is not asked.
//!
//! # What it does not do
//!
//! - **Nothing is drawn in the third dimension**: the tree's layers are
//!   not drawn at all, and a camera does not look at anything.
//! - **There is no view**: the upstream has a three-dimensional view and
//!   a camera made from it, and neither is here.
//! - **The camera's settings are given when it is made**: they are not
//!   changed afterwards, and a camera that is wrong is taken away and
//!   made again.

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::serde_json;
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Session, Text};

/// A **camera**: a thing the composition carries.
///
/// It is not drawn, and it is not a layer.
#[derive(NodeKind)]
#[node_kind(kind = "fx.camera", label = "Camera", layer = "fx")]
pub struct CameraKind;

impl CameraKind {
    /// A camera is not drawn.
    fn paint(_node: &Node, _document: &craftkit_sdk::Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Whether a point is inside a camera: never.
    fn hit(_node: &Node, _document: &craftkit_sdk::Document, _point: craftkit_sdk::Point) -> bool {
        false
    }
}

/// A **light**: a thing the composition carries.
///
/// It is not drawn, and it is not a layer.
#[derive(NodeKind)]
#[node_kind(kind = "fx.light", label = "Light", layer = "fx")]
pub struct LightKind;

impl LightKind {
    /// A light is not drawn.
    fn paint(_node: &Node, _document: &craftkit_sdk::Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Whether a point is inside a light: never.
    fn hit(_node: &Node, _document: &craftkit_sdk::Document, _point: craftkit_sdk::Point) -> bool {
        false
    }
}

/// The **kinds** of light there are.
///
/// The names are the upstream's, as the modes of a mask are: the fx
/// battery keeps the application's own words for the things it shows.
const LIGHT_KINDS: [&str; 5] = ["Parallel", "Spot", "Point", "Ambient", "Environment"];

/// The **kinds** of light, for the refusal that names them.
fn light_kinds() -> String {
    LIGHT_KINDS.join(", ")
}

/// The **composition** a node is, if it is one.
fn the_comp<'a>(session: &'a Session, command: &str, node: u64) -> Result<&'a Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no node `{node}`"),
        });
    };
    if found.kind != "fx.comp" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a composition", found.kind),
        });
    }
    Ok(found)
}

/// The **layer** a node is, if it is one.
fn the_layer<'a>(session: &'a Session, command: &str, node: u64) -> Result<&'a Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no node `{node}`"),
        });
    };
    if found.kind != "fx.layer" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a layer", found.kind),
        });
    }
    Ok(found)
}

/// A **point** of three numbers, if the value is one.
///
/// A point is a triple: two numbers say where a thing is on the page,
/// and three say where it is in the world.
fn a_point(value: &serde_json::Value, what: &str, command: &str) -> Result<serde_json::Value, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the {what} of a camera or a light is a point of three numbers"),
        });
    };
    if list.len() != 3 {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the {what} of a camera or a light is a point of three numbers"),
        });
    }
    if list.iter().any(|item| item.as_f64().map(|number| !number.is_finite()).unwrap_or(true)) {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the {what} of a camera or a light is a point of three numbers"),
        });
    }
    Ok(value.clone())
}

/// The **cameras** of a composition, by name.
fn cameras_of(session: &Session, comp: u64) -> Vec<(u64, String)> {
    let Some(node) = session.document().node(comp) else { return Vec::new() };
    node.children
        .iter()
        .filter(|child| child.kind == "fx.camera")
        .map(|child| (child.id, child.name.clone()))
        .collect()
}

/// The **lights** of a composition, by name.
fn lights_of(session: &Session, comp: u64) -> Vec<(u64, String)> {
    let Some(node) = session.document().node(comp) else { return Vec::new() };
    node.children
        .iter()
        .filter(|child| child.kind == "fx.light")
        .map(|child| (child.id, child.name.clone()))
        .collect()
}

/// The **camera** of a composition with that name, if there is one.
fn camera_of(session: &Session, command: &str, comp: u64, name: &str) -> Result<(u64, String), EngineError> {
    let cameras = cameras_of(session, comp);
    let found = cameras.iter().find(|(_, camera)| camera == name);
    match found {
        Some((id, camera)) => Ok((*id, camera.clone())),
        None => {
            let names = cameras.iter().map(|(_, camera)| camera.clone()).collect::<Vec<_>>().join(", ");
            Err(EngineError::Failed {
                id: command.to_string(),
                message: format!(
                    "there is no camera `{name}` in the composition `{comp}`: the cameras are {names}"
                ),
            })
        }
    }
}

/// The **light** of a composition with that name, if there is one.
fn light_of(session: &Session, command: &str, comp: u64, name: &str) -> Result<(u64, String), EngineError> {
    let lights = lights_of(session, comp);
    let found = lights.iter().find(|(_, light)| light == name);
    match found {
        Some((id, light)) => Ok((*id, light.clone())),
        None => {
            let names = lights.iter().map(|(_, light)| light.clone()).collect::<Vec<_>>().join(", ");
            Err(EngineError::Failed {
                id: command.to_string(),
                message: format!(
                    "there is no light `{name}` in the composition `{comp}`: the lights are {names}"
                ),
            })
        }
    }
}

/// The **facts** of a camera, as they are read out.
fn camera_facts(node: &Node) -> serde_json::Value {
    serde_json::json!({
        "name": node.name,
        "zoom": node.data.get("zoom").cloned().unwrap_or(serde_json::Value::Null),
        "position": node.data.get("position").cloned().unwrap_or(serde_json::Value::Null),
        "poi": node.data.get("poi").cloned().unwrap_or(serde_json::Value::Null),
    })
}

/// The **facts** of a light, as they are read out.
fn light_facts(node: &Node) -> serde_json::Value {
    serde_json::json!({
        "name": node.name,
        "kind": node.data.get("kind").cloned().unwrap_or(serde_json::Value::Null),
        "intensity": node.data.get("intensity").cloned().unwrap_or(serde_json::Value::Null),
        "position": node.data.get("position").cloned().unwrap_or(serde_json::Value::Null),
        "poi": node.data.get("poi").cloned().unwrap_or(serde_json::Value::Null),
    })
}

commands! {
    /// Make a layer **three-dimensional**.
    ///
    /// The layer keeps the **transform** it had — its position, its
    /// scale, its rotation — and gains a **depth** of its own, which is
    /// a fact of the layer's payload: it is saved with the layer and
    /// read back with it.
    ///
    /// A depth that is not a number is refused, and the tree refuses
    /// and it does not clamp.
    fx.layer.depth {
        area: "fx",
        layer: "fx",
        icon: "cube",
        mutates,
        undoable,
        params: {
            /// The layer that becomes three-dimensional.
            layer: NodeRef,
            /// Its depth, in the tree's own units.
            depth: Number,
        },
        run: {
            let id = "fx.layer.depth".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let depth = self.depth.0;
            if !depth.is_finite() {
                return Err(EngineError::Failed {
                    id,
                    message: "a depth is a number, and this is not one".to_string(),
                });
            }
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            props["three_d"] = serde_json::json!({ "depth": depth });
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the layer `{layer}` is three-dimensional, at a depth of {depth}"))
                .with_data(serde_json::json!({ "layer": layer, "depth": depth })))

        }
    }

    /// Make a **camera** in a composition.
    ///
    /// The camera is a **node** under the composition, and its **name**
    /// is its own: a name that is already there is refused, and a
    /// camera that is not there is refused by name.
    ///
    /// Its settings are given here and are not changed afterwards: a
    /// camera that is wrong is taken away and made again.
    fx.camera.create {
        area: "fx",
        layer: "fx",
        icon: "camera",
        mutates,
        undoable,
        params: {
            /// The composition the camera goes in.
            comp: NodeRef,
            /// What to call it.
            name: Text,
            /// Its zoom. Without it the zoom is one.
            zoom: Option<Number>,
            /// Where it is, a point of three numbers.
            position: Option<serde_json::Value>,
            /// What it looks at, a point of three numbers.
            poi: Option<serde_json::Value>,
        },
        run: {
            let id = "fx.camera.create".to_string();
            let comp = self.comp.0;
            the_comp(session, &id, comp)?;
            let name = self.name.0.clone();
            if name.trim().is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a camera has a name".to_string(),
                });
            }
            let taken = session
                .document()
                .node(comp)
                .map(|node| node.children.iter().any(|child| child.name == name))
                .unwrap_or(false);
            if taken {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the composition `{comp}` already has a `{name}`"),
                });
            }
            let zoom = match self.zoom {
                Some(zoom) => {
                    if !zoom.0.is_finite() || zoom.0 <= 0.0 {
                        return Err(EngineError::Failed {
                            id,
                            message: "the zoom of a camera is a number above zero".to_string(),
                        });
                    }
                    zoom.0
                }
                None => 1.0,
            };
            let position = match self.position.clone() {
                Some(position) => a_point(&position, "position", &id)?,
                None => serde_json::json!([0.0, 0.0, 0.0]),
            };
            let poi = match self.poi.clone() {
                Some(poi) => a_point(&poi, "point of interest", &id)?,
                None => serde_json::json!([0.0, 0.0, 0.0]),
            };
            let data = serde_json::json!({ "zoom": zoom, "position": position, "poi": poi });
            let camera =
                session.document_mut()?.add_node_with_under(Some(comp), name.clone(), "fx.camera", None, data.clone());
            Ok(Outcome::changed(format!("the camera `{name}` is made in the composition `{comp}`"))
                .with_data(serde_json::json!({
                    "comp": comp,
                    "id": camera,
                    "name": name,
                    "camera": data,
                })))

        }
    }

    /// Read a **camera** of a composition.
    ///
    /// A camera that is not there is refused, and the refusal names the
    /// cameras there are.
    fx.camera.get {
        area: "fx",
        layer: "fx",
        icon: "list",
        params: {
            /// The composition the camera is in.
            comp: NodeRef,
            /// What it is called.
            name: Text,
        },
        run: {
            let id = "fx.camera.get".to_string();
            let comp = self.comp.0;
            the_comp(session, &id, comp)?;
            let name = self.name.0.clone();
            let (camera, camera_name) = camera_of(session, &id, comp, &name)?;
            let Some(node) = session.document().node(camera) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no camera `{name}` in the composition `{comp}`"),
                });
            };
            let mut facts = camera_facts(node);
            facts["id"] = serde_json::json!(camera);
            facts["comp"] = serde_json::json!(comp);
            Ok(Outcome::new(format!("the camera `{camera_name}`")).with_data(facts))

        }
    }

    /// Take a **camera** away from a composition.
    fx.camera.remove {
        area: "fx",
        layer: "fx",
        icon: "trash",
        mutates,
        undoable,
        params: {
            /// The composition the camera is in.
            comp: NodeRef,
            /// What it is called.
            name: Text,
        },
        run: {
            let id = "fx.camera.remove".to_string();
            let comp = self.comp.0;
            the_comp(session, &id, comp)?;
            let name = self.name.0.clone();
            let (camera, camera_name) = camera_of(session, &id, comp, &name)?;
            session.document_mut()?.remove_node(camera);
            Ok(Outcome::changed(format!("the camera `{camera_name}` is taken away from the composition `{comp}`"))
                .with_data(serde_json::json!({ "comp": comp, "id": camera, "name": camera_name })))

        }
    }

    /// Make a **light** in a composition.
    ///
    /// The light is a **node** under the composition, and its **name**
    /// is its own. Its **kind** is one of the tree's: `Parallel`,
    /// `Spot`, `Point`, `Ambient` or `Environment`, and a kind that is
    /// not one of them is refused by name.
    fx.light.create {
        area: "fx",
        layer: "fx",
        icon: "sun",
        mutates,
        undoable,
        params: {
            /// The composition the light goes in.
            comp: NodeRef,
            /// What to call it.
            name: Text,
            /// Which kind of light it is.
            kind: Text,
            /// How bright it is, a percentage. Without it it is at a hundred.
            intensity: Option<Number>,
            /// Where it is, a point of three numbers.
            position: Option<serde_json::Value>,
            /// What it points at, a point of three numbers.
            poi: Option<serde_json::Value>,
        },
        run: {
            let id = "fx.light.create".to_string();
            let comp = self.comp.0;
            the_comp(session, &id, comp)?;
            let name = self.name.0.clone();
            if name.trim().is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a light has a name".to_string(),
                });
            }
            let wanted = self.kind.0.clone();
            let kind = LIGHT_KINDS
                .iter()
                .find(|candidate| candidate.eq_ignore_ascii_case(wanted.trim()))
                .copied()
                .unwrap_or("");
            if kind.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "there is no kind of light `{}`: the kinds are {}",
                        wanted.trim(),
                        light_kinds()
                    ),
                });
            }
            let taken = session
                .document()
                .node(comp)
                .map(|node| node.children.iter().any(|child| child.name == name))
                .unwrap_or(false);
            if taken {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the composition `{comp}` already has a `{name}`"),
                });
            }
            let intensity = match self.intensity {
                Some(intensity) => {
                    if !intensity.0.is_finite() || intensity.0 < 0.0 || intensity.0 > 100.0 {
                        return Err(EngineError::Failed {
                            id,
                            message: "the intensity of a light is a percentage, and this is not one".to_string(),
                        });
                    }
                    intensity.0
                }
                None => 100.0,
            };
            let position = match self.position.clone() {
                Some(position) => a_point(&position, "position", &id)?,
                None => serde_json::json!([0.0, 0.0, 0.0]),
            };
            let poi = match self.poi.clone() {
                Some(poi) => a_point(&poi, "point of interest", &id)?,
                None => serde_json::json!([0.0, 0.0, 0.0]),
            };
            let data = serde_json::json!({
                "kind": kind,
                "intensity": intensity,
                "position": position,
                "poi": poi,
            });
            let light =
                session.document_mut()?.add_node_with_under(Some(comp), name.clone(), "fx.light", None, data.clone());
            Ok(Outcome::changed(format!("the light `{name}` is made in the composition `{comp}`"))
                .with_data(serde_json::json!({
                    "comp": comp,
                    "id": light,
                    "name": name,
                    "light": data,
                })))

        }
    }

    /// Read a **light** of a composition.
    ///
    /// A light that is not there is refused, and the refusal names the
    /// lights there are.
    fx.light.get {
        area: "fx",
        layer: "fx",
        icon: "list",
        params: {
            /// The composition the light is in.
            comp: NodeRef,
            /// What it is called.
            name: Text,
        },
        run: {
            let id = "fx.light.get".to_string();
            let comp = self.comp.0;
            the_comp(session, &id, comp)?;
            let name = self.name.0.clone();
            let (light, light_name) = light_of(session, &id, comp, &name)?;
            let Some(node) = session.document().node(light) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no light `{name}` in the composition `{comp}`"),
                });
            };
            let mut facts = light_facts(node);
            facts["id"] = serde_json::json!(light);
            facts["comp"] = serde_json::json!(comp);
            Ok(Outcome::new(format!("the light `{light_name}`")).with_data(facts))

        }
    }

    /// Take a **light** away from a composition.
    fx.light.remove {
        area: "fx",
        layer: "fx",
        icon: "trash",
        mutates,
        undoable,
        params: {
            /// The composition the light is in.
            comp: NodeRef,
            /// What it is called.
            name: Text,
        },
        run: {
            let id = "fx.light.remove".to_string();
            let comp = self.comp.0;
            the_comp(session, &id, comp)?;
            let name = self.name.0.clone();
            let (light, light_name) = light_of(session, &id, comp, &name)?;
            session.document_mut()?.remove_node(light);
            Ok(Outcome::changed(format!("the light `{light_name}` is taken away from the composition `{comp}`"))
                .with_data(serde_json::json!({ "comp": comp, "id": light, "name": light_name })))

        }
    }
}
