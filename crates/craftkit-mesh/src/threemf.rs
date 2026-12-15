//! The **3MF** container: the package one.
//!
//! # What is in it
//!
//! A file of 3MF is a **ZIP package**: the model is a part of it, and the
//! part is XML.
//!
//! ```text
//! <model unit="millimeter">
//!   <resources>
//!     <object id="1" name="Cube" type="model">
//!       <mesh>
//!         <vertices><vertex x="0" y="0" z="0"/></vertices>
//!         <triangles><triangle v1="0" v2="1" v3="2"/></triangles>
//!       </mesh>
//!     </object>
//!     <basematerials id="2"><base name="red" displaycolor="#ff0000"/></basematerials>
//!   </resources>
//!   <build><item objectid="1"/></build>
//! </model>
//! ```
//!
//! The **resources** are the objects, the materials, the colours and the
//! textures; the **build** says which objects are placed.
//!
//! # What the port found
//!
//! - **The model part is found by its name.** The package says which
//!   part is the model in its relationships, and this reader does not
//!   read relationships: it takes the part whose name ends in
//!   `.model`, and the one the format names — `3D/3dmodel.model` — when
//!   it is there.
//! - **A property group says what the numbers of a triangle mean.** A
//!   triangle names a group and three indices: the group is a set of
//!   materials, or a set of colours, or a set of texture coordinates,
//!   and the indices say which of them each corner of the triangle has.
//!   A triangle with no group is plain.
//! - **What this crate does not keep is said.** The **unit** of the
//!   file, the **transform** of a placement and the **textures**
//!   themselves are not in the model: the first two are warnings, and
//!   the third is a file the scene refers to and does not carry.

use std::collections::BTreeMap;

use craftkit_xml::El;
use craftkit_zip::Package;

use crate::{
    Corner, Error, MAX_MESH_CORNERS, MAX_MESH_FACES, MAX_MESH_FILE_BYTES, MAX_MESH_MATERIALS, MAX_MESH_PARTS,
    MAX_MESH_VERTICES, Material, Mesh, NO_INDEX, Part, Scene,
};

/// The **3MF** container.
pub struct ThreeMf;

impl ThreeMf {
    /// Whether the bytes are the container: they are a ZIP package.
    pub fn is_3mf(bytes: &[u8]) -> bool {
        bytes.len() >= 4 && bytes[..4] == [b'P', b'K', 0x03, 0x04]
    }

    /// Read the container.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        let mut package = Package::open(bytes).map_err(|error| Error::Malformed(error.to_string()))?;
        let Some(name) = model_part(&package) else {
            return Err(Error::Malformed("the package holds no model part".to_string()));
        };
        let data = package
            .read_limited(&name, MAX_MESH_FILE_BYTES as u64)
            .map_err(|error| Error::Malformed(error.to_string()))?
            .ok_or_else(|| Error::Missing(format!("the package does not hold {name}")))?;
        let root = craftkit_xml::parse(&data).map_err(|error| Error::Malformed(error.to_string()))?;
        if root.name != "model" {
            return Err(Error::Malformed("the model part is not a model".to_string()));
        }
        read_model(&root)
    }
}

/// The part of the package that holds the model.
fn model_part(package: &Package<'_>) -> Option<String> {
    let mut names: Vec<String> = package
        .names()
        .into_iter()
        .map(craftkit_zip::normalize)
        .filter(|name| name.ends_with(".model"))
        .collect();
    names.sort();
    let named = names.iter().any(|name| name == "3d/3dmodel.model");
    if named {
        return Some("3D/3dmodel.model".to_string());
    }
    names.into_iter().next()
}

/// The **property groups** of a model: what the numbers of a triangle
/// mean.
#[derive(Default)]
struct Groups {
    /// The materials, by the group that holds them.
    base: BTreeMap<String, Vec<usize>>,
    /// The colours, by the group that holds them.
    colors: BTreeMap<String, Vec<[f64; 4]>>,
    /// The texture coordinates, by the group that holds them: the group
    /// holds the indices of the textures, and the textures hold the
    /// coordinates.
    textures: BTreeMap<String, Vec<String>>,
    /// The coordinates of a texture, by the texture that holds them.
    coordinates: BTreeMap<String, Vec<[f64; 2]>>,
}

/// One **triangle**: its three points, and what its group says of them.
struct Triangle {
    positions: [usize; 3],
    uvs: Option<[usize; 3]>,
    colors: Option<[[f64; 4]; 3]>,
    material: Option<usize>,
}

/// Read the model part.
fn read_model(root: &El) -> Result<Scene, Error> {
    let mut warnings: Vec<String> = Vec::new();
    if let Some(unit) = root.attr("unit")
        && unit != "millimeter"
    {
        warnings.push(format!("the file's unit is {unit}; the numbers are kept as they are"));
    }

    let resources = root.child("resources");
    let Some(resources) = resources else {
        return Err(Error::Malformed("the model holds no resources".to_string()));
    };

    let mut materials: Vec<Material> = Vec::new();
    let mut groups = Groups::default();
    let mut externals: Vec<String> = Vec::new();
    read_properties(resources, &mut groups, &mut materials, &mut externals)?;

    let mut meshes: Vec<Mesh> = Vec::new();
    for object in resources.kids("object") {
        let Some(mesh) = object.child("mesh") else {
            warnings.push(format!(
                "the object {} holds no mesh, and this model has no place for a placement",
                object.attr("id").unwrap_or("")
            ));
            continue;
        };
        if meshes.len() >= MAX_MESH_PARTS {
            return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
        }
        meshes.push(object_mesh(object, mesh, &groups, &mut warnings)?);
    }

    Ok(Scene { meshes, materials, externals, warnings })
}

/// Read the property groups: the materials, the colours and the textures.
fn read_properties(
    resources: &El,
    groups: &mut Groups,
    materials: &mut Vec<Material>,
    externals: &mut Vec<String>,
) -> Result<(), Error> {
    for group in resources.kids("basematerials") {
        let Some(id) = group.attr("id") else { continue };
        let mut indices = Vec::new();
        for base in group.kids("base") {
            let name = base.attr("name").unwrap_or("").to_string();
            let base_color = base.attr("displaycolor").and_then(colour_of);
            if materials.len() >= MAX_MESH_MATERIALS {
                return Err(Error::TooLarge { what: "materials", limit: MAX_MESH_MATERIALS });
            }
            materials.push(Material { name, base_color, metallic: None, roughness: None });
            indices.push(materials.len() - 1);
        }
        groups.base.insert(id.to_string(), indices);
    }
    for group in resources.kids("colorgroup") {
        let Some(id) = group.attr("id") else { continue };
        let mut colors = Vec::new();
        for color in group.kids("color") {
            colors.push(color.attr("color").and_then(colour_of).unwrap_or([1.0, 1.0, 1.0, 1.0]));
        }
        groups.colors.insert(id.to_string(), colors);
    }
    for texture in resources.kids("texture2d") {
        let Some(id) = texture.attr("id") else { continue };
        if let Some(path) = texture.attr("path") {
            externals.push(path.to_string());
        }
        let mut coordinates = Vec::new();
        for coordinate in texture.kids("tex2coord") {
            coordinates.push([
                coordinate.attr("u").and_then(|value| value.parse::<f64>().ok()).unwrap_or(0.0),
                coordinate.attr("v").and_then(|value| value.parse::<f64>().ok()).unwrap_or(0.0),
            ]);
        }
        groups.coordinates.insert(id.to_string(), coordinates);
    }
    for group in resources.kids("texture2dgroup") {
        let Some(id) = group.attr("id") else { continue };
        let mut textures = Vec::new();
        for coordinate in group.kids("tex2coord") {
            if let Some(texture) = coordinate.attr("texid") {
                textures.push(texture.to_string());
            }
        }
        groups.textures.insert(id.to_string(), textures);
    }
    Ok(())
}

/// The mesh of one object.
fn object_mesh(object: &El, mesh: &El, groups: &Groups, warnings: &mut Vec<String>) -> Result<Mesh, Error> {
    let name = object.attr("name").unwrap_or_else(|| object.attr("id").unwrap_or("")).to_string();
    let mut out = Mesh { name, ..Mesh::default() };

    if let Some(vertices) = mesh.child("vertices") {
        for vertex in vertices.kids("vertex") {
            let Some(x) = vertex.attr_f64("x") else { continue };
            let Some(y) = vertex.attr_f64("y") else { continue };
            let Some(z) = vertex.attr_f64("z") else { continue };
            if out.positions.len() >= MAX_MESH_VERTICES {
                return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
            }
            out.positions.push([x, y, z]);
            out.colors.push([1.0, 1.0, 1.0, 1.0]);
        }
    }

    // The **texture coordinates** of the mesh: one pool, and the corner
    // of a triangle says which of them it has.
    let mut uvs: Vec<[f64; 2]> = Vec::new();
    let mut uv_index: BTreeMap<(String, usize), usize> = BTreeMap::new();

    let mut triangles: Vec<Triangle> = Vec::new();
    if let Some(triangles_element) = mesh.child("triangles") {
        for triangle in triangles_element.kids("triangle") {
            let Some(vertices) = corners_of(triangle) else { continue };
            let group = triangle.attr("pid");
            let indices = [
                triangle.attr_u32("p1").unwrap_or(0) as usize,
                triangle.attr_u32("p2").unwrap_or(0) as usize,
                triangle.attr_u32("p3").unwrap_or(0) as usize,
            ];
            let mut uvs_of_triangle: Option<[usize; 3]> = None;
            let mut colors_of_triangle: Option<[[f64; 4]; 3]> = None;
            let mut material: Option<usize> = None;
            if let Some(group) = group {
                if let Some(indices_of_group) = groups.base.get(group) {
                    material = indices_of_group.get(indices[0]).copied();
                }
                if let Some(colors) = groups.colors.get(group) {
                    colors_of_triangle = Some([
                        colors.get(indices[0]).copied().unwrap_or([1.0; 4]),
                        colors.get(indices[1]).copied().unwrap_or([1.0; 4]),
                        colors.get(indices[2]).copied().unwrap_or([1.0; 4]),
                    ]);
                }
                if let Some(textures) = groups.textures.get(group) {
                    let mut found = [0usize; 3];
                    for (corner, index) in indices.iter().enumerate() {
                        let Some(texture) = textures.get(*index) else { continue };
                        let coordinates = groups.coordinates.get(texture).cloned().unwrap_or_default();
                        let Some(coordinate) = coordinates.get(*index) else { continue };
                        // The texture of a picture has its top at one.
                        let flipped = [coordinate[0], 1.0 - coordinate[1]];
                        let key = (texture.clone(), *index);
                        let at = match uv_index.get(&key) {
                            Some(at) => *at,
                            None => {
                                uvs.push(flipped);
                                let at = uvs.len() - 1;
                                uv_index.insert(key, at);
                                at
                            }
                        };
                        found[corner] = at;
                    }
                    uvs_of_triangle = Some(found);
                }
            }
            if triangles.len() >= MAX_MESH_FACES {
                return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
            }
            triangles.push(Triangle {
                positions: vertices,
                uvs: uvs_of_triangle,
                colors: colors_of_triangle,
                material,
            });
        }
    }

    // The **colours** of the points: a point with two colours is a point
    // the model cannot hold, and it is said so.
    for triangle in &triangles {
        let Some(colors) = triangle.colors else { continue };
        for (corner, position) in triangle.positions.iter().enumerate() {
            let Some(color) = out.colors.get_mut(*position) else { continue };
            if *color != colors[corner] && *color != [1.0, 1.0, 1.0, 1.0] {
                warnings.push(format!("the point {position} has two colours; the first one is kept"));
                continue;
            }
            *color = colors[corner];
        }
    }

    // The **parts**: one for the plain triangles, and one for each
    // material.
    let mut parts: Vec<Part> = Vec::new();
    let mut by_material: BTreeMap<Option<usize>, usize> = BTreeMap::new();
    for triangle in &triangles {
        let key = triangle.material;
        let index = match by_material.get(&key) {
            Some(index) => *index,
            None => {
                if parts.len() >= MAX_MESH_PARTS {
                    return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
                }
                parts.push(Part { material: key, ..Part::default() });
                let index = parts.len() - 1;
                by_material.insert(key, index);
                index
            }
        };
        let Some(part) = parts.get_mut(index) else { continue };
        for (corner, position) in triangle.positions.iter().enumerate() {
            if *position >= out.positions.len() {
                return Err(Error::Malformed(format!(
                    "a face names the point {position}, and there is no such point"
                )));
            }
            part.corners.push(Corner {
                position: *position as u32,
                normal: NO_INDEX,
                uv: match triangle.uvs {
                    Some(uvs) => uvs[corner] as u32,
                    None => NO_INDEX,
                },
            });
        }
        part.face_sizes.push(3);
        if part.corners.len() > MAX_MESH_CORNERS {
            return Err(Error::TooLarge { what: "corners", limit: MAX_MESH_CORNERS });
        }
    }
    out.parts = parts;
    if !uvs.is_empty() {
        out.uv_sets.push(uvs);
    }
    Ok(out)
}

/// The three points of a triangle.
fn corners_of(triangle: &El) -> Option<[usize; 3]> {
    let v1 = triangle.attr_u32("v1")? as usize;
    let v2 = triangle.attr_u32("v2")? as usize;
    let v3 = triangle.attr_u32("v3")? as usize;
    Some([v1, v2, v3])
}

/// A colour of the file: `#rrggbb` or `#rrggbbaa`.
fn colour_of(value: &str) -> Option<[f64; 4]> {
    let value = value.trim().strip_prefix('#')?;
    if value.len() != 6 && value.len() != 8 {
        return None;
    }
    let mut bytes = [0u8; 4];
    bytes[3] = 255;
    for (index, part) in value.as_bytes().chunks(2).enumerate() {
        let text = std::str::from_utf8(part).ok()?;
        bytes[index] = u8::from_str_radix(text, 16).ok()?;
    }
    Some([bytes[0] as f64 / 255.0, bytes[1] as f64 / 255.0, bytes[2] as f64 / 255.0, bytes[3] as f64 / 255.0])
}
