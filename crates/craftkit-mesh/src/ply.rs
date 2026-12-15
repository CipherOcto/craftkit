//! The **PLY** container: the scan one.
//!
//! # What is in it
//!
//! A file of PLY is a **header** and a **body**. The header is words:
//!
//! ```text
//! ply
//! format ascii 1.0
//! comment made by a scanner
//! element vertex 4
//! property float x
//! element face 2
//! property list uchar int vertex_indices
//! end_header
//! ```
//!
//! and the body is the elements the header declared, in order, each of
//! them as many times as it said.
//!
//! # What the port found
//!
//! - **The header is a bound, not a promise.** A header may declare an
//!   element of a hundred million points, and the body may not be
//!   there. The bounds of this crate are on the **header** — how many
//!   elements it may declare and how many properties each of them may
//!   have — and on the **body** — how many points, faces and corners
//!   there may be.
//! - **A point cloud is a file without faces.** The format says a file
//!   of points is a file of PLY, and this crate reads it and says so: a
//!   mesh with no parts and all of its points.
//! - **The texture coordinate of a point is flipped.** The header says
//!   `t` or `v` for the second coordinate, and the convention of the
//!   format is the opposite of the one of a picture: the top of the
//!   texture is one, and not zero.

use crate::{
    Corner, Error, MAX_MESH_CORNERS, MAX_MESH_ELEMENTS, MAX_MESH_FACES, MAX_MESH_HEADER_BYTES,
    MAX_MESH_PROPERTIES, MAX_MESH_VERTICES, Mesh, NO_INDEX, Part, Scene,
};

/// The **PLY** container.
pub struct Ply;

impl Ply {
    /// Whether the bytes are the container: the first word is `ply`.
    pub fn is_ply(bytes: &[u8]) -> bool {
        bytes.len() >= 3 && bytes[..3].eq_ignore_ascii_case(b"ply")
    }

    /// Read the container.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        let header_end = header_end(bytes)?;
        let header = std::str::from_utf8(&bytes[..header_end])
            .map_err(|_| Error::Malformed("the header is not text".to_string()))?;
        let mut format = Format::Ascii;
        let mut elements: Vec<Element> = Vec::new();
        for line in header.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let mut words = line.split_whitespace();
            let Some(key) = words.next() else { continue };
            match key {
                "ply" => {}
                "format" => {
                    let name = words.next().unwrap_or("");
                    format = match name {
                        "ascii" => Format::Ascii,
                        "binary_little_endian" => Format::Binary { big: false },
                        "binary_big_endian" => Format::Binary { big: true },
                        other => {
                            return Err(Error::Unsupported(format!("the format `{other}`")));
                        }
                    };
                }
                "comment" | "obj_info" => {}
                "element" => {
                    let name = words.next().unwrap_or("").to_string();
                    let count = words
                        .next()
                        .and_then(|word| word.parse::<usize>().ok())
                        .ok_or_else(|| Error::Malformed("an element has no count".to_string()))?;
                    if elements.len() >= MAX_MESH_ELEMENTS {
                        return Err(Error::TooLarge { what: "elements", limit: MAX_MESH_ELEMENTS });
                    }
                    elements.push(Element { name, count, properties: Vec::new() });
                }
                "property" => {
                    let Some(element) = elements.last_mut() else {
                        return Err(Error::Malformed(
                            "a property is declared before any element".to_string(),
                        ));
                    };
                    if element.properties.len() >= MAX_MESH_PROPERTIES {
                        return Err(Error::TooLarge { what: "properties", limit: MAX_MESH_PROPERTIES });
                    }
                    let words: Vec<&str> = words.collect();
                    let property = if words.first() == Some(&"list") {
                        if words.len() < 4 {
                            return Err(Error::Malformed("a list property is short".to_string()));
                        }
                        Property {
                            name: words[3].to_string(),
                            kind: PropertyKind::List {
                                count: Kind::of(words[1])?,
                                item: Kind::of(words[2])?,
                            },
                        }
                    } else {
                        if words.len() < 2 {
                            return Err(Error::Malformed("a property is short".to_string()));
                        }
                        Property {
                            name: words[1].to_string(),
                            kind: PropertyKind::Scalar(Kind::of(words[0])?),
                        }
                    };
                    element.properties.push(property);
                }
                "end_header" => {}
                other => {
                    return Err(Error::Unsupported(format!("the header says `{other}`")));
                }
            }
        }

        let mut reader = Reader::new(&bytes[header_end..], format)?;
        let mut mesh = Mesh { name: "model".to_string(), ..Mesh::default() };
        let mut vertex_normals: Vec<u32> = Vec::new();
        let mut vertex_uvs: Vec<u32> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();

        for element in &elements {
            for _ in 0..element.count {
                let mut point = Point::default();
                let mut face: Vec<u32> = Vec::new();
                for property in &element.properties {
                    let (values, list) = match property.kind {
                        PropertyKind::Scalar(kind) => (vec![reader.scalar(kind)?], false),
                        PropertyKind::List { count, item } => {
                            let count = reader.scalar(count)? as usize;
                            (reader.list(count, item)?, true)
                        }
                    };
                    if list && (property.name == "vertex_indices" || property.name == "vertex_index") {
                        for value in values {
                            face.push(index_of(value)?);
                        }
                        continue;
                    }
                    match property.name.as_str() {
                        "x" => point.x = Some(values[0]),
                        "y" => point.y = Some(values[0]),
                        "z" => point.z = Some(values[0]),
                        "nx" => point.nx = Some(values[0]),
                        "ny" => point.ny = Some(values[0]),
                        "nz" => point.nz = Some(values[0]),
                        "s" | "u" => point.u = Some(values[0]),
                        "t" | "v" => point.v = Some(values[0]),
                        "red" => point.red = Some(values[0]),
                        "green" => point.green = Some(values[0]),
                        "blue" => point.blue = Some(values[0]),
                        "alpha" => point.alpha = Some(values[0]),
                        _ => {}
                    }
                }
                if element.name == "vertex" {
                    let (Some(x), Some(y), Some(z)) = (point.x, point.y, point.z) else {
                        return Err(Error::Malformed("a point has no place".to_string()));
                    };
                    if mesh.positions.len() >= MAX_MESH_VERTICES {
                        return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
                    }
                    mesh.positions.push([x, y, z]);
                    let normal = match (point.nx, point.ny, point.nz) {
                        (Some(nx), Some(ny), Some(nz)) => {
                            let index = mesh.normals.len() as u32;
                            mesh.normals.push([nx, ny, nz]);
                            index
                        }
                        _ => NO_INDEX,
                    };
                    vertex_normals.push(normal);
                    let uv = match (point.u, point.v) {
                        (Some(u), Some(v)) => {
                            if mesh.uv_sets.is_empty() {
                                mesh.uv_sets.push(Vec::new());
                            }
                            let index = mesh.uv_sets[0].len() as u32;
                            mesh.uv_sets[0].push([u, 1.0 - v]);
                            index
                        }
                        _ => NO_INDEX,
                    };
                    vertex_uvs.push(uv);
                    if let (Some(red), Some(green), Some(blue)) = (point.red, point.green, point.blue) {
                        let alpha = point.alpha.unwrap_or(1.0);
                        mesh.colors.push([red, green, blue, alpha]);
                    }
                } else if element.name == "face" {
                    if faces.len() >= MAX_MESH_FACES {
                        return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
                    }
                    faces.push(face);
                }
            }
        }

        if !faces.is_empty() {
            let mut part = Part { name: "model".to_string(), smoothing: true, ..Part::default() };
            for face in &faces {
                if face.len() < 3 {
                    return Err(Error::Malformed("a face has fewer than three corners".to_string()));
                }
                for vertex in face {
                    let vertex = *vertex as usize;
                    let Some(normal) = vertex_normals.get(vertex) else {
                        return Err(Error::Malformed(format!(
                            "the face names the point {vertex}, and there is no such point"
                        )));
                    };
                    let uv = vertex_uvs.get(vertex).copied().unwrap_or(NO_INDEX);
                    part.corners.push(Corner { position: vertex as u32, normal: *normal, uv });
                }
                part.face_sizes.push(face.len() as u32);
            }
            if part.corners.len() > MAX_MESH_CORNERS {
                return Err(Error::TooLarge { what: "corners", limit: MAX_MESH_CORNERS });
            }
            mesh.parts.push(part);
        }
        Ok(Scene { meshes: vec![mesh], ..Scene::default() })
    }
}

/// The **format** of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    /// The body is text.
    Ascii,
    /// The body is bytes, in one order or the other.
    Binary { big: bool },
}

/// One **element** of the header.
struct Element {
    name: String,
    count: usize,
    properties: Vec<Property>,
}

/// One **property** of an element.
struct Property {
    name: String,
    kind: PropertyKind,
}

/// The **kind** of a property's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PropertyKind {
    /// A single number.
    Scalar(Kind),
    /// A list of numbers.
    List { count: Kind, item: Kind },
}

/// The **kind** of a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A signed byte.
    I8,
    /// An unsigned byte.
    U8,
    /// A signed word.
    I16,
    /// An unsigned word.
    U16,
    /// A signed double word.
    I32,
    /// An unsigned double word.
    U32,
    /// A single-precision float.
    F32,
    /// A double-precision float.
    F64,
}

impl Kind {
    /// The kind of a name the header gives.
    fn of(name: &str) -> Result<Kind, Error> {
        let kind = match name {
            "char" | "int8" => Kind::I8,
            "uchar" | "uint8" => Kind::U8,
            "short" | "int16" => Kind::I16,
            "ushort" | "uint16" => Kind::U16,
            "int" | "int32" => Kind::I32,
            "uint" | "uint32" => Kind::U32,
            "float" | "float32" => Kind::F32,
            "double" | "float64" => Kind::F64,
            other => {
                return Err(Error::Unsupported(format!("the type `{other}`")));
            }
        };
        Ok(kind)
    }

    /// How many **bytes** a number of this kind holds.
    fn size(self) -> usize {
        match self {
            Kind::I8 | Kind::U8 => 1,
            Kind::I16 | Kind::U16 => 2,
            Kind::I32 | Kind::U32 | Kind::F32 => 4,
            Kind::F64 => 8,
        }
    }
}

/// The **numbers** of one point.
#[derive(Clone, Copy, Debug, Default)]
struct Point {
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    nx: Option<f64>,
    ny: Option<f64>,
    nz: Option<f64>,
    u: Option<f64>,
    v: Option<f64>,
    red: Option<f64>,
    green: Option<f64>,
    blue: Option<f64>,
    alpha: Option<f64>,
}

/// The **reader** over the body.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    big: bool,
    words: Vec<&'a str>,
    word: usize,
    ascii: bool,
}

impl<'a> Reader<'a> {
    /// A reader over a body.
    fn new(bytes: &'a [u8], format: Format) -> Result<Reader<'a>, Error> {
        Ok(match format {
            Format::Ascii => {
                let text = std::str::from_utf8(bytes)
                    .map_err(|_| Error::Malformed("the body is not text".to_string()))?;
                Reader {
                    bytes,
                    at: 0,
                    big: false,
                    words: text.split_whitespace().collect(),
                    word: 0,
                    ascii: true,
                }
            }
            Format::Binary { big } => Reader { bytes, at: 0, big, words: Vec::new(), word: 0, ascii: false },
        })
    }

    /// One **number** of a kind.
    fn scalar(&mut self, kind: Kind) -> Result<f64, Error> {
        if self.ascii {
            let Some(word) = self.words.get(self.word) else {
                return Err(Error::Malformed("the body ends early".to_string()));
            };
            self.word += 1;
            let number: f64 =
                word.parse().map_err(|_| Error::Malformed(format!("`{word}` is not a number")))?;
            if !number.is_finite() {
                return Err(Error::Malformed(format!("`{word}` is not a finite number")));
            }
            return Ok(number);
        }
        let size = kind.size();
        let end = self.at + size;
        if end > self.bytes.len() {
            return Err(Error::Malformed("the body ends early".to_string()));
        }
        let slice = &self.bytes[self.at..end];
        self.at = end;
        let value = match kind {
            Kind::I8 => slice[0] as i8 as f64,
            Kind::U8 => slice[0] as f64,
            Kind::I16 => {
                let bytes: [u8; 2] = [slice[0], slice[1]];
                if self.big { i16::from_be_bytes(bytes) as f64 } else { i16::from_le_bytes(bytes) as f64 }
            }
            Kind::U16 => {
                let bytes: [u8; 2] = [slice[0], slice[1]];
                if self.big { u16::from_be_bytes(bytes) as f64 } else { u16::from_le_bytes(bytes) as f64 }
            }
            Kind::I32 => {
                let bytes: [u8; 4] = [slice[0], slice[1], slice[2], slice[3]];
                if self.big { i32::from_be_bytes(bytes) as f64 } else { i32::from_le_bytes(bytes) as f64 }
            }
            Kind::U32 => {
                let bytes: [u8; 4] = [slice[0], slice[1], slice[2], slice[3]];
                if self.big { u32::from_be_bytes(bytes) as f64 } else { u32::from_le_bytes(bytes) as f64 }
            }
            Kind::F32 => {
                let bytes: [u8; 4] = [slice[0], slice[1], slice[2], slice[3]];
                if self.big { f32::from_be_bytes(bytes) as f64 } else { f32::from_le_bytes(bytes) as f64 }
            }
            Kind::F64 => {
                let mut bytes = [0u8; 8];
                bytes.copy_from_slice(slice);
                if self.big { f64::from_be_bytes(bytes) } else { f64::from_le_bytes(bytes) }
            }
        };
        if !value.is_finite() {
            return Err(Error::Malformed("a number is not finite".to_string()));
        }
        Ok(value)
    }

    /// A **list** of numbers.
    fn list(&mut self, count: usize, item: Kind) -> Result<Vec<f64>, Error> {
        if count > crate::MAX_MESH_CORNERS {
            return Err(Error::TooLarge { what: "numbers in one list", limit: crate::MAX_MESH_CORNERS });
        }
        let mut out = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            out.push(self.scalar(item)?);
        }
        Ok(out)
    }
}

/// Where the **header** ends: the line after `end_header`.
fn header_end(bytes: &[u8]) -> Result<usize, Error> {
    let mut at = 0usize;
    while at < bytes.len() {
        if at > MAX_MESH_HEADER_BYTES {
            return Err(Error::TooLarge { what: "bytes of header", limit: MAX_MESH_HEADER_BYTES });
        }
        let Some(end) = bytes[at..].iter().position(|byte| *byte == b'\n') else {
            return Err(Error::Malformed("the header has no end".to_string()));
        };
        let line = &bytes[at..at + end];
        let trimmed = line.strip_suffix(b"\r").unwrap_or(line);
        if trimmed.eq_ignore_ascii_case(b"end_header") {
            return Ok(at + end + 1);
        }
        at += end + 1;
    }
    Err(Error::Malformed("the header has no end".to_string()))
}

/// An **index** of a point, from a number the file gave.
fn index_of(value: f64) -> Result<u32, Error> {
    if value < 0.0 || value.fract() != 0.0 || value > u32::MAX as f64 {
        return Err(Error::Malformed(format!("`{value}` is not an index")));
    }
    Ok(value as u32)
}
