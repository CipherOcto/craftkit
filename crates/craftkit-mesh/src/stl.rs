//! The **STL** container: the printing one, in its binary form and in its
//! text form.
//!
//! # The two forms
//!
//! - The **binary** form is eighty bytes of header, a count of facets,
//!   and fifty bytes for each facet: a normal, three points and an
//!   attribute word. The count says how long the file is, and the file
//!   is that long — which is how the two forms are told apart, because
//!   a binary file may well begin with the word `solid`.
//! - The **text** form is words: `solid`, `facet`, `outer loop`,
//!   `vertex`, `endloop`, `endfacet`, `endsolid`. The words are not
//!   case-sensitive, and a file may hold more than one solid.
//!
//! # What the port found
//!
//! - **The binary form has no name.** The eighty bytes of the header are
//!   free text that no program is meant to read, and a file that has
//!   something printable in them is named by it and a file that has not
//!   is called `solid`.
//! - **The text form's facet may have more than three corners.** The
//!   format does not say so, but a file may hold a polygon, and this
//!   crate keeps the polygon whole rather than cutting it into a fan.

use crate::{
    Corner, Error, MAX_MESH_FACES, MAX_MESH_FILE_BYTES, MAX_MESH_LINE_BYTES, Mesh, NO_INDEX, Part, Scene,
};

/// The bytes of a **binary** header.
const BINARY_HEADER: usize = 80;

/// The bytes of one **facet** of the binary form.
const BINARY_FACET: usize = 50;

/// The **STL** container.
pub struct Stl;

impl Stl {
    /// Whether the bytes are the **binary** form.
    ///
    /// The count of facets says how long the file is, and the file is
    /// that long: this is the only marker the binary form has.
    pub fn is_binary(bytes: &[u8]) -> bool {
        if bytes.len() < BINARY_HEADER + 4 {
            return false;
        }
        let count = read_u32(&bytes[BINARY_HEADER..BINARY_HEADER + 4]);
        let expected = BINARY_HEADER + 4 + count as usize * BINARY_FACET;
        bytes.len() == expected
    }

    /// Read the container, whichever form it is in.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        if bytes.len() > MAX_MESH_FILE_BYTES {
            return Err(Error::TooLarge { what: "bytes", limit: MAX_MESH_FILE_BYTES });
        }
        if Stl::is_binary(bytes) {
            return Stl::read_binary(bytes);
        }
        if starts_with_word(bytes, b"solid") {
            return Stl::read_ascii(bytes);
        }
        Stl::read_binary(bytes)
    }

    /// Read the **binary** form.
    pub fn read_binary(bytes: &[u8]) -> Result<Scene, Error> {
        if bytes.len() < BINARY_HEADER + 4 {
            return Err(Error::Malformed("the file is too short to be a binary STL".to_string()));
        }
        let count = read_u32(&bytes[BINARY_HEADER..BINARY_HEADER + 4]) as usize;
        if count > MAX_MESH_FACES {
            return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
        }
        let wanted = BINARY_HEADER + 4 + count * BINARY_FACET;
        if bytes.len() < wanted {
            return Err(Error::Malformed(format!(
                "the file says {count} facets and ends before they are all there"
            )));
        }
        let mut mesh = Mesh { name: header_name(&bytes[..BINARY_HEADER]), ..Mesh::default() };
        let mut part = Part { name: mesh.name.clone(), smoothing: false, ..Part::default() };
        for face in 0..count {
            let start = BINARY_HEADER + 4 + face * BINARY_FACET;
            let normal =
                [read_f32(&bytes[start..]), read_f32(&bytes[start + 4..]), read_f32(&bytes[start + 8..])];
            let normal_index = mesh.normals.len() as u32;
            mesh.normals.push(normal);
            for corner in 0..3 {
                let at = start + 12 + corner * 12;
                let position =
                    [read_f32(&bytes[at..]), read_f32(&bytes[at + 4..]), read_f32(&bytes[at + 8..])];
                let index = mesh.positions.len() as u32;
                mesh.positions.push(position);
                part.corners.push(Corner { position: index, normal: normal_index, uv: NO_INDEX });
            }
            part.face_sizes.push(3);
        }
        mesh.parts.push(part);
        Ok(Scene { meshes: vec![mesh], ..Scene::default() })
    }

    /// Read the **text** form.
    pub fn read_ascii(bytes: &[u8]) -> Result<Scene, Error> {
        let mut mesh = Mesh { name: "solid".to_string(), ..Mesh::default() };
        let mut parts: Vec<Part> = Vec::new();
        let mut current: Option<Part> = None;
        let mut facet: Vec<[f64; 3]> = Vec::new();
        let mut normals: Vec<[f64; 3]> = Vec::new();
        let mut facet_normal: Option<[f64; 3]> = None;
        let mut in_loop = false;

        for line in lines(bytes)? {
            let words: Vec<&[u8]> =
                line.split(|b| b.is_ascii_whitespace()).filter(|w| !w.is_empty()).collect();
            let Some(key) = words.first() else { continue };
            let key = lower(key);
            match key.as_slice() {
                b"solid" => {
                    if let Some(part) = current.take() {
                        parts.push(part);
                    }
                    let name = text_of(&words[1..]);
                    let name = if name.is_empty() { "solid".to_string() } else { name };
                    current = Some(Part { name: name.clone(), smoothing: false, ..Part::default() });
                    if mesh.name == "solid" {
                        mesh.name = name;
                    }
                }
                b"facet" => {
                    if current.is_none() {
                        current = Some(Part { name: "solid".to_string(), ..Part::default() });
                    }
                    facet.clear();
                    facet_normal = None;
                    let mut rest = &words[1..];
                    if rest.first().is_some_and(|word| lower(word) == b"normal") {
                        rest = &rest[1..];
                    }
                    let numbers = numbers_of(rest)?;
                    if numbers.len() >= 3 {
                        facet_normal = Some([numbers[0], numbers[1], numbers[2]]);
                    }
                }
                b"outer" => in_loop = true,
                b"vertex" => {
                    let numbers = numbers_of(&words[1..])?;
                    if numbers.len() < 3 {
                        return Err(Error::Malformed("a vertex has fewer than three numbers".to_string()));
                    }
                    facet.push([numbers[0], numbers[1], numbers[2]]);
                }
                b"endloop" => in_loop = false,
                b"endfacet" => {
                    if in_loop {
                        return Err(Error::Malformed("a facet ends without ending its loop".to_string()));
                    }
                    if facet.len() < 3 {
                        return Err(Error::Malformed("a facet has fewer than three corners".to_string()));
                    }
                    if facet.len() > crate::MAX_MESH_FACE_CORNERS {
                        return Err(Error::TooLarge {
                            what: "corners in one face",
                            limit: crate::MAX_MESH_FACE_CORNERS,
                        });
                    }
                    let part =
                        current.get_or_insert_with(|| Part { name: "solid".to_string(), ..Part::default() });
                    let normal_index = match facet_normal {
                        Some(normal) => {
                            let index = normals.len() as u32;
                            normals.push(normal);
                            Some(index)
                        }
                        None => None,
                    };
                    for point in &facet {
                        let index = mesh.positions.len() as u32;
                        mesh.positions.push(*point);
                        part.corners.push(Corner {
                            position: index,
                            normal: normal_index.unwrap_or(NO_INDEX),
                            uv: NO_INDEX,
                        });
                    }
                    part.face_sizes.push(facet.len() as u32);
                }
                b"endsolid" => {
                    if let Some(part) = current.take() {
                        parts.push(part);
                    }
                }
                _ => {}
            }
        }
        if let Some(part) = current.take() {
            parts.push(part);
        }
        mesh.normals = normals;
        mesh.parts = parts;
        if mesh.parts.is_empty() {
            return Err(Error::Malformed("the file holds no solid".to_string()));
        }
        let scene = Scene { meshes: vec![mesh], ..Scene::default() };
        Ok(scene)
    }
}

/// The **lines** of a text container, each one within the bound.
fn lines(bytes: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
    let mut out = Vec::new();
    for line in bytes.split(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.len() > MAX_MESH_LINE_BYTES {
            return Err(Error::TooLarge { what: "bytes in one line", limit: MAX_MESH_LINE_BYTES });
        }
        out.push(line.to_vec());
    }
    Ok(out)
}

/// Whether the bytes begin with the given word, in any case.
fn starts_with_word(bytes: &[u8], word: &[u8]) -> bool {
    if bytes.len() < word.len() {
        return false;
    }
    lower(&bytes[..word.len()]) == word
}

/// A copy of the bytes, in lower case.
fn lower(bytes: &[u8]) -> Vec<u8> {
    bytes.to_ascii_lowercase()
}

/// The rest of a line, as text, without its whitespace.
fn text_of(words: &[&[u8]]) -> String {
    let mut out = String::new();
    for word in words {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&String::from_utf8_lossy(word));
    }
    out
}

/// The **numbers** of the rest of a line.
fn numbers_of(words: &[&[u8]]) -> Result<Vec<f64>, Error> {
    let mut out = Vec::with_capacity(words.len());
    for word in words {
        let text =
            std::str::from_utf8(word).map_err(|_| Error::Malformed("a word is not text".to_string()))?;
        let number: f64 = text.parse().map_err(|_| Error::Malformed(format!("`{text}` is not a number")))?;
        if !number.is_finite() {
            return Err(Error::Malformed(format!("`{text}` is not a finite number")));
        }
        out.push(number);
    }
    Ok(out)
}

/// The **name** of a binary file: what the header says, if it says
/// anything printable.
fn header_name(header: &[u8]) -> String {
    let text: String = header
        .iter()
        .take_while(|byte| **byte != 0)
        .map(|byte| if byte.is_ascii_graphic() || *byte == b' ' { *byte as char } else { '\u{fffd}' })
        .collect();
    let trimmed = text.trim().to_string();
    if trimmed.is_empty() { "solid".to_string() } else { trimmed }
}

/// A **number** of four bytes, little endian.
fn read_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// A **number** of four bytes, little endian, as a float.
fn read_f32(bytes: &[u8]) -> f64 {
    f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
}
