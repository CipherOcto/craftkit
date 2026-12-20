//! The **render workspace**: a scene with its bodies and its lights, and the
//! picture it exports.
//!
//! # What this is
//!
//! A **scene** is a node of the image battery that holds **bodies** and
//! **lights**. A body names a solid document and the **material** it is shown
//! in; a material is the name of a `core.appearance` in the document's
//! appearance library, and a name the library does not hold is refused by
//! name. A light is a **direction** the light travels in, and a scene with no
//! light is refused rather than rendered black.
//!
//! The **picture** is the image battery's own: `image.render.export` derives
//! every body's triangles from its solid document's evaluated facts — a box
//! from its bounds, a cylinder along `z` from its bounds and its circle —
//! projects them with one fixed orthographic camera, shades each face by the
//! lights, draws the triangles far to near into a picture, writes the PNG to
//! the path given and puts an `image.picture` node in the document that
//! points at the file.
//!
//! # The rules
//!
//! - a **scene** has a name that is not empty and no second scene of the same
//!   name; it holds at least one body and at most [`MAX_SCENE_BODIES`], and at
//!   least one light and at most [`MAX_SCENE_LIGHTS`];
//! - a **body** names a solid document whose body rebuilds, and a material
//!   that is in the appearance library;
//! - a **faceted** solid has no analytic faces in the derived facts and is
//!   refused by name rather than rendered as its bounding box;
//! - a **light** points somewhere: its direction is three finite numbers and
//!   not zero;
//! - a **picture** is a whole number of pixels on each side, from one to the
//!   rasteriser's own largest side and no more of the rasteriser's own
//!   largest number of pixels;
//! - nothing derived is stored: the scene holds its bodies and its lights and
//!   no geometry, and the triangles, the shading and the pixels are worked out
//!   every time the picture is exported.

use craftkit_derive::{Command, NodeKind};
use craftkit_raster::{Image, MAX_IMAGE_PIXELS, MAX_IMAGE_SIDE};
use craftkit_sdk::FormatValue;
use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{
    BlendMode, Canvas, Colour, Document, EngineError, Node, NodeRef, Number, Outcome, Point, Session, Text,
};

/// The most **bodies** one scene may hold.
///
/// The bound is this battery's: a scene of a thousand bodies is a scene
/// nobody renders in one picture, and a scene that asks for more is refused
/// by name.
const MAX_SCENE_BODIES: usize = 64;

/// The most **lights** one scene may hold.
///
/// The bound is this battery's: more lights than this make no picture
/// different, and a scene that asks for more is refused by name.
const MAX_SCENE_LIGHTS: usize = 8;

/// How many **segments** a cylinder is drawn round with.
///
/// A cylinder has no faces in the derived facts, so its round wall is
/// `CYLINDER_SEGMENTS` flat quads around the axis.
const CYLINDER_SEGMENTS: usize = 24;

/// The tolerance with which a cylinder's two cross-section extents must
/// agree.
const EXTENT_TOLERANCE: f64 = 1e-6;

/// The direction from the scene towards the **camera**: its paper x is to
/// the right, its paper y is up and its normal points back at the viewer.
const VIEW_EYE: [f64; 3] = [0.8, -0.9, 0.7];

/// The **up** of the world, which the camera's right is squared to.
const WORLD_UP: [f64; 3] = [0.0, 0.0, 1.0];

/// The **ambient** share of a face's colour that no light has to give.
///
/// It keeps a face the lights do not reach dark but not black, so a picture
/// with a light is a picture of a body and not a silhouette.
const AMBIENT: f64 = 0.15;

/// One **body** of a scene: the solid document and the material's name.
#[derive(Clone)]
struct BodyRef {
    body: u64,
    material: String,
}

/// One **solid** of a body: its kind, its name and its bounds.
struct SolidGeom {
    kind: String,
    name: String,
    min: [f64; 3],
    max: [f64; 3],
}

/// One **triangle** of the scene, in the world's coordinates: its three
/// corners, its outward normal and its material's colour.
#[derive(Clone, Copy)]
struct Triangle {
    points: [[f64; 3]; 3],
    normal: [f64; 3],
    colour: [f64; 3],
}

/// An **unknown field** of an object is refused by name.
fn only_keys(map: &Map<String, Json>, allowed: &[&str], what: &str) -> Result<(), String> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!(
                "`{key}` is not one of the values of {what}: they are {}",
                allowed.join(", ")
            ));
        }
    }
    Ok(())
}

/// A **number** field of an object, checked to be finite.
fn number_in(map: &Map<String, Json>, key: &str, what: &str) -> Result<f64, String> {
    let Some(value) = map.get(key) else {
        return Err(format!("{what} needs `{key}`"));
    };
    let Some(number) = value.as_f64() else {
        return Err(format!("`{key}` of {what} is not a number"));
    };
    if !number.is_finite() {
        return Err(format!("`{key}` of {what} is not a finite number: it is {number}"));
    }
    Ok(number)
}

/// A **triple** of finite numbers.
fn triple(value: &Json, what: &str) -> Result<[f64; 3], String> {
    let Some(items) = value.as_array() else {
        return Err(format!("{what} is not a list of three numbers"));
    };
    if items.len() != 3 {
        return Err(format!("{what} is not a list of three numbers"));
    }
    let mut out = [0.0f64; 3];
    for (slot, item) in items.iter().enumerate() {
        let Some(number) = item.as_f64() else {
            return Err(format!("{what} is not a list of three numbers"));
        };
        if !number.is_finite() {
            return Err(format!("{what} is not a finite number: it is {number}"));
        }
        out[slot] = number;
    }
    Ok(out)
}

/// The **colour** of a material: the named appearance in the document's
/// appearance library.
fn appearance_colour(document: &Document, name: &str) -> Result<Colour, String> {
    let Some(node) = document.walk().find(|node| node.kind == "core.appearance" && node.name == name) else {
        return Err(format!(
            "`{name}` is not in the appearance library: there is no appearance named `{name}`"
        ));
    };
    let Some(appearance) = node.appearance.as_ref() else {
        return Err(format!("the appearance `{name}` has no colours"));
    };
    let colour = appearance.fill.colour();
    if colour.0[3] <= 0.0 {
        return Err(format!("the appearance `{name}` is transparent"));
    }
    Ok(colour)
}

/// The **solids** of a body, read from the evaluator's derived facts.
fn body_solids(session: &Session, body: u64) -> Result<Vec<SolidGeom>, String> {
    let Some(node) = session.document().node(body) else {
        return Err(format!("there is no solid document `{body}`"));
    };
    if node.kind != "solid.document" {
        return Err(format!("the node `{body}` is a `{}` and not a solid document", node.kind));
    }
    let plan = session.evaluate();
    let Some(item) = plan.items.iter().find(|item| item.node == body) else {
        return Err(format!("the body of `{body}` could not be evaluated"));
    };
    if item.kind != "solid.document" {
        return Err(format!("the node `{body}` is a `{}` and not a solid document", item.kind));
    }
    if let Some(error) = item.value.get("error").and_then(|error| error.as_str()) {
        return Err(format!("the body cannot be rendered: {error}"));
    }
    let Some(body_value) = item.value.get("body").filter(|body| !body.is_null()) else {
        return Err("the body cannot be rendered: it has no body".to_string());
    };
    let Some(items) = body_value.get("solids").and_then(|value| value.as_array()) else {
        return Err("the body names no solids".to_string());
    };
    if items.is_empty() {
        return Err("the body has no solid to render".to_string());
    }
    let mut solids: Vec<SolidGeom> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(map) = item.as_object() else {
            return Err(format!("the solid {} of the body is not an object", index + 1));
        };
        let Some(kind) = map.get("kind").and_then(|value| value.as_str()) else {
            return Err(format!("the solid {} of the body has no kind", index + 1));
        };
        let name = map.get("name").and_then(|value| value.as_str()).unwrap_or("").to_string();
        let Some(bounds) = map.get("bounds") else {
            return Err(format!("the solid `{name}` has no bounds"));
        };
        let min = triple(
            bounds.get("min").unwrap_or(&Json::Null),
            &format!("the lowest corner of the solid `{name}`"),
        )?;
        let max = triple(
            bounds.get("max").unwrap_or(&Json::Null),
            &format!("the highest corner of the solid `{name}`"),
        )?;
        for slot in 0..3 {
            if max[slot] < min[slot] {
                return Err(format!("the solid `{name}` has bounds that run backwards"));
            }
        }
        match kind {
            "box" => {}
            "cylinder" => {
                let across_x = max[0] - min[0];
                let across_y = max[1] - min[1];
                if !across_x.is_finite() || across_x <= 0.0 || (across_x - across_y).abs() > EXTENT_TOLERANCE
                {
                    return Err(format!(
                        "the solid `{name}` is a cylinder whose cross-section is not a circle"
                    ));
                }
            }
            other => {
                return Err(format!(
                    "the solid `{name}` is a `{other}` solid and its bounds are not its silhouette"
                ));
            }
        }
        solids.push(SolidGeom { kind: kind.to_string(), name, min, max });
    }
    Ok(solids)
}

/// The **bodies** a scene holds, checked: a list of `{ body, material }`, each
/// a solid document whose body rebuilds and a material in the appearance
/// library.
fn parse_bodies(session: &Session, value: &Json) -> Result<Vec<BodyRef>, String> {
    let Some(items) = value.as_array() else {
        return Err("the bodies of a scene are a list".to_string());
    };
    if items.is_empty() {
        return Err("a scene holds at least one body".to_string());
    }
    if items.len() > MAX_SCENE_BODIES {
        return Err(format!("a scene may hold at most {MAX_SCENE_BODIES} bodies"));
    }
    let mut bodies: Vec<BodyRef> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let what = format!("the body {}", index + 1);
        let Some(map) = item.as_object() else {
            return Err(format!("{what} is not an object"));
        };
        only_keys(map, &["body", "material"], "a body of a scene")?;
        let Some(body) = map.get("body").and_then(|value| value.as_u64()) else {
            return Err(format!("{what} needs a `body` node"));
        };
        let Some(raw) = map.get("material").and_then(|value| value.as_str()) else {
            return Err(format!("{what} needs a `material` name"));
        };
        let material = raw.trim().to_string();
        if material.is_empty() {
            return Err(format!("{what} needs a material name"));
        }
        let _ = body_solids(session, body)?;
        let _ = appearance_colour(session.document(), &material)?;
        bodies.push(BodyRef { body, material });
    }
    Ok(bodies)
}

/// The **lights** a scene holds, checked: a list of `{ direction }` with a
/// non-zero finite direction each, and at least one light.
fn parse_lights(value: &Json) -> Result<Vec<[f64; 3]>, String> {
    let Some(items) = value.as_array() else {
        return Err("the lights of a scene are a list".to_string());
    };
    if items.is_empty() {
        return Err("a scene needs at least one light".to_string());
    }
    if items.len() > MAX_SCENE_LIGHTS {
        return Err(format!("a scene may have at most {MAX_SCENE_LIGHTS} lights"));
    }
    let mut lights: Vec<[f64; 3]> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let what = format!("the light {}", index + 1);
        let Some(map) = item.as_object() else {
            return Err(format!("{what} is not an object"));
        };
        only_keys(map, &["direction"], "a light")?;
        let Some(direction) = map.get("direction").and_then(|value| value.as_object()) else {
            return Err(format!("{what} needs a `direction`"));
        };
        only_keys(direction, &["x", "y", "z"], "a light direction")?;
        let vector = [
            number_in(direction, "x", &what)?,
            number_in(direction, "y", &what)?,
            number_in(direction, "z", &what)?,
        ];
        if normalize(vector).is_none() {
            return Err(format!("{what} points nowhere: its direction is zero"));
        }
        lights.push(vector);
    }
    Ok(lights)
}

/// The **vector** from one point to another.
fn sub(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

/// The **dot product** of two vectors.
fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

/// The **cross product** of two vectors.
fn cross(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

/// A **unit vector**, or `None` when the vector is zero or not finite.
fn normalize(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(vector, vector).sqrt();
    if !length.is_finite() || length <= 1e-12 {
        return None;
    }
    Some([vector[0] / length, vector[1] / length, vector[2] / length])
}

/// One **triangle** into the scene: its corners in the order they run round
/// its outside.
fn push_triangle(
    out: &mut Vec<Triangle>,
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
    colour: [f64; 3],
) -> Result<(), String> {
    let Some(normal) = normalize(cross(sub(b, a), sub(c, a))) else {
        return Err("a triangle of the body has no area".to_string());
    };
    out.push(Triangle { points: [a, b, c], normal, colour });
    Ok(())
}

/// One **quad** into the scene: two triangles round its outside.
fn push_quad(
    out: &mut Vec<Triangle>,
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
    d: [f64; 3],
    colour: [f64; 3],
) -> Result<(), String> {
    push_triangle(out, a, b, c, colour)?;
    push_triangle(out, a, c, d, colour)
}

/// The **triangles** of a box: its six faces.
fn box_triangles(solid: &SolidGeom, colour: [f64; 3], out: &mut Vec<Triangle>) -> Result<(), String> {
    let [x0, y0, z0] = solid.min;
    let [x1, y1, z1] = solid.max;
    if x1 <= x0 || y1 <= y0 || z1 <= z0 {
        return Err(format!("the solid `{}` has no extent", solid.name));
    }
    push_quad(out, [x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0], colour)?;
    push_quad(out, [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1], colour)?;
    push_quad(out, [x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], colour)?;
    push_quad(out, [x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0], colour)?;
    push_quad(out, [x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0], colour)?;
    push_quad(out, [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1], colour)?;
    Ok(())
}

/// The **triangles** of a cylinder along `z`: its round wall and its two caps.
fn cylinder_triangles(solid: &SolidGeom, colour: [f64; 3], out: &mut Vec<Triangle>) -> Result<(), String> {
    let across_x = solid.max[0] - solid.min[0];
    let across_y = solid.max[1] - solid.min[1];
    if !across_x.is_finite() || across_x <= 0.0 || (across_x - across_y).abs() > EXTENT_TOLERANCE {
        return Err(format!("the solid `{}` is a cylinder whose cross-section is not a circle", solid.name));
    }
    let radius = across_x / 2.0;
    let centre_x = (solid.min[0] + solid.max[0]) / 2.0;
    let centre_y = (solid.min[1] + solid.max[1]) / 2.0;
    let z0 = solid.min[2];
    let z1 = solid.max[2];
    if z1 <= z0 {
        return Err(format!("the solid `{}` has no height", solid.name));
    }
    let point = |angle: f64, z: f64| [centre_x + radius * angle.cos(), centre_y + radius * angle.sin(), z];
    for index in 0..CYLINDER_SEGMENTS {
        let a0 = std::f64::consts::TAU * index as f64 / CYLINDER_SEGMENTS as f64;
        let a1 = std::f64::consts::TAU * (index + 1) as f64 / CYLINDER_SEGMENTS as f64;
        push_quad(out, point(a0, z0), point(a1, z0), point(a1, z1), point(a0, z1), colour)?;
        push_triangle(out, [centre_x, centre_y, z1], point(a0, z1), point(a1, z1), colour)?;
        push_triangle(out, [centre_x, centre_y, z0], point(a1, z0), point(a0, z0), colour)?;
    }
    Ok(())
}

/// A **side** of a picture: a whole number of pixels within the rasteriser's
/// own bounds.
fn render_side(value: f64, what: &str) -> Result<u32, String> {
    if !value.is_finite() || value < 1.0 || value.fract() != 0.0 || value > MAX_IMAGE_SIDE as f64 {
        return Err(format!(
            "`{what}` of a picture is a whole number of pixels from 1 to {MAX_IMAGE_SIDE}: it is {value}"
        ));
    }
    Ok(value as u32)
}

/// One **triangle** into the picture: the pixels inside it are mixed over
/// what is there.
fn rasterize(image: &mut Image, a: (f64, f64), b: (f64, f64), c: (f64, f64), colour: Colour) {
    let (x0, y0) = a;
    let (mut x1, mut y1) = b;
    let (mut x2, mut y2) = c;
    let mut area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
    if area.abs() < 1e-12 {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut x1, &mut x2);
        std::mem::swap(&mut y1, &mut y2);
        area = -area;
    }
    let width = image.width();
    let height = image.height();
    if width == 0 || height == 0 {
        return;
    }
    let min_x = x0.min(x1).min(x2).floor().max(0.0);
    let min_y = y0.min(y1).min(y2).floor().max(0.0);
    let max_x = x0.max(x1).max(x2).ceil().min(width as f64 - 1.0);
    let max_y = y0.max(y1).max(y2).ceil().min(height as f64 - 1.0);
    if max_x < min_x || max_y < min_y {
        return;
    }
    let min_x = min_x as usize;
    let min_y = min_y as usize;
    let max_x = (max_x as usize).min(width - 1);
    let max_y = (max_y as usize).min(height - 1);
    for py in min_y..=max_y {
        let y = py as f64 + 0.5;
        for px in min_x..=max_x {
            let x = px as f64 + 0.5;
            let w0 = (x1 - x) * (y2 - y) - (x2 - x) * (y1 - y);
            let w1 = (x2 - x) * (y0 - y) - (x0 - x) * (y2 - y);
            let w2 = area - w0 - w1;
            if w0 >= -1e-9 && w1 >= -1e-9 && w2 >= -1e-9 {
                image.blend(px, py, colour, BlendMode::Normal);
            }
        }
    }
}

/// The **picture** of a scene: its PNG bytes.
fn render_scene(
    session: &Session,
    bodies: &[BodyRef],
    lights: &[[f64; 3]],
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let document = session.document();
    let mut triangles: Vec<Triangle> = Vec::new();
    for entry in bodies {
        let colour = appearance_colour(document, &entry.material)?;
        let rgb = [f64::from(colour.0[0]), f64::from(colour.0[1]), f64::from(colour.0[2])];
        let solids = body_solids(session, entry.body)?;
        for solid in &solids {
            match solid.kind.as_str() {
                "box" => box_triangles(solid, rgb, &mut triangles)?,
                "cylinder" => cylinder_triangles(solid, rgb, &mut triangles)?,
                other => {
                    return Err(format!(
                        "the solid `{}` is a `{other}` solid and cannot be rendered",
                        solid.name
                    ));
                }
            }
        }
    }
    if triangles.is_empty() {
        return Err("the scene has nothing to render".to_string());
    }
    let mut light_dirs: Vec<[f64; 3]> = Vec::with_capacity(lights.len());
    for light in lights {
        let Some(direction) = normalize(*light) else {
            return Err("a light points nowhere: its direction is zero".to_string());
        };
        light_dirs.push(direction);
    }
    let Some(eye) = normalize(VIEW_EYE) else {
        return Err("the view has no direction".to_string());
    };
    let Some(right) = normalize(cross(WORLD_UP, eye)) else {
        return Err("the view has no right".to_string());
    };
    let Some(up) = normalize(cross(eye, right)) else {
        return Err("the view has no up".to_string());
    };
    let visible: Vec<&Triangle> =
        triangles.iter().filter(|triangle| dot(triangle.normal, eye) > 0.0).collect();
    if visible.is_empty() {
        return Err("the scene shows no face to the camera".to_string());
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for triangle in &visible {
        for point in triangle.points {
            let sx = dot(point, right);
            let sy = dot(point, up);
            min_x = min_x.min(sx);
            max_x = max_x.max(sx);
            min_y = min_y.min(sy);
            max_y = max_y.max(sy);
        }
    }
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return Err("the scene has no extent to render".to_string());
    }
    let span_x = (max_x - min_x).max(1e-12);
    let span_y = (max_y - min_y).max(1e-12);
    let margin = (width.min(height) as f64 / 16.0).max(1.0);
    let usable_w = (f64::from(width) - 2.0 * margin).max(1.0);
    let usable_h = (f64::from(height) - 2.0 * margin).max(1.0);
    let scale = (usable_w / span_x).min(usable_h / span_y);
    let used_w = span_x * scale;
    let used_h = span_y * scale;
    let offset_x = (f64::from(width) - used_w) / 2.0;
    let offset_y = (f64::from(height) - used_h) / 2.0;
    let to_pixel = |point: [f64; 3]| -> (f64, f64) {
        let sx = dot(point, right);
        let sy = dot(point, up);
        (offset_x + (sx - min_x) * scale, offset_y + (max_y - sy) * scale)
    };
    let mut order: Vec<(&Triangle, f64)> = visible
        .iter()
        .map(|triangle| {
            let depth =
                (dot(triangle.points[0], eye) + dot(triangle.points[1], eye) + dot(triangle.points[2], eye))
                    / 3.0;
            (*triangle, depth)
        })
        .collect();
    order.sort_by(|left, right| left.1.partial_cmp(&right.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut image = Image::new(width as usize, height as usize, Colour::WHITE);
    for (triangle, _) in order {
        let diffuse: f64 =
            light_dirs.iter().map(|light| (-dot(triangle.normal, *light)).max(0.0)).sum::<f64>();
        let shade = AMBIENT + (1.0 - AMBIENT) * diffuse.min(1.0);
        let colour = Colour([
            (triangle.colour[0] * shade).clamp(0.0, 1.0) as f32,
            (triangle.colour[1] * shade).clamp(0.0, 1.0) as f32,
            (triangle.colour[2] * shade).clamp(0.0, 1.0) as f32,
            1.0,
        ]);
        rasterize(
            &mut image,
            to_pixel(triangle.points[0]),
            to_pixel(triangle.points[1]),
            to_pixel(triangle.points[2]),
            colour,
        );
    }
    Ok(image.to_png())
}

/// The **render workspace**: a scene that holds its bodies and its lights.
///
/// The scene holds the body node, the material's name and the lights'
/// directions; the geometry, the shading and the pixels are derived when a
/// picture is exported.
#[derive(NodeKind)]
#[node_kind(kind = "image.scene", label = "Render scene", layer = "image", evaluates)]
pub struct RenderSceneKind;

impl RenderSceneKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: Point) -> bool {
        false
    }

    /// What a scene **means**: its bodies with their materials' colours, and
    /// its lights.
    fn evaluate(node: &Node, document: &Document) -> Option<Json> {
        let bodies =
            node.data.get("bodies").and_then(|bodies| bodies.as_array()).cloned().unwrap_or_default();
        let lights =
            node.data.get("lights").and_then(|lights| lights.as_array()).cloned().unwrap_or_default();
        let held: Vec<Json> = bodies
            .iter()
            .map(|entry| {
                let body = entry.get("body").cloned().unwrap_or(Json::Null);
                let material =
                    entry.get("material").and_then(|material| material.as_str()).unwrap_or("").to_string();
                let colour = appearance_colour(document, &material)
                    .map(|colour| colour.to_json())
                    .unwrap_or(Json::Null);
                json!({ "body": body, "material": material, "colour": colour })
            })
            .collect();
        Some(json!({
            "bodies": held,
            "lights": lights,
            "bodies_count": bodies.len(),
            "lights_count": lights.len(),
        }))
    }
}

/// **Add** a **render scene**: its bodies, their materials and its lights.
///
/// A body names a solid document whose body rebuilds, and a material names
/// an appearance in the document's appearance library. A scene with no
/// light, with no body, with a material the library does not hold or with a
/// faceted solid is refused by name.
#[derive(Command)]
#[command(id = "image.scene.add", area = "image", layer = "image", icon = "plus", mutates, undoable)]
pub struct AddScene {
    /// What to call the scene.
    pub name: Text,
    /// The bodies of the scene: `[{ "body": <node>, "material": "<appearance>" }]`.
    pub bodies: craftkit_sdk::serde_json::Value,
    /// The lights of the scene: `[{ "direction": { "x": …, "y": …, "z": … } }]`.
    pub lights: craftkit_sdk::serde_json::Value,
}

impl AddScene {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "image.scene.add".to_string();
        let fail = |message: String| EngineError::Failed { id: id.clone(), message };
        let name = self.name.0.trim().to_string();
        if name.is_empty() {
            return Err(fail("a scene has a name".to_string()));
        }
        if session
            .document()
            .roots()
            .iter()
            .any(|root| root.kind == RENDER_SCENE_KIND.kind && root.name == name)
        {
            return Err(fail(format!("the document already has a scene named `{name}`")));
        }
        let bodies = parse_bodies(session, &self.bodies).map_err(fail)?;
        let lights = parse_lights(&self.lights).map_err(fail)?;
        let body_json: Vec<Json> =
            bodies.iter().map(|entry| json!({ "body": entry.body, "material": entry.material })).collect();
        let light_json: Vec<Json> = lights
            .iter()
            .map(|direction| json!({ "direction": { "x": direction[0], "y": direction[1], "z": direction[2] } }))
            .collect();
        let scene = session.document_mut()?.add_node_with_under(
            None,
            name.clone(),
            RENDER_SCENE_KIND.kind,
            None,
            json!({ "bodies": body_json, "lights": light_json }),
        );
        Ok(Outcome::changed(format!("added the scene `{name}`")).with_data(json!({
            "id": scene,
            "name": name,
            "bodies": bodies.len(),
            "lights": lights.len(),
        })))
    }
}

/// **Export** the picture of a render scene.
///
/// The picture is written as a PNG file at the path given, and the document
/// holds an `image.picture` node that points at the file. The scene with no
/// light is refused rather than rendered black, and a size that is not a
/// whole number of pixels within the rasteriser's own bounds is refused by
/// name.
#[derive(Command)]
#[command(id = "image.render.export", area = "image", layer = "image", icon = "image", mutates, undoable)]
pub struct RenderExport {
    /// The scene to render.
    pub scene: NodeRef,
    /// Where to write the PNG file.
    pub path: Text,
    /// How wide the picture is, in pixels.
    pub width: Number,
    /// How tall the picture is, in pixels.
    pub height: Number,
    /// What to call the picture in the document.
    ///
    /// Without it, the name of the file.
    pub name: Option<Text>,
}

impl RenderExport {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "image.render.export".to_string();
        let fail = |message: String| EngineError::Failed { id: id.clone(), message };
        let scene_id = self.scene.0;
        let Some(node) = session.document().node(scene_id).cloned() else {
            return Err(fail(format!("there is no scene `{scene_id}`")));
        };
        if node.kind != RENDER_SCENE_KIND.kind {
            return Err(fail(format!("the node `{scene_id}` is a `{}` and not a scene", node.kind)));
        }
        let bodies = parse_bodies(session, node.data.get("bodies").unwrap_or(&Json::Null)).map_err(fail)?;
        let lights = parse_lights(node.data.get("lights").unwrap_or(&Json::Null)).map_err(fail)?;
        let width = render_side(self.width.0, "width").map_err(fail)?;
        let height = render_side(self.height.0, "height").map_err(fail)?;
        if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS as u64 {
            return Err(fail(format!(
                "a picture of {width} by {height} is more than the {MAX_IMAGE_PIXELS} pixels a picture may have"
            )));
        }
        let path = self.path.0.trim().to_string();
        if path.is_empty() {
            return Err(fail("a picture needs a path to write".to_string()));
        }
        let name = match &self.name {
            Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
            _ => std::path::Path::new(&path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|stem| !stem.is_empty())
                .unwrap_or("render")
                .to_string(),
        };
        let bytes = render_scene(session, &bodies, &lights, width, height).map_err(fail)?;
        std::fs::write(std::path::Path::new(&path), &bytes)
            .map_err(|error| fail(format!("the picture could not be written to `{path}`: {error}")))?;
        let rect = craftkit_sdk::Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        let picture = session.document_mut()?.add_node_with_under(
            None,
            name.clone(),
            "image.picture",
            Some(rect),
            json!({ "width": width, "height": height, "format": "png" }),
        );
        if let Some(picture_node) = session.document_mut()?.node_mut(picture) {
            picture_node.stream = Some(path.clone());
        }
        Ok(Outcome::changed(format!("rendered the picture `{name}`")).with_data(json!({
            "id": picture,
            "name": name,
            "width": width,
            "height": height,
            "format": "png",
            "path": path,
            "bodies": bodies.len(),
            "lights": lights.len(),
        })))
    }
}
