//! **Masks** on an element: its points, an inversion, a feather and a size.
//!
//! A mask is a shape over the element's own box: a freeform point is a
//! position from zero to one, a size is a fraction above zero, and the
//! masks live in the element's payload under `masks`. A mask is created
//! by its first point.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_art::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the art battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A project with one scene, one video track and one video element.
fn a_project_with_an_element() -> (Session, u64, u64) {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let project = session
        .execute("art.project.add", &json!({ "name": "the film" }))
        .expect("the project is added")
        .data["id"]
        .as_u64()
        .expect("the project has an id");
    let scene = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act one", "main": true }))
        .expect("the scene is added")
        .data["id"]
        .as_u64()
        .expect("the scene has an id");
    let track = session
        .execute("art.track.video.add", &json!({ "scene": scene, "name": "V1" }))
        .expect("the track is added")
        .data["id"]
        .as_u64()
        .expect("the track has an id");
    let element = session
        .execute(
            "art.element.video.add",
            &json!({ "track": track, "name": "clip", "start": 0, "duration": 1000 }),
        )
        .expect("the element is added")
        .data["id"]
        .as_u64()
        .expect("the element has an id");
    (session, project, element)
}

/// A mask comes into being with **its first point**, and its defaults are
/// those of a mask that covers the whole element.
#[test]
fn a_mask_comes_into_being_with_its_first_point() {
    let (mut session, _, element) = a_project_with_an_element();
    let outcome = session
        .execute("art.mask.point", &json!({ "element": element, "mask": 1, "x": 0.1, "y": 0.2 }))
        .expect("the first point is put");
    assert_eq!(outcome.data["point"], json!({ "x": 0.1, "y": 0.2 }), "the point is where it was asked");
    let mask = &outcome.data["masks"][0];
    assert_eq!(mask["id"], json!(1), "the mask is numbered one");
    assert_eq!(mask["inverted"], json!(false), "not inverted");
    assert_eq!(mask["feather"], json!(0.0), "no feather");
    assert_eq!(mask["width"], json!(1.0), "as wide as the element");
    assert_eq!(mask["height"], json!(1.0), "and as tall");
    assert_eq!(mask["points"].as_array().map(Vec::len), Some(1), "with its one point");
}

/// A second point joins **the same mask**, and the points keep their
/// order.
#[test]
fn a_second_point_joins_the_same_mask() {
    let (mut session, _, element) = a_project_with_an_element();
    session
        .execute("art.mask.point", &json!({ "element": element, "mask": 1, "x": 0.1, "y": 0.2 }))
        .expect("the first point is put");
    let outcome = session
        .execute("art.mask.point", &json!({ "element": element, "mask": 1, "x": 0.8, "y": 0.9 }))
        .expect("the second point is put");
    let points = outcome.data["masks"][0]["points"].as_array().expect("points");
    assert_eq!(points.len(), 2, "the mask holds both points");
    assert_eq!(points[0], json!({ "x": 0.1, "y": 0.2 }), "the first point first");
    assert_eq!(points[1], json!({ "x": 0.8, "y": 0.9 }), "the second after it");
}

/// A point **outside the element's box** is refused by name.
#[test]
fn a_point_outside_the_box_is_refused() {
    let (mut session, _, element) = a_project_with_an_element();
    let error = session
        .execute("art.mask.point", &json!({ "element": element, "mask": 1, "x": 1.5, "y": 0.5 }))
        .expect_err("a point past the right edge is outside the box");
    assert!(error.to_string().contains("from zero to one"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.mask.point", &json!({ "element": element, "mask": 1, "x": 0.5, "y": -0.1 }))
        .expect_err("a point above the top edge is outside the box");
    assert!(error.to_string().contains("from zero to one"), "the refusal says what is wrong: {error}");
    let node = session.document().node(element).expect("the element is there");
    assert!(node.data.get("masks").is_none(), "and the element was not changed");
}

/// A mask **that is not there** is refused by name, and so is a number
/// that is not the next one.
#[test]
fn a_mask_that_is_not_there_is_refused() {
    let (mut session, _, element) = a_project_with_an_element();
    let error = session
        .execute("art.mask.point", &json!({ "element": element, "mask": 5, "x": 0.5, "y": 0.5 }))
        .expect_err("there is no mask 5, and the next one is 1");
    assert!(error.to_string().contains("numbered 5"), "the refusal names the mask: {error}");
    let error = session
        .execute("art.mask.invert", &json!({ "element": element, "mask": 1 }))
        .expect_err("there is no mask 1 yet");
    assert!(error.to_string().contains("numbered 1"), "the refusal names the mask: {error}");
}

/// A mask is **inverted**, and flips when it is not told which way.
#[test]
fn a_mask_is_inverted_and_flips() {
    let (mut session, _, element) = a_project_with_an_element();
    session
        .execute("art.mask.point", &json!({ "element": element, "mask": 1, "x": 0.5, "y": 0.5 }))
        .expect("the mask is made");
    let outcome = session
        .execute("art.mask.invert", &json!({ "element": element, "mask": 1 }))
        .expect("the mask is flipped");
    assert_eq!(outcome.data["inverted"], json!(true), "a mask that was not inverted is now inverted");
    let outcome = session
        .execute("art.mask.invert", &json!({ "element": element, "mask": 1 }))
        .expect("the mask is flipped back");
    assert_eq!(outcome.data["inverted"], json!(false), "and back again");
    let outcome = session
        .execute("art.mask.invert", &json!({ "element": element, "mask": 1, "inverted": true }))
        .expect("the mask is set inverted");
    assert_eq!(outcome.data["inverted"], json!(true), "an explicit value sets it");
}

/// A mask's **feather** is a number from zero up.
#[test]
fn a_mask_is_feathered() {
    let (mut session, _, element) = a_project_with_an_element();
    session
        .execute("art.mask.point", &json!({ "element": element, "mask": 1, "x": 0.5, "y": 0.5 }))
        .expect("the mask is made");
    let outcome = session
        .execute("art.mask.feather", &json!({ "element": element, "mask": 1, "feather": 12.5 }))
        .expect("the mask is feathered");
    assert_eq!(outcome.data["feather"], json!(12.5), "the feather is what was asked");
    let error = session
        .execute("art.mask.feather", &json!({ "element": element, "mask": 1, "feather": -1 }))
        .expect_err("a negative feather is not a feather");
    assert!(error.to_string().contains("from zero up"), "the refusal says what is wrong: {error}");
}

/// A mask's **size** is a width and a height above zero, as fractions of
/// the element's box.
#[test]
fn a_mask_is_sized() {
    let (mut session, _, element) = a_project_with_an_element();
    session
        .execute("art.mask.point", &json!({ "element": element, "mask": 1, "x": 0.5, "y": 0.5 }))
        .expect("the mask is made");
    let outcome = session
        .execute("art.mask.size", &json!({ "element": element, "mask": 1, "width": 0.5, "height": 0.25 }))
        .expect("the mask is sized");
    assert_eq!(outcome.data["width"], json!(0.5), "the width is what was asked");
    assert_eq!(outcome.data["height"], json!(0.25), "and the height");
    let error = session
        .execute("art.mask.size", &json!({ "element": element, "mask": 1, "width": 0, "height": 1 }))
        .expect_err("a width of zero is not a size");
    assert!(error.to_string().contains("above zero"), "the refusal says what is wrong: {error}");
}

/// A kind of element **that has no mask** is refused by name.
#[test]
fn a_kind_of_element_that_has_no_mask_is_refused() {
    let (mut session, _, _) = a_project_with_an_element();
    let scene = session
        .document()
        .walk()
        .find(|node| node.kind == "art.scene")
        .map(|node| node.id)
        .expect("the scene is there");
    let track = session.document().walk().find(|node| node.kind == "art.track.text").map(|node| node.id);
    let track = match track {
        Some(id) => id,
        None => session
            .execute("art.track.text.add", &json!({ "scene": scene, "name": "T1" }))
            .expect("the text track is added")
            .data["id"]
            .as_u64()
            .expect("the text track has an id"),
    };
    let text = session
        .execute(
            "art.element.text.add",
            &json!({ "track": track, "name": "title", "start": 0, "duration": 100, "content": "hello" }),
        )
        .expect("the text element is added")
        .data["id"]
        .as_u64()
        .expect("the text element has an id");
    let error = session
        .execute("art.mask.point", &json!({ "element": text, "mask": 1, "x": 0.5, "y": 0.5 }))
        .expect_err("a text element has no mask");
    assert!(error.to_string().contains("has no mask"), "the refusal says what is wrong: {error}");
}

/// A mask on something that is **not an element** is refused.
#[test]
fn a_mask_on_something_that_is_not_an_element_is_refused() {
    let (mut session, project, _) = a_project_with_an_element();
    let error = session
        .execute("art.mask.invert", &json!({ "element": project, "mask": 1 }))
        .expect_err("a project is not an element");
    assert!(error.to_string().contains("not an element"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.mask.invert", &json!({ "element": 999, "mask": 1 }))
        .expect_err("there is no element 999");
    assert!(error.to_string().contains("no element"), "the refusal says what is wrong: {error}");
}
