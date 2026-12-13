//! The **render queue**: the renders that are asked for, and what they
//! would write.
//!
//! The queue is the tree — every render of the document, in order — and
//! the frames, the size and the files of a render are **derived**.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_film::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the film battery.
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

/// A **bin**, an **item** in it, and their ids.
fn item(session: &mut Session, name: &str) -> (u64, u64) {
    let outcome = session.execute("film.bin.add", &json!({ "name": "the bin" })).expect("the bin is added");
    let bin = outcome.data["id"].as_u64().expect("the bin has an id");
    let outcome = session
        .execute("film.item.add", &json!({ "bin": bin, "name": name, "item": 1 }))
        .expect("the item is added");
    let item = outcome.data["id"].as_u64().expect("the item has an id");
    (bin, item)
}

/// A **sequence**: an item with a track and a clip on it.
fn sequence(session: &mut Session) -> (u64, u64) {
    let (bin, item) = item(session, "the item");
    let outcome = session
        .execute("film.track.add", &json!({ "name": "the track", "sequence": item, "kind": "video" }))
        .expect("the track is added");
    let track = outcome.data["id"].as_u64().expect("the track has an id");
    session
        .execute(
            "film.clip.add",
            &json!({ "track": track, "item": item, "start": 0, "duration": 50, "source_in": 0 }),
        )
        .expect("the clip is added");
    (bin, item)
}

/// A **render** of an item, and its id.
fn queued(session: &mut Session, item: u64) -> u64 {
    let outcome = session
        .execute("film.render.queue", &json!({ "item": item, "width": 1920, "height": 1080 }))
        .expect("the render is queued");
    outcome.data["render"].as_u64().expect("the render has an id")
}

/// The **queue**, as the reader says it.
fn queue(session: &mut Session) -> Vec<Json> {
    let outcome = session.execute("film.render.get", &json!({})).expect("the queue is read");
    outcome.data["queue"].as_array().cloned().unwrap_or_default()
}

/// The **facts** of a render, as the reader says them.
fn facts(session: &mut Session, render: u64) -> Json {
    let outcome =
        session.execute("film.render.get", &json!({ "render": render })).expect("the render is read");
    outcome.data["render"].clone()
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: Json) -> String {
    let failure = session.execute(command, &params).expect_err("the command is refused");
    failure.to_string()
}

/// A render may be **queued**, and it is a node of the tree.
#[test]
fn a_render_may_be_queued() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let read = facts(&mut session, render);
    assert_eq!(read["item"], json!(item), "the render is of that item");
    assert_eq!(read["status"], json!("queued"), "and it is queued");
    assert_eq!(read["settings"]["quality"], json!("best"), "the quality is the upstream's");
    assert_eq!(read["settings"]["resolution"], json!(1.0), "and the resolution is the whole");
    assert_eq!(read["settings"]["span"]["kind"], json!("work_area"), "and the span is the work area");
    assert_eq!(read["output"]["format"], json!("png"), "the format is the tree's own");
}

/// The queue reads back **in order**.
#[test]
fn the_queue_reads_back_in_order() {
    let mut session = session();
    let (_bin, one) = item(&mut session, "the one");
    let (_bin, two) = item(&mut session, "the two");
    let first = queued(&mut session, one);
    let second = queued(&mut session, two);
    let queue = queue(&mut session);
    assert_eq!(queue.len(), 2, "there are two renders in the queue");
    assert_eq!(queue[0]["id"], json!(first), "the first is the first");
    assert_eq!(queue[1]["id"], json!(second), "and the second is the second");
}

/// The **settings** of a render round-trip.
#[test]
fn the_settings_round_trip() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    session
        .execute(
            "film.render.settings",
            &json!({
                "render": render,
                "quality": "draft",
                "resolution": 0.5,
                "motion_blur": false,
                "guide_layers": "current",
                "color_depth": "16",
                "proxy_use": "none",
                "frame_rate": "25",
            }),
        )
        .expect("the settings are set");
    let read = facts(&mut session, render);
    assert_eq!(read["settings"]["quality"], json!("draft"), "the quality is held");
    assert_eq!(read["settings"]["resolution"], json!(0.5), "the resolution is held");
    assert_eq!(read["settings"]["motion_blur"], json!(false), "the motion blur is held");
    assert_eq!(read["settings"]["guide_layers"], json!("current"), "the guide layers are held");
    assert_eq!(read["settings"]["color_depth"], json!("16"), "the colour depth is held");
    assert_eq!(read["settings"]["proxy_use"], json!("none"), "the proxy use is held");
    assert_eq!(read["settings"]["frame_rate"]["num"], json!(25), "the rate is the tree's own");
}

/// The **output** of a render round-trips.
#[test]
fn the_output_round_trips() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    session
        .execute(
            "film.render.output",
            &json!({
                "render": render,
                "channels": "rgba",
                "alpha": "premultiplied",
                "template": "out/[compName].[frameNumber].[fileExtension]",
                "crop_top": 10,
                "crop_left": 20,
                "crop_bottom": 30,
                "crop_right": 40,
                "resize": true,
                "resize_width": 640,
                "resize_height": 360,
            }),
        )
        .expect("the output is set");
    let read = facts(&mut session, render);
    assert_eq!(read["output"]["channels"], json!("rgba"), "the channels are held");
    assert_eq!(read["output"]["alpha"], json!("premultiplied"), "the alpha is held");
    assert_eq!(
        read["output"]["template"],
        json!("out/[compName].[frameNumber].[fileExtension]"),
        "the template is held"
    );
    assert_eq!(read["output"]["crop"]["top"], json!(10), "the crop is held");
    assert_eq!(read["output"]["crop"]["right"], json!(40), "and every edge of it");
    assert_eq!(read["output"]["resize"]["enabled"], json!(true), "the resize is held");
    assert_eq!(read["output"]["resize"]["width"], json!(640), "and its width");
}

/// The **frames** of a render are derived from the span and the
/// composition.
#[test]
fn the_frames_are_derived() {
    let mut session = session();
    let (_bin, item) = sequence(&mut session);
    session
        .execute("film.workarea.set", &json!({ "sequence": item, "start": 10, "end": 40 }))
        .expect("the work area is set");
    let render = queued(&mut session, item);
    let read = facts(&mut session, render);
    assert_eq!(read["first_frame"], json!(10), "the render begins at the work area");
    assert_eq!(read["frames"], json!(31), "and it is thirty-one frames long");
    // The whole of the composition: the end of the longest of its tracks.
    session
        .execute("film.render.settings", &json!({ "render": render, "span": "length" }))
        .expect("the span is set");
    let read = facts(&mut session, render);
    assert_eq!(read["first_frame"], json!(0), "the whole begins at the first frame");
    assert_eq!(read["frames"], json!(50), "and it is as long as the clip");
}

/// A **custom span** says its two frames.
#[test]
fn a_custom_span_says_its_two_frames() {
    let mut session = session();
    let (_bin, item) = sequence(&mut session);
    let render = queued(&mut session, item);
    session
        .execute("film.render.settings", &json!({ "render": render, "span": "custom", "start": 5, "end": 9 }))
        .expect("the span is set");
    let read = facts(&mut session, render);
    assert_eq!(read["first_frame"], json!(5), "the span begins where it was set");
    assert_eq!(read["frames"], json!(5), "and it is five frames long");
}

/// A span that ends before it begins is **refused**.
#[test]
fn a_span_that_ends_before_it_begins_is_refused() {
    let mut session = session();
    let (_bin, item) = sequence(&mut session);
    let render = queued(&mut session, item);
    let message = error(
        &mut session,
        "film.render.settings",
        json!({ "render": render, "span": "custom", "start": 9, "end": 5 }),
    );
    assert!(message.contains("ends at frame 5"), "the error says where the span ends: {message}");
}

/// The **size** of the pictures is derived from the resolution, the crop
/// and the resize.
#[test]
fn the_size_is_derived() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let read = facts(&mut session, render);
    assert_eq!(read["size"]["width"], json!(1920), "the size is the composition's");
    assert_eq!(read["size"]["height"], json!(1080), "and its height too");
    session
        .execute("film.render.settings", &json!({ "render": render, "resolution": 0.5 }))
        .expect("the resolution is set");
    let read = facts(&mut session, render);
    assert_eq!(read["size"]["width"], json!(960), "the resolution halves the width");
    assert_eq!(read["size"]["height"], json!(540), "and the height");
    session
        .execute("film.render.output", &json!({ "render": render, "crop_left": 60, "crop_top": 40 }))
        .expect("the crop is set");
    let read = facts(&mut session, render);
    assert_eq!(read["size"]["width"], json!(900), "the crop takes off the left");
    assert_eq!(read["size"]["height"], json!(500), "and off the top");
}

/// The **file** a render would write is derived from the template.
#[test]
fn the_file_is_derived() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let read = facts(&mut session, render);
    assert_eq!(read["first_file"], json!("the item.0000.png"), "the file is named by the template");
}

/// A format the tree **cannot write** is refused by name.
#[test]
fn a_format_the_tree_cannot_write_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let message = error(&mut session, "film.render.output", json!({ "render": render, "format": "h264" }));
    assert!(message.contains("h264"), "the error names the format: {message}");
    assert!(message.contains("png"), "and says what the tree writes: {message}");
}

/// The **formats** the tree writes are its own.
#[test]
fn the_formats_the_tree_writes_are_its_own() {
    let mut session = session();
    let outcome = session.execute("film.render.formats", &json!({})).expect("the formats are read");
    assert_eq!(outcome.data["formats"], json!(["png"]), "the tree writes a PNG and nothing else");
    let refused = outcome.data["refused"].as_array().cloned().unwrap_or_default();
    assert_eq!(refused.len(), 13, "and it refuses the other thirteen by name");
}

/// The **resolution** outside its bound is refused, where the upstream
/// clamps it.
#[test]
fn the_resolution_outside_its_bound_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let message = error(&mut session, "film.render.settings", json!({ "render": render, "resolution": 9.0 }));
    assert!(message.contains("resolution"), "the error names the resolution: {message}");
}

/// The **crop** outside its bound is refused, where the upstream clamps
/// it.
#[test]
fn the_crop_outside_its_bound_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let message = error(&mut session, "film.render.output", json!({ "render": render, "crop_top": 30000 }));
    assert!(message.contains("crop edge"), "the error names the crop: {message}");
}

/// The **resize** outside its bound is refused, where the upstream
/// clamps it.
#[test]
fn the_resize_outside_its_bound_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let message = error(
        &mut session,
        "film.render.output",
        json!({ "render": render, "resize": true, "resize_width": 40000, "resize_height": 100 }),
    );
    assert!(message.contains("side of the picture"), "the error names the side: {message}");
}

/// A **template** that does not name the frame is refused: a render
/// never writes one file twice.
#[test]
fn a_template_that_does_not_name_the_frame_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let message = error(
        &mut session,
        "film.render.output",
        json!({ "render": render, "template": "[compName].[fileExtension]" }),
    );
    assert!(message.contains("one file twice"), "the error says the rule: {message}");
}

/// A **template** that says a fourth thing is refused.
#[test]
fn a_template_that_says_a_fourth_thing_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let message = error(
        &mut session,
        "film.render.output",
        json!({ "render": render, "template": "[compName].[frameNumber].[folder]" }),
    );
    assert!(message.contains("[folder]"), "the error names what it said: {message}");
}

/// A render never writes one file **twice**.
#[test]
fn a_render_never_writes_one_file_twice() {
    let mut session = session();
    let (_bin, one) = item(&mut session, "the one");
    let (_bin, two) = item(&mut session, "the two");
    let first = queued(&mut session, one);
    let second = queued(&mut session, two);
    session
        .execute(
            "film.render.output",
            &json!({ "render": first, "template": "[frameNumber].[fileExtension]" }),
        )
        .expect("the template is set");
    let message = error(
        &mut session,
        "film.render.output",
        json!({ "render": second, "template": "[frameNumber].[fileExtension]" }),
    );
    assert!(message.contains("one file twice"), "the error says the rule: {message}");
}

/// An **alpha** on a picture without one is refused.
#[test]
fn an_alpha_on_a_picture_without_one_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let message =
        error(&mut session, "film.render.output", json!({ "render": render, "alpha": "premultiplied" }));
    assert!(message.contains("no alpha"), "the error says why: {message}");
}

/// A render of something that is **not an item** is refused.
#[test]
fn a_render_of_something_that_is_not_an_item_is_refused() {
    let mut session = session();
    let (bin, _item) = item(&mut session, "the item");
    let message =
        error(&mut session, "film.render.queue", json!({ "item": bin, "width": 1920, "height": 1080 }));
    assert!(message.contains("not an item"), "the error says what it is: {message}");
}

/// A **side** of the composition outside its bound is refused.
#[test]
fn a_side_outside_its_bound_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let message =
        error(&mut session, "film.render.queue", json!({ "item": item, "width": 0, "height": 1080 }));
    assert!(message.contains("side of the composition"), "the error names the side: {message}");
}

/// A render may be **taken out** of the queue.
#[test]
fn a_render_may_be_taken_out_of_the_queue() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    session.execute("film.render.remove", &json!({ "render": render })).expect("the render is out");
    let queue = queue(&mut session);
    assert!(queue.is_empty(), "the queue is empty again");
}

/// The **kind** of a render is the tree's own.
#[test]
fn the_kind_of_a_render_is_the_trees_own() {
    let mut session = session();
    let (_bin, item) = item(&mut session, "the item");
    let render = queued(&mut session, item);
    let node = session.document().node(render).expect("the render is in the document");
    assert_eq!(node.kind, "film.render", "the render is a render");
}
