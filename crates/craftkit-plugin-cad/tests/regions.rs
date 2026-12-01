//! The **regions** of a drawing, and the **boolean** that combines them.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_cad::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the cad battery.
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

/// A **block** to put things in.
fn a_block(session: &mut Session) -> u64 {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    outcome.data["id"].as_u64().expect("the block has an id")
}

/// A **region** in a block: a square of a side, at a corner.
fn a_square(session: &mut Session, block: u64, name: &str, at: (f64, f64), side: f64) -> u64 {
    let points: Vec<Json> = vec![
        json!({ "x": at.0, "y": at.1 }),
        json!({ "x": at.0 + side, "y": at.1 }),
        json!({ "x": at.0 + side, "y": at.1 + side }),
        json!({ "x": at.0, "y": at.1 + side }),
    ];
    let outcome = session
        .execute("cad.region.add", &json!({ "block": block, "name": name, "points": points }))
        .expect("the region is added");
    outcome.data["id"].as_u64().expect("the region has an id")
}

/// The **loops** of a region, read from the plan.
fn loops_of(session: &mut Session, region: u64) -> Vec<Vec<(f64, f64)>> {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == region).expect("the region is in the plan");
    item.value["geometry"]["loops"]
        .as_array()
        .expect("the region has loops")
        .iter()
        .map(|one| {
            one.as_array()
                .expect("a loop is a list of points")
                .iter()
                .map(|point| {
                    (
                        point["x"].as_f64().expect("a point has an x"),
                        point["y"].as_f64().expect("a point has a y"),
                    )
                })
                .collect()
        })
        .collect()
}

/// The **area** of a loop, signed: positive when it runs
/// counter-clockwise.
fn area_of(one: &[(f64, f64)]) -> f64 {
    let mut total = 0.0;
    for index in 0..one.len() {
        let here = one[index];
        let next = one[(index + 1) % one.len()];
        total += here.0 * next.1 - next.0 * here.1;
    }
    total / 2.0
}

/// Two squares that **overlap** make a region that is the size of
/// both less the part they share.
#[test]
fn two_overlapping_squares_make_their_union() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let second = a_square(&mut session, block, "the second", (5.0, 5.0), 10.0);
    let outcome = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the union",
                "first": first,
                "second": second,
                "kind": "union",
            }),
        )
        .expect("the regions are combined");
    let union = outcome.data["id"].as_u64().expect("the result has an id");
    let loops = loops_of(&mut session, union);
    assert_eq!(loops.len(), 1, "the union is one loop");
    assert_eq!(area_of(&loops[0]), 175.0, "and it is the area of both less the part they share");
}

/// The **intersection** of two squares is the part they share.
#[test]
fn two_overlapping_squares_make_their_intersection() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let second = a_square(&mut session, block, "the second", (5.0, 5.0), 10.0);
    let outcome = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the meeting",
                "first": first,
                "second": second,
                "kind": "intersect",
            }),
        )
        .expect("the regions are combined");
    let meeting = outcome.data["id"].as_u64().expect("the result has an id");
    let loops = loops_of(&mut session, meeting);
    assert_eq!(loops.len(), 1, "the meeting is one loop");
    assert_eq!(area_of(&loops[0]), 25.0, "and it is the part they share");
}

/// The **difference** is the first without the second, and the hole is
/// a hole.
#[test]
fn a_difference_is_the_first_without_the_second() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let second = a_square(&mut session, block, "the second", (5.0, 5.0), 10.0);
    let outcome = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the rest",
                "first": first,
                "second": second,
                "kind": "difference",
            }),
        )
        .expect("the regions are combined");
    let rest = outcome.data["id"].as_u64().expect("the result has an id");
    let loops = loops_of(&mut session, rest);
    assert_eq!(loops.len(), 1, "the difference is one loop");
    assert_eq!(area_of(&loops[0]), 75.0, "and it is the first without the second");
}

/// A square **inside** another leaves a hole in it.
#[test]
fn a_square_inside_another_leaves_a_hole() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let second = a_square(&mut session, block, "the second", (2.0, 2.0), 2.0);
    let outcome = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the ring",
                "first": first,
                "second": second,
                "kind": "difference",
            }),
        )
        .expect("the regions are combined");
    let ring = outcome.data["id"].as_u64().expect("the result has an id");
    let loops = loops_of(&mut session, ring);
    assert_eq!(loops.len(), 2, "the ring has an outer loop and a hole");
    assert!(area_of(&loops[0]) > 0.0, "the outer loop runs one way round");
    assert!(area_of(&loops[1]) < 0.0, "and the hole runs the other way");
    assert_eq!(area_of(&loops[0]) + area_of(&loops[1]), 96.0, "and the area is what is left of the square");
}

/// Two squares that **do not meet** make a union of two.
#[test]
fn two_squares_that_do_not_meet_make_two() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let second = a_square(&mut session, block, "the second", (50.0, 0.0), 10.0);
    let outcome = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the pair",
                "first": first,
                "second": second,
                "kind": "union",
            }),
        )
        .expect("the regions are combined");
    let pair = outcome.data["id"].as_u64().expect("the result has an id");
    let loops = loops_of(&mut session, pair);
    assert_eq!(loops.len(), 2, "the union is two loops");
    assert_eq!(area_of(&loops[0]) + area_of(&loops[1]), 200.0, "and it is both of them");
}

/// A combination that is **nothing** is refused.
#[test]
fn a_combination_that_is_nothing_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let second = a_square(&mut session, block, "the second", (50.0, 0.0), 10.0);
    let error = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the nothing",
                "first": first,
                "second": second,
                "kind": "intersect",
            }),
        )
        .expect_err("the two squares do not meet");
    assert!(error.to_string().contains("does not work out"), "and the error says why: {error}");
}

/// A kind that is **not a kind** is refused by name.
#[test]
fn a_kind_that_is_not_a_kind_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let second = a_square(&mut session, block, "the second", (5.0, 5.0), 10.0);
    let error = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the what",
                "first": first,
                "second": second,
                "kind": "xor",
            }),
        )
        .expect_err("there is no kind of combination called xor");
    assert!(error.to_string().contains("`xor`"), "and the error says why: {error}");
}

/// A **region of fewer than three points** encloses nothing, and is
/// refused.
#[test]
fn a_region_of_two_points_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute(
            "cad.region.add",
            &json!({
                "block": block,
                "name": "the sliver",
                "points": [{ "x": 0.0, "y": 0.0 }, { "x": 1.0, "y": 1.0 }],
            }),
        )
        .expect_err("two points enclose nothing");
    assert!(error.to_string().contains("enclose nothing"), "and the error says why: {error}");
}

/// A region that is **not there** is refused.
#[test]
fn a_region_that_is_not_there_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let error = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the nothing",
                "first": first,
                "second": 9999,
                "kind": "union",
            }),
        )
        .expect_err("there is no region 9999");
    assert!(error.to_string().contains("there is no region"), "and the error says why: {error}");
}

/// Two squares that **share an edge** meet in a way this tree does
/// not work out, and are refused.
#[test]
fn two_squares_that_share_an_edge_are_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_square(&mut session, block, "the first", (0.0, 0.0), 10.0);
    let second = a_square(&mut session, block, "the second", (10.0, 0.0), 10.0);
    let error = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the pair",
                "first": first,
                "second": second,
                "kind": "union",
            }),
        )
        .expect_err("the two squares share an edge");
    assert!(error.to_string().contains("does not work out"), "and the error says why: {error}");
}

/// A region is a **kind** of its own, and a node of it says so.
#[test]
fn a_region_is_a_kind_of_its_own() {
    let mut session = session();
    let block = a_block(&mut session);
    let region = a_square(&mut session, block, "the square", (0.0, 0.0), 10.0);
    let node = session.document().node(region).expect("the region is there");
    assert_eq!(node.kind, "cad.region", "it is a region");
}
