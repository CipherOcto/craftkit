//! The **mesh containers** and the **mesh-to-solid kernel**.
//!
//! # What this is
//!
//! A mesh container is read into the tree's one neutral mesh model by
//! `mesh.container.read`: the file's positions and its faces are kept whole
//! in a node of the `mesh.model` kind, and the container the file was in is
//! named. `solid.mesh.reconstruct` turns a closed mesh back into a solid
//! document whose feature list rebuilds the body the mesh describes: a box
//! when the mesh is one, a cylinder when it certifies one, and a faceted
//! solid made of its triangles otherwise.
//!
//! # The rules
//!
//! - the **container** is named by the file's own shape or words; a file
//!   that is not a mesh container is refused by name;
//! - a **mesh** is read within the bounds of the neutral model, and a mesh
//!   whose triangles are more than a body takes is refused by name;
//! - a **closed** mesh belongs to a solid: every undirected edge belongs to
//!   exactly two triangles, the two run in opposite directions, no triangle
//!   has no area, and the signed volume is positive — an open mesh, a mesh
//!   whose triangles do not agree on a direction and a mesh that is inside
//!   out are all refused by name;
//! - a mesh that is **not closed** is never silently closed;
//! - a **box** is recognised when every point lies on the boundary of its
//!   bounds and its volume and area are the box's;
//! - a **cylinder** is recognised along the `z` axis when every point lies on
//!   its wall or on its caps and its volume and area are the cylinder's within
//!   the fit tolerance;
//! - any other closed mesh is rebuilt as the **faceted** solid its triangles
//!   describe.

use std::f64::consts::PI;
use std::path::Path;

use craftkit_derive::{NodeKind, commands};
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Session, Text};

/// The kind of a **mesh node**: the neutral mesh model of one file.
pub const MESH_KIND: &str = "mesh.model";

/// How far a point may be from a face of a box, as a share of the box's size,
/// and still be on it.
const PLACE_TOLERANCE: f64 = 1e-6;

/// How far a mesh's volume and area may be from a box's or a cylinder's, as a
/// share of the solid's own, for the mesh to be that solid.
///
/// A cylinder meshed with straight facets encloses a little less than the
/// cylinder; the bound admits a mesh of about thirty facets and no fewer.
const FIT_TOLERANCE: f64 = 0.01;

/// The **bounds** of a list of positions.
fn bounds_of(positions: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for position in positions {
        for slot in 0..3 {
            min[slot] = min[slot].min(position[slot]);
            max[slot] = max[slot].max(position[slot]);
        }
    }
    (min, max)
}

/// A **mesh** read from a node: the positions, the faces kept whole, and the
/// triangles the faces derive.
struct Model {
    container: String,
    positions: Vec<[f64; 3]>,
    faces: Vec<Vec<u32>>,
    triangles: Vec<[u32; 3]>,
}

/// A **number list** of three numbers: a position.
fn position_of(value: &Json) -> Result<[f64; 3], String> {
    let pair = value.as_array().ok_or_else(|| "a position is not a list of three numbers".to_string())?;
    if pair.len() != 3 {
        return Err(format!("a position has {} numbers and a position has three", pair.len()));
    }
    let mut point = [0.0f64; 3];
    for (slot, number) in pair.iter().enumerate() {
        let Some(number) = number.as_f64() else {
            return Err("a position is not a list of numbers".to_string());
        };
        if !number.is_finite() {
            return Err(format!("a position is not finite: it holds {number}"));
        }
        point[slot] = number;
    }
    Ok(point)
}

/// A **face** of a mesh node: the position index of each of its corners.
fn face_of(value: &Json, positions: usize) -> Result<Vec<u32>, String> {
    let corners = value.as_array().ok_or_else(|| "a face is not a list of positions".to_string())?;
    if corners.len() < 3 {
        return Err(format!("a face has {} corners and a face has three or more", corners.len()));
    }
    if corners.len() > craftkit_mesh::MAX_MESH_FACE_CORNERS {
        return Err(format!(
            "a face has {} corners and the most a face takes is {}",
            corners.len(),
            craftkit_mesh::MAX_MESH_FACE_CORNERS
        ));
    }
    let mut face = Vec::with_capacity(corners.len());
    for corner in corners {
        let Some(number) = corner.as_u64() else {
            return Err("a face names a corner that is not a whole number".to_string());
        };
        let Ok(index) = u32::try_from(number) else {
            return Err(format!("the face names the position {number}, which is not a position"));
        };
        if index as usize >= positions {
            return Err(format!(
                "the face names the position {index} and the mesh holds {positions} positions"
            ));
        }
        face.push(index);
    }
    Ok(face)
}

/// The **triangles** of the faces kept whole, as triples of position indices.
fn triangles_of(positions: &[[f64; 3]], faces: &[Vec<u32>]) -> Result<Vec<[u32; 3]>, String> {
    if faces.is_empty() {
        return Err("the mesh holds no face".to_string());
    }
    let mut mesh = craftkit_mesh::Mesh { positions: positions.to_vec(), ..craftkit_mesh::Mesh::default() };
    let mut part = craftkit_mesh::Part::default();
    for face in faces {
        let Ok(size) = u32::try_from(face.len()) else {
            return Err("a face has more corners than a face can hold".to_string());
        };
        part.face_sizes.push(size);
        for position in face {
            part.corners.push(craftkit_mesh::Corner::at(*position));
        }
    }
    mesh.parts.push(part);
    let derived = mesh.triangles(0).map_err(|error| format!("the mesh cannot be triangulated: {error}"))?;
    let mut triangles = Vec::with_capacity(derived.len());
    for triangle in derived {
        let mut mapped = [0u32; 3];
        for (slot, corner) in triangle.iter().enumerate() {
            let Some(part) = mesh.parts.first() else {
                return Err("the triangulation named a corner the face does not hold".to_string());
            };
            let Some(corner) = part.corners.get(*corner as usize) else {
                return Err("the triangulation named a corner the face does not hold".to_string());
            };
            mapped[slot] = corner.position;
        }
        triangles.push(mapped);
    }
    Ok(triangles)
}

/// The **model** a mesh node holds.
fn model_of(node: &Node) -> Result<Model, String> {
    let container = node
        .data
        .get("container")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "the mesh node says no container".to_string())?
        .to_string();
    let Some(raw_positions) = node.data.get("positions").and_then(|value| value.as_array()) else {
        return Err("the mesh node holds no positions".to_string());
    };
    let mut positions = Vec::with_capacity(raw_positions.len());
    for position in raw_positions {
        positions.push(position_of(position)?);
    }
    if positions.is_empty() {
        return Err("the mesh node holds no position".to_string());
    }
    let Some(raw_faces) = node.data.get("faces").and_then(|value| value.as_array()) else {
        return Err("the mesh node holds no faces".to_string());
    };
    let mut faces = Vec::with_capacity(raw_faces.len());
    for face in raw_faces {
        faces.push(face_of(face, positions.len())?);
    }
    let triangles = triangles_of(&positions, &faces)?;
    Ok(Model { container, positions, faces, triangles })
}

/// The **mesh node** a command names.
fn mesh_node(session: &Session, id: &str, node: u64) -> Result<Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no mesh `{node}`"),
        });
    };
    if found.kind != MESH_KIND {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{node}` is a `{}` and not a mesh", found.kind),
        });
    }
    Ok(found.clone())
}

/// The **values** of an analytic solid: its own values and its place, with a
/// zero coordinate left out because nothing is not a zero.
fn placed(mut values: Json, origin: [f64; 3]) -> Json {
    if let Some(map) = values.as_object_mut() {
        for (slot, key) in ["x", "y", "z"].iter().enumerate() {
            if origin[slot] != 0.0 {
                map.insert((*key).to_string(), json!(origin[slot]));
            }
        }
    }
    values
}

/// Whether two numbers agree within the place tolerance of a size.
fn near(one: f64, other: f64, scale: f64) -> bool {
    (one - other).abs() <= PLACE_TOLERANCE * scale.max(1.0)
}

/// The **box** a closed mesh is, if it is one: every point on the boundary of
/// its bounds, and its volume and its area the box's.
fn box_values(positions: &[[f64; 3]], volume: f64, area: f64, min: [f64; 3], max: [f64; 3]) -> Option<Json> {
    let length = max[0] - min[0];
    let width = max[1] - min[1];
    let height = max[2] - min[2];
    if !(length > 0.0 && width > 0.0 && height > 0.0) {
        return None;
    }
    let expected_volume = length * width * height;
    let expected_area = 2.0 * (length * width + length * height + width * height);
    let scale = length.max(width).max(height);
    if (volume - expected_volume).abs() > FIT_TOLERANCE * expected_volume.max(1.0) {
        return None;
    }
    if (area - expected_area).abs() > FIT_TOLERANCE * expected_area.max(1.0) {
        return None;
    }
    let on_boundary = positions.iter().all(|point| {
        (0..3).any(|slot| near(point[slot], min[slot], scale) || near(point[slot], max[slot], scale))
    });
    if !on_boundary {
        return None;
    }
    Some(placed(json!({ "length": length, "width": width, "height": height }), min))
}

/// The **cylinder** a closed mesh is, if it is one along the `z` axis: every
/// point on its wall or on its caps, and its volume and its area the
/// cylinder's.
fn cylinder_values(
    positions: &[[f64; 3]],
    volume: f64,
    area: f64,
    min: [f64; 3],
    max: [f64; 3],
) -> Option<Json> {
    let across = max[0] - min[0];
    let through = max[1] - min[1];
    let height = max[2] - min[2];
    if !(across > 0.0 && through > 0.0 && height > 0.0) {
        return None;
    }
    let scale = across.max(through).max(height);
    if !near(across, through, scale) {
        return None;
    }
    let radius = (across + through) / 4.0;
    let centre = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
    let on_surface = positions.iter().all(|point| {
        let dx = point[0] - centre[0];
        let dy = point[1] - centre[1];
        let distance = (dx * dx + dy * dy).sqrt();
        near(distance, radius, scale) || near(point[2], min[2], scale) || near(point[2], max[2], scale)
    });
    if !on_surface {
        return None;
    }
    let expected_volume = PI * radius * radius * height;
    let expected_area = 2.0 * PI * radius * radius + 2.0 * PI * radius * height;
    if (volume - expected_volume).abs() > FIT_TOLERANCE * expected_volume.max(1.0) {
        return None;
    }
    if (area - expected_area).abs() > FIT_TOLERANCE * expected_area.max(1.0) {
        return None;
    }
    Some(placed(json!({ "radius": radius, "height": height }), [centre[0], centre[1], min[2]]))
}

/// What a **mesh node** means: the container it was read from, how many
/// positions and faces it holds, how many triangles those faces derive, its
/// bounds, whether it is a closed solid, and its volume and area when it is.
fn mesh_facts(node: &Node) -> Json {
    let container =
        node.data.get("container").and_then(|value| value.as_str()).unwrap_or("unknown").to_string();
    let model = match model_of(node) {
        Ok(model) => model,
        Err(error) => {
            return json!({
                "container": container,
                "positions": Json::Null,
                "faces": Json::Null,
                "triangles": Json::Null,
                "bounds": Json::Null,
                "closed": false,
                "volume": Json::Null,
                "area": Json::Null,
                "error": error,
            });
        }
    };
    let (min, max) = bounds_of(&model.positions);
    match crate::body::closed_mesh(&model.positions, &model.triangles) {
        Ok((volume, area, min, max)) => json!({
            "container": model.container,
            "positions": model.positions.len(),
            "faces": model.faces.len(),
            "triangles": model.triangles.len(),
            "bounds": { "min": min, "max": max },
            "closed": true,
            "volume": volume,
            "area": area,
            "error": Json::Null,
        }),
        Err(error) => json!({
            "container": model.container,
            "positions": model.positions.len(),
            "faces": model.faces.len(),
            "triangles": model.triangles.len(),
            "bounds": { "min": min, "max": max },
            "closed": false,
            "volume": Json::Null,
            "area": Json::Null,
            "error": error,
        }),
    }
}

/// A **mesh node**: the positions and faces of one container, kept as the
/// neutral model keeps them.
#[derive(NodeKind)]
#[node_kind(kind = "mesh.model", label = "Mesh", layer = "solid", evaluates)]
pub struct MeshModelKind;

impl MeshModelKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a mesh node **means**: its container, its counts, its bounds and,
    /// when it is a closed solid, its volume and area.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(mesh_facts(node))
    }
}

commands! {
    /// **Read** a **mesh** file into the tree's one neutral mesh model.
    ///
    /// The file is read by its shape and its words, and its positions and
    /// faces are kept whole in a node of the `mesh.model` kind. A file that
    /// is not one of the containers this tree reads, or a mesh larger than a
    /// body takes, is refused by name.
    mesh.container.read {
        area: "mesh",
        layer: "solid",
        icon: "file",
        mutates,
        undoable,
        params: {
            /// The file to read.
            path: Text,
            /// What to call the mesh.
            ///
            /// Without it, the name of the file.
            name: Option<Text>,
        },
        run: {
            let id = "mesh.container.read".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed { id, message: "a file has a path".to_string() });
            }
            let bytes = craftkit_sdk::files::read_bounded(
                Path::new(&path),
                craftkit_mesh::MAX_MESH_FILE_BYTES as u64,
            )
            .map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the file cannot be read: {message}"),
            })?;
            let Some(container) = craftkit_mesh::container_of(&bytes) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the file is not a mesh container this tree reads: it is not STL, OBJ, PLY, \
                              glTF, 3MF, COLLADA, FBX or Alembic"
                        .to_string(),
                });
            };
            let scene = craftkit_mesh::Mesh::read(&bytes).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the mesh cannot be read: {error}"),
            })?;
            let mut positions: Vec<[f64; 3]> = Vec::new();
            let mut faces: Vec<Vec<u32>> = Vec::new();
            let mut triangles = 0usize;
            for mesh in &scene.meshes {
                let Ok(base) = u32::try_from(positions.len()) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the mesh holds more than {} positions", u32::MAX),
                    });
                };
                positions.extend(mesh.positions.iter().copied());
                for part in 0..mesh.parts.len() {
                    triangles += mesh.triangles(part).map_err(|error| EngineError::Failed {
                        id: id.clone(),
                        message: format!("the mesh cannot be triangulated: {error}"),
                    })?.len();
                    let held = &mesh.parts[part];
                    for index in 0..held.face_count() {
                        let Some(corners) = held.face(index) else {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!("the face {index} has no corners"),
                            });
                        };
                        let mut face: Vec<u32> = Vec::with_capacity(corners.len());
                        for corner in corners {
                            let Some(position) = base.checked_add(corner.position) else {
                                return Err(EngineError::Failed {
                                    id: id.clone(),
                                    message: "a face names a position the mesh does not hold".to_string(),
                                });
                            };
                            face.push(position);
                        }
                        faces.push(face);
                    }
                }
            }
            crate::body::check_faceted_size(triangles, positions.len())
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            if faces.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the mesh holds no face".to_string(),
                });
            }
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => Path::new(&path)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| "the mesh".to_string()),
            };
            let data = json!({
                "container": container,
                "positions": positions,
                "faces": faces,
            });
            let node = session.document_mut()?.add_node_with_under(
                None,
                name.clone(),
                MESH_KIND,
                None,
                data,
            );
            Ok(Outcome::changed(format!("read {path}")).with_data(json!({
                "id": node,
                "name": name,
                "container": container,
                "positions": positions.len(),
                "faces": faces.len(),
                "triangles": triangles,
                "meshes": scene.meshes.len(),
                "materials": scene.materials.len(),
                "warnings": scene.warnings,
            })))
        }
    }

    /// **Reconstruct** a closed mesh as a solid document whose feature list
    /// rebuilds its body.
    ///
    /// The mesh is read from the neutral model, checked to be closed and
    /// outward-facing, and turned into a box, a cylinder or a faceted solid
    /// — the first of them that describes it. An open mesh, a mesh whose
    /// triangles do not agree on a direction and a mesh that is inside out
    /// are refused by name.
    solid.mesh.reconstruct {
        area: "solid",
        layer: "solid",
        icon: "mesh",
        mutates,
        undoable,
        params: {
            /// The mesh to reconstruct.
            mesh: NodeRef,
            /// What to call the solid document.
            ///
            /// Without it, the name of the mesh.
            name: Option<Text>,
        },
        run: {
            let id = "solid.mesh.reconstruct".to_string();
            let node = mesh_node(session, &id, self.mesh.0)?;
            let model = model_of(&node).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the mesh `{}` cannot be read: {message}", node.name),
            })?;
            let (volume, area, min, max) = crate::body::closed_mesh(&model.positions, &model.triangles)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let (kind, values) = if let Some(values) =
                box_values(&model.positions, volume, area, min, max)
            {
                ("box", values)
            } else if let Some(values) =
                cylinder_values(&model.positions, volume, area, min, max)
            {
                ("cylinder", values)
            } else {
                (
                    "faceted",
                    json!({ "positions": model.positions, "triangles": model.triangles }),
                )
            };
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => {
                    if node.name.trim().is_empty() {
                        "the mesh".to_string()
                    } else {
                        node.name.clone()
                    }
                }
            };
            let document = session.document_mut()?.add_node_with_under(
                None,
                name.clone(),
                crate::body::DOCUMENT_KIND,
                None,
                json!({}),
            );
            let feature = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                crate::body::FEATURE_KIND,
                None,
                json!({ "kind": kind, "values": values }),
            );
            Ok(Outcome::changed(format!("reconstructed {name} as a {kind}")).with_data(json!({
                "document": document,
                "feature": feature,
                "name": name,
                "kind": kind,
                "volume": volume,
                "area": area,
                "bounds": { "min": min, "max": max },
            })))
        }
    }
}
