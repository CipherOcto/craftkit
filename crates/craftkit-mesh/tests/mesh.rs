//! The **neutral mesh model**, and the readers that fill it.
//!
//! The files the tests build are built **here**, in the test: the tree
//! carries no artwork of any kind, and a test that brought its own mesh
//! would break that rule.

use craftkit_mesh::{
    Abc, Dae, Error, Fbx, Gltf, MAX_MESH_ACCESSORS, MAX_MESH_CORNERS, MAX_MESH_ELEMENTS,
    MAX_MESH_FACE_CORNERS, MAX_MESH_FACES, MAX_MESH_FILE_BYTES, MAX_MESH_HEADER_BYTES, MAX_MESH_JSON_BYTES,
    MAX_MESH_LINE_BYTES, MAX_MESH_MATERIALS, MAX_MESH_PARTS, MAX_MESH_PROPERTIES, MAX_MESH_UV_SETS,
    MAX_MESH_VERTICES, Mesh, NO_INDEX, Obj, Ply, Stl, ThreeMf,
};

/// The bytes of a **binary** STL of one facet.
fn a_binary_stl() -> Vec<u8> {
    let mut bytes = vec![0u8; 80];
    bytes.extend_from_slice(&1u32.to_le_bytes());
    for value in [0.0f32, 0.0, 1.0] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for (x, y) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)] {
        for value in [x, y, 0.0f32] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes
}

/// The bytes of a **text** STL of one solid.
fn a_text_stl(corners: usize) -> Vec<u8> {
    let mut text = String::from("solid shape\n  facet normal 0 0 1\n    outer loop\n");
    let pentagon = [(1.0, 0.0), (0.309, 0.951), (-0.809, 0.588), (-0.809, -0.588), (0.309, -0.951)];
    for index in 0..corners {
        let (x, y) = pentagon[index % pentagon.len()];
        text.push_str(&format!("      vertex {x} {y} 0\n"));
    }
    text.push_str("    endloop\n  endfacet\nendsolid shape\n");
    text.into_bytes()
}

/// The bytes of an **OBJ** file.
fn an_obj() -> Vec<u8> {
    let text = "\
v 0 0 0
v 1 0 0
v 0 1 0
vt 0 0
vt 1 0
vn 0 0 1
o triangle
f 1/1/1 2/2/1 3//1
";
    text.as_bytes().to_vec()
}

/// The bytes of a **PLY** file in text.
fn a_text_ply() -> Vec<u8> {
    let text = "\
ply
format ascii 1.0
comment made by a test
element vertex 3
property float x
property float y
property float z
property float nx
property float ny
property float nz
property float s
property float t
element face 1
property list uchar int vertex_indices
end_header
0 0 0 0 0 1 0 1
1 0 0 0 0 1 1 1
0 1 0 0 0 1 0 0
3 0 1 2
";
    text.as_bytes().to_vec()
}

/// The bytes of a **PLY** file in the little-endian binary form.
fn a_binary_ply() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(
        b"ply\nformat binary_little_endian 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n",
    );
    for (x, y) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)] {
        for value in [x, y, 0.0f32] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes.push(3);
    for index in 0..3u32 {
        bytes.extend_from_slice(&index.to_le_bytes());
    }
    bytes
}

/// The **JSON** of a glTF file whose buffer is in the file itself.
fn a_gltf_json() -> Vec<u8> {
    let text = format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"buffers\":[{{\"byteLength\":36,\"uri\":\"data:application/octet-stream;base64,{}\"}}],\
\"bufferViews\":[{{\"buffer\":0,\"byteOffset\":0,\"byteLength\":36}}],\
\"accessors\":[{{\"bufferView\":0,\"componentType\":5126,\"count\":3,\"type\":\"VEC3\"}}],\
\"meshes\":[{{\"name\":\"triangle\",\"primitives\":[{{\"attributes\":{{\"POSITION\":0}},\"material\":0}}]}}],\
\"materials\":[{{\"name\":\"red\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[1,0,0,1],\"metallicFactor\":0.5}}}}]}}",
        "AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"
    );
    text.into_bytes()
}

/// The bytes of a **GLB** file: the JSON, and the binary chunk beside it.
fn a_glb() -> Vec<u8> {
    let json = "{\"asset\":{\"version\":\"2.0\"},\"buffers\":[{\"byteLength\":42}],\
\"bufferViews\":[{\"buffer\":0,\"byteOffset\":0,\"byteLength\":36},{\"buffer\":0,\"byteOffset\":36,\"byteLength\":6}],\
\"accessors\":[{\"bufferView\":0,\"componentType\":5126,\"count\":3,\"type\":\"VEC3\"},\
{\"bufferView\":1,\"componentType\":5123,\"count\":3,\"type\":\"SCALAR\"}],\
\"meshes\":[{\"name\":\"triangle\",\"primitives\":[{\"attributes\":{\"POSITION\":0},\"indices\":1}]}]}";
    let mut binary = Vec::new();
    for (x, y) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)] {
        for value in [x, y, 0.0f32] {
            binary.extend_from_slice(&value.to_le_bytes());
        }
    }
    for index in 0..3u16 {
        binary.extend_from_slice(&index.to_le_bytes());
    }
    let mut json_bytes = json.as_bytes().to_vec();
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let mut binary_bytes = binary;
    while !binary_bytes.len().is_multiple_of(4) {
        binary_bytes.push(0);
    }
    let total = 12 + 8 + json_bytes.len() + 8 + binary_bytes.len();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"glTF");
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&(total as u32).to_le_bytes());
    bytes.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    bytes.extend_from_slice(&json_bytes);
    bytes.extend_from_slice(&(binary_bytes.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    bytes.extend_from_slice(&binary_bytes);
    bytes
}

/// A **binary** STL is read into the model.
#[test]
fn a_binary_stl_is_read() {
    let bytes = a_binary_stl();
    assert!(Stl::is_binary(&bytes), "the file is the binary form");
    let scene = Stl::read(&bytes).expect("the file is read");
    assert_eq!(scene.meshes.len(), 1, "the file holds one mesh");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.parts.len(), 1, "and the mesh holds one part");
    let part = &mesh.parts[0];
    assert_eq!(part.face_count(), 1, "the part holds one face");
    assert_eq!(part.corner_count(), 3, "and the face holds three corners");
    assert_eq!(mesh.positions.len(), 3, "the mesh holds three points");
    assert_eq!(mesh.positions[1], [1.0, 0.0, 0.0], "and the points are the ones of the file");
    assert_eq!(mesh.normals.len(), 1, "the facet has one normal");
    assert_eq!(part.corners[0].normal, 0, "and every corner of the facet uses it");
}

/// The **binary** form is told by the length of the file.
#[test]
fn the_binary_form_is_told_by_its_length() {
    let mut bytes = a_binary_stl();
    bytes.push(0);
    assert!(!Stl::is_binary(&bytes), "a file that is longer than it says is not the binary form");
}

/// A **text** STL is read into the model.
#[test]
fn a_text_stl_is_read() {
    let bytes = a_text_stl(3);
    let scene = Stl::read(&bytes).expect("the file is read");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.name, "shape", "the solid is named by the file");
    assert_eq!(mesh.parts.len(), 1, "the file holds one solid");
    assert_eq!(mesh.parts[0].face_count(), 1, "with one facet");
    assert_eq!(mesh.positions.len(), 3, "and three points");
    assert_eq!(mesh.normals.len(), 1, "and one normal");
}

/// A **facet** of more than three corners is kept whole, and the
/// triangles of it are derived.
#[test]
fn a_polygon_is_kept_whole_and_triangulated_on_demand() {
    let bytes = a_text_stl(5);
    let scene = Stl::read(&bytes).expect("the file is read");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.parts[0].face_sizes, vec![5], "the facet is a face of five corners");
    let triangles = mesh.triangles(0).expect("the face is triangulated");
    assert_eq!(triangles.len(), 3, "a face of five corners is three triangles");
    let positions = mesh.triangle_positions(0).expect("the triangles have points");
    assert_eq!(positions.len(), 9, "three triangles are nine points");
}

/// An **OBJ** file is read into the model.
#[test]
fn an_obj_is_read() {
    let bytes = an_obj();
    let scene = Obj::read(&bytes).expect("the file is read");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.positions.len(), 3, "the file holds three points");
    assert_eq!(mesh.uv_sets.len(), 1, "and one set of texture coordinates");
    assert_eq!(mesh.uv_sets[0].len(), 2, "with two of them");
    assert_eq!(mesh.normals.len(), 1, "and one normal");
    let part = &mesh.parts[0];
    assert_eq!(part.name, "triangle", "the object is named by the file");
    assert_eq!(part.face_count(), 1, "and holds one face");
    let face = part.face(0).expect("the face is there");
    assert_eq!(face.len(), 3, "with three corners");
    assert_eq!(face[0].position, 0, "the first corner is the first point");
    assert_eq!(face[0].uv, 0, "and the first texture coordinate");
    assert_eq!(face[0].normal, 0, "and the normal");
    assert_eq!(face[2].uv, NO_INDEX, "and a corner may name no texture coordinate");
}

/// The **indices** of an OBJ file may count from the end.
#[test]
fn the_indices_of_an_obj_may_count_from_the_end() {
    let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\n";
    let scene = Obj::read(text.as_bytes()).expect("the file is read");
    let face = scene.meshes[0].parts[0].face(0).expect("the face is there");
    assert_eq!(face[0].position, 0, "the last point is the first corner");
    assert_eq!(face[2].position, 2, "and the first point is the last corner");
}

/// An **OBJ** file holds as many objects as it says.
#[test]
fn an_obj_holds_its_objects() {
    let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\no first\no second\nf 1 2 3\n";
    let scene = Obj::read(text.as_bytes()).expect("the file is read");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.parts.len(), 2, "the file holds two objects");
    assert_eq!(mesh.parts[0].name, "first", "the first is named by the file");
    assert_eq!(mesh.parts[1].name, "second", "and so is the second");
}

/// A **PLY** file in text is read into the model.
#[test]
fn a_text_ply_is_read() {
    let bytes = a_text_ply();
    assert!(Ply::is_ply(&bytes), "the file is a PLY");
    let scene = Ply::read(&bytes).expect("the file is read");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.positions.len(), 3, "the file holds three points");
    assert_eq!(mesh.normals.len(), 3, "and three normals");
    assert_eq!(mesh.uv_sets[0].len(), 3, "and three texture coordinates");
    assert_eq!(mesh.uv_sets[0][0], [0.0, 0.0], "the texture coordinate is flipped");
    assert_eq!(mesh.parts.len(), 1, "the file holds one part");
    assert_eq!(mesh.parts[0].face_count(), 1, "with one face");
}

/// A **PLY** file in the binary form is read into the model, and the
/// model does not care which form it came in.
#[test]
fn a_binary_ply_is_read() {
    let scene = Ply::read(&a_binary_ply()).expect("the file is read");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.positions.len(), 3, "the file holds three points");
    assert_eq!(mesh.parts[0].face_count(), 1, "and one face");
    let text = Ply::read(&a_text_ply()).expect("the text file is read");
    assert_eq!(mesh.positions, text.meshes[0].positions, "the two forms of the file say the same shape");
}

/// A **glTF** file whose buffer is in the file itself is read.
#[test]
fn a_gltf_is_read() {
    let bytes = a_gltf_json();
    let scene = Gltf::read(&bytes).expect("the file is read");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.name, "triangle", "the mesh is named by the file");
    assert_eq!(mesh.positions.len(), 3, "and holds three points");
    assert_eq!(mesh.parts.len(), 1, "and one primitive");
    assert_eq!(mesh.parts[0].face_count(), 1, "with one face");
    assert_eq!(scene.materials.len(), 1, "the file holds one material");
    assert_eq!(scene.materials[0].base_color, Some([1.0, 0.0, 0.0, 1.0]), "and its colour");
    assert_eq!(scene.materials[0].metallic, Some(0.5), "and how metallic it is");
}

/// A **GLB** file is the JSON form with a header, and it is read.
#[test]
fn a_glb_is_read() {
    let bytes = a_glb();
    assert!(Gltf::is_gltf(&bytes), "the file is the binary form");
    let scene = Gltf::read(&bytes).expect("the file is read");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.positions.len(), 3, "the file holds three points");
    assert_eq!(mesh.parts[0].face_count(), 1, "and one face");
    let triangles = mesh.triangles(0).expect("the face is triangulated");
    assert_eq!(triangles.len(), 1, "and one triangle");
}

/// A **package**: a ZIP archive, written by hand.
///
/// The parts are **stored**, not compressed: a reader of a package is
/// tested against packages that were written by somebody else.
fn a_package(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    for (name, data) in parts {
        let name = name.as_bytes();
        let body = data.as_bytes();
        let checksum = craftkit_zip::crc32(body);
        let offset = out.len() as u32;
        // The **local header**.
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&checksum.to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(body);
        // The **directory entry**.
        directory.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&checksum.to_le_bytes());
        directory.extend_from_slice(&(body.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(body.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u32.to_le_bytes());
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(name);
    }
    let directory_at = out.len() as u32;
    out.extend_from_slice(&directory);
    // The **end of the directory**.
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    out.extend_from_slice(&(directory.len() as u32).to_le_bytes());
    out.extend_from_slice(&directory_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// A **3MF** package: a model part, and a material group.
fn a_threemf() -> Vec<u8> {
    a_package(&[(
        "3D/3dmodel.model",
        r##"<model unit="millimeter">
          <resources>
            <object id="1" name="Cube" type="model">
              <mesh>
                <vertices>
                  <vertex x="0" y="0" z="0"/>
                  <vertex x="1" y="0" z="0"/>
                  <vertex x="0" y="1" z="0"/>
                </vertices>
                <triangles>
                  <triangle v1="0" v2="1" v3="2" pid="2" p1="0" p2="0" p3="0"/>
                </triangles>
              </mesh>
            </object>
            <basematerials id="2"><base name="red" displaycolor="#ff0000"/></basematerials>
          </resources>
          <build><item objectid="1"/></build>
        </model>"##,
    )])
}

/// A **COLLADA** document: a geometry, a material and a scene.
fn a_dae() -> Vec<u8> {
    br##"<COLLADA xmlns="http://www.collada.org/2005/11/COLLADASchema" version="1.4.1">
  <asset><unit meter="0.01"/><up_axis>Z_UP</up_axis></asset>
  <library_geometries>
    <geometry id="g" name="Triangle">
      <mesh>
        <source id="p">
          <float_array id="f" count="9">0 0 0 1 0 0 0 1 0</float_array>
          <technique_common><accessor source="#f" count="3" stride="3"/></technique_common>
        </source>
        <source id="n">
          <float_array id="fn" count="9">0 0 1 0 0 1 0 0 1</float_array>
          <technique_common><accessor source="#fn" count="3" stride="3"/></technique_common>
        </source>
        <source id="t">
          <float_array id="ft" count="6">0 0 1 0 0 1</float_array>
          <technique_common><accessor source="#ft" count="3" stride="2"/></technique_common>
        </source>
        <vertices id="v"><input semantic="POSITION" source="#p"/></vertices>
        <triangles count="1" material="mat">
          <input semantic="VERTEX" source="#v" offset="0"/>
          <input semantic="NORMAL" source="#n" offset="1"/>
          <input semantic="TEXCOORD" source="#t" offset="2"/>
          <p>0 0 0 1 1 1 2 2 2</p>
        </triangles>
      </mesh>
    </geometry>
  </library_geometries>
  <library_effects>
    <effect id="eff"><profile_COMMON><technique sid="common">
      <phong><diffuse><color>1 0 0 1</color></diffuse></phong>
    </technique></profile_COMMON></effect>
  </library_effects>
  <library_materials>
    <material id="mat" name="Red"><instance_effect url="#eff"/></material>
  </library_materials>
  <library_visual_scenes>
    <visual_scene id="s"><node id="n1" name="Triangle">
      <translate>1 2 3</translate>
    </node></visual_scene>
  </library_visual_scenes>
  <scene><instance_visual_scene url="#s"/></scene>
</COLLADA>"##
        .to_vec()
}

/// One **property** of a record, as it is written.
enum Prop {
    Int(i64),
    Float(f64),
    Str(String),
    Floats(Vec<f64>),
    Ints(Vec<i64>),
}

/// One **record**, as it is written.
struct Rec {
    name: String,
    props: Vec<Prop>,
    children: Vec<Rec>,
}

impl Rec {
    fn new(name: &str, props: Vec<Prop>) -> Rec {
        Rec { name: name.to_string(), props, children: Vec::new() }
    }

    fn with(mut self, child: Rec) -> Rec {
        self.children.push(child);
        self
    }
}

/// The bytes of the **properties** of a record.
fn property_bytes(props: &[Prop]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for prop in props {
        match prop {
            Prop::Int(number) => {
                out.push(b'I');
                out.extend_from_slice(&(*number as i32).to_le_bytes());
            }
            Prop::Float(number) => {
                out.push(b'D');
                out.extend_from_slice(&number.to_le_bytes());
            }
            Prop::Str(text) => {
                out.push(b'S');
                out.extend_from_slice(&(text.len() as u32).to_le_bytes());
                out.extend_from_slice(text.as_bytes());
            }
            Prop::Floats(numbers) => {
                out.push(b'd');
                out.extend_from_slice(&(numbers.len() as u32).to_le_bytes());
                out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&(numbers.len() as u32 * 8).to_le_bytes());
                for number in numbers {
                    out.extend_from_slice(&number.to_le_bytes());
                }
            }
            Prop::Ints(numbers) => {
                out.push(b'l');
                out.extend_from_slice(&(numbers.len() as u32).to_le_bytes());
                out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&(numbers.len() as u32 * 8).to_le_bytes());
                for number in numbers {
                    out.extend_from_slice(&number.to_le_bytes());
                }
            }
        }
    }
    out
}

/// Write a record, and the records under it.
///
/// The **end offset** of a record is where it ends in the file, and it
/// is absolute: so the records are written first and their offsets are
/// patched afterwards.
fn write_record(record: &Rec, out: &mut Vec<u8>, patches: &mut Vec<(usize, usize)>) {
    let start = out.len();
    out.extend_from_slice(&[0u8; 13]);
    patches.push((start, out.len()));
    out.extend_from_slice(record.name.as_bytes());
    let properties = property_bytes(&record.props);
    out.extend_from_slice(&properties);
    let list_length = properties.len();
    for child in &record.children {
        write_record(child, out, patches);
    }
    let end = out.len();
    for (at, _) in patches.iter() {
        if *at == start {
            out[*at..*at + 4].copy_from_slice(&(end as u32).to_le_bytes());
            out[*at + 4..*at + 8].copy_from_slice(&(record.props.len() as u32).to_le_bytes());
            out[*at + 8..*at + 12].copy_from_slice(&(list_length as u32).to_le_bytes());
            out[*at + 12] = record.name.len() as u8;
        }
    }
}

/// A **binary FBX** file: a magic, a version, and the records.
fn a_fbx() -> Vec<u8> {
    let geometry = Rec::new("Geometry", vec![Prop::Int(100)])
        .with(Rec::new("Vertices", vec![Prop::Floats(vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0])]))
        .with(Rec::new("PolygonVertexIndex", vec![Prop::Ints(vec![0, 1, -3])]))
        .with(
            Rec::new("LayerElementNormal", vec![])
                .with(Rec::new("MappingInformationType", vec![Prop::Str("ByVertex".to_string())]))
                .with(Rec::new("ReferenceInformationType", vec![Prop::Str("IndexToDirect".to_string())]))
                .with(Rec::new("Normals", vec![Prop::Floats(vec![0.0, 0.0, 1.0])]))
                .with(Rec::new("NormalsIndex", vec![Prop::Ints(vec![0])])),
        )
        .with(
            Rec::new("LayerElementMaterial", vec![])
                .with(Rec::new("MappingInformationType", vec![Prop::Str("AllSame".to_string())]))
                .with(Rec::new("ReferenceInformationType", vec![Prop::Str("IndexToDirect".to_string())]))
                .with(Rec::new("Materials", vec![Prop::Ints(vec![200])])),
        );
    let material = Rec::new("Material", vec![Prop::Int(200), Prop::Str("Material::Red".to_string())])
        .with(Rec::new("DiffuseColor", vec![Prop::Float(0.8)]));
    let model = Rec::new("Model", vec![Prop::Int(300), Prop::Str("Model::Cube".to_string())]);
    let objects = Rec::new("Objects", vec![]).with(geometry).with(material).with(model);
    let connections = Rec::new("Connections", vec![])
        .with(Rec::new("C", vec![Prop::Str("OO".to_string()), Prop::Int(100), Prop::Int(300)]));
    let root = Rec::new("FBXRoot", vec![]).with(objects).with(connections);

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"Kaydara FBX Binary  \0\x1a\0");
    out.extend_from_slice(&7400u32.to_le_bytes());
    let mut patches: Vec<(usize, usize)> = Vec::new();
    write_record(&root, &mut out, &mut patches);
    // The **null record**: it ends the file.
    out.extend_from_slice(&[0u8; 13]);
    out
}

/// A **file** is read by the shape of its bytes.
#[test]
fn a_file_is_read_by_its_shape() {
    let scene = Mesh::read(&an_obj()).expect("the file is read");
    assert_eq!(scene.meshes.len(), 1, "the file holds one mesh");
    assert_eq!(scene.meshes[0].parts.len(), 1, "and one part");
    assert!(Mesh::read(&a_binary_stl()).is_ok(), "the binary form is read too");
    assert!(Mesh::read(&a_text_ply()).is_ok(), "and so is the scan one");
}

/// The triangles of a part are the part's corners, not each face's own.
#[test]
fn the_triangles_of_a_part_are_its_own_corners() {
    let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\nv 1 0 1\nv 1 1 1\nf 1 2 3\nf 4 5 6\n";
    let scene = Mesh::read(text.as_bytes()).expect("the file is read");
    let mesh = &scene.meshes[0];
    let triangles = mesh.triangles(0).expect("the faces are triangulated");
    assert_eq!(triangles, vec![[0, 1, 2], [3, 4, 5]], "the second face is the part's second triangle");
    let positions = mesh.triangle_positions(0).expect("the positions are derived");
    assert_eq!(positions[3], [0.0, 0.0, 1.0], "and the second triangle's first point is the fourth");
}

/// A file that is **not** a mesh is refused by name.
#[test]
fn a_file_that_is_not_a_mesh_is_refused() {
    let bytes = b"this is not a mesh at all, and it is not one either";
    match Mesh::read(bytes) {
        Err(Error::Malformed(_)) => {}
        other => panic!("the file is refused, and it was {other:?}"),
    }
}

/// A file that says **more faces** than the bound allows is refused.
#[test]
fn a_file_with_too_many_faces_is_refused() {
    let mut bytes = vec![0u8; 80];
    bytes.extend_from_slice(&((MAX_MESH_FACES + 1) as u32).to_le_bytes());
    match Stl::read_binary(&bytes) {
        Err(Error::TooLarge { what, limit }) => {
            assert_eq!(what, "faces", "the faces are what is too many");
            assert_eq!(limit, MAX_MESH_FACES, "and the bound is the bound of the crate");
        }
        other => panic!("the file is refused, and it was {other:?}"),
    }
}

/// A 3MF package is read into the neutral model.
#[test]
fn a_threemf_package_is_read() {
    let scene = ThreeMf::read(&a_threemf()).expect("the package is read");
    assert_eq!(scene.meshes.len(), 1, "the package holds one mesh");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.name, "Cube");
    assert_eq!(mesh.positions.len(), 3, "and three points");
    assert_eq!(mesh.parts.len(), 1, "and one part");
    let part = &mesh.parts[0];
    assert_eq!(part.face_count(), 1, "with one face");
    assert_eq!(part.face(0).map(|face| face.len()), Some(3), "of three corners");
    assert_eq!(part.corners[0].position, 0);
    assert_eq!(part.corners[2].position, 2);
    // The material of the triangle is the base material it names.
    assert_eq!(part.material, Some(0));
    assert_eq!(scene.materials.len(), 1, "and one material");
    assert_eq!(scene.materials[0].name, "red");
    assert_eq!(scene.materials[0].base_color, Some([1.0, 0.0, 0.0, 1.0]));
}

/// A 3MF package is read by the reader of any mesh.
#[test]
fn a_threemf_package_is_read_by_the_reader_of_any_mesh() {
    let scene = Mesh::read(&a_threemf()).expect("the package is read");
    assert_eq!(scene.meshes.len(), 1);
    assert_eq!(scene.triangle_count().expect("the triangles are counted"), 1);
}

/// A COLLADA document is read into the neutral model.
#[test]
fn a_collada_document_is_read() {
    let scene = Dae::read(&a_dae()).expect("the document is read");
    assert_eq!(scene.meshes.len(), 1, "the document holds one mesh");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.name, "Triangle");
    assert_eq!(mesh.positions.len(), 3, "and three points");
    assert_eq!(mesh.normals.len(), 3, "and three normals");
    assert_eq!(mesh.uv_sets.len(), 1, "and one set of texture coordinates");
    assert_eq!(mesh.parts.len(), 1, "and one part");
    let part = &mesh.parts[0];
    assert_eq!(part.face_count(), 1, "with one face");
    assert_eq!(part.face(0).map(|face| face.len()), Some(3), "of three corners");
    assert_eq!(part.corners[0].position, 0);
    assert_eq!(part.corners[0].normal, 0);
    assert_eq!(part.corners[0].uv, 0);
    assert_eq!(part.material, Some(0), "and the material it names");
    assert_eq!(scene.materials.len(), 1, "and one material");
    assert_eq!(scene.materials[0].name, "Red");
    assert_eq!(scene.materials[0].base_color, Some([1.0, 0.0, 0.0, 1.0]));
}

/// What the file does not say in the model is said in a warning.
#[test]
fn what_the_model_does_not_keep_is_a_warning() {
    let scene = Dae::read(&a_dae()).expect("the document is read");
    assert!(scene.warnings.iter().any(|warning| warning.contains("Z_UP")), "{:?}", scene.warnings);
    assert!(scene.warnings.iter().any(|warning| warning.contains("transform")), "{:?}", scene.warnings);
}

/// A COLLADA document is read by the reader of any mesh.
#[test]
fn a_collada_document_is_read_by_the_reader_of_any_mesh() {
    let scene = Mesh::read(&a_dae()).expect("the document is read");
    assert_eq!(scene.meshes.len(), 1);
    assert_eq!(scene.triangle_count().expect("the triangles are counted"), 1);
}

/// A package with no model part is refused.
#[test]
fn a_package_with_no_model_part_is_refused() {
    let bytes = a_package(&[("other.txt", "not a model")]);
    let error = ThreeMf::read(&bytes).expect_err("the package holds no model");
    assert!(matches!(error, Error::Malformed(_)), "{error:?}");
}

/// A binary FBX file is read into the neutral model.
#[test]
fn a_binary_fbx_is_read() {
    let scene = Fbx::read(&a_fbx()).expect("the file is read");
    assert_eq!(scene.meshes.len(), 1, "the file holds one mesh");
    let mesh = &scene.meshes[0];
    // The **name** of the mesh is the name of the model that holds it.
    assert_eq!(mesh.name, "Cube");
    assert_eq!(mesh.positions.len(), 3, "and three points");
    assert_eq!(mesh.normals.len(), 1, "and one normal");
    assert_eq!(mesh.parts.len(), 1, "and one part");
    let part = &mesh.parts[0];
    assert_eq!(part.face_count(), 1, "with one face");
    assert_eq!(part.face(0).map(|face| face.len()), Some(3), "of three corners");
    assert_eq!(part.corners[0].position, 0);
    assert_eq!(part.corners[1].position, 1);
    assert_eq!(part.corners[2].position, 2);
    assert_eq!(part.corners[0].normal, 0, "and the normal of the layer");
    assert_eq!(part.corners[1].normal, NO_INDEX, "and none where the layer has none");
    assert_eq!(part.material, Some(0), "and the material of the layer");
    assert_eq!(scene.materials.len(), 1, "and one material");
    assert_eq!(scene.materials[0].name, "Red");
    assert_eq!(scene.materials[0].base_color, Some([0.8, 0.8, 0.8, 1.0]));
}

/// A binary FBX file is read by the reader of any mesh.
#[test]
fn a_binary_fbx_is_read_by_the_reader_of_any_mesh() {
    let scene = Mesh::read(&a_fbx()).expect("the file is read");
    assert_eq!(scene.meshes.len(), 1);
    assert_eq!(scene.triangle_count().expect("the triangles are counted"), 1);
}

/// The text form of FBX is refused by name.
#[test]
fn the_text_form_of_fbx_is_refused() {
    let error = Fbx::read(b"; FBX 7.4.0 project file\n").expect_err("the text form is not read");
    assert!(matches!(error, Error::Unsupported(_)), "{error:?}");
}

/// The **bounds** of the crate are the bounds it says they are.
#[test]
fn the_bounds_of_the_crate_are_named() {
    let file = MAX_MESH_FILE_BYTES;
    let json = MAX_MESH_JSON_BYTES;
    let header = MAX_MESH_HEADER_BYTES;
    let line = MAX_MESH_LINE_BYTES;
    let vertices = MAX_MESH_VERTICES;
    let faces = MAX_MESH_FACES;
    let corners = MAX_MESH_CORNERS;
    let parts = MAX_MESH_PARTS;
    let materials = MAX_MESH_MATERIALS;
    let sets = MAX_MESH_UV_SETS;
    let face_corners = MAX_MESH_FACE_CORNERS;
    let elements = MAX_MESH_ELEMENTS;
    let properties = MAX_MESH_PROPERTIES;
    let accessors = MAX_MESH_ACCESSORS;
    assert!(file >= json, "the file is bigger than the JSON in it");
    assert!(header < file, "the header is smaller than the file");
    assert!(line < header, "a line is smaller than a header");
    assert!(vertices > 0 && faces > 0 && corners > 0, "the shape may hold something");
    assert!(parts > 0 && materials > 0 && sets > 0, "and so may the rest of it");
    assert!(face_corners > 2, "a face has at least three corners");
    assert!(elements > 0 && properties > 0 && accessors > 0, "a header may declare something");
}

// ── The Alembic container ─────────────────────────────────────────────

/// The bytes of some numbers of one kind.
fn f32s(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// The bytes of some whole numbers.
fn i32s(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// The bytes of some whole numbers that are never negative.
fn u32s(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// The bytes of some numbers of the widest kind.
fn f64s(values: &[f64]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// One **property** of an Alembic object, as it is written.
struct OgawaProp {
    name: String,
    meta: String,
    kind: u32,
    pod: u32,
    extent: u32,
    group: u64,
}

/// The writer of the **Ogawa** container: groups, blocks of data, and the
/// numbers that link them.
struct Ogawa {
    bytes: Vec<u8>,
}

impl Ogawa {
    fn new() -> Ogawa {
        Ogawa { bytes: vec![0u8; 16] }
    }

    /// A **block of data**: its length, and then the bytes.
    fn data(&mut self, payload: &[u8]) -> u64 {
        let at = self.bytes.len() as u64;
        self.bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        self.bytes.extend_from_slice(payload);
        at | (1u64 << 63)
    }

    /// A **group**: how many children it has, and then the children.
    fn group(&mut self, children: &[u64]) -> u64 {
        let at = self.bytes.len() as u64;
        self.bytes.extend_from_slice(&(children.len() as u64).to_le_bytes());
        for child in children {
            self.bytes.extend_from_slice(&child.to_le_bytes());
        }
        at
    }

    /// A **sample**: a key, and then the numbers.
    fn sample(&mut self, payload: &[u8]) -> u64 {
        let mut block = vec![0u8; 16];
        block.extend_from_slice(payload);
        self.data(&block)
    }

    /// An **array** property: a sample, and the shape of it.
    fn array(&mut self, name: &str, meta: &str, pod: u32, extent: u32, payload: &[u8]) -> OgawaProp {
        let sample = self.sample(payload);
        let shape = self.data(&[]);
        let group = self.group(&[sample, shape]);
        OgawaProp { name: name.to_string(), meta: meta.to_string(), kind: 2, pod, extent, group }
    }

    /// A **scalar** property: one sample.
    fn scalar(&mut self, name: &str, pod: u32, extent: u32, payload: &[u8]) -> OgawaProp {
        let sample = self.sample(payload);
        let group = self.group(&[sample]);
        OgawaProp { name: name.to_string(), meta: String::new(), kind: 1, pod, extent, group }
    }

    /// A **compound** property: other properties.
    fn compound(&mut self, name: &str, meta: &str, properties: Vec<OgawaProp>) -> OgawaProp {
        let mut header: Vec<u8> = Vec::new();
        for property in &properties {
            let info =
                property.kind | (2 << 2) | (property.pod << 4) | (property.extent << 12) | (0xff << 20);
            header.extend_from_slice(&info.to_le_bytes());
            if property.kind != 0 {
                header.extend_from_slice(&1u32.to_le_bytes());
            }
            header.extend_from_slice(&(property.name.len() as u32).to_le_bytes());
            header.extend_from_slice(property.name.as_bytes());
            header.extend_from_slice(&(property.meta.len() as u32).to_le_bytes());
            header.extend_from_slice(property.meta.as_bytes());
        }
        let mut children: Vec<u64> = properties.iter().map(|property| property.group).collect();
        children.push(self.data(&header));
        let group = self.group(&children);
        OgawaProp { name: name.to_string(), meta: meta.to_string(), kind: 0, pod: 0, extent: 0, group }
    }

    /// An **object**: its properties, its children, and the header that
    /// names them.
    fn object(&mut self, properties: Vec<OgawaProp>, children: Vec<(&str, &str, u64)>) -> u64 {
        let properties = self.compound("", "", properties);
        let mut header: Vec<u8> = Vec::new();
        for (name, meta, _) in &children {
            header.extend_from_slice(&(name.len() as u32).to_le_bytes());
            header.extend_from_slice(name.as_bytes());
            if meta.is_empty() {
                header.push(0);
            } else {
                header.push(0xff);
                header.extend_from_slice(&(meta.len() as u32).to_le_bytes());
                header.extend_from_slice(meta.as_bytes());
            }
        }
        // The hash of the object ends the header.
        header.extend_from_slice(&[0u8; 32]);
        let mut kids = vec![properties.group];
        kids.extend(children.iter().map(|child| child.2));
        kids.push(self.data(&header));
        self.group(&kids)
    }

    /// The **archive**: the six things it holds.
    fn archive(mut self, top: u64, indexed_meta: &[&str]) -> Vec<u8> {
        let mut meta: Vec<u8> = Vec::new();
        for entry in indexed_meta {
            meta.push(entry.len() as u8);
            meta.extend_from_slice(entry.as_bytes());
        }
        let kids = [
            self.data(&0i32.to_le_bytes()),
            self.data(&10709i32.to_le_bytes()),
            top,
            self.data(b"_ai_Application=test"),
            self.data(&[]),
            self.data(&meta),
        ];
        let root = self.group(&kids);
        self.bytes[..5].copy_from_slice(b"Ogawa");
        self.bytes[5] = 0xff;
        self.bytes[6..8].copy_from_slice(&[0, 1]);
        self.bytes[8..16].copy_from_slice(&root.to_le_bytes());
        self.bytes
    }
}

/// An **Alembic** file in the Ogawa container: a transform that holds a
/// mesh of two quads, with a face set for each of them.
fn an_alembic() -> Vec<u8> {
    let mut file = Ogawa::new();
    let points =
        f32s(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0]);
    let indices = i32s(&[0, 3, 4, 1, 1, 4, 5, 2]);
    let counts = i32s(&[4, 4]);
    let normals =
        f32s(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let uv_values = f32s(&[0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.0, 0.5, 0.5, 0.5, 1.0, 0.5]);
    let uv_indices = u32s(&[0, 3, 4, 1, 1, 4, 5, 2]);

    let p = file.array("P", "interpretation=point", 10, 3, &points);
    let face_indices = file.array(".faceIndices", "", 6, 1, &indices);
    let face_counts = file.array(".faceCounts", "", 6, 1, &counts);
    let uv_values = file.array(".vals", "", 10, 2, &uv_values);
    let uv_indices = file.array(".indices", "", 5, 1, &uv_indices);
    let uv = file.compound("uv", "geoScope=fvr", vec![uv_values, uv_indices]);
    let normal = file.array("N", "geoScope=vtx", 10, 3, &normals);
    let geometry =
        file.compound(".geom", "schema=AbcGeom_PolyMesh_v1", vec![p, face_indices, face_counts, uv, normal]);

    let left_faces = file.array(".faces", "", 6, 1, &i32s(&[0]));
    let left_set = file.compound(".faceset", "schema=AbcGeom_FaceSet_v1", vec![left_faces]);
    let left = file.object(vec![left_set], Vec::new());
    let right_faces = file.array(".faces", "", 6, 1, &i32s(&[1]));
    let right_set = file.compound(".faceset", "schema=AbcGeom_FaceSet_v1", vec![right_faces]);
    let right = file.object(vec![right_set], Vec::new());
    let mesh = file.object(
        vec![geometry],
        vec![("left", "schema=AbcGeom_FaceSet_v1", left), ("right", "schema=AbcGeom_FaceSet_v1", right)],
    );

    let ops = file.scalar(".ops", 1, 2, &[0x10, 0x00]);
    let values = file.scalar(".vals", 11, 6, &f64s(&[1.0, 2.0, 3.0, 2.0, 2.0, 2.0]));
    let xform = file.compound(".xform", "schema=AbcGeom_Xform_v3", vec![ops, values]);
    let xform_object = file.object(vec![xform], vec![("shape", "schema=AbcGeom_PolyMesh_v1", mesh)]);
    let top = file.object(Vec::new(), vec![("strip", "schema=AbcGeom_Xform_v3", xform_object)]);
    file.archive(top, &["schema=AbcGeom_PolyMesh_v1"])
}

/// An **Alembic** file is read into the neutral model.
#[test]
fn an_alembic_file_is_read() {
    let scene = Abc::read(&an_alembic()).expect("the file is read");
    assert_eq!(scene.meshes.len(), 1, "the file holds one mesh");
    let mesh = &scene.meshes[0];
    assert_eq!(mesh.name, "strip", "and it is named after the transform that holds it");
    assert_eq!(mesh.positions.len(), 6, "with six points");
    assert_eq!(mesh.normals.len(), 1, "and one normal, because the file says it six times");
    assert_eq!(mesh.uv_sets.len(), 1, "and one set of texture coordinates");
    assert_eq!(mesh.uv_sets[0].len(), 6, "of six pairs");

    assert_eq!(mesh.parts.len(), 2, "and two parts, one for each face set");
    let left = &mesh.parts[0];
    assert_eq!(left.material, Some(0), "the first part is the first face set");
    assert_eq!(left.face_count(), 1, "with one face");
    assert_eq!(left.face(0).map(|face| face.len()), Some(4), "of four corners");
    // The file winds its polygons the other way round, and every container
    // in this crate says the same thing.
    let corners: Vec<u32> = left.face(0).unwrap_or_default().iter().map(|corner| corner.position).collect();
    assert_eq!(corners, [1, 4, 3, 0], "so the corners are the other way round");
    assert_eq!(left.corners[0].normal, 0, "and every corner has the one normal");
    let uv = left.corners[0].uv as usize;
    assert_eq!(mesh.uv_sets[0][uv], [0.5, 1.0], "and a texture coordinate of its own");

    assert_eq!(scene.materials.len(), 2, "and two materials");
    assert_eq!(scene.materials[0].name, "left", "named after the face set");
    assert_eq!(scene.materials[1].name, "right", "and the other one too");
    assert_eq!(scene.triangle_count().expect("the triangles are derived"), 4, "and four triangles");
}

/// The **transform** of an object has no place in this model, and it is
/// said.
#[test]
fn the_transform_of_an_alembic_object_is_a_warning() {
    let scene = Abc::read(&an_alembic()).expect("the file is read");
    assert!(
        scene.warnings.iter().any(|warning| warning.contains("transform")),
        "the transform is said: {:?}",
        scene.warnings
    );
}

/// The Alembic file is read by the reader of **any** mesh.
#[test]
fn an_alembic_file_is_read_by_the_reader_of_any_mesh() {
    let scene = Mesh::read(&an_alembic()).expect("the file is read");
    assert_eq!(scene.meshes.len(), 1, "the file holds one mesh");
}

/// The other container an Alembic file may be written in is refused by
/// name.
#[test]
fn the_hdf5_form_of_alembic_is_refused_by_name() {
    let bytes = b"\x89HDF\r\n\x1a\n and then the rest of the file";
    match Abc::read(bytes) {
        Err(Error::Unsupported(_)) => {}
        other => panic!("the file is refused, and it was {other:?}"),
    }
}
