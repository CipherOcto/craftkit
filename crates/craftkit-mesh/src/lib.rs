//! `craftkit-mesh` — the **neutral mesh model**, and the readers that fill it.
//!
//! # What this is
//!
//! A mesh is a shape, and a shape has many **containers**: the printing
//! one, the modelling one, the web one, the scan one. Each of them says
//! the same thing in its own words — *here are the points, here are the
//! faces between them* — and each of them says it differently enough that
//! a program that speaks one of them speaks none of the others.
//!
//! This crate is the **one model** the tree speaks, and the **readers**
//! that fill it:
//!
//! - **STL** — the printing container, in its binary form and in its
//!   text form;
//! - **OBJ** — the modelling container, with its groups, its materials
//!   and its texture coordinates;
//! - **PLY** — the scan container, with its header and its lists;
//! - **glTF** — the web container, in its JSON form and in its binary
//!   **GLB** form;
//! - **3MF** — the package container: a ZIP archive whose model part is
//!   XML;
//! - **COLLADA** — the markup container: the whole file is XML;
//! - **FBX** — the binary container: a magic, a version, and a tree of
//!   records;
//! - **Alembic** — the Ogawa container: a tree of groups and blocks of
//!   data, and every link in it is a number.
//!
//! # The model
//!
//! A **mesh** is a pool of **positions**, a pool of **normals**, a pool of
//! **texture coordinates** (one pool per set), a pool of **colours**, and
//! a list of **parts**. A part is a name, a material, and a list of
//! **faces**; a face is a list of **corners**; a corner says which
//! position, which normal and which texture coordinate it uses.
//!
//! **A face is kept whole.** A face of five corners is a face of five
//! corners in the model, and the **triangles** of it are *derived* when
//! somebody asks — never stored, never guessed at read time. The
//! derivation is the ear-clipping of the polygon, and it is the same
//! derivation for every container, so two files that say the same shape
//! say the same triangles.
//!
//! **Nothing is stored that can be derived.** The model holds what the
//! file said: the points, the faces, the names. It does not hold the
//! area of a face, the normal of a face, the bounds of a mesh, or the
//! triangles of a polygon.
//!
//! # What is not here
//!
//! - **A writer.** This crate reads. The tree has no mesh container of
//!   its own to write into, and a writer for a format nobody here
//!   exports would be a library with no caller.
//!
//! # What the port found
//!
//! - **A face is a polygon in four of the five containers.** Only the
//!   web container insists on triangles. Keeping the polygon whole is
//!   what makes the model neutral: a fan that is right for one file is
//!   wrong for another, and the ear-clipping is right for both.
//! - **The printing container has two spellings and no marker.** A file
//!   that begins with `solid` may still be a binary file, so the shape
//!   of the file is read first and the words are read second.
//! - **The web container's binary form is its JSON with a header.** The
//!   two are read by the same reader, and the binary form is the JSON
//!   form with one more chunk.
//! - **The two containers that need a package or a markup say what
//!   their numbers mean in different words.** The 3MF file names a
//!   **property group** and three indices into it; the COLLADA file
//!   names an **input** with an **offset**, and the numbers of a face
//!   are interleaved. Neither is the other's spelling, and the model
//!   is the same for both.
//! - **A polygon of a binary file ends with a negative number.** The
//!   FBX file says the vertices of a polygon by the numbers of the
//!   points, and the last of them is the complement of its number — so
//!   a triangle of the points 0, 1 and 2 ends with `-3`.
//! - **A container of groups and blocks is a tree of numbers.** The
//!   Alembic file names everything by the number that says where it
//!   lives, and the highest bit of that number says whether it names a
//!   group or a block of data. The **scope** of a parameter is said in
//!   words: per vertex, per face, per corner, or the same for all of
//!   them.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod abc;
mod dae;
mod fbx;
mod gltf;
mod obj;
mod ply;
mod stl;
mod threemf;
mod triangulate;

pub use abc::Abc;
pub use dae::Dae;
pub use fbx::Fbx;
pub use gltf::Gltf;
pub use obj::Obj;
pub use ply::Ply;
pub use stl::Stl;
pub use threemf::ThreeMf;

use std::fmt;

/// The index that says **there is nothing there**.
///
/// A corner may have no normal and no texture coordinate, and the model
/// says so with this number rather than with a zero: a zero is a
/// position, and a position is not nothing.
pub const NO_INDEX: u32 = u32::MAX;

/// The most **bytes** one mesh file may hold.
pub const MAX_MESH_FILE_BYTES: usize = 64 * 1024 * 1024;

/// The most **bytes** of JSON one glTF file may hold.
pub const MAX_MESH_JSON_BYTES: usize = 16 * 1024 * 1024;

/// The most **bytes** of header one PLY file may hold.
pub const MAX_MESH_HEADER_BYTES: usize = 1024 * 1024;

/// The most **bytes** one line of a text container may hold.
pub const MAX_MESH_LINE_BYTES: usize = 65_536;

/// The most **vertices** one mesh may hold.
pub const MAX_MESH_VERTICES: usize = 4_000_000;

/// The most **faces** one mesh may hold.
pub const MAX_MESH_FACES: usize = 4_000_000;

/// The most **corners** one mesh may hold.
pub const MAX_MESH_CORNERS: usize = 16_000_000;

/// The most **parts** one file may hold.
pub const MAX_MESH_PARTS: usize = 100_000;

/// The most **materials** one file may hold.
pub const MAX_MESH_MATERIALS: usize = 100_000;

/// The most **sets of texture coordinates** one mesh may hold.
pub const MAX_MESH_UV_SETS: usize = 8;

/// The most **corners** one face may hold.
pub const MAX_MESH_FACE_CORNERS: usize = 4096;

/// The most **elements** one PLY header may declare.
pub const MAX_MESH_ELEMENTS: usize = 64;

/// The most **properties** one PLY element may declare.
pub const MAX_MESH_PROPERTIES: usize = 256;

/// The most **accessors** one glTF file may hold.
pub const MAX_MESH_ACCESSORS: usize = 100_000;

/// Why a mesh could not be read.
///
/// The four kinds are the tree's own: the file is **malformed**, the
/// file is **too large**, the file says something this crate does not
/// **support**, or something the file needs is **missing**.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not the container they claim to be.
    Malformed(String),
    /// A bound of this crate was reached.
    TooLarge {
        /// What was too large.
        what: &'static str,
        /// The bound that was reached.
        limit: usize,
    },
    /// The container is one this crate does not read.
    Unsupported(String),
    /// Something the container needs is not in the file.
    Missing(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed(message) => write!(f, "the file is malformed: {message}"),
            Error::TooLarge { what, limit } => {
                write!(f, "the file holds more than {limit} {what}")
            }
            Error::Unsupported(message) => write!(f, "this crate does not read that: {message}"),
            Error::Missing(message) => write!(f, "something the file needs is missing: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// One **corner** of a face: a position, a normal and a texture coordinate.
///
/// Each of the three is an **index** into a pool, and each may be
/// [`NO_INDEX`] when the file did not say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    /// The position of the corner.
    pub position: u32,
    /// The normal of the corner.
    pub normal: u32,
    /// The texture coordinate of the corner.
    pub uv: u32,
}

impl Corner {
    /// A corner that says a position and nothing else.
    pub fn at(position: u32) -> Corner {
        Corner { position, normal: NO_INDEX, uv: NO_INDEX }
    }
}

/// One **part** of a mesh: a named group of faces.
///
/// A part is what a container calls a **group**, a **solid** or an
/// **object**, and what a file calls a **primitive** when the file is
/// the web one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    /// The name of the part.
    pub name: String,
    /// The **material** of the part, as an index into the materials of
    /// the scene.
    pub material: Option<usize>,
    /// Whether the faces of the part are **smoothed** — whether the
    /// normals of its corners are shared.
    pub smoothing: bool,
    /// How many corners each face has, in order.
    pub face_sizes: Vec<u32>,
    /// The corners of all the faces, in order.
    pub corners: Vec<Corner>,
}

impl Part {
    /// How many **faces** the part holds.
    pub fn face_count(&self) -> usize {
        self.face_sizes.len()
    }

    /// How many **corners** the part holds.
    pub fn corner_count(&self) -> usize {
        self.corners.len()
    }

    /// The **corners** of one face.
    ///
    /// The faces are laid out in order, so the corners of a face are
    /// the ones between the face before it and the face after it.
    pub fn face(&self, index: usize) -> Option<&[Corner]> {
        if index >= self.face_sizes.len() {
            return None;
        }
        let mut start = 0usize;
        for size in self.face_sizes.iter().take(index) {
            start += *size as usize;
        }
        let end = start + self.face_sizes[index] as usize;
        self.corners.get(start..end)
    }
}

/// One **mesh**: the pools of a shape and its parts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// The name of the mesh.
    pub name: String,
    /// The **positions**: the points of the shape.
    pub positions: Vec<[f64; 3]>,
    /// The **normals**.
    pub normals: Vec<[f64; 3]>,
    /// The **texture coordinates**, one pool per set.
    pub uv_sets: Vec<Vec<[f64; 2]>>,
    /// The **colours**.
    pub colors: Vec<[f64; 4]>,
    /// The **parts** of the mesh.
    pub parts: Vec<Part>,
}

/// The **container** of the bytes, by its name, or `None` when the bytes are
/// not one this crate reads.
///
/// The name is the format's own: `STL`, `OBJ`, `PLY`, `glTF`, `GLB`, `3MF`,
/// `COLLADA`, `FBX` or `Alembic`.
pub fn container_of(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() > MAX_MESH_FILE_BYTES {
        return None;
    }
    if Gltf::is_gltf(bytes) {
        Some("GLB")
    } else if Gltf::is_json(bytes) {
        Some("glTF")
    } else if Ply::is_ply(bytes) {
        Some("PLY")
    } else if Obj::is_obj(bytes) {
        Some("OBJ")
    } else if Dae::is_dae(bytes) {
        Some("COLLADA")
    } else if ThreeMf::is_3mf(bytes) {
        Some("3MF")
    } else if Fbx::is_fbx(bytes) {
        Some("FBX")
    } else if Abc::is_abc(bytes) {
        Some("Alembic")
    } else if Stl::is_binary(bytes) || starts_with_solid(bytes) {
        Some("STL")
    } else {
        None
    }
}

/// Whether the bytes begin with the word `solid`, which is how the text form
/// of the printing container begins.
fn starts_with_solid(bytes: &[u8]) -> bool {
    let mut at = 0usize;
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    let bytes = bytes.get(at..).unwrap_or(&[]);
    bytes.len() >= 5 && bytes[..5].eq_ignore_ascii_case(b"solid")
}

impl Mesh {
    /// Read **any** mesh container, and say which one it was.
    ///
    /// The container is found by the shape of the bytes and the words in
    /// them: the binary container of the web one begins with `glTF`, the
    /// scan one with `ply`, and the printing one is the only one left —
    /// and the printing one is read by its length first, because a file
    /// that begins with `solid` may still be a binary file.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        if bytes.len() > MAX_MESH_FILE_BYTES {
            return Err(Error::TooLarge { what: "bytes", limit: MAX_MESH_FILE_BYTES });
        }
        if Gltf::is_gltf(bytes) || Gltf::is_json(bytes) {
            return Gltf::read(bytes);
        }
        if Ply::is_ply(bytes) {
            return Ply::read(bytes);
        }
        if Obj::is_obj(bytes) {
            return Obj::read(bytes);
        }
        if Dae::is_dae(bytes) {
            return Dae::read(bytes);
        }
        if ThreeMf::is_3mf(bytes) {
            return ThreeMf::read(bytes);
        }
        if Fbx::is_fbx(bytes) {
            return Fbx::read(bytes);
        }
        if Abc::is_abc(bytes) {
            return Abc::read(bytes);
        }
        Stl::read(bytes)
    }

    /// The **triangles** of one part, as triples of **corner** indices.
    ///
    /// The triangles are **derived**: a face of five corners becomes
    /// three triangles, and the derivation is the ear-clipping of the
    /// polygon. The same shape gives the same triangles whichever
    /// container it came in.
    pub fn triangles(&self, part: usize) -> Result<Vec<[u32; 3]>, Error> {
        let part = self
            .parts
            .get(part)
            .ok_or_else(|| Error::Missing(format!("the mesh has no part number {part}")))?;
        let mut out = Vec::new();
        // The corner indices a face derives are its own; they are moved to
        // the part's corners by the corner the face begins at.
        let mut start = 0usize;
        for index in 0..part.face_count() {
            let corners = part
                .face(index)
                .ok_or_else(|| Error::Malformed(format!("the face number {index} has no corners")))?;
            let base = u32::try_from(start)
                .map_err(|_| Error::TooLarge { what: "corners", limit: u32::MAX as usize })?;
            for triangle in triangulate::polygon(&self.positions, corners)? {
                let [a, b, c] = triangle;
                out.push([
                    a.checked_add(base)
                        .ok_or(Error::TooLarge { what: "corners", limit: u32::MAX as usize })?,
                    b.checked_add(base)
                        .ok_or(Error::TooLarge { what: "corners", limit: u32::MAX as usize })?,
                    c.checked_add(base)
                        .ok_or(Error::TooLarge { what: "corners", limit: u32::MAX as usize })?,
                ]);
            }
            start += corners.len();
        }
        Ok(out)
    }

    /// The **positions** of the triangles of one part.
    ///
    /// This is the derived thing a canvas wants: the points of the
    /// shape, three at a time.
    pub fn triangle_positions(&self, index: usize) -> Result<Vec<[f64; 3]>, Error> {
        let part = self
            .parts
            .get(index)
            .ok_or_else(|| Error::Missing(format!("the mesh has no part number {index}")))?;
        let triangles = self.triangles(index)?;
        let mut out = Vec::with_capacity(triangles.len() * 3);
        for triangle in triangles {
            for corner in triangle {
                let corner = part
                    .corners
                    .get(corner as usize)
                    .ok_or_else(|| Error::Malformed(format!("the corner {corner} is not in the part")))?;
                let position = self.positions.get(corner.position as usize).ok_or_else(|| {
                    Error::Malformed(format!("the position {} is not in the mesh", corner.position))
                })?;
                out.push(*position);
            }
        }
        Ok(out)
    }
}

/// One **material** of a scene.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Material {
    /// The name of the material.
    pub name: String,
    /// The **base colour**, when the file said one.
    pub base_color: Option<[f64; 4]>,
    /// How **metallic** the material is, when the file said.
    pub metallic: Option<f64>,
    /// How **rough** the material is, when the file said.
    pub roughness: Option<f64>,
}

/// One **scene**: what one file holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// The **meshes** of the scene.
    pub meshes: Vec<Mesh>,
    /// The **materials** of the scene.
    pub materials: Vec<Material>,
    /// The **files** the scene refers to and does not carry.
    pub externals: Vec<String>,
    /// What the reader **noticed** and could not read.
    pub warnings: Vec<String>,
}

impl Scene {
    /// How many **triangles** the scene holds, over all its parts.
    ///
    /// This is a derived value, and it is derived on demand: the model
    /// holds faces, not triangles.
    pub fn triangle_count(&self) -> Result<usize, Error> {
        let mut total = 0;
        for mesh in &self.meshes {
            for part in 0..mesh.parts.len() {
                total += mesh.triangles(part)?.len();
            }
        }
        Ok(total)
    }
}
