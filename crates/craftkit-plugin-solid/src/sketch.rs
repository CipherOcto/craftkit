//! The **sketch**: a profile of points and the constraints that hold them.
//!
//! A sketch is a node under a solid document, holding a list of **points** and
//! a list of **constraints**. Solving the sketch moves the points until every
//! constraint holds — or refuses the sketch and leaves the geometry where it
//! was.
//!
//! # The rules
//!
//! - a **point** has a name, an `x` and a `y`; its name is unique in the
//!   sketch and its place is a finite number;
//! - a **constraint** is a kind from the closed table `fix`, `coincident`,
//!   `horizontal`, `vertical`, `distance`, `distance_x` and `distance_y`;
//! - `fix` holds a point where it stands, `coincident` puts two points in one
//!   place, `horizontal` and `vertical` put two points in a row or a column,
//!   and `distance`, `distance_x` and `distance_y` are driving dimensions
//!   whose value is a finite length above zero;
//! - a constraint that names a point the sketch does not hold, or puts a
//!   constraint between one point and itself, is refused **by name**;
//! - a sketch may have at most sixty-four points and two hundred and fifty-six
//!   constraints; a longer list is refused by name;
//! - **solving** drives every constraint's residual to zero together: a
//!   sketch whose constraints cannot all hold is **refused**, and the solver
//!   does not move the geometry to satisfy some of them and drop the rest;
//! - the solved points are written back into the sketch, and the sketch's own
//!   facts say whether its constraints hold as they stand.

use std::f64::consts::SQRT_2;

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Session, Text};

/// The kind of a **sketch**: a node under a solid document.
pub const SKETCH_KIND: &str = "solid.sketch";

/// The **kinds** a constraint may have: the tree's own closed table.
pub const CONSTRAINT_KINDS: [&str; 7] =
    ["fix", "coincident", "horizontal", "vertical", "distance", "distance_x", "distance_y"];

/// The most **points** one sketch may hold.
///
/// The bound is this battery's: a sketch of a million points is a document
/// nobody can open, and a caller that wants one is refused by name.
const MAX_POINTS: usize = 64;

/// The most **constraints** one sketch may hold.
const MAX_CONSTRAINTS: usize = 256;

/// The most solving steps one call may take.
const MAX_STEPS: usize = 100;

/// The residual a constraint has to reach to count as holding.
const TOLERANCE: f64 = 1e-9;

/// The largest residual a solved sketch may keep and still be accepted.
const ACCEPTED: f64 = 1e-7;

/// A **point** of a sketch: its name and its place.
#[derive(Clone)]
struct Point {
    name: String,
    x: f64,
    y: f64,
}

/// A **constraint**, with its points resolved to their indices.
#[derive(Clone)]
enum Constraint {
    /// Hold a point where it stood when the sketch was last solved.
    Fix { point: usize, x: f64, y: f64 },
    /// Put two points in one place.
    Coincident { a: usize, b: usize },
    /// Put two points in a row: the same `y`.
    Horizontal { a: usize, b: usize },
    /// Put two points in a column: the same `x`.
    Vertical { a: usize, b: usize },
    /// Hold the distance between two points at a length.
    Distance { a: usize, b: usize, value: f64 },
    /// Hold the distance along `x` between two points at a length.
    DistanceX { a: usize, b: usize, value: f64 },
    /// Hold the distance along `y` between two points at a length.
    DistanceY { a: usize, b: usize, value: f64 },
}

/// One **point's** place, from its JSON form.
///
/// A point is an object with a `name`, an `x` and a `y`; an unknown value, a
/// missing value, a value that is not a number and a name already used are
/// refused by name.
fn checked_point(value: &Json, seen: &[String]) -> Result<Point, String> {
    let Some(map) = value.as_object() else {
        return Err("a point is not an object".to_string());
    };
    for key in map.keys() {
        if !["name", "x", "y"].contains(&key.as_str()) {
            return Err(format!("`{key}` is not one of the values of a point: they are name, x, y"));
        }
    }
    let Some(name) = map.get("name").and_then(|name| name.as_str()) else {
        return Err("a point has a name".to_string());
    };
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("a point has a name".to_string());
    }
    if seen.iter().any(|held| held == &name) {
        return Err(format!("the sketch already has a point named `{name}`"));
    }
    let mut place = [0.0; 2];
    for (axis, key) in ["x", "y"].iter().enumerate() {
        let Some(value) = map.get(*key) else {
            return Err(format!("a point needs `{key}`"));
        };
        let Some(number) = value.as_f64() else {
            return Err(format!("`{key}` is not a number"));
        };
        if !number.is_finite() {
            return Err(format!(
                "`{key}` is not a place: a place is a finite number, and this one is {number}"
            ));
        }
        place[axis] = number;
    }
    Ok(Point { name, x: place[0], y: place[1] })
}

/// The **points** of a sketch, checked in their JSON form.
fn checked_points(value: &Json) -> Result<Vec<Point>, String> {
    let Some(items) = value.as_array() else {
        return Err("the points of a sketch are a list".to_string());
    };
    if items.len() > MAX_POINTS {
        return Err(format!("a sketch may have at most {MAX_POINTS} points"));
    }
    let mut points: Vec<Point> = Vec::with_capacity(items.len());
    for item in items {
        let seen: Vec<String> = points.iter().map(|point| point.name.clone()).collect();
        let point = checked_point(item, &seen)?;
        points.push(point);
    }
    Ok(points)
}

/// The **index** of a point, by name.
fn index_of(points: &[Point], name: &str) -> Result<usize, String> {
    points
        .iter()
        .position(|point| point.name == name)
        .ok_or_else(|| format!("there is no point named `{name}` in the sketch"))
}

/// The **name** of a point field of a constraint.
fn point_field(map: &Map<String, Json>, key: &str, kind: &str) -> Result<String, String> {
    let Some(value) = map.get(key) else {
        return Err(format!("a {kind} needs `{key}`"));
    };
    let Some(name) = value.as_str() else {
        return Err(format!("`{key}` is not a point name"));
    };
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(format!("`{key}` is not a point name"));
    }
    Ok(name)
}

/// The **two points** a constraint is between, resolved to their indices.
fn two_points(map: &Map<String, Json>, points: &[Point], kind: &str) -> Result<(usize, usize), String> {
    let a = point_field(map, "a", kind)?;
    let b = point_field(map, "b", kind)?;
    let a_index = index_of(points, &a)?;
    let b_index = index_of(points, &b)?;
    if a_index == b_index {
        return Err(format!("a {kind} is between two points, and these are one"));
    }
    Ok((a_index, b_index))
}

/// The **length** of a driving dimension.
fn length_field(map: &Map<String, Json>) -> Result<f64, String> {
    let Some(value) = map.get("value") else {
        return Err("a dimension needs `value`".to_string());
    };
    let Some(number) = value.as_f64() else {
        return Err("`value` is not a number".to_string());
    };
    if !number.is_finite() || number <= 0.0 {
        return Err(format!(
            "`value` is not a length: a length is a finite number above zero, and this one is {number}"
        ));
    }
    Ok(number)
}

/// One **constraint**, checked against its kind and the sketch's points.
fn checked_constraint(value: &Json, points: &[Point]) -> Result<Constraint, String> {
    let Some(map) = value.as_object() else {
        return Err("a constraint is not an object".to_string());
    };
    let Some(kind_text) = map.get("kind").and_then(|kind| kind.as_str()) else {
        return Err("a constraint has a kind".to_string());
    };
    let kind = kind_text.trim().to_ascii_lowercase();
    let some_kind = CONSTRAINT_KINDS.iter().find(|known| **known == kind).copied().ok_or_else(|| {
        format!(
            "`{}` is not a kind of constraint: it is one of {}",
            kind_text.trim(),
            CONSTRAINT_KINDS.join(", ")
        )
    })?;
    let allowed: &[&str] = match some_kind {
        "fix" => &["kind", "point"],
        "coincident" | "horizontal" | "vertical" => &["kind", "a", "b"],
        _ => &["kind", "a", "b", "value"],
    };
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!(
                "`{key}` is not one of the values of a {some_kind}: they are {}",
                allowed.join(", ")
            ));
        }
    }
    match some_kind {
        "fix" => {
            let name = point_field(map, "point", some_kind)?;
            let index = index_of(points, &name)?;
            let point = &points[index];
            Ok(Constraint::Fix { point: index, x: point.x, y: point.y })
        }
        "coincident" => {
            let (a, b) = two_points(map, points, some_kind)?;
            Ok(Constraint::Coincident { a, b })
        }
        "horizontal" => {
            let (a, b) = two_points(map, points, some_kind)?;
            Ok(Constraint::Horizontal { a, b })
        }
        "vertical" => {
            let (a, b) = two_points(map, points, some_kind)?;
            Ok(Constraint::Vertical { a, b })
        }
        "distance" => {
            let (a, b) = two_points(map, points, some_kind)?;
            Ok(Constraint::Distance { a, b, value: length_field(map)? })
        }
        "distance_x" => {
            let (a, b) = two_points(map, points, some_kind)?;
            Ok(Constraint::DistanceX { a, b, value: length_field(map)? })
        }
        _ => {
            let (a, b) = two_points(map, points, some_kind)?;
            Ok(Constraint::DistanceY { a, b, value: length_field(map)? })
        }
    }
}

/// The **constraints** of a sketch, checked in their JSON form.
fn checked_constraints(value: &Json, points: &[Point]) -> Result<Vec<Constraint>, String> {
    let Some(items) = value.as_array() else {
        return Err("the constraints of a sketch are a list".to_string());
    };
    if items.len() > MAX_CONSTRAINTS {
        return Err(format!("a sketch may have at most {MAX_CONSTRAINTS} constraints"));
    }
    let mut constraints = Vec::with_capacity(items.len());
    for item in items {
        constraints.push(checked_constraint(item, points)?);
    }
    Ok(constraints)
}

/// A sketch's **points and constraints**, from the node's data.
fn sketch_of(node: &Node) -> Result<(Vec<Point>, Vec<Constraint>), String> {
    let Some(points) = node.data.get("points") else {
        return Err("the sketch has no points".to_string());
    };
    let points = checked_points(points)?;
    let Some(constraints) = node.data.get("constraints") else {
        return Err("the sketch has no constraints".to_string());
    };
    let constraints = checked_constraints(constraints, &points)?;
    Ok((points, constraints))
}

/// One **residual** and what it depends on.
///
/// The terms are the derivative of the residual with respect to the variables:
/// variable `2 * i` is the `x` of point `i`, and `2 * i + 1` its `y`.
struct Row {
    residual: f64,
    terms: Vec<(usize, f64)>,
}

/// The **residuals** of the constraints at a place, with their derivatives.
fn rows_at(constraints: &[Constraint], places: &[f64]) -> Vec<Row> {
    let mut rows = Vec::new();
    let at = |point: usize, axis: usize| -> f64 { places.get(2 * point + axis).copied().unwrap_or(0.0) };
    for constraint in constraints {
        match *constraint {
            Constraint::Fix { point, x, y } => {
                rows.push(Row { residual: at(point, 0) - x, terms: vec![(2 * point, 1.0)] });
                rows.push(Row { residual: at(point, 1) - y, terms: vec![(2 * point + 1, 1.0)] });
            }
            Constraint::Coincident { a, b } => {
                rows.push(Row { residual: at(a, 0) - at(b, 0), terms: vec![(2 * a, 1.0), (2 * b, -1.0)] });
                rows.push(Row {
                    residual: at(a, 1) - at(b, 1),
                    terms: vec![(2 * a + 1, 1.0), (2 * b + 1, -1.0)],
                });
            }
            Constraint::Horizontal { a, b } => {
                rows.push(Row {
                    residual: at(a, 1) - at(b, 1),
                    terms: vec![(2 * a + 1, 1.0), (2 * b + 1, -1.0)],
                });
            }
            Constraint::Vertical { a, b } => {
                rows.push(Row { residual: at(a, 0) - at(b, 0), terms: vec![(2 * a, 1.0), (2 * b, -1.0)] });
            }
            Constraint::Distance { a, b, value } => {
                let dx = at(a, 0) - at(b, 0);
                let dy = at(a, 1) - at(b, 1);
                let distance = dx.hypot(dy);
                // A pair that starts in one place is pushed apart on a fixed
                // diagonal rather than left on a flat spot of the residual.
                let (ux, uy) = if distance > 1e-12 {
                    (dx / distance, dy / distance)
                } else {
                    (SQRT_2 / 2.0, SQRT_2 / 2.0)
                };
                rows.push(Row {
                    residual: distance - value,
                    terms: vec![(2 * a, ux), (2 * a + 1, uy), (2 * b, -ux), (2 * b + 1, -uy)],
                });
            }
            Constraint::DistanceX { a, b, value } => {
                let dx = at(a, 0) - at(b, 0);
                let sign = if dx < 0.0 { -1.0 } else { 1.0 };
                rows.push(Row { residual: dx.abs() - value, terms: vec![(2 * a, sign), (2 * b, -sign)] });
            }
            Constraint::DistanceY { a, b, value } => {
                let dy = at(a, 1) - at(b, 1);
                let sign = if dy < 0.0 { -1.0 } else { 1.0 };
                rows.push(Row {
                    residual: dy.abs() - value,
                    terms: vec![(2 * a + 1, sign), (2 * b + 1, -sign)],
                });
            }
        }
    }
    rows
}

/// The **largest** residual in a set of rows.
fn largest(rows: &[Row]) -> f64 {
    rows.iter().map(|row| row.residual.abs()).fold(0.0, f64::max)
}

/// The **cost** of a place: half the sum of the squared residuals.
fn cost_of(rows: &[Row]) -> f64 {
    rows.iter().map(|row| row.residual * row.residual).sum::<f64>() / 2.0
}

/// A **solved linear system**, or `None` when the matrix has no answer.
fn linear_solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let mut pivot = col;
        for row in (col + 1)..n {
            if a[row].get(col).copied().unwrap_or(0.0).abs() > a[pivot].get(col).copied().unwrap_or(0.0).abs()
            {
                pivot = row;
            }
        }
        let leading = a[pivot].get(col).copied().unwrap_or(0.0);
        if !leading.is_finite() || leading.abs() < 1e-14 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let lead = a[col][col];
        for row in (col + 1)..n {
            let factor = a[row][col] / lead;
            if factor == 0.0 {
                continue;
            }
            let (before, rest) = a.split_at_mut(row);
            let lead_row = &before[col];
            if let Some(target) = rest.first_mut() {
                for (k, cell) in target.iter_mut().enumerate().skip(col) {
                    *cell -= factor * lead_row.get(k).copied().unwrap_or(0.0);
                }
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut sum = b.get(i).copied().unwrap_or(0.0);
        for (k, value) in x.iter().enumerate().skip(i + 1) {
            sum -= a.get(i).and_then(|row| row.get(k)).copied().unwrap_or(0.0) * value;
        }
        let diagonal = a.get(i).and_then(|row| row.get(i)).copied().unwrap_or(0.0);
        if !diagonal.is_finite() || diagonal.abs() < 1e-14 {
            return None;
        }
        let value = sum / diagonal;
        if !value.is_finite() {
            return None;
        }
        x[i] = value;
    }
    Some(x)
}

/// One **solving step**: the damped normal equations at a place.
///
/// Returns the step to take, or `None` when the normal equations have no
/// answer.
fn step_at(rows: &[Row], places: &[f64], damping: f64) -> Option<Vec<f64>> {
    let n = places.len();
    let mut a = vec![vec![0.0; n]; n];
    let mut g = vec![0.0; n];
    for row in rows {
        for (i, di) in &row.terms {
            if *i >= n {
                continue;
            }
            g[*i] += di * row.residual;
            for (j, dj) in &row.terms {
                if *j >= n {
                    continue;
                }
                a[*i][*j] += di * dj;
            }
        }
    }
    for (i, row) in a.iter_mut().enumerate() {
        row[i] += damping;
    }
    let rhs: Vec<f64> = g.iter().map(|value| -value).collect();
    linear_solve(a, rhs)
}

/// The **answer** of a solve: the places, the steps taken and the largest
/// residual left.
struct Solved {
    places: Vec<f64>,
    steps: usize,
    residual: f64,
}

/// Solve a sketch's constraints together, or refuse the sketch.
///
/// The solve starts from the places it was given and takes damped steps until
/// every residual is below the tolerance. A sketch whose residuals cannot all
/// reach zero is refused whole: the places it returns are only the ones that
/// satisfy every constraint.
fn solve(constraints: &[Constraint], start: &[f64]) -> Result<Solved, String> {
    let mut places = start.to_vec();
    let mut damping = 1e-3;
    let mut steps = 0usize;
    for _ in 0..MAX_STEPS {
        let rows = rows_at(constraints, &places);
        let largest_now = largest(&rows);
        if largest_now <= TOLERANCE {
            return Ok(Solved { places, steps, residual: largest_now });
        }
        let cost = cost_of(&rows);
        let mut accepted = false;
        for _ in 0..16 {
            let Some(step) = step_at(&rows, &places, damping) else {
                damping *= 10.0;
                continue;
            };
            let next: Vec<f64> = places.iter().zip(step.iter()).map(|(place, delta)| place + delta).collect();
            if next.iter().any(|place| !place.is_finite()) {
                damping *= 10.0;
                continue;
            }
            let next_cost = cost_of(&rows_at(constraints, &next));
            if next_cost < cost {
                places = next;
                damping = (damping / 3.0).max(1e-12);
                accepted = true;
                break;
            }
            damping = (damping * 5.0).min(1e12);
        }
        steps += 1;
        if !accepted {
            break;
        }
    }
    let residual = largest(&rows_at(constraints, &places));
    if residual <= ACCEPTED {
        Ok(Solved { places, steps, residual })
    } else {
        Err(format!("the constraints cannot all hold: the largest residual is {residual}"))
    }
}

/// The **facts** of a sketch: its points, its constraint count, and whether
/// the constraints hold as the geometry stands.
fn sketch_facts(node: &Node) -> Json {
    match sketch_of(node) {
        Ok((points, constraints)) => {
            let places: Vec<f64> = points.iter().flat_map(|point| [point.x, point.y]).collect();
            let residual = largest(&rows_at(&constraints, &places));
            json!({
                "points": points.iter().map(|point| json!({
                    "name": point.name,
                    "x": point.x,
                    "y": point.y,
                })).collect::<Vec<_>>(),
                "constraints": constraints.len(),
                "holds": residual <= ACCEPTED,
                "residual": residual,
            })
        }
        Err(error) => json!({
            "points": Json::Null,
            "constraints": Json::Null,
            "holds": false,
            "error": error,
        }),
    }
}

/// The **sketches** of a document, as the document's facts report them.
pub(super) fn sketches_of(document: &Node) -> Json {
    let sketches: Vec<Json> = document
        .children
        .iter()
        .filter(|child| child.kind == SKETCH_KIND)
        .map(|child| {
            let points = child
                .data
                .get("points")
                .and_then(|points| points.as_array())
                .map_or(0, |points| points.len());
            let constraints = child
                .data
                .get("constraints")
                .and_then(|constraints| constraints.as_array())
                .map_or(0, |constraints| constraints.len());
            json!({
                "id": child.id,
                "name": child.name,
                "points": points,
                "constraints": constraints,
            })
        })
        .collect();
    json!(sketches)
}

/// The **sketch** a command is about: a node that is a sketch.
fn sketch_node(session: &Session, command: &str, sketch: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(sketch) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no sketch `{sketch}`"),
        });
    };
    if node.kind != SKETCH_KIND {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{sketch}` is a `{}` and not a sketch", node.kind),
        });
    }
    Ok(node.clone())
}

/// A **sketch** of a solid document: its points and the constraints on them.
#[derive(NodeKind)]
#[node_kind(kind = "solid.sketch", label = "Sketch", layer = "solid", evaluates)]
pub struct SolidSketchKind;

impl SolidSketchKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a sketch **means**: its points, its constraints, and whether the
    /// constraints hold as the geometry stands. Holding is **derived** from
    /// the geometry every time it is read.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(sketch_facts(node))
    }
}

commands! {
    /// Put a **sketch** in a solid document: a profile of points and the
    /// constraints that hold them.
    solid.sketch.add {
        area: "solid",
        layer: "solid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The document the sketch goes in.
            document: NodeRef,
            /// What to call it.
            name: Text,
            /// The points, as a list of `{ name, x, y }` objects.
            points: Json,
            /// The constraints, as a list of `{ kind, ... }` objects.
            constraints: Json,
        },
        run: {
            let id = "solid.sketch.add".to_string();
            let document = self.document.0;
            let held = crate::body::document_of(session, &id, document)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a sketch has a name".to_string() });
            }
            if held.children.iter().any(|child| child.kind == SKETCH_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a sketch named `{name}`"),
                });
            }
            let points = checked_points(&self.points).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            let constraints =
                checked_constraints(&self.constraints, &points).map_err(|message| EngineError::Failed {
                    id: id.clone(),
                    message,
                })?;
            let points_json: Vec<Json> = points
                .iter()
                .map(|point| json!({ "name": point.name, "x": point.x, "y": point.y }))
                .collect();
            let node = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                SKETCH_KIND,
                None,
                json!({ "points": points_json, "constraints": self.constraints }),
            );
            Ok(Outcome::changed(format!("added the sketch `{name}`")).with_data(json!({
                "document": document,
                "id": node,
                "name": name,
                "points": points.len(),
                "constraints": constraints.len(),
            })))
        }
    }

    /// **Solve** a sketch's constraints, moving its geometry to satisfy them.
    ///
    /// The solver moves every point until all constraints hold together. A
    /// sketch whose constraints cannot all hold is refused, and its geometry
    /// is left exactly where it was.
    solid.sketch.solve {
        area: "solid",
        layer: "solid",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The sketch to solve.
            sketch: NodeRef,
        },
        run: {
            let id = "solid.sketch.solve".to_string();
            let sketch = self.sketch.0;
            let node = sketch_node(session, &id, sketch)?;
            let (points, constraints) = sketch_of(&node).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            let start: Vec<f64> = points.iter().flat_map(|point| [point.x, point.y]).collect();
            let solved = solve(&constraints, &start).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the sketch `{}`: {message}", node.name),
            })?;
            let mut updated: Vec<Json> = Vec::with_capacity(points.len());
            for (i, point) in points.iter().enumerate() {
                let x = solved.places.get(2 * i).copied().unwrap_or(point.x);
                let y = solved.places.get(2 * i + 1).copied().unwrap_or(point.y);
                updated.push(json!({ "name": point.name, "x": x, "y": y }));
            }
            let Some(mutating) = session.document_mut()?.node_mut(sketch) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no sketch `{sketch}`"),
                });
            };
            mutating.data["points"] = Json::Array(updated.clone());
            Ok(Outcome::changed(format!("solved the sketch `{}`", node.name)).with_data(json!({
                "sketch": sketch,
                "points": updated,
                "constraints": constraints.len(),
                "steps": solved.steps,
                "residual": solved.residual,
            })))
        }
    }
}
