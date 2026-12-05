//! The **Lottie** format: read and written.
//!
//! The reader and the writer are one shared library, and the rule that
//! shapes it is that a key the model does not name is kept: a document
//! that is read and written again is the document it was.

use craftkit_lottie::Animation;

/// Whether two numbers are **close enough**: the format's numbers are
/// rounded, and a round trip is a round trip and not an identity.
fn close(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-9
}

/// A **Lottie file**: a composition and two layers, with a key the
/// model does not name in it.
const FILE: &str = r#"{
  "v": "5.12.0",
  "nm": "the composition",
  "fr": 30,
  "ip": 0,
  "op": 60,
  "w": 1920,
  "h": 1080,
  "ddd": 0,
  "meta": { "author": "somebody" },
  "markers": [ { "tm": 10, "cm": "here" } ],
  "layers": [
    {
      "ddd": 0,
      "ind": 1,
      "ty": 4,
      "nm": "the front",
      "sr": 1,
      "ks": {
        "o": { "a": 0, "k": 80 },
        "r": { "a": 0, "k": 0 },
        "p": { "a": 0, "k": [ 10, 20, 0 ] },
        "a": { "a": 0, "k": [ 0, 0, 0 ] },
        "s": { "a": 0, "k": [ 100, 100, 100 ] }
      },
      "ao": 0,
      "ip": 0,
      "op": 60,
      "st": 0,
      "bm": 0,
      "shapes": [ { "ty": "gr", "nm": "a group" } ]
    },
    {
      "ddd": 0,
      "ind": 2,
      "ty": 3,
      "nm": "the back",
      "sr": 1,
      "ks": {
        "o": { "a": 0, "k": 100 },
        "r": {
          "a": 1,
          "k": [
            { "t": 0, "s": [ 0 ], "i": { "x": [ 0.5 ], "y": [ 1 ] }, "o": { "x": [ 0.5 ], "y": [ 0 ] } },
            { "t": 30, "s": [ 90 ] }
          ]
        },
        "p": { "a": 0, "k": [ 0, 0, 0 ] },
        "a": { "a": 0, "k": [ 0, 0, 0 ] },
        "s": { "a": 0, "k": [ 100, 100, 100 ] }
      },
      "ao": 0,
      "ip": 10,
      "op": 60,
      "st": 0,
      "bm": 0
    }
  ]
}"#;

/// The document is **read**: its composition and its layers.
#[test]
fn the_document_is_read() {
    let animation = Animation::read(FILE).expect("the file is read");
    assert_eq!(animation.name.as_deref(), Some("the composition"), "the name");
    assert_eq!(animation.frame_rate, Some(30.0), "the frame rate");
    assert_eq!(animation.width, Some(1920.0), "the width");
    assert_eq!(animation.height, Some(1080.0), "the height");
    assert_eq!(animation.in_point, Some(0.0), "the first frame");
    assert_eq!(animation.out_point, Some(60.0), "the frame after the last");
    assert_eq!(animation.layers.as_ref().map(|layers| layers.len()), Some(2), "the layers");
}

/// A layer is **read**: its name, its number, its points and its
/// transform.
#[test]
fn a_layer_is_read() {
    let animation = Animation::read(FILE).expect("the file is read");
    let layer = animation.layer(1).expect("the layer is there");
    assert_eq!(layer.name.as_deref(), Some("the front"), "the name");
    assert_eq!(layer.kind, Some(4), "what it shows, by its number");
    assert_eq!(layer.in_point, Some(0.0), "the first frame");
    assert_eq!(layer.out_point, Some(60.0), "the frame after the last");
    let transform = layer.transform.as_ref().expect("the transform is there");
    let position = transform
        .position
        .as_ref()
        .and_then(|value| match &value.value {
            craftkit_lottie::PropValue::Static(value) => Some(value.clone()),
            _ => None,
        })
        .expect("the position is there");
    let numbers: Vec<f64> = position
        .as_array()
        .expect("the position is a list")
        .iter()
        .map(|value| value.as_f64().expect("the position is numbers"))
        .collect();
    assert_eq!(numbers, vec![10.0, 20.0, 0.0], "the position");
    assert_eq!(
        transform.opacity.as_ref().and_then(|value| match &value.value {
            craftkit_lottie::PropValue::Static(value) => value.as_f64(),
            _ => None,
        }),
        Some(80.0),
        "the opacity"
    );
}

/// An **animated** property carries its keyframes, with the frame, the
/// value, the hold and the two tangents.
#[test]
fn an_animated_property_carries_its_keyframes() {
    let animation = Animation::read(FILE).expect("the file is read");
    let layer = animation.layer(2).expect("the layer is there");
    let transform = layer.transform.as_ref().expect("the transform is there");
    let rotation = transform.rotation.as_ref().expect("the rotation is there");
    assert!(rotation.animated, "the rotation is animated");
    let craftkit_lottie::PropValue::Keys(keys) = &rotation.value else {
        panic!("the rotation has keyframes");
    };
    assert_eq!(keys.len(), 2, "two keyframes");
    assert_eq!(keys[0].frame, 0.0, "the first is at the first frame");
    assert_eq!(keys[1].frame, 30.0, "and the second at the thirtieth");
    let value = keys[0].value.as_ref().expect("the first has a value");
    let numbers: Vec<f64> = value
        .as_array()
        .expect("the value is a list")
        .iter()
        .map(|item| item.as_f64().expect("the value is numbers"))
        .collect();
    assert_eq!(numbers, vec![0.0], "the value of the first");
    assert!(keys[0].in_tangent.is_some(), "the first carries its in tangent");
    assert!(keys[0].out_tangent.is_some(), "and its out tangent");
}

/// The reader and the writer **agree**: a document that is read and
/// written again is the document it was.
#[test]
fn the_reader_and_the_writer_agree() {
    let first = Animation::read(FILE).expect("the file is read");
    let text = first.write();
    let second = Animation::read(&text).expect("the file is read again");
    assert_eq!(first, second, "the two readings are the same document");
}

/// A key the model does not name is **kept**: the file has a metadata
/// and markers and shapes in it, and they are written back.
#[test]
fn a_key_the_model_does_not_name_is_kept() {
    let animation = Animation::read(FILE).expect("the file is read");
    let text = animation.write();
    assert!(text.contains("\"meta\""), "the metadata is kept: {text}");
    assert!(text.contains("\"markers\""), "the markers are kept: {text}");
    assert!(text.contains("\"shapes\""), "the shapes are kept: {text}");
    assert!(text.contains("a group"), "and what is in them: {text}");
}

/// A file that is **not** a Lottie file is refused, and the refusal
/// says what is wrong with it.
#[test]
fn a_file_that_is_not_a_lottie_file_is_refused() {
    let error = Animation::read("not json at all").expect_err("the file is refused");
    assert!(error.contains("not JSON"), "the error says so: {error}");
    let error = Animation::read("[1, 2, 3]").expect_err("the file is refused");
    assert!(error.contains("not an object"), "the error says so: {error}");
}

/// A document with **nothing** in it is still a document: the writer
/// writes what it read.
#[test]
fn a_document_with_nothing_in_it_is_still_a_document() {
    let animation = Animation::read("{}").expect("the file is read");
    assert!(animation.name.is_none(), "there is no name");
    assert!(animation.layers.is_none(), "and no layers");
    let text = animation.write();
    assert_eq!(text.trim(), "{}", "and it is written as it was read: {text}");
}

/// The **header** of a document: its size, its frame rate and its
/// time — and the format's own rules for what the file leaves out.
#[test]
fn the_header_of_a_document_follows_the_formats_own_rules() {
    let animation = Animation::read(FILE).expect("the file is read");
    let header = animation.header().expect("the header is there");
    assert_eq!(header.width, 1920.0, "the width");
    assert_eq!(header.height, 1080.0, "the height");
    assert_eq!(header.frame_rate, 30.0, "the frame rate");
    assert_eq!(header.in_point, 0.0, "the first frame");
    assert_eq!(header.out_point, 60.0, "the frame after the last");
    assert_eq!(header.duration(), 60.0, "and how long it is");
}

/// A file with **no size** in it has no header: the format needs one.
#[test]
fn a_file_with_no_size_in_it_has_no_header() {
    let animation = Animation::read(r#"{ "layers": [] }"#).expect("the file is read");
    let error = animation.header().expect_err("the header is refused");
    assert!(error.contains("width"), "the refusal names the width: {error}");
}

/// A file that leaves the **frame rate** and the **time** out gets the
/// format's own: thirty frames a second, and a second of time.
#[test]
fn a_file_that_leaves_the_frame_rate_out_gets_thirty() {
    let animation = Animation::read(r#"{ "w": 100, "h": 100 }"#).expect("the file is read");
    let header = animation.header().expect("the header is there");
    assert_eq!(header.frame_rate, 30.0, "the frame rate is thirty");
    assert_eq!(header.in_point, 0.0, "the first frame is zero");
    assert_eq!(header.out_point, 30.0, "and the file is a second long");
    let animation = Animation::read(r#"{ "w": 100, "h": 100, "fr": -1 }"#).expect("the file is read");
    let header = animation.header().expect("the header is there");
    assert_eq!(header.frame_rate, 30.0, "and a frame rate that is not positive is thirty too");
}

/// The **ease** of a segment and the **handles** of the same segment
/// say the same thing in different words.
#[test]
fn the_ease_and_the_handles_say_the_same_thing() {
    let ease = craftkit_lottie::Ease { speed: 2.0, influence: 0.5 };
    let tangents = craftkit_lottie::Tangents::from_speed(ease, ease, 10.0, 5.0);
    assert_eq!(tangents.ox, 0.5, "the out handle takes half the segment");
    assert_eq!(tangents.ix, 0.5, "and the in handle takes half of it too");
    assert_eq!(tangents.oy, 0.5, "the value is half way there");
    assert_eq!(tangents.iy, 0.5, "and the in handle is at the half of it too");
    let (out, into) = tangents.to_speed(10.0, 5.0);
    assert_eq!(out.speed, 2.0, "the speed comes back");
    assert_eq!(out.influence, 0.5, "and the influence");
    assert_eq!(into.speed, 2.0, "on both sides");
    assert_eq!(into.influence, 0.5, "and the influence too");
}

/// The **linear** handles are the handles of a straight line, and they
/// are the handles of the linear ease.
#[test]
fn the_linear_handles_are_the_handles_of_a_straight_line() {
    let tangents = craftkit_lottie::Tangents::linear();
    assert!(tangents.is_linear(), "they are on the diagonal");
    let (out, into) = tangents.to_speed(10.0, 5.0);
    assert_eq!(out.speed, 2.0, "the speed of a straight line");
    assert!(close(out.influence, 1.0 / 3.0), "and the influence of one: {}", out.influence);
    assert_eq!(into.speed, 2.0, "on both sides");
    assert!(close(into.influence, 1.0 / 3.0), "and the influence of one: {}", into.influence);
}

/// The handles a keyframe **says** are read, and a handle that says
/// nothing is a third of the way along.
#[test]
fn the_handles_a_keyframe_says_are_read() {
    let out = serde_json::json!({ "x": [ 0.5 ], "y": [ 0.25 ] });
    let into = serde_json::json!({ "x": [ 0.75 ], "y": [ 0.75 ] });
    let tangents = craftkit_lottie::Tangents::read(Some(&out), Some(&into), 0);
    assert_eq!(tangents.ox, 0.5, "the out handle");
    assert_eq!(tangents.oy, 0.25, "and its progress");
    assert_eq!(tangents.ix, 0.75, "the in handle");
    assert_eq!(tangents.iy, 0.75, "and its progress");
    let tangents = craftkit_lottie::Tangents::read(None, None, 0);
    assert_eq!(tangents.ox, 1.0 / 3.0, "a handle that says nothing is a third of the way");
    assert_eq!(tangents.oy, 1.0 / 3.0, "and a straight one");
    assert_eq!(tangents.ix, 2.0 / 3.0, "and the in handle is two thirds of the way");
    assert_eq!(tangents.iy, 2.0 / 3.0, "and a straight one");
}
