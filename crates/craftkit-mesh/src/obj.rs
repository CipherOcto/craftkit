//! The **OBJ** container: the modelling one.
//!
//! # What is in it
//!
//! A file of OBJ is a file of **statements**, one per line:
//!
//! ```text
//! v  x y z [r g b]     a point, and sometimes a colour
//! vt u v               a texture coordinate
//! vn x y z             a normal
//! f  a/b/c ...         a face, of three corners or more
//! o  name              an object
//! g  name              a group
//! usemtl name          the material of what follows
//! mtllib file.mtl      a file of materials this one refers to
//! s  off | 1           whether the faces are smoothed
//! ```
//!
//! A corner of a face names a point, a texture coordinate and a normal,
//! and any of the three may be left out: `v`, `v/vt` and `v//vn` are
//! all corners.
//!
//! # The indices
//!
//! An index is counted from one, and it may be **negative**: `-1` is the
//! point that was added last, and the count is relative to the pool **as
//! it stands at that line**. A file that uses the negative form is read
//! the same way whichever reader reads it.
//!
//! # What the port found
//!
//! - **The pools are shared by the parts of the mesh.** An object and a
//!   group are parts of one mesh, and the points they use are points of
//!   that mesh. The upstream gave every object a mesh of its own, with
//!   its own points; this crate keeps one mesh and its parts, and says
//!   so.
//! - **There is no reader of the material file.** The tree has no
//!   resolver for a file beside another one, so a `mtllib` statement is
//!   **recorded** — in the externals of the scene — and the materials
//!   themselves are the names the file used.

use crate::{
    Corner, Error, MAX_MESH_CORNERS, MAX_MESH_FACE_CORNERS, MAX_MESH_FACES, MAX_MESH_FILE_BYTES,
    MAX_MESH_LINE_BYTES, MAX_MESH_MATERIALS, MAX_MESH_PARTS, Material, Mesh, NO_INDEX, Part, Scene,
};

/// The **OBJ** container.
pub struct Obj;

impl Obj {
    /// Whether the bytes are the container.
    ///
    /// The format has no marker of its own, so it is found by its
    /// statements: a file that says where its points are and which of
    /// them a face holds is a file of this kind.
    pub fn is_obj(bytes: &[u8]) -> bool {
        let Ok(text) = std::str::from_utf8(bytes) else { return false };
        let mut points = false;
        let mut faces = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with("v ") {
                points = true;
            }
            if line.starts_with("f ") {
                faces = true;
            }
            if points && faces {
                return true;
            }
        }
        false
    }

    /// Read the container.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        if bytes.len() > MAX_MESH_FILE_BYTES {
            return Err(Error::TooLarge { what: "bytes", limit: MAX_MESH_FILE_BYTES });
        }
        let mut mesh = Mesh { name: "model".to_string(), ..Mesh::default() };
        let mut scene = Scene::default();
        let mut current: Option<Part> = None;
        let mut smoothing = true;

        for line in bytes.split(|byte| *byte == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.len() > MAX_MESH_LINE_BYTES {
                return Err(Error::TooLarge { what: "bytes in one line", limit: MAX_MESH_LINE_BYTES });
            }
            let text =
                std::str::from_utf8(line).map_err(|_| Error::Malformed("a line is not text".to_string()))?;
            let mut words = text.split_whitespace();
            let Some(key) = words.next() else { continue };
            let rest: Vec<&str> = words.collect();
            match key {
                "v" => {
                    let numbers = numbers(&rest)?;
                    if numbers.len() < 3 {
                        return Err(Error::Malformed("a point has fewer than three numbers".to_string()));
                    }
                    mesh.positions.push([numbers[0], numbers[1], numbers[2]]);
                    if numbers.len() >= 6 {
                        mesh.colors.push([numbers[3], numbers[4], numbers[5], 1.0]);
                    }
                }
                "vt" => {
                    let numbers = numbers(&rest)?;
                    if numbers.len() < 2 {
                        return Err(Error::Malformed(
                            "a texture coordinate has fewer than two numbers".to_string(),
                        ));
                    }
                    if mesh.uv_sets.is_empty() {
                        mesh.uv_sets.push(Vec::new());
                    }
                    mesh.uv_sets[0].push([numbers[0], numbers[1]]);
                }
                "vn" => {
                    let numbers = numbers(&rest)?;
                    if numbers.len() < 3 {
                        return Err(Error::Malformed("a normal has fewer than three numbers".to_string()));
                    }
                    mesh.normals.push([numbers[0], numbers[1], numbers[2]]);
                }
                "f" => {
                    if rest.len() < 3 {
                        return Err(Error::Malformed("a face has fewer than three corners".to_string()));
                    }
                    if rest.len() > MAX_MESH_FACE_CORNERS {
                        return Err(Error::TooLarge {
                            what: "corners in one face",
                            limit: MAX_MESH_FACE_CORNERS,
                        });
                    }
                    let mut corners = Vec::with_capacity(rest.len());
                    for word in &rest {
                        corners.push(corner_of(word, &mesh)?);
                    }
                    let part = current.get_or_insert_with(|| Part {
                        name: "default".to_string(),
                        smoothing,
                        ..Part::default()
                    });
                    if part.corners.len() + corners.len() > MAX_MESH_CORNERS {
                        return Err(Error::TooLarge { what: "corners", limit: MAX_MESH_CORNERS });
                    }
                    if part.face_sizes.len() >= MAX_MESH_FACES {
                        return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
                    }
                    part.corners.extend(corners);
                    part.face_sizes.push(rest.len() as u32);
                }
                "o" | "g" => {
                    if let Some(part) = current.take() {
                        mesh.parts.push(part);
                    }
                    if mesh.parts.len() >= MAX_MESH_PARTS {
                        return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
                    }
                    let name = rest.join(" ");
                    let name = if name.is_empty() { key.to_string() } else { name };
                    current = Some(Part { name, smoothing, ..Part::default() });
                }
                "usemtl" => {
                    let name = rest.join(" ");
                    let index = material_index(&mut scene.materials, &name)?;
                    let part = current.get_or_insert_with(|| Part {
                        name: "default".to_string(),
                        smoothing,
                        ..Part::default()
                    });
                    part.material = Some(index);
                }
                "mtllib" => {
                    for name in rest {
                        if !scene.externals.iter().any(|held| held == name) {
                            scene.externals.push(name.to_string());
                        }
                    }
                }
                "s" => {
                    smoothing = !matches!(rest.first().copied(), Some("off") | Some("0"));
                    if let Some(part) = current.as_mut() {
                        part.smoothing = smoothing;
                    }
                }
                _ => {}
            }
        }
        if let Some(part) = current.take() {
            mesh.parts.push(part);
        }
        if mesh.parts.is_empty() {
            return Err(Error::Malformed("the file holds no face".to_string()));
        }
        scene.meshes.push(mesh);
        Ok(scene)
    }
}

/// The **index** of a material by name, adding it when it is new.
fn material_index(materials: &mut Vec<Material>, name: &str) -> Result<usize, Error> {
    if let Some(index) = materials.iter().position(|held| held.name == name) {
        return Ok(index);
    }
    if materials.len() >= MAX_MESH_MATERIALS {
        return Err(Error::TooLarge { what: "materials", limit: MAX_MESH_MATERIALS });
    }
    materials.push(Material { name: name.to_string(), ..Material::default() });
    Ok(materials.len() - 1)
}

/// One **corner** of a face, read from its word.
fn corner_of(word: &str, mesh: &Mesh) -> Result<Corner, Error> {
    let mut parts = word.split('/');
    let position = index_of(parts.next(), mesh.positions.len(), "a point")?;
    let uv = match parts.next() {
        Some("") | None => NO_INDEX,
        Some(text) => index_of(Some(text), mesh.uv_sets.first().map_or(0, Vec::len), "a texture coordinate")?,
    };
    let normal = match parts.next() {
        Some("") | None => NO_INDEX,
        Some(text) => index_of(Some(text), mesh.normals.len(), "a normal")?,
    };
    Ok(Corner { position, normal, uv })
}

/// One **index** of a pool, counted from one or from the end.
fn index_of(text: Option<&str>, length: usize, what: &str) -> Result<u32, Error> {
    let text = text.ok_or_else(|| Error::Malformed(format!("a corner names no {what}")))?;
    if text.is_empty() {
        return Err(Error::Malformed(format!("a corner names no {what}")));
    }
    let value: i64 = text.parse().map_err(|_| Error::Malformed(format!("`{text}` is not an index")))?;
    let resolved = if value > 0 {
        value - 1
    } else if value < 0 {
        length as i64 + value
    } else {
        return Err(Error::Malformed("an index counted from zero".to_string()));
    };
    if resolved < 0 || resolved as usize >= length {
        return Err(Error::Malformed(format!("the index {value} names no {what}")));
    }
    Ok(resolved as u32)
}

/// The **numbers** of a list of words.
fn numbers(words: &[&str]) -> Result<Vec<f64>, Error> {
    let mut out = Vec::with_capacity(words.len());
    for word in words {
        let number: f64 = word.parse().map_err(|_| Error::Malformed(format!("`{word}` is not a number")))?;
        if !number.is_finite() {
            return Err(Error::Malformed(format!("`{word}` is not a finite number")));
        }
        out.push(number);
    }
    Ok(out)
}
