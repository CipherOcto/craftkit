//! The **FBX** container: the binary one.
//!
//! # What is in it
//!
//! A binary FBX file is a **magic**, a **version**, and a tree of
//! **records**. Every record says where it ends, how many properties it
//! has, how long the list of them is, and its name; then come the
//! properties, and then the records under it.
//!
//! The scene is two of the top-level records: **Objects** — the
//! geometries, the models and the materials — and **Connections**, which
//! say which model holds which geometry.
//!
//! # What the port found
//!
//! - **A property is a type and a value.** The type is one byte: a
//!   number, a string, a blob, or an **array**. An array is a count, an
//!   **encoding** and a payload, and the encoding may say the payload
//!   is a **zlib** stream.
//! - **A polygon ends with a negative number.** The indices of a
//!   polygon's vertices are the numbers of the points, and the last one
//!   is the bitwise complement of its number: a polygon of three points
//!   ends with a negative number.
//! - **A layer says how its numbers are numbered.** The **mapping** says
//!   whether the numbers are per vertex, per face, per face-corner or
//!   the same for all of them, and the **reference** says whether they
//!   are the numbers themselves or indices into them.
//! - **What this crate does not keep is said.** The **transform** of a
//!   model, the **skins** and the **animations** are not in the model:
//!   the first is a warning, and the other two are not read at all.

use std::collections::{BTreeMap, BTreeSet};

use craftkit_deflate::{Limits as DeflateLimits, zlib};

use crate::{
    Corner, Error, MAX_MESH_CORNERS, MAX_MESH_FACES, MAX_MESH_FILE_BYTES, MAX_MESH_MATERIALS, MAX_MESH_PARTS,
    MAX_MESH_VERTICES, Material, Mesh, NO_INDEX, Part, Scene,
};

/// The magic at the front of a binary FBX file.
const MAGIC: &[u8] = b"Kaydara FBX Binary  \0\x1a\0";

/// The deepest a record may be.
const MAX_DEPTH: usize = 64;

/// The most bytes an array may hold once it is inflated.
const MAX_ARRAY_BYTES: usize = 256 * 1024 * 1024;

/// The **FBX** container.
pub struct Fbx;

impl Fbx {
    /// Whether the bytes are the container: they begin with the magic.
    pub fn is_fbx(bytes: &[u8]) -> bool {
        bytes.starts_with(MAGIC)
    }

    /// Read the container.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        if bytes.len() > MAX_MESH_FILE_BYTES {
            return Err(Error::TooLarge { what: "bytes", limit: MAX_MESH_FILE_BYTES });
        }
        if !bytes.starts_with(MAGIC) {
            return Err(Error::Unsupported(
                "this reader reads the binary form of FBX, and not the text one".to_string(),
            ));
        }
        let mut at = MAGIC.len();
        let version = read_u32(bytes, &mut at)?;
        // The **offsets** of the records are 64 bits wide from version
        // 7500 on, and 32 bits wide before that.
        let wide = version >= 7500;
        let root = read_record(bytes, &mut at, wide, 0)?;
        read_scene(&root)
    }
}

/// One **value**: the property of a record.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    /// A whole number.
    Int(i64),
    /// A number that is not whole.
    Float(f64),
    /// Some text.
    Str(String),
    /// Some bytes.
    Bytes(Vec<u8>),
    /// A list of numbers.
    Floats(Vec<f64>),
    /// A list of whole numbers.
    Ints(Vec<i64>),
}

impl Value {
    /// The value as a number.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(number) => Some(*number as f64),
            Value::Float(number) => Some(*number),
            _ => None,
        }
    }

    /// The value as a whole number.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(number) => Some(*number),
            _ => None,
        }
    }

    /// The value as text.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(text) => Some(text),
            _ => None,
        }
    }

    /// The value as a list of numbers.
    pub fn as_floats(&self) -> Option<&[f64]> {
        match self {
            Value::Floats(numbers) => Some(numbers),
            _ => None,
        }
    }

    /// The value as a list of whole numbers.
    pub fn as_ints(&self) -> Option<&[i64]> {
        match self {
            Value::Ints(numbers) => Some(numbers),
            _ => None,
        }
    }
}

/// One **record**: a name, its properties, and the records under it.
#[derive(Clone, Debug, PartialEq)]
struct Record {
    name: String,
    properties: Vec<Value>,
    children: Vec<Record>,
}

impl Record {
    /// The first child of that name.
    fn child(&self, name: &str) -> Option<&Record> {
        self.children.iter().find(|child| child.name == name)
    }

    /// The children of that name.
    fn kids(&self, name: &str) -> impl Iterator<Item = &Record> {
        self.children.iter().filter(move |child| child.name == name)
    }
}

/// Read the record at the place.
fn read_record(bytes: &[u8], at: &mut usize, wide: bool, depth: usize) -> Result<Record, Error> {
    if depth > MAX_DEPTH {
        return Err(Error::TooLarge { what: "records", limit: MAX_DEPTH });
    }
    let start = *at;
    let header = if wide { 25 } else { 13 };
    let end = read_offset(bytes, at, wide)? as usize;
    let count = read_offset(bytes, at, wide)?;
    let list = read_offset(bytes, at, wide)? as usize;
    let name_length = read_u8(bytes, at)? as usize;
    if end == 0 && count == 0 && list == 0 && name_length == 0 {
        // The **null record**: it says nothing and it ends the list.
        *at = start + header;
        return Ok(Record { name: String::new(), properties: Vec::new(), children: Vec::new() });
    }
    if end <= start || end > bytes.len() {
        return Err(Error::Malformed(format!(
            "the record at {start} ends at {end}, and the file is {} bytes",
            bytes.len()
        )));
    }
    let name = read_text(bytes, at, name_length)?;
    let list_end = at.saturating_add(list);
    if list_end > bytes.len() {
        return Err(Error::Malformed("the properties of a record are outside the file".to_string()));
    }
    let mut properties = Vec::new();
    for _ in 0..count {
        properties.push(read_property(bytes, at)?);
    }
    if *at > list_end {
        return Err(Error::Malformed(
            "the properties of a record are longer than the record says".to_string(),
        ));
    }
    *at = list_end;
    let mut children = Vec::new();
    while *at < end {
        children.push(read_record(bytes, at, wide, depth + 1)?);
    }
    *at = end;
    Ok(Record { name, properties, children })
}

/// Read the property at the place.
fn read_property(bytes: &[u8], at: &mut usize) -> Result<Value, Error> {
    let kind = read_u8(bytes, at)?;
    match kind {
        b'Y' => Ok(Value::Int(i16::from_le_bytes(two(bytes, at)?) as i64)),
        b'C' => Ok(Value::Int(i64::from(read_u8(bytes, at)?))),
        b'I' => Ok(Value::Int(i32::from_le_bytes(four(bytes, at)?) as i64)),
        b'L' => Ok(Value::Int(i64::from_le_bytes(eight(bytes, at)?))),
        b'F' => Ok(Value::Float(f32::from_le_bytes(four(bytes, at)?) as f64)),
        b'D' => Ok(Value::Float(f64::from_le_bytes(eight(bytes, at)?))),
        b'S' => {
            let length = read_u32(bytes, at)? as usize;
            Ok(Value::Str(read_text(bytes, at, length)?))
        }
        b'R' => {
            let length = read_u32(bytes, at)? as usize;
            Ok(Value::Bytes(read_blob(bytes, at, length)?))
        }
        b'f' | b'd' | b'l' | b'i' | b'b' => read_array(bytes, at, kind),
        other => {
            Err(Error::Malformed(format!("the property type {} is not one this reader has", other as char)))
        }
    }
}

/// Read an **array** property.
fn read_array(bytes: &[u8], at: &mut usize, kind: u8) -> Result<Value, Error> {
    let count = read_u32(bytes, at)? as usize;
    let encoding = read_u32(bytes, at)?;
    let compressed = read_u32(bytes, at)? as usize;
    let start = *at;
    let payload = bytes
        .get(start..start.saturating_add(compressed))
        .ok_or_else(|| Error::Malformed("an array is outside the file".to_string()))?;
    let data = match encoding {
        0 => payload.to_vec(),
        1 => zlib(payload, &DeflateLimits { max_output: MAX_ARRAY_BYTES })
            .map_err(|error| Error::Malformed(error.to_string()))?,
        other => {
            return Err(Error::Malformed(format!("the array encoding {other} is not one this reader has")));
        }
    };
    *at = start + compressed;
    let width = match kind {
        b'f' | b'i' => 4,
        b'd' | b'l' => 8,
        _ => 1,
    };
    if count.saturating_mul(width) > data.len() {
        return Err(Error::Malformed("an array is shorter than it says".to_string()));
    }
    match kind {
        b'f' => {
            let mut numbers = Vec::with_capacity(count);
            for chunk in data.as_chunks::<4>().0.iter() {
                numbers.push(f32::from_le_bytes(*chunk) as f64);
            }
            Ok(Value::Floats(numbers))
        }
        b'd' => {
            let mut numbers = Vec::with_capacity(count);
            for chunk in data.as_chunks::<8>().0.iter() {
                numbers.push(f64::from_le_bytes(*chunk));
            }
            Ok(Value::Floats(numbers))
        }
        b'l' => {
            let mut numbers = Vec::with_capacity(count);
            for chunk in data.as_chunks::<8>().0.iter() {
                numbers.push(i64::from_le_bytes(*chunk));
            }
            Ok(Value::Ints(numbers))
        }
        b'i' => {
            let mut numbers = Vec::with_capacity(count);
            for chunk in data.as_chunks::<4>().0.iter() {
                numbers.push(i32::from_le_bytes(*chunk) as i64);
            }
            Ok(Value::Ints(numbers))
        }
        _ => {
            let mut numbers = Vec::with_capacity(count);
            for byte in data.iter().take(count) {
                numbers.push(i64::from(*byte));
            }
            Ok(Value::Ints(numbers))
        }
    }
}

/// Read the scene out of the records.
fn read_scene(root: &Record) -> Result<Scene, Error> {
    let Some(objects) = root.child("Objects") else {
        return Err(Error::Malformed("the file holds no objects".to_string()));
    };
    let mut warnings: Vec<String> = Vec::new();

    // The **materials** of the file, and the number of each one.
    let mut materials: Vec<Material> = Vec::new();
    let mut by_id: BTreeMap<i64, usize> = BTreeMap::new();
    for material in objects.kids("Material") {
        let Some(id) = object_id(material) else { continue };
        let name = object_name(material).unwrap_or_else(|| id.to_string());
        let base_color = material
            .child("DiffuseColor")
            .and_then(|color| color.properties.first())
            .and_then(|value| value.as_f64())
            .map(|red| [red, red, red, 1.0]);
        if materials.len() >= MAX_MESH_MATERIALS {
            return Err(Error::TooLarge { what: "materials", limit: MAX_MESH_MATERIALS });
        }
        let index = materials.len();
        materials.push(Material { name, base_color, metallic: None, roughness: None });
        by_id.insert(id, index);
    }

    // The **models** of the file, by their id: a geometry takes the name
    // of the model that holds it.
    let mut models: BTreeMap<i64, String> = BTreeMap::new();
    for model in objects.kids("Model") {
        let Some(id) = object_id(model) else { continue };
        let name = object_name(model).unwrap_or_else(|| id.to_string());
        models.insert(id, name.clone());
        if model.child("Properties70").is_some() || model.child("Properties60").is_some() {
            warnings.push(format!(
                "the model {name} is placed with a transform, and this model has no place for one"
            ));
        }
    }

    // The **geometries** of the file, by their id.
    let mut geometries: BTreeSet<i64> = BTreeSet::new();
    for geometry in objects.kids("Geometry") {
        if let Some(id) = object_id(geometry) {
            geometries.insert(id);
        }
    }

    // The **connections**: which model holds which geometry.
    let mut owner: BTreeMap<i64, String> = BTreeMap::new();
    if let Some(connections) = root.child("Connections") {
        for connection in connections.children.iter() {
            if connection.name != "C" && connection.name != "Connect" {
                continue;
            }
            let Some(kind) = connection.properties.first().and_then(Value::as_str) else { continue };
            if kind != "OO" {
                continue;
            }
            let Some(child) = connection.properties.get(1).and_then(Value::as_i64) else { continue };
            let Some(parent) = connection.properties.get(2).and_then(Value::as_i64) else { continue };
            if let Some(name) = models.get(&parent)
                && geometries.contains(&child)
            {
                owner.insert(child, name.clone());
            }
        }
    }

    let mut meshes: Vec<Mesh> = Vec::new();
    for geometry in objects.kids("Geometry") {
        if meshes.len() >= MAX_MESH_PARTS {
            return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
        }
        let name = object_id(geometry)
            .and_then(|id| owner.get(&id).cloned())
            .or_else(|| object_name(geometry))
            .unwrap_or_default();
        meshes.push(geometry_mesh(geometry, &name, &by_id)?);
    }

    Ok(Scene { meshes, materials, externals: Vec::new(), warnings })
}

/// The **id** of an object: the number that names it.
fn object_id(record: &Record) -> Option<i64> {
    let first = record.properties.first()?;
    if let Some(number) = first.as_i64() {
        return Some(number);
    }
    record.properties.get(1).and_then(Value::as_i64)
}

/// The **name** of an object: what it calls itself.
///
/// The name is in the text of the object — `Model::Cube` is the model
/// called *Cube* — and the number before it is the id.
fn object_name(record: &Record) -> Option<String> {
    let text = record.properties.iter().find_map(|value| value.as_str())?;
    let name = text.rsplit("::").next().unwrap_or(text);
    Some(name.to_string())
}

/// The mesh of one geometry.
fn geometry_mesh(geometry: &Record, name: &str, materials: &BTreeMap<i64, usize>) -> Result<Mesh, Error> {
    let mut out = Mesh { name: name.to_string(), ..Mesh::default() };

    // The **points**: three numbers each.
    if let Some(vertices) = geometry.child("Vertices")
        && let Some(numbers) = vertices.properties.first().and_then(Value::as_floats)
    {
        for chunk in numbers.chunks(3) {
            if chunk.len() < 3 {
                break;
            }
            if out.positions.len() >= MAX_MESH_VERTICES {
                return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
            }
            out.positions.push([chunk[0], chunk[1], chunk[2]]);
        }
    }

    // The **normals** and the **texture coordinates**: their own pools,
    // and their own numbering.
    let normals = layer(geometry, "LayerElementNormal", "Normals", 3);
    let uvs = layer(geometry, "LayerElementUV", "UV", 2);

    // The **faces**: the indices of the points, and a negative number
    // ends a polygon.
    let Some(indices) = geometry
        .child("PolygonVertexIndex")
        .and_then(|record| record.properties.first())
        .and_then(Value::as_ints)
    else {
        return Ok(out);
    };

    // The **material** of each face.
    let materials_layer = geometry.child("LayerElementMaterial");
    let material_numbers = materials_layer
        .and_then(|layer| layer.child("Materials"))
        .and_then(|record| record.properties.first())
        .and_then(Value::as_ints)
        .unwrap_or(&[]);
    let material_mapping = mapping_of(materials_layer, "ByPolygon");

    let mut parts: Vec<Part> = Vec::new();
    let mut by_material: BTreeMap<Option<usize>, usize> = BTreeMap::new();
    let mut face = 0usize;
    let mut corner = 0usize;
    let mut current: Vec<usize> = Vec::new();
    for index in indices {
        let vertex = if *index < 0 { !*index } else { *index } as usize;
        if *index < 0 {
            // The end of a polygon: the number is the complement of the
            // number of the point.
            current.push(vertex);
            if vertex >= out.positions.len() {
                return Err(Error::Malformed(format!(
                    "a face names the point {vertex}, and there is no such point"
                )));
            }
            let material = material_of(material_numbers, &material_mapping, face, materials);
            let index = part_index(&mut parts, &mut by_material, material)?;
            let Some(part) = parts.get_mut(index) else { continue };
            for position in current.iter() {
                let normal = normals.at(corner, *position);
                let uv = uvs.at(corner, *position);
                part.corners.push(Corner {
                    position: *position as u32,
                    normal: match normal {
                        Some(index) => index as u32,
                        None => NO_INDEX,
                    },
                    uv: match uv {
                        Some(index) => index as u32,
                        None => NO_INDEX,
                    },
                });
            }
            part.face_sizes.push(current.len() as u32);
            if part.corners.len() > MAX_MESH_CORNERS {
                return Err(Error::TooLarge { what: "corners", limit: MAX_MESH_CORNERS });
            }
            face += 1;
            corner += current.len();
            current.clear();
            continue;
        }
        current.push(vertex);
    }
    if parts.len() > MAX_MESH_PARTS {
        return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
    }
    if parts.iter().map(|part| part.face_sizes.len()).sum::<usize>() > MAX_MESH_FACES {
        return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
    }
    out.parts = parts;

    // The **pools** of the normals and of the texture coordinates.
    for chunk in normals.pool.chunks(3) {
        if chunk.len() < 3 {
            break;
        }
        out.normals.push([chunk[0], chunk[1], chunk[2]]);
    }
    let mut coordinates: Vec<[f64; 2]> = Vec::new();
    for chunk in uvs.pool.chunks(2) {
        if chunk.len() < 2 {
            break;
        }
        coordinates.push([chunk[0], chunk[1]]);
    }
    if !coordinates.is_empty() {
        out.uv_sets.push(coordinates);
    }
    Ok(out)
}

/// One **layer**: a pool of numbers and the numbering of them.
struct Layer {
    /// The numbers themselves.
    pool: Vec<f64>,
    /// The indices into them, when the layer says they are indices.
    indices: Vec<i64>,
    /// How the numbers are numbered.
    mapping: String,
    /// Whether the numbers are the numbers themselves or indices into
    /// them.
    direct: bool,
}

impl Layer {
    /// The index of the number a corner has.
    fn at(&self, corner: usize, vertex: usize) -> Option<usize> {
        let base = match self.mapping.as_str() {
            "ByVertex" | "ByVertice" | "ByControlPoint" => vertex,
            "ByPolygon" => corner,
            "AllSame" => 0,
            _ => corner,
        };
        if self.direct {
            return if base < self.pool.len() { Some(base) } else { None };
        }
        let index = *self.indices.get(base)?;
        if index < 0 {
            return None;
        }
        let index = index as usize;
        if index < self.pool.len() { Some(index) } else { None }
    }
}

/// Read a layer element of a geometry.
fn layer(geometry: &Record, name: &str, data: &str, width: usize) -> Layer {
    let mut out = Layer {
        pool: Vec::new(),
        indices: Vec::new(),
        mapping: "ByPolygonVertex".to_string(),
        direct: false,
    };
    let Some(element) = geometry.child(name) else { return out };
    if let Some(text) = element
        .child("MappingInformationType")
        .and_then(|mapping| mapping.properties.first())
        .and_then(Value::as_str)
    {
        out.mapping = text.to_string();
    }
    if let Some(text) = element
        .child("ReferenceInformationType")
        .and_then(|reference| reference.properties.first())
        .and_then(Value::as_str)
    {
        out.direct = text == "Direct";
    }
    if let Some(numbers) = element.child(data).and_then(|record| record.properties.first())
        && let Some(numbers) = numbers.as_floats()
    {
        for chunk in numbers.chunks(width) {
            if chunk.len() < width {
                break;
            }
            out.pool.extend_from_slice(chunk);
        }
    }
    if let Some(indices) = element.child("NormalsIndex").or_else(|| element.child("UVIndex"))
        && let Some(numbers) = indices.properties.first()
        && let Some(numbers) = numbers.as_ints()
    {
        out.indices = numbers.to_vec();
    }
    out
}

/// The numbering a layer says.
fn mapping_of(layer: Option<&Record>, default: &str) -> String {
    let Some(layer) = layer else { return default.to_string() };
    match layer.child("MappingInformationType").and_then(|record| record.properties.first()) {
        Some(value) => value.as_str().unwrap_or(default).to_string(),
        None => default.to_string(),
    }
}

/// The material of a face.
///
/// The numbers of the layer are the **ids** of the materials of the
/// file, and the id says which material of the scene it is.
fn material_of(
    numbers: &[i64],
    mapping: &str,
    face: usize,
    materials: &BTreeMap<i64, usize>,
) -> Option<usize> {
    if numbers.is_empty() {
        return None;
    }
    let number = match mapping {
        "AllSame" => 0,
        _ => face,
    };
    let id = *numbers.get(number)?;
    if id < 0 {
        return None;
    }
    materials.get(&id).copied()
}

/// The part a face belongs to: one for each material.
fn part_index(
    parts: &mut Vec<Part>,
    by_material: &mut BTreeMap<Option<usize>, usize>,
    material: Option<usize>,
) -> Result<usize, Error> {
    match by_material.get(&material) {
        Some(index) => Ok(*index),
        None => {
            if parts.len() >= MAX_MESH_PARTS {
                return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
            }
            parts.push(Part { material, ..Part::default() });
            let index = parts.len() - 1;
            by_material.insert(material, index);
            Ok(index)
        }
    }
}

/// Read a byte at the place.
fn read_u8(bytes: &[u8], at: &mut usize) -> Result<u8, Error> {
    let value = bytes
        .get(*at)
        .copied()
        .ok_or_else(|| Error::Malformed("the file ends in the middle of a number".to_string()))?;
    *at += 1;
    Ok(value)
}

/// Read two bytes at the place.
fn two(bytes: &[u8], at: &mut usize) -> Result<[u8; 2], Error> {
    let slice = bytes
        .get(*at..*at + 2)
        .ok_or_else(|| Error::Malformed("the file ends in the middle of a number".to_string()))?;
    *at += 2;
    Ok([slice[0], slice[1]])
}

/// Read four bytes at the place.
fn four(bytes: &[u8], at: &mut usize) -> Result<[u8; 4], Error> {
    let slice = bytes
        .get(*at..*at + 4)
        .ok_or_else(|| Error::Malformed("the file ends in the middle of a number".to_string()))?;
    *at += 4;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

/// Read eight bytes at the place.
fn eight(bytes: &[u8], at: &mut usize) -> Result<[u8; 8], Error> {
    let slice = bytes
        .get(*at..*at + 8)
        .ok_or_else(|| Error::Malformed("the file ends in the middle of a number".to_string()))?;
    *at += 8;
    Ok([slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7]])
}

/// Read a number at the place: four bytes or eight, as the version says.
fn read_offset(bytes: &[u8], at: &mut usize, wide: bool) -> Result<u64, Error> {
    if wide {
        Ok(u64::from_le_bytes(eight(bytes, at)?))
    } else {
        Ok(u32::from_le_bytes(four(bytes, at)?) as u64)
    }
}

/// Read a number at the place.
fn read_u32(bytes: &[u8], at: &mut usize) -> Result<u32, Error> {
    Ok(u32::from_le_bytes(four(bytes, at)?))
}

/// Read so many bytes at the place.
fn read_blob(bytes: &[u8], at: &mut usize, length: usize) -> Result<Vec<u8>, Error> {
    let slice = bytes
        .get(*at..*at + length)
        .ok_or_else(|| Error::Malformed("the file ends in the middle of a blob".to_string()))?;
    *at += length;
    Ok(slice.to_vec())
}

/// Read so many bytes at the place, as text.
fn read_text(bytes: &[u8], at: &mut usize, length: usize) -> Result<String, Error> {
    let blob = read_blob(bytes, at, length)?;
    Ok(String::from_utf8_lossy(&blob).into_owned())
}
