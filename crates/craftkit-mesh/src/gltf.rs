//! The **glTF** container: the web one, in its JSON form and in its
//! binary **GLB** form.
//!
//! # What is in it
//!
//! A file of glTF is a **JSON** description and, sometimes, a **buffer**
//! of numbers beside it. The JSON says:
//!
//! - the **buffers** — where the numbers are;
//! - the **buffer views** — a slice of a buffer, and how its numbers are
//!   laid out;
//! - the **accessors** — how many numbers, of what type, and where they
//!   are;
//! - the **meshes** — the **primitives**, and the attributes of each of
//!   them;
//! - the **materials**, the **nodes** and the **scenes**.
//!
//! The **GLB** form is the same JSON with a header and, usually, one
//! more chunk: the **binary** chunk, which is the first buffer.
//!
//! # What the port found
//!
//! - **The binary form is the JSON form.** A file of GLB holds a JSON
//!   chunk and, perhaps, a binary chunk, and the reader of the two is
//!   the reader of the JSON either way. This crate has one reader and
//!   two doorways into it.
//! - **A buffer may be in the file itself.** A `data:` URI carries the
//!   numbers in the JSON, base64-encoded, and this crate reads it. A
//!   buffer that is a **file beside the file** is refused by name: the
//!   tree has no resolver for a second file, and a mesh that needs one
//!   is not a mesh that can be read here.
//! - **Only triangles are read.** The format has four other modes, and
//!   they are refused rather than guessed at: a file that says a
//!   primitive is a *line* is not a file of faces.

use craftkit_payload::{Limits, Payload, Refusal};

use crate::{
    Corner, Error, MAX_MESH_ACCESSORS, MAX_MESH_CORNERS, MAX_MESH_FACES, MAX_MESH_FILE_BYTES,
    MAX_MESH_JSON_BYTES, MAX_MESH_MATERIALS, MAX_MESH_PARTS, MAX_MESH_UV_SETS, MAX_MESH_VERTICES, Material,
    Mesh, NO_INDEX, Part, Scene,
};

/// The **glTF** container.
pub struct Gltf;

impl Gltf {
    /// Whether the bytes are the **binary** form.
    pub fn is_gltf(bytes: &[u8]) -> bool {
        bytes.len() >= 4 && bytes[..4] == *b"glTF"
    }

    /// Whether the bytes are the **JSON** form of the web container.
    ///
    /// The JSON form has no magic: it is found by its opening brace and the
    /// `asset` member every glTF document carries.
    pub fn is_json(bytes: &[u8]) -> bool {
        let mut at = 0usize;
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if bytes.get(at) != Some(&b'{') {
            return false;
        }
        let Ok(text) = std::str::from_utf8(&bytes[at..]) else { return false };
        text.contains("\"asset\"")
    }

    /// Read the container, whichever form it is in.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        if bytes.len() > MAX_MESH_FILE_BYTES {
            return Err(Error::TooLarge { what: "bytes", limit: MAX_MESH_FILE_BYTES });
        }
        let (json, binary) = split(bytes)?;
        if json.len() > MAX_MESH_JSON_BYTES {
            return Err(Error::TooLarge { what: "bytes of JSON", limit: MAX_MESH_JSON_BYTES });
        }
        let value: serde_json::Value = serde_json::from_slice(json)
            .map_err(|error| Error::Malformed(format!("the JSON is not JSON: {error}")))?;
        let limits =
            Limits { entries: MAX_MESH_ACCESSORS, key_length: 128, text_length: 65_536, value: 1.0e12 };
        let root = Payload::new(&value, limits);
        let buffers = read_buffers(&root, binary)?;
        let views = read_views(&root, &buffers)?;
        let accessors = read_accessors(&root)?;
        let materials = read_materials(&root)?;
        let mut scene = Scene { materials, ..Scene::default() };

        let meshes = list_of(&root, "meshes")?;
        for mesh_value in meshes {
            let mesh = Payload::new(mesh_value, limits);
            let name = opt_text(&mesh, "name")?.unwrap_or("mesh").to_string();
            let primitives = list_of(&mesh, "primitives")?;
            let mut out = Mesh { name: name.clone(), ..Mesh::default() };
            for primitive_value in primitives {
                let primitive = Payload::new(primitive_value, limits);
                let part = read_primitive(&primitive, &accessors, &views, &buffers, &mut out)?;
                if out.parts.len() >= MAX_MESH_PARTS {
                    return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
                }
                out.parts.push(part);
            }
            scene.meshes.push(out);
        }
        Ok(scene)
    }
}

/// One **buffer** of numbers.
struct Buffer {
    bytes: Vec<u8>,
}

/// One **view** of a buffer: a slice, and how its numbers are laid out.
struct View {
    buffer: usize,
    offset: usize,
    length: usize,
    stride: Option<usize>,
}

/// One **accessor**: how many numbers, of what type, and where.
struct Accessor {
    view: Option<usize>,
    offset: usize,
    component: Component,
    count: usize,
    components: usize,
    normalized: bool,
    sparse: Option<Sparse>,
}

/// The **sparse** part of an accessor: the values that are not zero.
struct Sparse {
    count: usize,
    indices: (usize, usize, Component),
    values: (usize, usize),
}

/// The **type** of one number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Component {
    /// A signed byte.
    I8,
    /// An unsigned byte.
    U8,
    /// A signed word.
    I16,
    /// An unsigned word.
    U16,
    /// An unsigned double word.
    U32,
    /// A single-precision float.
    F32,
}

impl Component {
    /// The type of a number the file names.
    fn of(code: f64) -> Result<Component, Error> {
        let component = match code as u32 {
            5120 => Component::I8,
            5121 => Component::U8,
            5122 => Component::I16,
            5123 => Component::U16,
            5125 => Component::U32,
            5126 => Component::F32,
            other => {
                return Err(Error::Unsupported(format!("the component type {other}")));
            }
        };
        Ok(component)
    }

    /// How many **bytes** a number of this type holds.
    fn size(self) -> usize {
        match self {
            Component::I8 | Component::U8 => 1,
            Component::I16 | Component::U16 => 2,
            Component::U32 | Component::F32 => 4,
        }
    }

    /// The number the bytes hold, read as a number.
    fn read(self, bytes: &[u8]) -> f64 {
        match self {
            Component::I8 => bytes[0] as i8 as f64,
            Component::U8 => bytes[0] as f64,
            Component::I16 => i16::from_le_bytes([bytes[0], bytes[1]]) as f64,
            Component::U16 => u16::from_le_bytes([bytes[0], bytes[1]]) as f64,
            Component::U32 => u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64,
            Component::F32 => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64,
        }
    }

    /// The number, **normalised** into the range of a fraction.
    fn normalized(self, value: f64) -> f64 {
        match self {
            Component::I8 => value / 127.0,
            Component::U8 => value / 255.0,
            Component::I16 => value / 32767.0,
            Component::U16 => value / 65535.0,
            _ => value,
        }
    }
}

/// The **JSON** of the file, and the **binary** chunk beside it.
fn split(bytes: &[u8]) -> Result<(&[u8], Option<&[u8]>), Error> {
    if !Gltf::is_gltf(bytes) {
        return Ok((bytes, None));
    }
    if bytes.len() < 12 {
        return Err(Error::Malformed("the binary header is short".to_string()));
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 {
        return Err(Error::Unsupported(format!("the version of the file is {version}")));
    }
    let mut json: Option<&[u8]> = None;
    let mut binary: Option<&[u8]> = None;
    let mut at = 12usize;
    while at + 8 <= bytes.len() {
        let length = u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize;
        let kind = u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]);
        let start = at + 8;
        let end = start + length;
        if end > bytes.len() {
            return Err(Error::Malformed("a chunk runs past the end of the file".to_string()));
        }
        match kind {
            0x4E4F_534A => json = Some(&bytes[start..end]),
            0x004E_4942 => binary = Some(&bytes[start..end]),
            _ => {}
        }
        at = start + length.div_ceil(4) * 4;
    }
    let Some(json) = json else {
        return Err(Error::Malformed("the file has no JSON chunk".to_string()));
    };
    Ok((json, binary))
}

/// The **buffers** of the file: where the numbers are.
fn read_buffers(root: &Payload, binary: Option<&[u8]>) -> Result<Vec<Buffer>, Error> {
    let mut out = Vec::new();
    for value in list_of(root, "buffers")? {
        let buffer = Payload::new(value, root.limits());
        let uri = opt_text(&buffer, "uri")?;
        let bytes = match uri {
            Some(uri) => {
                let Some(encoded) = uri.strip_prefix("data:") else {
                    return Err(Error::Missing(format!(
                        "the buffer `{uri}` is a file beside this one, and this crate cannot open it"
                    )));
                };
                let Some(at) = encoded.find("base64,") else {
                    return Err(Error::Unsupported(
                        "a buffer that is not base64 is not a buffer this crate reads".to_string(),
                    ));
                };
                base64(&encoded[at + "base64,".len()..])?
            }
            None => match binary {
                Some(bytes) => bytes.to_vec(),
                None => {
                    return Err(Error::Missing("the file has a buffer and no bytes".to_string()));
                }
            },
        };
        out.push(Buffer { bytes });
    }
    Ok(out)
}

/// The **views** of the buffers.
fn read_views(root: &Payload, buffers: &[Buffer]) -> Result<Vec<View>, Error> {
    let mut out = Vec::new();
    for value in list_of(root, "bufferViews")? {
        let view = Payload::new(value, root.limits());
        let buffer = number(&view, "buffer")? as usize;
        if buffer >= buffers.len() {
            return Err(Error::Malformed(format!("a view names the buffer {buffer}")));
        }
        let offset = opt_number(&view, "byteOffset")?.unwrap_or(0.0) as usize;
        let length = number(&view, "byteLength")? as usize;
        let stride = opt_number(&view, "byteStride")?.map(|value| value as usize);
        out.push(View { buffer, offset, length, stride });
    }
    Ok(out)
}

/// The **accessors** of the file.
fn read_accessors(root: &Payload) -> Result<Vec<Accessor>, Error> {
    let mut out = Vec::new();
    for value in list_of(root, "accessors")? {
        let accessor = Payload::new(value, root.limits());
        let view = opt_number(&accessor, "bufferView")?.map(|value| value as usize);
        let offset = opt_number(&accessor, "byteOffset")?.unwrap_or(0.0) as usize;
        let component = Component::of(number(&accessor, "componentType")?)?;
        let count = number(&accessor, "count")? as usize;
        let components = match opt_text(&accessor, "type")? {
            Some("SCALAR") => 1,
            Some("VEC2") => 2,
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            Some(other) => {
                return Err(Error::Unsupported(format!("the type `{other}`")));
            }
            None => return Err(Error::Malformed("an accessor has no type".to_string())),
        };
        let normalized = opt_boolean(&accessor, "normalized")?.unwrap_or(false);
        let sparse = match opt_list(&accessor, "sparse")? {
            Some(list) => {
                let sparse = Payload::new(list[0], root.limits());
                let count = number(&sparse, "count")? as usize;
                let indices = Payload::new(
                    opt_value(&sparse, "indices")?
                        .ok_or_else(|| Error::Malformed("a sparse accessor has no indices".to_string()))?,
                    root.limits(),
                );
                let values = Payload::new(
                    opt_value(&sparse, "values")?
                        .ok_or_else(|| Error::Malformed("a sparse accessor has no values".to_string()))?,
                    root.limits(),
                );
                Some(Sparse {
                    count,
                    indices: (
                        number(&indices, "bufferView")? as usize,
                        opt_number(&indices, "byteOffset")?.unwrap_or(0.0) as usize,
                        Component::of(number(&indices, "componentType")?)?,
                    ),
                    values: (
                        number(&values, "bufferView")? as usize,
                        opt_number(&values, "byteOffset")?.unwrap_or(0.0) as usize,
                    ),
                })
            }
            None => None,
        };
        if out.len() >= MAX_MESH_ACCESSORS {
            return Err(Error::TooLarge { what: "accessors", limit: MAX_MESH_ACCESSORS });
        }
        out.push(Accessor { view, offset, component, count, components, normalized, sparse });
    }
    Ok(out)
}

/// The **materials** of the file.
fn read_materials(root: &Payload) -> Result<Vec<Material>, Error> {
    let mut out = Vec::new();
    for value in list_of(root, "materials")? {
        let material = Payload::new(value, root.limits());
        let name = opt_text(&material, "name")?.unwrap_or("material").to_string();
        let mut base_color = None;
        let mut metallic = None;
        let mut roughness = None;
        if let Some(value) = opt_value(&material, "pbrMetallicRoughness")? {
            let pbr = Payload::new(value, root.limits());
            if let Some(values) = opt_list(&pbr, "baseColorFactor")?
                && values.len() >= 4
            {
                base_color = Some([
                    number_of(values[0])?,
                    number_of(values[1])?,
                    number_of(values[2])?,
                    number_of(values[3])?,
                ]);
            }
            metallic = opt_number(&pbr, "metallicFactor")?;
            roughness = opt_number(&pbr, "roughnessFactor")?;
        }
        if out.len() >= MAX_MESH_MATERIALS {
            return Err(Error::TooLarge { what: "materials", limit: MAX_MESH_MATERIALS });
        }
        out.push(Material { name, base_color, metallic, roughness });
    }
    Ok(out)
}

/// One **primitive** of a mesh: its attributes, and the faces they make.
fn read_primitive(
    primitive: &Payload,
    accessors: &[Accessor],
    views: &[View],
    buffers: &[Buffer],
    mesh: &mut Mesh,
) -> Result<Part, Error> {
    let mut part = Part { name: mesh.name.clone(), smoothing: true, ..Part::default() };
    let attributes = primitive.table("attributes").map_err(refusal)?;
    let mut position_accessor = None;
    let mut normal_accessor = None;
    let mut color_accessor = None;
    let mut uv_accessors: Vec<(usize, usize)> = Vec::new();
    for (name, code) in attributes {
        let code = code as usize;
        if name == "POSITION" {
            position_accessor = Some(code);
        } else if name == "NORMAL" {
            normal_accessor = Some(code);
        } else if name == "COLOR_0" {
            color_accessor = Some(code);
        } else if let Some(set) = name.strip_prefix("TEXCOORD_") {
            let set = set.parse::<usize>().unwrap_or(0);
            if set >= MAX_MESH_UV_SETS {
                return Err(Error::TooLarge { what: "sets of texture coordinates", limit: MAX_MESH_UV_SETS });
            }
            uv_accessors.push((set, code));
        }
    }
    let Some(position_accessor) = position_accessor else {
        return Err(Error::Malformed("a primitive has no positions".to_string()));
    };
    let positions = read(accessors, views, buffers, position_accessor)?;
    if positions.len() / 3 > MAX_MESH_VERTICES {
        return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
    }
    for chunk in positions.chunks(3) {
        mesh.positions.push([chunk[0], chunk[1], chunk[2]]);
    }
    if let Some(code) = normal_accessor {
        let normals = read(accessors, views, buffers, code)?;
        for chunk in normals.chunks(3) {
            mesh.normals.push([chunk[0], chunk[1], chunk[2]]);
        }
    }
    if let Some(code) = color_accessor {
        let colors = read(accessors, views, buffers, code)?;
        for chunk in colors.chunks(4) {
            if chunk.len() >= 4 {
                mesh.colors.push([chunk[0], chunk[1], chunk[2], chunk[3]]);
            } else if chunk.len() >= 3 {
                mesh.colors.push([chunk[0], chunk[1], chunk[2], 1.0]);
            }
        }
    }
    for (set, code) in uv_accessors {
        let values = read(accessors, views, buffers, code)?;
        while mesh.uv_sets.len() <= set {
            mesh.uv_sets.push(Vec::new());
        }
        for chunk in values.chunks(2) {
            if chunk.len() >= 2 {
                mesh.uv_sets[set].push([chunk[0], chunk[1]]);
            }
        }
    }

    let indices = match opt_number(primitive, "indices")? {
        Some(code) => read(accessors, views, buffers, code as usize)?,
        None => (0..mesh.positions.len()).map(|index| index as f64).collect(),
    };
    let mode = opt_number(primitive, "mode")?.unwrap_or(4.0) as u32;
    let triangles: Vec<[usize; 3]> = match mode {
        4 => indices
            .chunks(3)
            .filter(|chunk| chunk.len() == 3)
            .map(|chunk| [chunk[0] as usize, chunk[1] as usize, chunk[2] as usize])
            .collect(),
        5 => strip(&indices),
        6 => fan(&indices),
        other => {
            return Err(Error::Unsupported(format!("the primitive mode {other}")));
        }
    };
    if triangles.len() > MAX_MESH_FACES {
        return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
    }
    for triangle in triangles {
        for corner in triangle {
            if corner >= mesh.positions.len() {
                return Err(Error::Malformed(format!(
                    "a face names the point {corner}, and there is no such point"
                )));
            }
            part.corners.push(Corner {
                position: corner as u32,
                normal: if mesh.normals.is_empty() { NO_INDEX } else { corner as u32 },
                uv: if mesh.uv_sets.is_empty() { NO_INDEX } else { corner as u32 },
            });
        }
        part.face_sizes.push(3);
    }
    if part.corners.len() > MAX_MESH_CORNERS {
        return Err(Error::TooLarge { what: "corners", limit: MAX_MESH_CORNERS });
    }
    if let Some(material) = opt_number(primitive, "material")? {
        part.material = Some(material as usize);
    }
    Ok(part)
}

/// The **triangles** of a strip.
fn strip(indices: &[f64]) -> Vec<[usize; 3]> {
    let mut out = Vec::new();
    for index in 0..indices.len().saturating_sub(2) {
        let (a, b, c) = (indices[index] as usize, indices[index + 1] as usize, indices[index + 2] as usize);
        if index % 2 == 0 {
            out.push([a, b, c]);
        } else {
            out.push([b, a, c]);
        }
    }
    out
}

/// The **triangles** of a fan.
fn fan(indices: &[f64]) -> Vec<[usize; 3]> {
    let mut out = Vec::new();
    if indices.is_empty() {
        return out;
    }
    let first = indices[0] as usize;
    for index in 1..indices.len().saturating_sub(1) {
        out.push([first, indices[index] as usize, indices[index + 1] as usize]);
    }
    out
}

/// The **numbers** of an accessor, read out of the buffers.
fn read(accessors: &[Accessor], views: &[View], buffers: &[Buffer], index: usize) -> Result<Vec<f64>, Error> {
    let Some(accessor) = accessors.get(index) else {
        return Err(Error::Malformed(format!("there is no accessor number {index}")));
    };
    let mut out = vec![0.0f64; accessor.count * accessor.components];
    if let Some(view_index) = accessor.view {
        let Some(view) = views.get(view_index) else {
            return Err(Error::Malformed(format!("there is no view number {view_index}")));
        };
        let Some(buffer) = buffers.get(view.buffer) else {
            return Err(Error::Malformed(format!("there is no buffer number {}", view.buffer)));
        };
        let stride = view.stride.unwrap_or(accessor.component.size() * accessor.components);
        let view_end = view.offset + view.length;
        for element in 0..accessor.count {
            let start = view.offset + accessor.offset + element * stride;
            for component in 0..accessor.components {
                let at = start + component * accessor.component.size();
                if at + accessor.component.size() > view_end {
                    return Err(Error::Malformed("an accessor runs past the end of its view".to_string()));
                }
                let Some(slice) = buffer.bytes.get(at..at + accessor.component.size()) else {
                    return Err(Error::Malformed("an accessor runs past the end of its buffer".to_string()));
                };
                let value = accessor.component.read(slice);
                out[element * accessor.components + component] =
                    if accessor.normalized { accessor.component.normalized(value) } else { value };
            }
        }
    }
    if let Some(sparse) = &accessor.sparse {
        let Some(view) = views.get(sparse.indices.0) else {
            return Err(Error::Malformed("a sparse accessor names no view".to_string()));
        };
        let Some(buffer) = buffers.get(view.buffer) else {
            return Err(Error::Malformed("a sparse accessor names no buffer".to_string()));
        };
        let values_view = views
            .get(sparse.values.0)
            .ok_or_else(|| Error::Malformed("a sparse accessor names no view for its values".to_string()))?;
        let Some(values_buffer) = buffers.get(values_view.buffer) else {
            return Err(Error::Malformed("a sparse accessor names no buffer for its values".to_string()));
        };
        for element in 0..sparse.count {
            let at = view.offset + sparse.indices.1 + element * sparse.indices.2.size();
            let Some(slice) = buffer.bytes.get(at..at + sparse.indices.2.size()) else {
                return Err(Error::Malformed("a sparse accessor runs past its buffer".to_string()));
            };
            let index = sparse.indices.2.read(slice) as usize;
            let at = values_view.offset + sparse.values.1 + element * accessor.component.size();
            let Some(slice) = values_buffer.bytes.get(at..at + accessor.component.size()) else {
                return Err(Error::Malformed("a sparse accessor runs past its values".to_string()));
            };
            let value = accessor.component.read(slice);
            let value = if accessor.normalized { accessor.component.normalized(value) } else { value };
            if index >= accessor.count {
                return Err(Error::Malformed(
                    "a sparse accessor names a point that is not there".to_string(),
                ));
            }
            for component in 0..accessor.components {
                out[index * accessor.components + component] = value;
            }
        }
    }
    Ok(out)
}

/// A **number** a JSON holds.
fn number_of(value: &serde_json::Value) -> Result<f64, Error> {
    value
        .as_f64()
        .filter(|number| number.is_finite())
        .ok_or_else(|| Error::Malformed("a number is not a number".to_string()))
}

/// A **number** under a name.
fn number(payload: &Payload, name: &str) -> Result<f64, Error> {
    payload.number(name).map_err(refusal)
}

/// A **number** under a name, if it is there.
fn opt_number(payload: &Payload, name: &str) -> Result<Option<f64>, Error> {
    match payload.number(name) {
        Ok(value) => Ok(Some(value)),
        Err(Refusal::NotFound { .. }) => Ok(None),
        Err(error) => Err(refusal(error)),
    }
}

/// A **string** under a name, if it is there.
fn opt_text<'a>(payload: &Payload<'a>, name: &str) -> Result<Option<&'a str>, Error> {
    match payload.text(name) {
        Ok(value) => Ok(Some(value)),
        Err(Refusal::NotFound { .. }) => Ok(None),
        Err(error) => Err(refusal(error)),
    }
}

/// A **boolean** under a name, if it is there.
fn opt_boolean(payload: &Payload, name: &str) -> Result<Option<bool>, Error> {
    match payload.boolean(name) {
        Ok(value) => Ok(Some(value)),
        Err(Refusal::NotFound { .. }) => Ok(None),
        Err(error) => Err(refusal(error)),
    }
}

/// A **value** under a name, if it is there.
fn opt_value<'a>(payload: &Payload<'a>, name: &str) -> Result<Option<&'a serde_json::Value>, Error> {
    match payload.value(name) {
        Ok(value) => Ok(Some(value)),
        Err(Refusal::NotFound { .. }) => Ok(None),
        Err(error) => Err(refusal(error)),
    }
}

/// A **list** under a name, or nothing.
fn list_of<'a>(payload: &Payload<'a>, name: &str) -> Result<Vec<&'a serde_json::Value>, Error> {
    Ok(opt_list(payload, name)?.unwrap_or_default())
}

/// A **list** under a name, if it is there.
fn opt_list<'a>(payload: &Payload<'a>, name: &str) -> Result<Option<Vec<&'a serde_json::Value>>, Error> {
    match payload.list(name) {
        Ok(value) => Ok(Some(value)),
        Err(Refusal::NotFound { .. }) => Ok(None),
        Err(error) => Err(refusal(error)),
    }
}

/// A **refusal** of the reader, as an error of this crate.
fn refusal(error: Refusal) -> Error {
    Error::Malformed(error.to_string())
}

/// The **bytes** of a base64 text.
fn base64(text: &str) -> Result<Vec<u8>, Error> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in text.bytes() {
        if byte == b'=' || byte == b'\n' || byte == b'\r' {
            continue;
        }
        let Some(position) = ALPHABET.iter().position(|held| *held == byte) else {
            return Err(Error::Malformed("a base64 text holds a character it does not".to_string()));
        };
        buffer = (buffer << 6) | position as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Ok(out)
}
