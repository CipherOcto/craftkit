//! The **parallel** check: whether two lines are parallel, and how far
//! from it they are.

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

/// A **block** in a drawing.
fn a_block(session: &mut Session) -> u64 {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    outcome.data["id"].as_u64().expect("the block has an id")
}

/// A **line** in a block, from one point to another.
fn a_line(session: &mut Session, block: u64, name: &str, from: (f64, f64), to: (f64, f64)) -> u64 {
    let outcome = session
        .execute(
            "cad.entity.line.add",
            &json!({
                "block": block,
                "name": name,
                "from": { "x": from.0, "y": from.1 },
                "to": { "x": to.0, "y": to.1 },
            }),
        )
        .expect("the line is added");
    outcome.data["id"].as_u64().expect("the line has an id")
}

/// The **answer** of the parallel check.
fn check(session: &mut Session, first: u64, second: u64, tolerance: Option<f64>) -> Json {
    let mut params = json!({ "first": first, "second": second });
    if let Some(tolerance) = tolerance {
        params["tolerance"] = json!(tolerance);
    }
    session.execute("cad.measure.parallel", &params).expect("the lines are measured").data
}

/// Two parallel lines are parallel, and the distances are worked out from
/// the first line extended.
#[test]
fn two_parallel_lines_are_parallel_and_their_distances_are_measured() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_line(&mut session, block, "the first", (0.0, 0.0), (10.0, 0.0));
    let second = a_line(&mut session, block, "the second", (0.0, 5.0), (10.0, 5.0));
    let answer = check(&mut session, first, second, None);
    assert_eq!(answer["parallel"], json!(true), "they are parallel");
    assert_eq!(answer["exact"], json!(true), "and exactly so");
    assert_eq!(answer["angle"], json!(0.0), "at no angle");
    assert_eq!(answer["offset"], json!(0.0), "with no offset");
    assert_eq!(answer["length"], json!(10.0), "the second line is ten long");
    assert_eq!(answer["distanceStart"], json!(5.0), "and five from the first at its start");
    assert_eq!(answer["distanceEnd"], json!(5.0), "and five at its end");
    let tolerance = answer["tolerance"].as_f64().expect("a tolerance");
    assert!(tolerance > 0.0 && tolerance.is_finite(), "the default tolerance is positive: {tolerance}");
}

/// A tilted line is not parallel, and the offset and the angle grow
/// with the turn; a tolerance the caller gives may accept it.
#[test]
fn a_tilted_line_is_not_parallel_and_a_tolerance_may_accept_it() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_line(&mut session, block, "the first", (0.0, 0.0), (10_000.0, 0.0));
    let second = a_line(&mut session, block, "the second", (0.0, 500.0), (10_000.0, 500.001));
    let answer = check(&mut session, first, second, None);
    assert_eq!(answer["parallel"], json!(false), "a milli-unit turn is not parallel");
    assert_eq!(answer["exact"], json!(false), "and not exact");
    let offset = answer["offset"].as_f64().expect("an offset");
    assert!((offset - 0.001).abs() < 1e-9, "the offset is a thousandth: {offset}");
    let angle = answer["angle"].as_f64().expect("an angle");
    assert!(angle > 0.0, "the angle is not nothing: {angle}");
    let start = answer["distanceStart"].as_f64().expect("a distance");
    let end = answer["distanceEnd"].as_f64().expect("a distance");
    assert!((start - 500.0).abs() < 1e-9, "the start is five hundred away: {start}");
    assert!(end > start, "and the end is farther: {end}");
    let accepted = check(&mut session, first, second, Some(0.01));
    assert_eq!(accepted["parallel"], json!(true), "a tolerance of a hundredth accepts the turn");
    assert_eq!(accepted["tolerance"], json!(0.01), "and says so");
}

/// The direction of a line does not matter: the second line may run the
/// other way.
#[test]
fn the_direction_of_a_line_does_not_matter() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_line(&mut session, block, "the first", (0.0, 0.0), (10.0, 0.0));
    let forward = a_line(&mut session, block, "the forward", (0.0, 5.0), (10.0, 5.0));
    let backward = a_line(&mut session, block, "the backward", (10.0, 5.0), (0.0, 5.0));
    let flipped = check(&mut session, first, backward, None);
    let straight = check(&mut session, first, forward, None);
    assert_eq!(flipped["parallel"], json!(true), "the backward line is parallel too");
    assert_eq!(flipped["exact"], json!(true), "and exactly so");
    assert_eq!(flipped["angle"], json!(0.0), "at no angle");
    assert_eq!(flipped["distanceStart"], straight["distanceStart"], "and the same distances");
    assert_eq!(flipped["distanceEnd"], straight["distanceEnd"], "at both ends");
}

/// Proportional directions are exactly parallel: a unit vector would
/// round them apart.
#[test]
fn proportional_directions_are_exactly_parallel() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_line(&mut session, block, "the first", (0.0, 0.0), (2.0, 5.0));
    let second = a_line(&mut session, block, "the second", (0.0, 1.0), (6.0, 16.0));
    let answer = check(&mut session, first, second, Some(0.0));
    assert_eq!(answer["parallel"], json!(true), "2:5 and 6:15 are the same direction");
    assert_eq!(answer["offset"], json!(0.0), "with no offset");
    assert_eq!(answer["angle"], json!(0.0), "and no angle");
}

/// Tiny and huge lines are measured without underflow or overflow, and a
/// pair that cannot be measured is refused.
#[test]
fn tiny_and_huge_lines_are_measured_without_underflow_or_overflow() {
    let mut session = session();
    let block = a_block(&mut session);
    // Perpendicular lines 1e-200 long: the raw cross product would
    // underflow to nothing.
    let tiny = a_line(&mut session, block, "the tiny", (0.0, 0.0), (1e-200, 0.0));
    let other = a_line(&mut session, block, "the other", (0.0, 0.0), (0.0, 1e-200));
    let answer = check(&mut session, tiny, other, Some(0.0));
    assert_eq!(answer["parallel"], json!(false), "perpendicular lines are not parallel");
    let angle = answer["angle"].as_f64().expect("an angle");
    assert!((angle - 90.0).abs() < 1e-9, "the angle is a right one: {angle}");
    // Collinear diagonals near 1e155: the raw cross product would overflow.
    let diagonal = a_line(&mut session, block, "the diagonal", (0.0, 0.0), (1e155, 1e155));
    let along = a_line(&mut session, block, "the along", (1e155, 1e155), (2e155, 2e155));
    let answer = check(&mut session, diagonal, along, None);
    assert_eq!(answer["parallel"], json!(true), "the diagonals are parallel");
    let offset = answer["offset"].as_f64().expect("an offset");
    assert!(offset.is_finite(), "and the offset is finite: {offset}");
    // A length ratio whose default tolerance would be infinite: refused
    // without a tolerance, measured with one.
    let short = a_line(&mut session, block, "the short", (0.0, 0.0), (1e-200, 0.0));
    let tall = a_line(&mut session, block, "the tall", (0.0, 0.0), (0.0, 1e200));
    let refused = session
        .execute("cad.measure.parallel", &json!({ "first": short, "second": tall }))
        .expect_err("a default tolerance past a number's range is refused");
    assert!(refused.to_string().contains("too large to measure"), "and the error says why: {refused}");
    let answer = check(&mut session, short, tall, Some(1.0));
    assert_eq!(answer["parallel"], json!(false), "with a tolerance it is measured and not parallel");
    // Ends whose gap is past a number's range: refused.
    let far = a_line(&mut session, block, "the far", (-1.7e308, 0.0), (1.6e308, 0.0));
    let farther = a_line(&mut session, block, "the farther", (1.6e308, 1.0), (1.7e308, 1.0));
    let error = session
        .execute("cad.measure.parallel", &json!({ "first": far, "second": farther }))
        .expect_err("lines whose gap overflows are refused");
    assert!(error.to_string().contains("too large to measure"), "and the error says why: {error}");
}

/// A line without length, a thing that is not a line and a refused
/// tolerance are refused by name.
#[test]
fn what_cannot_be_checked_is_refused_by_name() {
    let mut session = session();
    let block = a_block(&mut session);
    let first = a_line(&mut session, block, "the first", (0.0, 0.0), (10.0, 0.0));
    let nothing = a_line(&mut session, block, "the nothing", (1.0, 1.0), (1.0, 1.0));
    let error = session
        .execute("cad.measure.parallel", &json!({ "first": first, "second": nothing }))
        .expect_err("a line of no length is refused");
    assert!(error.to_string().contains("no length"), "and the error says why: {error}");
    let outcome = session
        .execute(
            "cad.entity.circle.add",
            &json!({
                "block": block,
                "name": "the circle",
                "center": { "x": 0.0, "y": 0.0 },
                "radius": 5.0,
            }),
        )
        .expect("the circle is added");
    let circle = outcome.data["id"].as_u64().expect("the circle has an id");
    let error = session
        .execute("cad.measure.parallel", &json!({ "first": first, "second": circle }))
        .expect_err("a circle is not a line");
    assert!(error.to_string().contains("not a line"), "and the error says why: {error}");
    let error = session
        .execute("cad.measure.parallel", &json!({ "first": first, "second": first, "tolerance": -1.0 }))
        .expect_err("a negative tolerance is refused");
    assert!(error.to_string().contains("tolerance"), "and the error says why: {error}");
    let error = session
        .execute("cad.measure.parallel", &json!({ "first": first, "second": 999_999u64 }))
        .expect_err("a missing entity is refused");
    assert!(error.to_string().contains("there is no entity"), "and the error says why: {error}");
}
