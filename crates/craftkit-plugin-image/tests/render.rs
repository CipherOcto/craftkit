//! The **render workspace**: a scene holds its bodies and its lights, the
//! picture it exports is the picture of that scene, a scene with no light is
//! refused rather than rendered black, and a material that is not in the
//! appearance library is refused by name.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The image battery's **anchor**: the one name that keeps its commands
/// linked.
#[allow(dead_code)]
static IMAGE_ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_image::CRAFTKIT_PLUGIN_ANCHOR;

/// The solid battery's **anchor**: a scene lights a body, and the body is
/// the solid battery's derived facts.
#[allow(dead_code)]
static SOLID_ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_solid::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of both batteries.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over both batteries' contributions.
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

/// An **appearance** of the document, as a node.
fn an_appearance(session: &mut Session, name: &str, fill: &str) -> u64 {
    let outcome = session
        .execute("core.appearance.add", &json!({ "name": name, "fill": fill }))
        .expect("the appearance is added");
    outcome.data["id"].as_u64().expect("the appearance has an id")
}

/// A **solid document**.
fn a_document(session: &mut Session, name: &str) -> u64 {
    let outcome =
        session.execute("solid.document.add", &json!({ "name": name })).expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **feature** of a solid document.
fn a_feature(session: &mut Session, document: u64, kind: &str, name: &str, values: Json) -> u64 {
    let outcome = session
        .execute(
            "solid.feature.add",
            &json!({ "document": document, "kind": kind, "name": name, "values": values }),
        )
        .expect("the feature is added");
    outcome.data["id"].as_u64().expect("the feature has an id")
}

/// A **box** solid document.
fn a_box(session: &mut Session, name: &str, length: f64, width: f64, height: f64) -> u64 {
    let document = a_document(session, name);
    a_feature(session, document, "box", name, json!({ "length": length, "width": width, "height": height }));
    document
}

/// A **tetrahedron**: a faceted solid, whose analytic silhouette the derived
/// facts do not hold.
fn a_tetrahedron(session: &mut Session, name: &str) -> u64 {
    let document = a_document(session, name);
    a_feature(
        session,
        document,
        "faceted",
        name,
        json!({
            "positions": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            "triangles": [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        }),
    );
    document
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// A scratch **path** for one file.
fn a_path(name: &str) -> String {
    craftkit_scratch::file(name).expect("the scratch is made").to_string_lossy().to_string()
}

/// The pixels of a PNG file, read back with the tree's own reader.
struct Pixels {
    width: u32,
    height: u32,
    samples: Vec<u8>,
    channels: usize,
}

impl Pixels {
    /// Read a PNG file back.
    fn read(path: &str) -> Self {
        let bytes = std::fs::read(path).expect("the picture is written");
        let limits = craftkit_png::Limits { max_output: 16 * 1024 * 1024 };
        let picture = craftkit_png::read(&bytes, &limits).expect("the picture is a PNG");
        Self {
            width: picture.width,
            height: picture.height,
            samples: picture.samples,
            channels: usize::from(picture.channels),
        }
    }

    /// One pixel's red, green, blue and alpha.
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = (y as usize * self.width as usize + x as usize) * self.channels;
        if self.channels >= 4 {
            [self.samples[at], self.samples[at + 1], self.samples[at + 2], self.samples[at + 3]]
        } else {
            [self.samples[at], self.samples[at + 1], self.samples[at + 2], 255]
        }
    }

    /// Whether a pixel is the picture's white background.
    fn is_background(&self, pixel: [u8; 4]) -> bool {
        pixel == [255, 255, 255, 255]
    }

    /// The pixels that are not the background.
    fn drawn(&self) -> Vec<[u8; 4]> {
        let mut out = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let pixel = self.pixel(x, y);
                if !self.is_background(pixel) {
                    out.push(pixel);
                }
            }
        }
        out
    }
}

/// **A scene** holds its bodies and its lights, and the picture it exports is
/// the picture of that scene: the bodies take their material's colour, the
/// lights shade their faces, and the document holds the picture node that
/// points at the file.
#[test]
fn a_scene_holds_its_bodies_and_its_lights_and_exports_its_picture() {
    let mut session = session();
    an_appearance(&mut session, "steel", "#3366cc");
    an_appearance(&mut session, "warm", "#cc3333");
    let block = a_box(&mut session, "block", 4.0, 3.0, 2.0);

    let outcome = session
        .execute(
            "image.scene.add",
            &json!({
                "name": "workspace",
                "bodies": [{ "body": block, "material": "steel" }],
                "lights": [{ "direction": { "x": 0.0, "y": 0.0, "z": -1.0 } }],
            }),
        )
        .expect("the scene is added");
    let scene = outcome.data["id"].as_u64().expect("the scene has an id");
    assert_eq!(outcome.data["bodies"], json!(1), "the scene holds its body");
    assert_eq!(outcome.data["lights"], json!(1), "and its light");
    let node = session.document().node(scene).expect("the scene is there");
    assert_eq!(node.kind, "image.scene", "the scene is the image battery's own");
    assert_eq!(node.name, "workspace", "named what it was called");
    assert_eq!(session.document().parent_of(scene), Some(None), "the scene is at the top level");

    // The scene's facts: its bodies with their materials' colours, and its
    // lights.
    let facts = facts_of(&session, scene);
    assert_eq!(facts["bodies_count"], json!(1), "the facts count the bodies");
    assert_eq!(facts["lights_count"], json!(1), "and the lights");
    assert_eq!(facts["bodies"][0]["body"], json!(block), "the body is named");
    assert_eq!(facts["bodies"][0]["material"], json!("steel"), "with its material");
    let colour = &facts["bodies"][0]["colour"];
    assert!(colour["b"].as_f64().expect("blue") > colour["r"].as_f64().expect("red"), "steel is blue");

    // Export the picture of the scene.
    let path = a_path("scene-blue.png");
    let exported = session
        .execute(
            "image.render.export",
            &json!({ "scene": scene, "path": path, "width": 64.0, "height": 48.0, "name": "blue block" }),
        )
        .expect("the scene is rendered");
    assert_eq!(exported.data["width"], json!(64), "the picture is as wide as asked");
    assert_eq!(exported.data["height"], json!(48), "and as tall");
    assert_eq!(exported.data["format"], json!("png"), "and it is a PNG");
    assert_eq!(exported.data["path"], json!(path), "written to the path given");
    let picture = exported.data["id"].as_u64().expect("the picture has an id");
    let picture_node = session.document().node(picture).expect("the picture node is there");
    assert_eq!(picture_node.kind, "image.picture", "the picture is the image battery's");
    assert_eq!(picture_node.name, "blue block", "named as asked");
    assert_eq!(picture_node.stream.as_deref(), Some(path.as_str()), "and it points at the file");
    assert_eq!(picture_node.data["width"].as_u64(), Some(64), "the payload holds its width");
    assert_eq!(picture_node.data["height"].as_u64(), Some(48), "and its height");
    let rect = picture_node.rect.expect("the picture is placed");
    assert!(rect.w == 64.0 && rect.h == 48.0, "in a place of its own pixels: {rect:?}");

    let blue = Pixels::read(&path);
    assert_eq!((blue.width, blue.height), (64, 48), "the file is the size asked for");
    let drawn = blue.drawn();
    assert!(!drawn.is_empty(), "the scene drew something");
    assert!(drawn.len() < 64 * 48, "and the background is still white");
    let face = drawn[0];
    assert!(u16::from(face[2]) > u16::from(face[0]), "the block is drawn in its steel blue: {face:?}");
    let distinct: std::collections::BTreeSet<[u8; 4]> = drawn.iter().copied().collect();
    assert!(distinct.len() >= 2, "the light shades the block's faces differently: {distinct:?}");

    // A second scene, with the same body in the other material, exports a
    // picture in that material's colour: the picture is of the scene.
    let warm = session
        .execute(
            "image.scene.add",
            &json!({
                "name": "warm scene",
                "bodies": [{ "body": block, "material": "warm" }],
                "lights": [{ "direction": { "x": 0.0, "y": 0.0, "z": -1.0 } }],
            }),
        )
        .expect("the second scene is added");
    let warm_scene = warm.data["id"].as_u64().expect("the second scene has an id");
    let warm_path = a_path("scene-warm.png");
    session
        .execute(
            "image.render.export",
            &json!({ "scene": warm_scene, "path": warm_path, "width": 64.0, "height": 48.0 }),
        )
        .expect("the second scene is rendered");
    let red = Pixels::read(&warm_path);
    let warm_drawn = red.drawn();
    assert!(!warm_drawn.is_empty(), "the second scene drew something");
    let warm_face = warm_drawn[0];
    assert!(
        u16::from(warm_face[0]) > u16::from(warm_face[2]),
        "the block is drawn in its warm red: {warm_face:?}"
    );

    // Without a name, the picture is named for the file.
    let unnamed = a_path("cube-render.png");
    let quiet = session
        .execute(
            "image.render.export",
            &json!({ "scene": scene, "path": unnamed, "width": 16.0, "height": 16.0 }),
        )
        .expect("the scene is rendered");
    assert_eq!(quiet.data["name"], json!("cube-render"), "the picture is named for its file");
}

/// **Refusals**: a scene with no light, a material that is not in the
/// appearance library, a faceted body, a malformed body or light, and an
/// export with a wrong node, a bad size or no path are refused by name and
/// write nothing.
#[test]
fn a_scene_that_cannot_be_lit_or_a_picture_that_cannot_be_sized_is_refused() {
    let mut session = session();
    let block = a_box(&mut session, "block", 4.0, 3.0, 2.0);
    let tetra = a_tetrahedron(&mut session, "tetra");
    let steel = an_appearance(&mut session, "steel", "#3366cc");
    let light = json!([{ "direction": { "x": 0.0, "y": 0.0, "z": -1.0 } }]);
    let bodies = json!([{ "body": block, "material": "steel" }]);

    let refused = |session: &mut Session, params: Json, needle: &str| {
        let error = session.execute("image.scene.add", &params).expect_err("the scene is refused");
        let text = error.to_string();
        assert!(text.contains(needle), "the refusal names `{needle}`: {text}");
    };
    // A scene with no light is refused rather than rendered black.
    refused(&mut session, json!({ "name": "dark", "bodies": bodies, "lights": [] }), "at least one light");
    // A material that is not in the appearance library is refused.
    refused(
        &mut session,
        json!({
            "name": "missing material",
            "bodies": [{ "body": block, "material": "brass" }],
            "lights": light,
        }),
        "not in the appearance library",
    );
    // A faceted solid is refused by name rather than rendered as its box.
    refused(
        &mut session,
        json!({
            "name": "tetra scene",
            "bodies": [{ "body": tetra, "material": "steel" }],
            "lights": light,
        }),
        "faceted",
    );
    // A body that is not a solid document is refused.
    refused(
        &mut session,
        json!({
            "name": "appearance body",
            "bodies": [{ "body": steel, "material": "steel" }],
            "lights": light,
        }),
        "not a solid document",
    );
    // An unknown field of a body or of a light is refused by name.
    refused(
        &mut session,
        json!({
            "name": "unknown body field",
            "bodies": [{ "body": block, "material": "steel", "shininess": 3.0 }],
            "lights": light,
        }),
        "shininess",
    );
    refused(
        &mut session,
        json!({
            "name": "unknown light field",
            "bodies": bodies,
            "lights": [{ "direction": { "x": 0.0, "y": 0.0, "z": -1.0 }, "colour": "white" }],
        }),
        "colour",
    );
    // A light that points nowhere is refused.
    refused(
        &mut session,
        json!({
            "name": "zero light",
            "bodies": bodies,
            "lights": [{ "direction": { "x": 0.0, "y": 0.0, "z": 0.0 } }],
        }),
        "points nowhere",
    );
    // A scene with no body, too many bodies or too many lights is refused.
    refused(&mut session, json!({ "name": "empty", "bodies": [], "lights": light }), "at least one body");
    let many_bodies: Vec<Json> = (0..65).map(|_| json!({ "body": block, "material": "steel" })).collect();
    refused(
        &mut session,
        json!({ "name": "many bodies", "bodies": many_bodies, "lights": light }),
        "at most 64 bodies",
    );
    let many_lights: Vec<Json> =
        (0..9).map(|_| json!({ "direction": { "x": 0.0, "y": 0.0, "z": -1.0 } })).collect();
    refused(
        &mut session,
        json!({ "name": "many lights", "bodies": bodies, "lights": many_lights }),
        "at most 8 lights",
    );
    // A scene needs a name, and no second scene of the same name.
    refused(&mut session, json!({ "name": "  ", "bodies": bodies, "lights": light }), "a scene has a name");

    // One scene that is good, for the export refusals.
    let scene = session
        .execute("image.scene.add", &json!({ "name": "good", "bodies": bodies, "lights": light }))
        .expect("the scene is added")
        .data["id"]
        .as_u64()
        .expect("the scene has an id");
    let second =
        session.execute("image.scene.add", &json!({ "name": "good", "bodies": bodies, "lights": light }));
    let error = second.expect_err("a second scene of the same name is refused");
    assert!(error.to_string().contains("already has a scene named `good`"), "{error}");

    let path = a_path("refused.png");
    let pictures_before = session.document().walk().filter(|node| node.kind == "image.picture").count();
    let refused_export = |session: &mut Session, params: Json, needle: &str| {
        let error = session.execute("image.render.export", &params).expect_err("the export is refused");
        let text = error.to_string();
        assert!(text.contains(needle), "the refusal names `{needle}`: {text}");
    };
    // The node rendered must be a scene.
    refused_export(
        &mut session,
        json!({ "scene": steel, "path": path, "width": 16.0, "height": 16.0 }),
        "not a scene",
    );
    // There must be a scene.
    refused_export(
        &mut session,
        json!({ "scene": 99_999, "path": path, "width": 16.0, "height": 16.0 }),
        "there is no scene",
    );
    // The size is a whole number of pixels, within the kit's own bounds.
    for width in [0.0, -4.0, 16.5, 9000.0] {
        refused_export(
            &mut session,
            json!({ "scene": scene, "path": path, "width": width, "height": 16.0 }),
            "whole number of pixels",
        );
    }
    // A picture may not be more pixels than a picture may have.
    refused_export(
        &mut session,
        json!({ "scene": scene, "path": path, "width": 4097.0, "height": 4097.0 }),
        "pixels a picture may have",
    );
    // There must be a path to write.
    refused_export(
        &mut session,
        json!({ "scene": scene, "path": "  ", "width": 16.0, "height": 16.0 }),
        "needs a path",
    );
    // Nothing was written and no picture was added by the refused exports.
    let pictures_after = session.document().walk().filter(|node| node.kind == "image.picture").count();
    assert_eq!(pictures_after, pictures_before, "a refused export adds no picture");
    assert!(!std::path::Path::new(&path).exists(), "and writes no file");
}
