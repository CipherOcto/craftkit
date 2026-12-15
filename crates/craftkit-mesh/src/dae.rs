//! The **COLLADA** container: the markup one.
//!
//! # What is in it
//!
//! A file of COLLADA is XML. It holds **libraries** — of geometries, of
//! materials, of effects and of visual scenes — and a **scene** that
//! says which of them is shown.
//!
//! ```text
//! <COLLADA>
//!   <asset><unit meter="0.01"/><up_axis>Z_UP</up_axis></asset>
//!   <library_geometries>
//!     <geometry id="g" name="Cube">
//!       <mesh>
//!         <source id="p"><float_array id="f" count="9">0 0 0 1 0 0 0 1 0</float_array>
//!           <technique_common><accessor source="#f" count="3" stride="3"/></technique_common></source>
//!         <vertices id="v"><input semantic="POSITION" source="#p"/></vertices>
//!         <triangles count="1"><input semantic="VERTEX" source="#v" offset="0"/>
//!           <p>0 1 2</p></triangles>
//!       </mesh>
//!     </geometry>
//!   </library_geometries>
//! </COLLADA>
//! ```
//!
//! # What the port found
//!
//! - **A source is a pool of numbers and an accessor says how to read
//!   them.** The `float_array` holds the numbers and the **accessor**
//!   says how many of them make a point: its `stride` and its `count`.
//! - **A primitive's indices are interleaved.** The `<input>` elements
//!   say which **offset** each of them has, and the numbers of a `<p>`
//!   are the corners of the face, each of them as many numbers as
//!   there are inputs.
//! - **A vertex is a position.** The `VERTEX` input points at the
//!   `<vertices>` element, and that element says which source the
//!   positions are in.
//! - **What this crate does not keep is said.** The **transform** of a
//!   node, the **unit** of the file and the **axis** it stands up on are
//!   not in the model: they are warnings.

use std::collections::BTreeMap;

use craftkit_xml::El;

use crate::{
    Corner, Error, MAX_MESH_CORNERS, MAX_MESH_FACES, MAX_MESH_FILE_BYTES, MAX_MESH_MATERIALS, MAX_MESH_PARTS,
    MAX_MESH_VERTICES, Material, Mesh, NO_INDEX, Part, Scene,
};

/// The **COLLADA** container.
pub struct Dae;

impl Dae {
    /// Whether the bytes are the container: they are XML, and the root
    /// of it is `COLLADA`.
    pub fn is_dae(bytes: &[u8]) -> bool {
        let head = &bytes[..bytes.len().min(1024)];
        let text = String::from_utf8_lossy(head);
        text.contains("<COLLADA")
    }

    /// Read the container.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        if bytes.len() > MAX_MESH_FILE_BYTES {
            return Err(Error::TooLarge { what: "bytes", limit: MAX_MESH_FILE_BYTES });
        }
        let root = craftkit_xml::parse(bytes).map_err(|error| Error::Malformed(error.to_string()))?;
        if root.name != "COLLADA" {
            return Err(Error::Malformed("the file is not a COLLADA document".to_string()));
        }
        read_document(&root)
    }
}

/// Read the document.
fn read_document(root: &El) -> Result<Scene, Error> {
    let mut warnings: Vec<String> = Vec::new();
    if let Some(asset) = root.child("asset") {
        if let Some(unit) = asset.child("unit").and_then(|unit| unit.attr_f64("meter"))
            && unit != 1.0
        {
            warnings.push(format!("the file's unit is {unit} metre; the numbers are kept as they are"));
        }
        if let Some(axis) = asset.child("up_axis").map(|axis| axis.text.trim().to_string())
            && axis != "Y_UP"
        {
            warnings.push(format!("the file stands on the {axis} axis; the numbers are kept as they are"));
        }
    }

    let mut materials: Vec<Material> = Vec::new();
    let mut by_symbol: BTreeMap<String, usize> = BTreeMap::new();
    read_materials(root, &mut materials, &mut by_symbol)?;

    let mut meshes: Vec<Mesh> = Vec::new();
    if let Some(library) = root.child("library_geometries") {
        for geometry in library.kids("geometry") {
            let Some(mesh) = geometry.child("mesh") else { continue };
            if meshes.len() >= MAX_MESH_PARTS {
                return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
            }
            meshes.push(geometry_mesh(geometry, mesh, &by_symbol, &mut warnings)?);
        }
    }

    // The **nodes** of the visual scene carry the transforms of the
    // objects, and this model has no place for them.
    if let Some(library) = root.child("library_visual_scenes") {
        for scene in library.kids("visual_scene") {
            for node in scene.kids("node") {
                if node
                    .children
                    .iter()
                    .any(|child| matches!(child.name.as_str(), "matrix" | "translate" | "rotate" | "scale"))
                {
                    warnings.push(format!(
                        "the node {} is placed with a transform, and this model has no place for one",
                        node.attr("name").unwrap_or_else(|| node.attr("id").unwrap_or(""))
                    ));
                }
            }
        }
    }

    Ok(Scene { meshes, materials, externals: Vec::new(), warnings })
}

/// Read the library of materials, and the effects they name.
fn read_materials(
    root: &El,
    materials: &mut Vec<Material>,
    by_symbol: &mut BTreeMap<String, usize>,
) -> Result<(), Error> {
    let mut colors: BTreeMap<String, [f64; 4]> = BTreeMap::new();
    if let Some(library) = root.child("library_effects") {
        for effect in library.kids("effect") {
            let Some(id) = effect.attr("id") else { continue };
            let mut color = None;
            if let Some(profile) = effect.child("profile_COMMON")
                && let Some(technique) = profile.child("technique")
            {
                for shading in &technique.children {
                    if let Some(diffuse) = shading.child("diffuse")
                        && let Some(value) = diffuse.child("color")
                    {
                        color = color_of(&value.text);
                    }
                }
            }
            if let Some(color) = color {
                colors.insert(id.to_string(), color);
            }
        }
    }
    let Some(library) = root.child("library_materials") else { return Ok(()) };
    for material in library.kids("material") {
        let name = material.attr("name").unwrap_or_else(|| material.attr("id").unwrap_or("")).to_string();
        let base_color = material
            .child("instance_effect")
            .and_then(|instance| instance.attr("url"))
            .and_then(|url| url.strip_prefix('#'))
            .and_then(|id| colors.get(id).copied());
        if materials.len() >= MAX_MESH_MATERIALS {
            return Err(Error::TooLarge { what: "materials", limit: MAX_MESH_MATERIALS });
        }
        let index = materials.len();
        materials.push(Material { name: name.clone(), base_color, metallic: None, roughness: None });
        if let Some(id) = material.attr("id") {
            by_symbol.insert(id.to_string(), index);
        }
        by_symbol.insert(name, index);
    }
    Ok(())
}

/// The mesh of one geometry.
fn geometry_mesh(
    geometry: &El,
    mesh: &El,
    by_symbol: &BTreeMap<String, usize>,
    warnings: &mut Vec<String>,
) -> Result<Mesh, Error> {
    let name = geometry.attr("name").unwrap_or_else(|| geometry.attr("id").unwrap_or("")).to_string();
    let mut out = Mesh { name, ..Mesh::default() };

    // The **sources**: the pools of numbers, by their id.
    let mut sources: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut strides: BTreeMap<String, usize> = BTreeMap::new();
    for source in mesh.kids("source") {
        let Some(id) = source.attr("id") else { continue };
        let Some(array) = source.child("float_array") else { continue };
        let numbers: Vec<f64> = array
            .text
            .split_whitespace()
            .filter_map(|word| word.parse::<f64>().ok())
            .filter(|number| number.is_finite())
            .collect();
        let stride = source
            .path(&["technique_common", "accessor"])
            .and_then(|accessor| accessor.attr_u32("stride"))
            .unwrap_or(1) as usize;
        sources.insert(id.to_string(), numbers);
        strides.insert(id.to_string(), stride);
    }

    // The **positions**: the source the `<vertices>` element names.
    let position_source = mesh.child("vertices").and_then(|vertices| {
        vertices
            .kids("input")
            .find(|input| input.attr("semantic") == Some("POSITION"))
            .and_then(|input| input.attr("source"))
            .map(|source| source.trim_start_matches('#').to_string())
    });
    let Some(position_source) = position_source else { return Ok(out) };
    let numbers = sources.get(&position_source).cloned().unwrap_or_default();
    let step = strides.get(&position_source).copied().unwrap_or(3).max(1);
    for chunk in numbers.chunks(step) {
        if chunk.len() < 3 {
            break;
        }
        if out.positions.len() >= MAX_MESH_VERTICES {
            return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
        }
        out.positions.push([chunk[0], chunk[1], chunk[2]]);
    }

    // The **normals** and the **texture coordinates**: their own pools,
    // and the index of a corner says which of them it has.
    let mut normals: Vec<[f64; 3]> = Vec::new();
    let mut uvs: Vec<[f64; 2]> = Vec::new();
    let mut normals_of: BTreeMap<String, usize> = BTreeMap::new();
    let mut uvs_of: BTreeMap<String, usize> = BTreeMap::new();

    for primitive in &mesh.children {
        if !matches!(primitive.name.as_str(), "triangles" | "polylist" | "polygons") {
            if matches!(primitive.name.as_str(), "lines" | "linestrips" | "trifans" | "tristrips") {
                warnings.push(format!(
                    "the geometry holds a {} primitive, and this reader reads only faces",
                    primitive.name
                ));
            }
            continue;
        }
        let inputs = inputs_of(primitive);
        let stride = inputs.len();
        if stride == 0 {
            continue;
        }
        for input in &inputs {
            let Some(source) = input.source.clone() else { continue };
            let numbers = sources.get(&source).cloned().unwrap_or_default();
            let step = strides.get(&source).copied().unwrap_or(1).max(1);
            match input.semantic.as_str() {
                "NORMAL" => {
                    if normals_of.contains_key(&source) {
                        continue;
                    }
                    let mut pool = Vec::new();
                    for chunk in numbers.chunks(step) {
                        if chunk.len() < 3 {
                            break;
                        }
                        if pool.len() >= MAX_MESH_VERTICES {
                            return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
                        }
                        pool.push([chunk[0], chunk[1], chunk[2]]);
                    }
                    normals_of.insert(source.clone(), normals.len());
                    normals.extend(pool);
                }
                "TEXCOORD" => {
                    if uvs_of.contains_key(&source) {
                        continue;
                    }
                    let mut pool = Vec::new();
                    for chunk in numbers.chunks(step) {
                        if chunk.len() < 2 {
                            break;
                        }
                        if pool.len() >= MAX_MESH_VERTICES {
                            return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
                        }
                        // The texture of a picture has its top at one.
                        pool.push([chunk[0], 1.0 - chunk[1]]);
                    }
                    uvs_of.insert(source.clone(), uvs.len());
                    uvs.extend(pool);
                }
                _ => {}
            }
        }

        let mut part = Part::default();
        if let Some(symbol) = primitive.attr("material")
            && let Some(material) = by_symbol.get(symbol)
        {
            part.material = Some(*material);
        }
        for face in faces_of(primitive, stride) {
            if part.face_sizes.len() >= MAX_MESH_FACES {
                return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
            }
            let mut corners = Vec::new();
            for numbers in face.chunks(stride) {
                if numbers.len() < stride {
                    continue;
                }
                let corner = corner_of(&inputs, numbers);
                if corner.position >= out.positions.len() {
                    return Err(Error::Malformed(format!(
                        "a face names the point {}, and there is no such point",
                        corner.position
                    )));
                }
                corners.push(Corner {
                    position: corner.position as u32,
                    normal: match corner.normal {
                        Some(normal) if normal < normals.len() => normal as u32,
                        _ => NO_INDEX,
                    },
                    uv: match corner.uv {
                        Some(uv) if uv < uvs.len() => uv as u32,
                        _ => NO_INDEX,
                    },
                });
            }
            if corners.is_empty() {
                continue;
            }
            part.face_sizes.push(corners.len() as u32);
            part.corners.extend(corners);
            if part.corners.len() > MAX_MESH_CORNERS {
                return Err(Error::TooLarge { what: "corners", limit: MAX_MESH_CORNERS });
            }
        }
        if !part.corners.is_empty() {
            out.parts.push(part);
        }
    }

    out.normals = normals;
    if !uvs.is_empty() {
        out.uv_sets.push(uvs);
    }
    Ok(out)
}

/// One **input** of a primitive.
struct Input {
    semantic: String,
    source: Option<String>,
    offset: usize,
}

/// The inputs of a primitive, by their offset.
fn inputs_of(primitive: &El) -> Vec<Input> {
    let mut inputs: Vec<Input> = Vec::new();
    for input in primitive.kids("input") {
        let offset = input.attr_u32("offset").unwrap_or(0) as usize;
        inputs.push(Input {
            semantic: input.attr("semantic").unwrap_or_default().to_string(),
            source: input.attr("source").map(|source| source.trim_start_matches('#').to_string()),
            offset,
        });
    }
    inputs.sort_by_key(|input| input.offset);
    inputs
}

/// The **corners** of one index of a primitive: the position, the normal
/// and the texture coordinate it names.
struct Ref {
    position: usize,
    normal: Option<usize>,
    uv: Option<usize>,
}

/// The corner a group of numbers names.
///
/// The numbers of a corner are the ones of each **input**, in the order
/// of the offsets.
fn corner_of(inputs: &[Input], numbers: &[usize]) -> Ref {
    let mut corner = Ref { position: 0, normal: None, uv: None };
    for (index, input) in inputs.iter().enumerate() {
        let Some(value) = numbers.get(index).copied() else { continue };
        match input.semantic.as_str() {
            "VERTEX" => corner.position = value,
            "NORMAL" => corner.normal = Some(value),
            "TEXCOORD" => corner.uv = Some(value),
            _ => {}
        }
    }
    corner
}

/// The faces of a primitive: the numbers of each corner, in order.
fn faces_of(primitive: &El, stride: usize) -> Vec<Vec<usize>> {
    let mut faces = Vec::new();
    match primitive.name.as_str() {
        "triangles" => {
            for element in primitive.kids("p") {
                let numbers = numbers_of(element);
                for chunk in numbers.chunks(stride * 3) {
                    if chunk.len() == stride * 3 {
                        faces.push(chunk.to_vec());
                    }
                }
            }
        }
        "polylist" => {
            let counts: Vec<usize> = primitive.kids("vcount").flat_map(numbers_of).collect();
            for element in primitive.kids("p") {
                let numbers = numbers_of(element);
                let mut at = 0usize;
                for count in &counts {
                    let end = at + count * stride;
                    if end > numbers.len() {
                        break;
                    }
                    faces.push(numbers[at..end].to_vec());
                    at = end;
                }
            }
        }
        "polygons" => {
            for element in primitive.kids("p") {
                let numbers = numbers_of(element);
                if numbers.len() >= stride && numbers.len().is_multiple_of(stride) {
                    faces.push(numbers);
                }
            }
        }
        _ => {}
    }
    faces
}

/// The numbers of an element.
fn numbers_of(element: &El) -> Vec<usize> {
    element.text.split_whitespace().filter_map(|word| word.parse::<usize>().ok()).collect()
}

/// A colour of the file: four numbers.
fn color_of(text: &str) -> Option<[f64; 4]> {
    let numbers: Vec<f64> = text
        .split_whitespace()
        .filter_map(|word| word.parse::<f64>().ok())
        .filter(|number| number.is_finite())
        .collect();
    if numbers.len() < 3 {
        return None;
    }
    Some([numbers[0], numbers[1], numbers[2], numbers.get(3).copied().unwrap_or(1.0)])
}
