//! The **Alembic** container: the **Ogawa** one.
//!
//! # What is in it
//!
//! An Alembic file is a **cache of geometry over time**, and it is
//! written in the **Ogawa** container: a tree of **groups** and **blocks
//! of data**, and every link in the tree is a number that says where the
//! thing it names lives in the file.
//!
//! The file is a **tree of objects**, and each object says what it is in
//! its **schema**: a transform, a mesh, a face set. A **mesh** says where
//! its points are (`P`), which points make a face (`.faceIndices`) and
//! how many corners each face has (`.faceCounts`); it may also say where
//! its normals are (`N`) and where its texture coordinates are (`uv`).
//!
//! A **face set** says which faces belong to it, and it is what a file
//! calls a material.
//!
//! # What the port found
//!
//! - **The container is a graph of numbers.** A group says how many
//!   children it has, and then the children are the numbers that say
//!   where they are; the highest bit of a number says whether it names a
//!   group or a block of data.
//! - **A property is a type and a shape.** The header of a property says
//!   whether it is a number, an array or a compound, and it says how wide
//!   each element is and how many elements there are in a row.
//! - **The scope of a parameter is said in words.** A parameter of a mesh
//!   may be **per vertex**, **per face**, **per corner** or **the same
//!   for all of them**, and the file says which, in a word.
//! - **What this crate does not keep is said.** The **transform** of an
//!   object has no place in this model, so it is a warning, and the
//!   **hierarchy** of the objects is not kept either.
//! - **The file may be written in two containers.** The old one is
//!   **HDF5**, and it is refused by name: this reader reads Ogawa.

use std::collections::BTreeMap;

use crate::{
    Corner, Error, MAX_MESH_CORNERS, MAX_MESH_FACE_CORNERS, MAX_MESH_FACES, MAX_MESH_FILE_BYTES,
    MAX_MESH_MATERIALS, MAX_MESH_PARTS, MAX_MESH_VERTICES, Material, Mesh, NO_INDEX, Part, Scene,
};

/// The magic of the container this reader reads.
const OGAWA_MAGIC: &[u8] = b"Ogawa";

/// The magic of the other container an Alembic file may be written in.
const HDF5_MAGIC: &[u8] = b"\x89HDF\r\n\x1a\n";

/// The bit of a number that says it names a **block of data** and not a
/// group.
const DATA_BIT: u64 = 1 << 63;

/// The bytes of the **key** that begins every sample.
const SAMPLE_KEY_BYTES: usize = 16;

/// The bytes of the **hash** that ends the header of every object.
const OBJECT_HASH_BYTES: usize = 32;

/// The most **levels** the objects of one file may be nested in.
const MAX_ABC_DEPTH: usize = 64;

/// The most **entries** the indexed meta of one file may hold.
const MAX_ABC_META_ENTRIES: usize = 255;

/// The **Alembic** container.
pub struct Abc;

impl Abc {
    /// Whether the bytes are the container: they begin with `Ogawa`, or
    /// with the magic of the other container this reader refuses.
    pub fn is_abc(bytes: &[u8]) -> bool {
        bytes.starts_with(OGAWA_MAGIC) || bytes.starts_with(HDF5_MAGIC)
    }

    /// Read the container.
    pub fn read(bytes: &[u8]) -> Result<Scene, Error> {
        if bytes.len() > MAX_MESH_FILE_BYTES {
            return Err(Error::TooLarge { what: "bytes", limit: MAX_MESH_FILE_BYTES });
        }
        if bytes.starts_with(HDF5_MAGIC) {
            return Err(Error::Unsupported(
                "an HDF5-based Alembic file; write the file as Alembic Ogawa, the default since \
                 Alembic 1.5"
                    .to_string(),
            ));
        }
        if !bytes.starts_with(OGAWA_MAGIC) || bytes.len() < 16 {
            return Err(Error::Malformed("the file is not an Alembic Ogawa file".to_string()));
        }

        let mut archive = Ogawa { bytes, indexed_meta: vec![String::new()] };
        let root = archive.u64_at(8)?;
        let children = archive.group(root)?;
        // The archive holds six things, and only the third of them is not
        // a block of data: the top object of the file.
        if children.len() < 6 || !(0..6).all(|index| archive.is_data(children[index]) != (index == 2)) {
            return Err(Error::Malformed("the archive group does not have the Alembic layout".to_string()));
        }
        let meta = archive.data(children[5])?.to_vec();
        archive.read_indexed_meta(&meta)?;

        let mut walk = Walk { archive, scene: Scene::default(), materials: BTreeMap::new() };
        walk.object(children[2], "", 0)?;
        Ok(walk.scene)
    }
}

/// The **Ogawa** container: groups, blocks of data, and the numbers that
/// link them.
struct Ogawa<'a> {
    bytes: &'a [u8],
    indexed_meta: Vec<String>,
}

impl Ogawa<'_> {
    /// Whether a number names a block of data.
    fn is_data(&self, reference: u64) -> bool {
        reference & DATA_BIT != 0
    }

    /// The number at an offset of the file.
    fn u64_at(&self, offset: u64) -> Result<u64, Error> {
        let at = usize::try_from(offset)
            .map_err(|_| Error::Malformed("an offset of the file does not fit in memory".to_string()))?;
        let end = at
            .checked_add(8)
            .ok_or_else(|| Error::Malformed("an offset of the file overflows".to_string()))?;
        let bytes = self
            .bytes
            .get(at..end)
            .ok_or_else(|| Error::Malformed(format!("the offset {offset} is past the end of the file")))?;
        let mut eight = [0u8; 8];
        eight.copy_from_slice(bytes);
        Ok(u64::from_le_bytes(eight))
    }

    /// The children of a group.
    fn group(&self, reference: u64) -> Result<Vec<u64>, Error> {
        if self.is_data(reference) {
            return Err(Error::Malformed("the file names a block of data where a group is".to_string()));
        }
        if reference == 0 {
            return Ok(Vec::new());
        }
        let count = self.u64_at(reference)?;
        let room = (self.bytes.len() as u64).saturating_sub(reference.saturating_add(8)) / 8;
        if count > room {
            return Err(Error::Malformed(format!(
                "a group claims {count} children and the file does not hold them"
            )));
        }
        let mut children = Vec::with_capacity(count as usize);
        for index in 0..count {
            children.push(self.u64_at(reference + 8 + 8 * index)?);
        }
        Ok(children)
    }

    /// The bytes of a block of data.
    fn data(&self, reference: u64) -> Result<&[u8], Error> {
        if !self.is_data(reference) {
            return Err(Error::Malformed("the file names a group where a block of data is".to_string()));
        }
        let offset = reference & !DATA_BIT;
        if offset == 0 {
            return Ok(&[]);
        }
        let size = self.u64_at(offset)?;
        let start = usize::try_from(offset + 8)
            .map_err(|_| Error::Malformed("an offset of the file does not fit in memory".to_string()))?;
        let length = usize::try_from(size)
            .map_err(|_| Error::Malformed("a block of the file does not fit in memory".to_string()))?;
        let end = start
            .checked_add(length)
            .ok_or_else(|| Error::Malformed("a block of the file overflows".to_string()))?;
        self.bytes
            .get(start..end)
            .ok_or_else(|| Error::Malformed(format!("a block of {size} bytes runs past the end of the file")))
    }

    /// The meta of an index of the indexed meta.
    fn meta_at(&self, index: u8) -> String {
        self.indexed_meta.get(index as usize).cloned().unwrap_or_default()
    }

    /// The **indexed meta** of the archive: the meta the file names by
    /// number rather than by writing it out again.
    fn read_indexed_meta(&mut self, block: &[u8]) -> Result<(), Error> {
        let mut cursor = Cursor::new(block);
        while !cursor.at_end() && self.indexed_meta.len() < MAX_ABC_META_ENTRIES {
            let length = cursor.u8()? as usize;
            self.indexed_meta.push(cursor.string(length)?);
        }
        Ok(())
    }

    /// The **properties** of a compound: what a group holds.
    fn compound(&self, reference: u64) -> Result<Vec<Prop>, Error> {
        let children = self.group(reference)?;
        let Some(&header) = children.last().filter(|child| self.is_data(**child)) else {
            return Ok(Vec::new());
        };
        let block = self.data(header)?;
        let mut cursor = Cursor::new(block);
        let mut properties: Vec<Prop> = Vec::new();
        while !cursor.at_end() {
            let info = cursor.u32()?;
            let hint = (info & 0x0c) >> 2;
            let kind = match info & 0x03 {
                0 => PropKind::Compound,
                1 => PropKind::Scalar,
                _ => PropKind::Array,
            };
            let pod = (info & 0xf0) >> 4;
            let extent = ((info & 0xff000) >> 12) as usize;
            if kind != PropKind::Compound {
                // The number of samples, and then the shape of the array.
                cursor.hinted(hint)?;
                if info & 0x0200 != 0 {
                    cursor.hinted(hint)?;
                    cursor.hinted(hint)?;
                }
                if info & 0x0100 != 0 {
                    cursor.hinted(hint)?;
                }
            }
            let name_length = cursor.hinted(hint)?;
            let name = cursor.string(name_length)?;
            let meta_index = ((info & 0x0ff0_0000) >> 20) as u8;
            let meta = if meta_index == 0xff {
                let meta_length = cursor.hinted(hint)?;
                cursor.string(meta_length)?
            } else {
                self.meta_at(meta_index)
            };
            let group = children.get(properties.len()).copied().ok_or_else(|| {
                Error::Malformed(format!("the property \"{name}\" has no group of its own"))
            })?;
            properties.push(Prop { name, meta, kind, pod, extent, group });
        }
        Ok(properties)
    }

    /// The **numbers** of a property: its first sample.
    fn values(&self, property: &Prop) -> Result<Vec<f64>, Error> {
        let samples = self.group(property.group)?;
        let Some(&first) = samples.first() else { return Ok(Vec::new()) };
        let block = self.data(first)?;
        let raw = if block.is_empty() {
            block
        } else {
            block.get(SAMPLE_KEY_BYTES..).ok_or_else(|| {
                Error::Malformed(format!("the sample of \"{}\" is shorter than its key", property.name))
            })?
        };
        match property.pod {
            0..=11 => {}
            other => {
                return Err(Error::Unsupported(format!(
                    "the property \"{}\" has the data type {other}, and this reader does not know it",
                    property.name
                )));
            }
        }
        Ok(match property.pod {
            0 | 1 => raw.iter().map(|value| *value as f64).collect(),
            2 => raw.iter().map(|value| *value as i8 as f64).collect(),
            3 => raw.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair) as f64).collect(),
            4 => raw.as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair) as f64).collect(),
            5 => raw.as_chunks::<4>().0.iter().map(|word| u32::from_le_bytes(*word) as f64).collect(),
            6 => raw.as_chunks::<4>().0.iter().map(|word| i32::from_le_bytes(*word) as f64).collect(),
            7 => raw.as_chunks::<8>().0.iter().map(|word| u64::from_le_bytes(*word) as f64).collect(),
            8 => raw.as_chunks::<8>().0.iter().map(|word| i64::from_le_bytes(*word) as f64).collect(),
            9 => raw.as_chunks::<2>().0.iter().map(|pair| half_to_f64(u16::from_le_bytes(*pair))).collect(),
            10 => raw.as_chunks::<4>().0.iter().map(|word| f32::from_le_bytes(*word) as f64).collect(),
            _ => raw.as_chunks::<8>().0.iter().map(|word| f64::from_le_bytes(*word)).collect(),
        })
    }

    /// The **headers** of the children of an object: the name of each and
    /// the meta that says what it is.
    fn object_headers(&self, children: &[u64]) -> Result<Vec<(String, String)>, Error> {
        let Some(&header) = children.last().filter(|child| self.is_data(**child)) else {
            return Ok(Vec::new());
        };
        let block = self.data(header)?;
        let body = block.get(..block.len().saturating_sub(OBJECT_HASH_BYTES)).unwrap_or(block);
        let mut cursor = Cursor::new(body);
        let mut headers = Vec::new();
        while !cursor.at_end() {
            let name_length = cursor.u32()? as usize;
            let name = cursor.string(name_length)?;
            let index = cursor.u8()?;
            let meta = if index == 0xff {
                let meta_length = cursor.u32()? as usize;
                cursor.string(meta_length)?
            } else {
                self.meta_at(index)
            };
            headers.push((name, meta));
        }
        Ok(headers)
    }
}

/// The kind of a property.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PropKind {
    /// A property that holds other properties.
    Compound,
    /// A property that holds one number.
    Scalar,
    /// A property that holds a row of numbers.
    Array,
}

/// One **property** of an object.
struct Prop {
    name: String,
    meta: String,
    kind: PropKind,
    pod: u32,
    extent: usize,
    group: u64,
}

/// A **cursor** over a block of bytes.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Cursor<'a> {
        Cursor { bytes, at: 0 }
    }

    fn at_end(&self) -> bool {
        self.at >= self.bytes.len()
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let end = self.at.checked_add(count).ok_or_else(|| {
            Error::Malformed("a length in the file overflows the length of the file".to_string())
        })?;
        let bytes = self.bytes.get(self.at..end).ok_or_else(|| {
            Error::Malformed("a block of the file ends before the numbers it holds".to_string())
        })?;
        self.at = end;
        Ok(bytes)
    }

    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?.first().copied().unwrap_or(0))
    }

    fn u32(&mut self) -> Result<u32, Error> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// A length, written in the way the header says it is written.
    fn hinted(&mut self, hint: u32) -> Result<usize, Error> {
        Ok(match hint {
            0 => self.u8()? as usize,
            1 => {
                let bytes = self.take(2)?;
                u16::from_le_bytes([bytes[0], bytes[1]]) as usize
            }
            2 => self.u32()? as usize,
            other => {
                return Err(Error::Malformed(format!("the file writes a length in {other} ways")));
            }
        })
    }

    fn string(&mut self, length: usize) -> Result<String, Error> {
        Ok(String::from_utf8_lossy(self.take(length)?).into_owned())
    }
}

/// The **scope** of a parameter: what its numbers are numbered against.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Constant,
    Uniform,
    Vertex,
    FaceVarying,
}

/// One **parameter** of a mesh: its numbers, and how they are numbered.
struct Param {
    values: Vec<f64>,
    indices: Option<Vec<f64>>,
    scope: Scope,
}

impl Param {
    /// The numbers of one corner.
    fn at<const W: usize>(&self, corner: usize, point: usize, face: usize) -> Option<[f64; W]> {
        let index = match self.scope {
            Scope::Constant => 0,
            Scope::Uniform => face,
            Scope::Vertex => point,
            Scope::FaceVarying => corner,
        };
        let index = match &self.indices {
            Some(indices) => {
                let value = *indices.get(index)?;
                if value < 0.0 {
                    return None;
                }
                value as usize
            }
            None => index,
        };
        let start = index.checked_mul(W)?;
        let values = self.values.get(start..start.checked_add(W)?)?;
        values.try_into().ok()
    }
}

/// The **walk** over the objects of the file.
struct Walk<'a> {
    archive: Ogawa<'a>,
    scene: Scene,
    materials: BTreeMap<String, usize>,
}

impl Walk<'_> {
    /// A warning, said once.
    fn warn(&mut self, message: String) {
        if !self.scene.warnings.contains(&message) {
            self.scene.warnings.push(message);
        }
    }

    /// The objects of the file, one group of children at a time.
    fn object(&mut self, reference: u64, xform_name: &str, depth: usize) -> Result<(), Error> {
        if depth > MAX_ABC_DEPTH {
            return Err(Error::Malformed(format!(
                "the objects of the file are nested more than {MAX_ABC_DEPTH} deep"
            )));
        }
        let children = self.archive.group(reference)?;
        let headers = self.archive.object_headers(&children)?;
        for (index, (name, meta)) in headers.iter().enumerate() {
            let Some(group) = children.get(index + 1).copied().filter(|child| !self.archive.is_data(*child))
            else {
                return Err(Error::Malformed(format!("the object \"{name}\" has no group of its own")));
            };
            let schema = meta_of(meta, "schema").unwrap_or_default();
            let kids = self.archive.group(group)?;
            let properties = match kids.first() {
                Some(&first) if !self.archive.is_data(first) => self.archive.compound(first)?,
                _ => Vec::new(),
            };

            if schema.starts_with("AbcGeom_Xform") {
                // The place of an object is not in this model.
                self.warn(format!(
                    "the object \"{name}\" is placed with a transform, and this model has no place \
                     for one"
                ));
            }
            if schema.starts_with("AbcGeom_PolyMesh")
                && let Some(geometry) = compound_of(&properties, &schema, ".geom")
            {
                let sets = self.face_sets(&kids)?;
                let mesh_name = if xform_name.is_empty() { name.clone() } else { xform_name.to_string() };
                let mesh = self.mesh(geometry.group, &mesh_name, &sets)?;
                if self.scene.meshes.len() >= MAX_MESH_PARTS {
                    return Err(Error::TooLarge { what: "parts", limit: MAX_MESH_PARTS });
                }
                self.scene.meshes.push(mesh);
            }

            if !schema.starts_with("AbcGeom_FaceSet") {
                let owner = if schema.starts_with("AbcGeom_Xform") { name.as_str() } else { "" };
                self.object(group, owner, depth + 1)?;
            }
        }
        Ok(())
    }

    /// The **face sets** of a mesh object: the materials of it.
    fn face_sets(&self, kids: &[u64]) -> Result<Vec<(String, Vec<f64>)>, Error> {
        let headers = self.archive.object_headers(kids)?;
        let mut sets = Vec::new();
        for (index, (name, meta)) in headers.iter().enumerate() {
            let schema = meta_of(meta, "schema").unwrap_or_default();
            if !schema.starts_with("AbcGeom_FaceSet") {
                continue;
            }
            let Some(&group) = kids.get(index + 1).filter(|child| !self.archive.is_data(**child)) else {
                continue;
            };
            let properties = match self.archive.group(group)?.first() {
                Some(&first) if !self.archive.is_data(first) => self.archive.compound(first)?,
                _ => continue,
            };
            let Some(faceset) = compound_of(&properties, &schema, ".faceset") else { continue };
            let inner = self.archive.compound(faceset.group)?;
            if let Some(faces) = inner.iter().find(|property| property.name == ".faces") {
                sets.push((name.clone(), self.archive.values(faces)?));
            }
        }
        Ok(sets)
    }

    /// The **mesh** of one object.
    fn mesh(&mut self, reference: u64, name: &str, sets: &[(String, Vec<f64>)]) -> Result<Mesh, Error> {
        let properties = self.archive.compound(reference)?;
        let positions = self.property(&properties, "P")?;
        let indices = self.property(&properties, ".faceIndices")?;
        let counts = self.property(&properties, ".faceCounts")?;

        let points = positions.len() / 3;
        if points > MAX_MESH_VERTICES {
            return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
        }
        if counts.len() > MAX_MESH_FACES {
            return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
        }
        let mut mesh = Mesh { name: name.to_string(), ..Mesh::default() };
        for chunk in positions.as_chunks::<3>().0 {
            mesh.positions.push([chunk[0], chunk[1], chunk[2]]);
        }

        let shape = [points, counts.len(), indices.len()];
        let normals = self.param(&properties, "N", shape)?;
        let uvs = self.param(&properties, "uv", shape)?;

        // The **face sets** say which faces belong to which material.
        let mut material_of: Vec<Option<usize>> = vec![None; counts.len()];
        for (set, (_, faces)) in sets.iter().enumerate() {
            for face in faces {
                if *face < 0.0 {
                    continue;
                }
                let Some(slot) = material_of.get_mut(*face as usize) else { continue };
                if slot.is_none() {
                    *slot = Some(set);
                }
            }
        }

        let mut normal_pool: Vec<[f64; 3]> = Vec::new();
        let mut uv_pool: Vec<[f64; 2]> = Vec::new();
        let mut parts: BTreeMap<Option<usize>, Part> = BTreeMap::new();
        let mut order: Vec<Option<usize>> = Vec::new();
        let mut missing_uvs = 0usize;

        let mut at = 0usize;
        for (face, count) in counts.iter().enumerate() {
            let count = *count;
            if count < 0.0 {
                return Err(Error::Malformed(format!("the face {face} says it has {count} corners")));
            }
            let corners = count as usize;
            if corners > MAX_MESH_FACE_CORNERS {
                return Err(Error::TooLarge { what: "corners", limit: MAX_MESH_FACE_CORNERS });
            }
            let end = at.checked_add(corners).filter(|end| *end <= indices.len()).ok_or_else(|| {
                Error::Malformed(format!("the face {face} has its corners past the end of the indices"))
            })?;
            if corners >= 3 {
                let mut face_corners = Vec::with_capacity(corners);
                for (corner, &point_index) in indices.iter().enumerate().take(end).skip(at) {
                    let point = point_index;
                    if point < 0.0 || point as usize >= mesh.positions.len() {
                        return Err(Error::Malformed(format!(
                            "the face {face} names the point {point}, and there is no such point"
                        )));
                    }
                    let point = point as usize;
                    let normal = match normals.as_ref().and_then(|param| param.at::<3>(corner, point, face)) {
                        Some(value) => intern(&mut normal_pool, value)?,
                        None => NO_INDEX,
                    };
                    let uv = match uvs.as_ref() {
                        Some(param) => match param.at::<2>(corner, point, face) {
                            Some([u, v]) => {
                                // The texture of a picture has its top at one.
                                intern(&mut uv_pool, [u, 1.0 - v])?
                            }
                            None => {
                                missing_uvs += 1;
                                NO_INDEX
                            }
                        },
                        None => NO_INDEX,
                    };
                    face_corners.push(Corner { position: point as u32, normal, uv });
                }
                // The file winds its polygons the other way round, and every
                // container in this crate says the same thing.
                face_corners.reverse();

                let material = match material_of.get(face).copied().flatten().and_then(|set| sets.get(set)) {
                    Some((name, _)) => Some(self.material(name)?),
                    None => None,
                };
                let part = match parts.entry(material) {
                    std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        order.push(material);
                        entry.insert(Part { name: String::new(), material, ..Part::default() })
                    }
                };
                if part.face_sizes.len() >= MAX_MESH_FACES {
                    return Err(Error::TooLarge { what: "faces", limit: MAX_MESH_FACES });
                }
                part.face_sizes.push(face_corners.len() as u32);
                part.corners.extend(face_corners);
                if part.corners.len() > MAX_MESH_CORNERS {
                    return Err(Error::TooLarge { what: "corners", limit: MAX_MESH_CORNERS });
                }
            }
            at = end;
        }

        for material in order {
            if let Some(mut part) = parts.remove(&material) {
                if let Some(index) = material
                    && let Some(material) = self.scene.materials.get(index)
                {
                    part.name = material.name.clone();
                }
                mesh.parts.push(part);
            }
        }
        mesh.normals = normal_pool;
        if !uv_pool.is_empty() {
            mesh.uv_sets.push(uv_pool);
        }
        if missing_uvs > 0 {
            self.warn(format!(
                "{missing_uvs} corners of the file have no texture coordinate, and they say so"
            ));
        }
        Ok(mesh)
    }

    /// The numbers of one property of a mesh.
    fn property(&self, properties: &[Prop], name: &str) -> Result<Vec<f64>, Error> {
        let property = properties
            .iter()
            .find(|property| property.name == name)
            .ok_or_else(|| Error::Malformed(format!("the mesh has no {name}")))?;
        self.archive.values(property)
    }

    /// A **parameter** of a mesh: its numbers, and how they are numbered.
    fn param(&self, properties: &[Prop], name: &str, shape: [usize; 3]) -> Result<Option<Param>, Error> {
        let Some(property) = properties.iter().find(|property| property.name == name) else {
            return Ok(None);
        };
        let (values, indices) = match property.kind {
            PropKind::Array => (self.archive.values(property)?, None),
            PropKind::Compound => {
                let inner = self.archive.compound(property.group)?;
                let Some(values) = inner.iter().find(|property| property.name == ".vals") else {
                    return Ok(None);
                };
                let values = self.archive.values(values)?;
                let indices = match inner.iter().find(|property| property.name == ".indices") {
                    Some(indices) => Some(self.archive.values(indices)?),
                    None => None,
                };
                (values, indices)
            }
            PropKind::Scalar => return Ok(None),
        };
        let width = property.extent.max(1);
        let items = match &indices {
            Some(indices) => indices.len(),
            None => values.len() / width,
        };
        let [points, faces, corners] = shape;
        let scope = match meta_of(&property.meta, "geoScope").as_deref() {
            Some("con") => Scope::Constant,
            Some("uni") => Scope::Uniform,
            Some("vtx" | "var") => Scope::Vertex,
            Some("fvr") => Scope::FaceVarying,
            _ if items == corners => Scope::FaceVarying,
            _ if items == points => Scope::Vertex,
            _ if items == faces => Scope::Uniform,
            _ => Scope::Constant,
        };
        Ok(Some(Param { values, indices, scope }))
    }

    /// The **material** of a face set, by name.
    fn material(&mut self, name: &str) -> Result<usize, Error> {
        if let Some(&index) = self.materials.get(name) {
            return Ok(index);
        }
        if self.scene.materials.len() >= MAX_MESH_MATERIALS {
            return Err(Error::TooLarge { what: "materials", limit: MAX_MESH_MATERIALS });
        }
        let index = self.scene.materials.len();
        self.scene.materials.push(Material { name: name.to_string(), ..Material::default() });
        self.materials.insert(name.to_string(), index);
        Ok(index)
    }
}

/// The value of a key of a meta: `key=value;key=value`.
fn meta_of(meta: &str, key: &str) -> Option<String> {
    meta.split(';')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value.to_string())
}

/// The compound property of a schema: the one whose meta says the schema,
/// or the one with the name.
fn compound_of<'p>(properties: &'p [Prop], schema: &str, name: &str) -> Option<&'p Prop> {
    let compounds = || properties.iter().filter(|property| property.kind == PropKind::Compound);
    compounds()
        .find(|property| meta_of(&property.meta, "schema").as_deref() == Some(schema))
        .or_else(|| compounds().find(|property| property.name == name))
}

/// The index of a number in a pool, and the pool itself.
///
/// The same number twice is one number in the pool: the pool holds what
/// the file says, not how many times it said it.
fn intern<T: Copy + PartialEq>(pool: &mut Vec<T>, value: T) -> Result<u32, Error> {
    if let Some(index) = pool.iter().position(|held| *held == value) {
        return Ok(index as u32);
    }
    if pool.len() >= MAX_MESH_VERTICES {
        return Err(Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES });
    }
    let index = u32::try_from(pool.len())
        .map_err(|_| Error::TooLarge { what: "vertices", limit: MAX_MESH_VERTICES })?;
    pool.push(value);
    Ok(index)
}

/// A number of half a float, as a number of a float.
fn half_to_f64(bits: u16) -> f64 {
    let sign = if bits & 0x8000 != 0 { -1.0_f64 } else { 1.0_f64 };
    let exponent = (bits >> 10) & 0x1f;
    let mantissa = bits & 0x03ff;
    match exponent {
        0 => sign * (f64::from(mantissa) * 2.0_f64.powi(-24)),
        31 => {
            if mantissa == 0 {
                sign * f64::INFINITY
            } else {
                f64::NAN
            }
        }
        _ => sign * ((1.0 + f64::from(mantissa) / 1024.0) * 2.0_f64.powi(i32::from(exponent) - 15)),
    }
}
