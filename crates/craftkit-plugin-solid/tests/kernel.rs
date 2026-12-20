//! The **mesh containers** and the **mesh-to-solid kernel**: every mesh
//! container the upstream names is read into the one neutral mesh model, a
//! closed mesh becomes a body whose feature list rebuilds it, and an open
//! mesh is refused and never silently closed.
//!
//! The files the tests build are built **here**, in the test: the tree
//! carries no artwork of any kind.

use std::f64::consts::PI;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands linked into
/// the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_solid::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the solid battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
fn session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// A **scratch file** with the bytes written into it.
fn a_file(name: &str, bytes: &[u8]) -> String {
    let path = craftkit_scratch::file(name).expect("the scratch file is handed out");
    std::fs::write(&path, bytes).expect("the file is written");
    path.to_string_lossy().to_string()
}

/// A **solid document**.
fn a_document(session: &mut Session, name: &str) -> u64 {
    let outcome =
        session.execute("solid.document.add", &json!({ "name": name })).expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// The plan's kind of a node.
fn kind_of(session: &Session, node: u64) -> String {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").kind.clone()
}

/// The **body** the document rebuilds.
fn rebuilt(session: &mut Session, document: u64) -> Json {
    session.execute("solid.body.rebuild", &json!({ "document": document })).expect("the body rebuilds").data
}

/// The number of nodes of a kind in the document.
fn count_of(session: &Session, kind: &str) -> usize {
    session.document().walk().filter(|node| node.kind == kind).count()
}

/// The **eight points** of the unit cube, in order.
fn cube_points() -> Vec<[f64; 3]> {
    vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
    ]
}

/// The **twelve triangles** of the unit cube, facing outwards.
fn cube_triangles() -> Vec<[u32; 3]> {
    vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ]
}

/// The **triangles** of a list of points and indices.
fn placed(points: &[[f64; 3]], triangles: &[[u32; 3]]) -> Vec<[[f64; 3]; 3]> {
    triangles
        .iter()
        .map(|triangle| {
            let mut corners = [[0.0f64; 3]; 3];
            for (slot, index) in triangle.iter().enumerate() {
                corners[slot] = points[*index as usize];
            }
            corners
        })
        .collect()
}

/// A **binary STL** of the given triangles.
fn a_binary_stl(triangles: &[[[f64; 3]; 3]]) -> Vec<u8> {
    let mut bytes = vec![0u8; 80];
    bytes.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        for value in [0.0f32, 0.0, 1.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for corner in triangle {
            for value in corner {
                bytes.extend_from_slice(&(*value as f32).to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    bytes
}

/// A **text STL** of the given triangles.
fn a_text_stl(triangles: &[[[f64; 3]; 3]]) -> Vec<u8> {
    let mut text = String::from("solid cube\n");
    for triangle in triangles {
        text.push_str("  facet normal 0 0 1\n    outer loop\n");
        for corner in triangle {
            text.push_str(&format!("      vertex {} {} {}\n", corner[0], corner[1], corner[2]));
        }
        text.push_str("    endloop\n  endfacet\n");
    }
    text.push_str("endsolid cube\n");
    text.into_bytes()
}

/// An **OBJ** of the unit cube, with its six faces kept as quadrilaterals.
fn an_obj() -> Vec<u8> {
    let mut text = String::new();
    for point in cube_points() {
        text.push_str(&format!("v {} {} {}\n", point[0], point[1], point[2]));
    }
    text.push_str("o cube\nf 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n");
    text.into_bytes()
}

/// A **GLB** of the unit cube.
fn a_glb() -> Vec<u8> {
    let points = cube_points();
    let triangles = cube_triangles();
    let json = "{\"asset\":{\"version\":\"2.0\"},\"buffers\":[{\"byteLength\":168}],\
\"bufferViews\":[{\"buffer\":0,\"byteOffset\":0,\"byteLength\":96},{\"buffer\":0,\"byteOffset\":96,\"byteLength\":72}],\
\"accessors\":[{\"bufferView\":0,\"componentType\":5126,\"count\":8,\"type\":\"VEC3\"},\
{\"bufferView\":1,\"componentType\":5123,\"count\":36,\"type\":\"SCALAR\"}],\
\"meshes\":[{\"name\":\"cube\",\"primitives\":[{\"attributes\":{\"POSITION\":0},\"indices\":1}]}]}";
    let mut binary = Vec::new();
    for point in &points {
        for value in point {
            binary.extend_from_slice(&(*value as f32).to_le_bytes());
        }
    }
    for triangle in &triangles {
        for index in triangle {
            binary.extend_from_slice(&(*index as u16).to_le_bytes());
        }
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

/// A **package**: a ZIP archive whose parts are stored, not compressed.
fn a_package(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    for (name, data) in parts {
        let name = name.as_bytes();
        let body = data.as_bytes();
        let checksum = craftkit_zip::crc32(body);
        let offset = out.len() as u32;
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

/// A **3MF** package of the unit cube.
fn a_threemf() -> Vec<u8> {
    let mut model = String::from(
        "<model unit=\"millimeter\"><resources><object id=\"1\" name=\"Cube\" type=\"model\"><mesh><vertices>",
    );
    for point in cube_points() {
        model.push_str(&format!("<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", point[0], point[1], point[2]));
    }
    model.push_str("</vertices><triangles>");
    for triangle in cube_triangles() {
        model.push_str(&format!(
            "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>",
            triangle[0], triangle[1], triangle[2]
        ));
    }
    model.push_str("</triangles></mesh></object></resources><build><item objectid=\"1\"/></build></model>");
    a_package(&[("3D/3dmodel.model", &model)])
}

/// The **triangles** of a cylinder along the `z` axis, closed by two fans.
fn cylinder_triangles(radius: f64, height: f64, segments: usize) -> Vec<[[f64; 3]; 3]> {
    let at = |index: usize, z: f64| -> [f64; 3] {
        let angle = 2.0 * PI * (index % segments) as f64 / segments as f64;
        [radius * angle.cos(), radius * angle.sin(), z]
    };
    let bottom = [0.0, 0.0, 0.0];
    let top = [0.0, 0.0, height];
    let mut triangles: Vec<[[f64; 3]; 3]> = Vec::new();
    for index in 0..segments {
        let a = at(index, 0.0);
        let b = at(index + 1, 0.0);
        let c = at(index + 1, height);
        let d = at(index, height);
        triangles.push([a, b, c]);
        triangles.push([a, c, d]);
        triangles.push([bottom, b, a]);
        triangles.push([top, d, c]);
    }
    triangles
}

/// Whether two numbers agree to a tolerance.
fn close(one: f64, other: f64, tolerance: f64) -> bool {
    (one - other).abs() <= tolerance
}

/// **Every mesh container** the upstream names is read into the one neutral
/// mesh model, the same shape reads the same whichever container it came in,
/// and a file that is not a container is refused.
#[test]
fn every_mesh_container_reads_into_the_one_neutral_model() {
    let mut session = session();
    let points = cube_points();
    let triangles = cube_triangles();
    let facets = placed(&points, &triangles);
    let files: [(&str, Vec<u8>, &str, usize); 5] = [
        ("cube.stl", a_binary_stl(&facets), "STL", 12),
        ("cube-text.stl", a_text_stl(&facets), "STL", 12),
        ("cube.obj", an_obj(), "OBJ", 6),
        ("cube.glb", a_glb(), "GLB", 12),
        ("cube.3mf", a_threemf(), "3MF", 12),
    ];
    let mut ids: Vec<u64> = Vec::new();
    for (name, bytes, container, faces) in &files {
        let path = a_file(name, bytes);
        let outcome =
            session.execute("mesh.container.read", &json!({ "path": path })).expect("the container is read");
        assert_eq!(outcome.data["container"], json!(container), "{name} is read as its container");
        assert_eq!(outcome.data["faces"], json!(faces), "{name} keeps its faces whole");
        assert_eq!(outcome.data["triangles"], json!(12), "{name} derives twelve triangles");
        let id = outcome.data["id"].as_u64().expect("the mesh has an id");
        ids.push(id);
        assert_eq!(kind_of(&session, id), "mesh.model", "the mesh is a node of the mesh kind");
        let facts = facts_of(&session, id);
        assert_eq!(facts["container"], json!(container), "the facts name the container");
        assert_eq!(facts["closed"], json!(true), "{name} is a closed mesh");
        assert_eq!(facts["triangles"], json!(12), "and its facts count the triangles");
        assert!(close(facts["volume"].as_f64().expect("volume"), 1.0, 1e-9), "{name} encloses a unit volume");
        assert!(close(facts["area"].as_f64().expect("area"), 6.0, 1e-9), "{name} has area six");
        assert_eq!(facts["bounds"]["min"], json!([0.0, 0.0, 0.0]), "and the bounds of the cube");
        assert_eq!(facts["bounds"]["max"], json!([1.0, 1.0, 1.0]), "on both sides");
        assert_eq!(facts["error"], json!(null), "and no reason to refuse it");
    }
    // The name of a mesh is the file's own, or the one the caller gives.
    let named = session
        .execute(
            "mesh.container.read",
            &json!({ "path": a_file("named.obj", &an_obj()), "name": "the block" }),
        )
        .expect("the mesh is read");
    assert_eq!(named.data["name"], json!("the block"), "the mesh is named by the caller");

    // A file that is not a container, an empty path and a file that is not
    // there are refused, and none of them writes a mesh.
    let before = count_of(&session, "mesh.model");
    let refused = session
        .execute("mesh.container.read", &json!({ "path": a_file("plain.txt", b"not a mesh at all") }))
        .expect_err("a file that is not a mesh container is refused");
    assert!(refused.to_string().contains("not a mesh container"), "the refusal says: {refused}");
    let refused = session
        .execute("mesh.container.read", &json!({ "path": " " }))
        .expect_err("an empty path is refused");
    assert!(refused.to_string().contains("a file has a path"), "the refusal says: {refused}");
    let missing = craftkit_scratch::file("absent-mesh.obj").expect("the scratch file is handed out");
    let refused = session
        .execute("mesh.container.read", &json!({ "path": missing.to_string_lossy() }))
        .expect_err("a file that is not there is refused");
    assert!(refused.to_string().contains("cannot be read"), "the refusal says: {refused}");
    assert_eq!(count_of(&session, "mesh.model"), before, "no refused read wrote a mesh");
    assert_eq!(ids.len(), 5, "and every container gave one mesh");
}

/// A **closed mesh** becomes a body whose feature list rebuilds it, and an
/// open mesh, a mesh that disagrees on a direction and a mesh that is inside
/// out are all refused.
#[test]
fn a_closed_mesh_reconstructs_to_a_body_and_an_open_mesh_is_refused() {
    let mut session = session();
    let points = cube_points();
    let triangles = cube_triangles();
    let facets = placed(&points, &triangles);

    // A closed cube becomes a box, and its body is the cube's own.
    let cube = session
        .execute(
            "mesh.container.read",
            &json!({ "path": a_file("reconstruct.stl", &a_binary_stl(&facets)), "name": "cube" }),
        )
        .expect("the cube is read");
    let cube_id = cube.data["id"].as_u64().expect("the cube has an id");
    let mesh_facts = facts_of(&session, cube_id);
    let outcome = session
        .execute("solid.mesh.reconstruct", &json!({ "mesh": cube_id, "name": "the box" }))
        .expect("the cube reconstructs");
    assert_eq!(outcome.data["kind"], json!("box"), "a closed cube is a box");
    assert_eq!(outcome.data["name"], json!("the box"), "and the document is named by the caller");
    let document = outcome.data["document"].as_u64().expect("the document has an id");
    let feature = outcome.data["feature"].as_u64().expect("the feature has an id");
    assert_eq!(kind_of(&session, document), "solid.document", "the result is a solid document");
    assert_eq!(kind_of(&session, feature), "solid.feature", "holding one feature");
    let facts = facts_of(&session, document);
    assert_eq!(facts["features"][0]["kind"], json!("box"), "the feature is the box");
    assert_eq!(facts["features"][0]["values"]["length"], json!(1.0), "with the cube's length");
    assert_eq!(facts["features"][0]["values"]["width"], json!(1.0), "its width");
    assert_eq!(facts["features"][0]["values"]["height"], json!(1.0), "and its height");
    let body = rebuilt(&mut session, document);
    assert_eq!(body["features"], json!(1), "the body is one solid");
    assert!(close(body["volume"].as_f64().expect("volume"), 1.0, 1e-9), "of the cube's volume");
    assert!(close(body["area"].as_f64().expect("area"), 6.0, 1e-9), "and its surface area");
    assert_eq!(body["bounds"]["min"], json!([0.0, 0.0, 0.0]), "and its bounds");
    assert_eq!(body["bounds"]["max"], json!([1.0, 1.0, 1.0]), "on both sides");
    assert!(
        close(body["volume"].as_f64().expect("volume"), mesh_facts["volume"].as_f64().expect("mesh"), 1e-9),
        "the body rebuilds the volume the mesh facts report"
    );

    // A tetrahedron is not a box or a cylinder: it becomes a faceted solid.
    let tetra_points = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let tetra_triangles = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    let tetra = session
        .execute(
            "mesh.container.read",
            &json!({
                "path": a_file("tetra.stl", &a_binary_stl(&placed(&tetra_points, &tetra_triangles))),
                "name": "tetra",
            }),
        )
        .expect("the tetrahedron is read");
    let tetra_id = tetra.data["id"].as_u64().expect("the tetrahedron has an id");
    let outcome = session
        .execute("solid.mesh.reconstruct", &json!({ "mesh": tetra_id }))
        .expect("the tetrahedron reconstructs");
    assert_eq!(outcome.data["kind"], json!("faceted"), "a tetrahedron is a faceted solid");
    let tetra_document = outcome.data["document"].as_u64().expect("the document has an id");
    let body = rebuilt(&mut session, tetra_document);
    assert!(close(body["volume"].as_f64().expect("volume"), 1.0 / 6.0, 1e-9), "its volume is a sixth");
    assert!(
        close(body["area"].as_f64().expect("area"), (3.0 + 3.0f64.sqrt()) / 2.0, 1e-9),
        "and its area is the four triangles'"
    );
    assert_eq!(body["bounds"]["max"], json!([1.0, 1.0, 1.0]), "and its bounds");
    let facts = facts_of(&session, tetra_document);
    assert_eq!(facts["features"][0]["kind"], json!("faceted"), "the feature is the faceted solid");

    // A cylinder is a cylinder when it certifies one.
    let cylinder = session
        .execute(
            "mesh.container.read",
            &json!({
                "path": a_file("cylinder.stl", &a_binary_stl(&cylinder_triangles(2.0, 5.0, 64))),
                "name": "cylinder",
            }),
        )
        .expect("the cylinder is read");
    let cylinder_id = cylinder.data["id"].as_u64().expect("the cylinder has an id");
    let outcome = session
        .execute("solid.mesh.reconstruct", &json!({ "mesh": cylinder_id }))
        .expect("the cylinder reconstructs");
    assert_eq!(outcome.data["kind"], json!("cylinder"), "a cylinder is a cylinder");
    let cylinder_document = outcome.data["document"].as_u64().expect("the document has an id");
    let body = rebuilt(&mut session, cylinder_document);
    assert!(
        close(body["volume"].as_f64().expect("volume"), PI * 4.0 * 5.0, 1e-6),
        "with the cylinder's volume"
    );
    let facts = facts_of(&session, cylinder_document);
    assert!(close(facts["features"][0]["values"]["radius"].as_f64().expect("radius"), 2.0, 1e-9));
    assert!(close(facts["features"][0]["values"]["height"].as_f64().expect("height"), 5.0, 1e-9));

    // An open cube — one triangle missing — is refused and never closed.
    let open: Vec<[[f64; 3]; 3]> = facets.iter().take(triangles.len() - 1).copied().collect();
    let open = session
        .execute(
            "mesh.container.read",
            &json!({ "path": a_file("open.stl", &a_binary_stl(&open)), "name": "open" }),
        )
        .expect("the open mesh is read");
    let open_id = open.data["id"].as_u64().expect("the open mesh has an id");
    let facts = facts_of(&session, open_id);
    assert_eq!(facts["closed"], json!(false), "the open mesh is not closed");
    assert_eq!(facts["volume"], json!(null), "and it has no volume");
    assert!(facts["error"].as_str().expect("the reason").contains("not closed"), "and says why");
    let refused = session
        .execute("solid.mesh.reconstruct", &json!({ "mesh": open_id }))
        .expect_err("an open mesh is refused");
    assert!(refused.to_string().contains("not closed"), "the refusal says: {refused}");

    // One triangle turned round: the two triangles of an edge disagree.
    let mut wound = facets.clone();
    wound[0] = [wound[0][0], wound[0][2], wound[0][1]];
    let wound = session
        .execute(
            "mesh.container.read",
            &json!({ "path": a_file("wound.stl", &a_binary_stl(&wound)), "name": "wound" }),
        )
        .expect("the wound mesh is read");
    let wound_id = wound.data["id"].as_u64().expect("the wound mesh has an id");
    let refused = session
        .execute("solid.mesh.reconstruct", &json!({ "mesh": wound_id }))
        .expect_err("a mesh that disagrees on a direction is refused");
    assert!(refused.to_string().contains("not consistently oriented"), "the refusal says: {refused}");

    // Every triangle turned round: the mesh is inside out.
    let inside_out: Vec<[[f64; 3]; 3]> =
        facets.iter().map(|triangle| [triangle[0], triangle[2], triangle[1]]).collect();
    let inside_out = session
        .execute(
            "mesh.container.read",
            &json!({ "path": a_file("inside-out.stl", &a_binary_stl(&inside_out)), "name": "inside-out" }),
        )
        .expect("the inside-out mesh is read");
    let inside_out_id = inside_out.data["id"].as_u64().expect("the inside-out mesh has an id");
    let refused = session
        .execute("solid.mesh.reconstruct", &json!({ "mesh": inside_out_id }))
        .expect_err("a mesh that is inside out is refused");
    assert!(refused.to_string().contains("inside out"), "the refusal says: {refused}");

    // A node that is not a mesh, a node that is not there, and nothing is
    // written by any refusal.
    let documents_before = count_of(&session, "solid.document");
    let block = a_document(&mut session, "plain");
    let refused = session
        .execute("solid.mesh.reconstruct", &json!({ "mesh": block }))
        .expect_err("a node that is not a mesh is refused");
    assert!(refused.to_string().contains("and not a mesh"), "the refusal says: {refused}");
    let refused = session
        .execute("solid.mesh.reconstruct", &json!({ "mesh": 999_999 }))
        .expect_err("a mesh that is not there is refused");
    assert!(refused.to_string().contains("there is no mesh"), "the refusal says: {refused}");
    // The block is the one document added since the count was taken.
    assert_eq!(
        count_of(&session, "solid.document"),
        documents_before + 1,
        "no refused reconstruction wrote a document"
    );
}
