//! The **mass properties** of a region: area, perimeter, bounds,
//! centroid, moments and principal axes.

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

/// A **region** in a block, from its points.
fn a_region(session: &mut Session, block: u64, name: &str, points: &[(f64, f64)]) -> u64 {
    let points: Vec<Json> = points.iter().map(|point| json!({ "x": point.0, "y": point.1 })).collect();
    let outcome = session
        .execute("cad.region.add", &json!({ "block": block, "name": name, "points": points }))
        .expect("the region is added");
    outcome.data["id"].as_u64().expect("the region has an id")
}

/// The **answer** of the mass properties.
fn massprop(session: &mut Session, region: u64) -> Json {
    session
        .execute("cad.measure.massprop", &json!({ "region": region }))
        .expect("the mass properties are measured")
        .data
}

/// A **rectangle** has the area, the centroid and the moments its shape
/// says.
#[test]
fn a_rectangle_has_its_area_centroid_and_moments() {
    let mut session = session();
    let block = a_block(&mut session);
    let rectangle =
        a_region(&mut session, block, "the rectangle", &[(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (0.0, 4.0)]);
    let answer = massprop(&mut session, rectangle);
    assert_eq!(answer["entity"], json!(rectangle), "the answer names the region");
    assert_eq!(answer["area"], json!(40.0), "the area is ten times four");
    assert_eq!(answer["perimeter"], json!(28.0), "and the perimeter is twice ten and four");
    assert_eq!(answer["boundingBox"], json!([[0.0, 0.0], [10.0, 4.0]]), "the bounding box is its corners");
    assert_eq!(answer["centroid"], json!([5.0, 2.0]), "the centroid is its centre");
    let ixx = answer["momentsOfInertia"][0].as_f64().expect("a moment");
    let iyy = answer["momentsOfInertia"][1].as_f64().expect("a moment");
    assert!((ixx - 640.0 / 3.0).abs() < 1e-9, "the moment about the x axis: {ixx}");
    assert!((iyy - 4000.0 / 3.0).abs() < 1e-9, "and about the y axis: {iyy}");
    assert_eq!(answer["productOfInertia"], json!(400.0), "the product of inertia");
    let gyr_x = answer["radiiOfGyration"][0].as_f64().expect("a radius");
    let gyr_y = answer["radiiOfGyration"][1].as_f64().expect("a radius");
    assert!((gyr_x - (ixx / 40.0).sqrt()).abs() < 1e-9, "the radius of gyration in x: {gyr_x}");
    assert!((gyr_y - (iyy / 40.0).sqrt()).abs() < 1e-9, "and in y: {gyr_y}");
    let first = answer["principalMoments"][0].as_f64().expect("a principal moment");
    let second = answer["principalMoments"][1].as_f64().expect("a principal moment");
    assert!((first - 160.0 / 3.0).abs() < 1e-9, "the smaller principal moment: {first}");
    assert!((second - 1000.0 / 3.0).abs() < 1e-9, "and the larger: {second}");
    let along = answer["principalDirections"][0].as_array().expect("a direction");
    let across = answer["principalDirections"][1].as_array().expect("a direction");
    let length = |v: &[Json]| {
        let x = v[0].as_f64().expect("a number");
        let y = v[1].as_f64().expect("a number");
        x * x + y * y
    };
    assert!((length(along) - 1.0).abs() < 1e-9, "the first direction is a unit vector");
    assert!((length(across) - 1.0).abs() < 1e-9, "and the second too");
    let dot = along[0].as_f64().expect("a number") * across[0].as_f64().expect("a number")
        + along[1].as_f64().expect("a number") * across[1].as_f64().expect("a number");
    assert!(dot.abs() < 1e-9, "and they are perpendicular: {dot}");
}

/// A region at survey coordinates keeps its centroid and its centroidal
/// moments: the sums are taken about a corner of its bounding box.
#[test]
fn a_region_at_survey_coordinates_keeps_its_centroid_moments() {
    let mut session = session();
    let block = a_block(&mut session);
    let (x, y) = (1_000_000.0, 2_000_000.0);
    let square = a_region(
        &mut session,
        block,
        "the survey square",
        &[(x - 2.0, y - 2.0), (x + 2.0, y - 2.0), (x + 2.0, y + 2.0), (x - 2.0, y + 2.0)],
    );
    let answer = massprop(&mut session, square);
    assert!((answer["area"].as_f64().expect("an area") - 16.0).abs() < 1e-6, "the area is sixteen");
    let centroid = answer["centroid"].as_array().expect("a centroid");
    assert!((centroid[0].as_f64().expect("a number") - x).abs() < 1e-6, "the centroid is at x");
    assert!((centroid[1].as_f64().expect("a number") - y).abs() < 1e-6, "and at y");
    // A square of side four has the same centroidal moment about both
    // axes: a fourth power over twelve.
    let expected = 4.0_f64.powi(4) / 12.0;
    for index in 0..2 {
        let principal = answer["principalMoments"][index].as_f64().expect("a principal moment");
        assert!(
            (principal - expected).abs() < 1e-6,
            "the centroidal moment is {expected}, and it says {principal}"
        );
    }
}

/// A **hole** takes away area, perimeter and moments.
#[test]
fn a_hole_takes_away_area_and_moments() {
    let mut session = session();
    let block = a_block(&mut session);
    let outer =
        a_region(&mut session, block, "the outer", &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
    let hole = a_region(&mut session, block, "the hole", &[(4.0, 4.0), (6.0, 4.0), (6.0, 6.0), (4.0, 6.0)]);
    let outcome = session
        .execute(
            "cad.region.boolean",
            &json!({
                "block": block,
                "name": "the ring",
                "first": outer,
                "second": hole,
                "kind": "difference",
            }),
        )
        .expect("the ring is made");
    let ring = outcome.data["id"].as_u64().expect("the ring has an id");
    let answer = massprop(&mut session, ring);
    assert_eq!(answer["area"], json!(96.0), "the hole's two-by-two is taken away");
    assert_eq!(answer["perimeter"], json!(48.0), "and the hole's edge is part of the boundary");
    assert_eq!(answer["centroid"], json!([5.0, 5.0]), "the ring is centred where it was");
    assert_eq!(answer["boundingBox"], json!([[0.0, 0.0], [10.0, 10.0]]), "and its bounds are the outer ones");
    // The outer square's centroidal moment less the hole's.
    let expected = 10.0_f64.powi(4) / 12.0 - 2.0_f64.powi(4) / 12.0;
    for index in 0..2 {
        let principal = answer["principalMoments"][index].as_f64().expect("a principal moment");
        assert!(
            (principal - expected).abs() < 1e-9,
            "the centroidal moment is {expected}, and it says {principal}"
        );
    }
}

/// What is not a region, is not there or encloses no area is refused by
/// name.
#[test]
fn what_has_no_mass_properties_is_refused_by_name() {
    let mut session = session();
    let block = a_block(&mut session);
    let outcome = session
        .execute(
            "cad.entity.line.add",
            &json!({
                "block": block,
                "name": "the line",
                "from": { "x": 0.0, "y": 0.0 },
                "to": { "x": 10.0, "y": 0.0 },
            }),
        )
        .expect("the line is added");
    let line = outcome.data["id"].as_u64().expect("the line has an id");
    let error = session
        .execute("cad.measure.massprop", &json!({ "region": line }))
        .expect_err("a line is not a region");
    assert!(error.to_string().contains("not a region"), "and the error says why: {error}");
    let error = session
        .execute("cad.measure.massprop", &json!({ "region": 999_999u64 }))
        .expect_err("a missing region is refused");
    assert!(error.to_string().contains("there is no region"), "and the error says why: {error}");
    let flat = a_region(&mut session, block, "the flat", &[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]);
    let error = session
        .execute("cad.measure.massprop", &json!({ "region": flat }))
        .expect_err("a region of no area has no properties");
    assert!(error.to_string().contains("no area"), "and the error says why: {error}");
}
