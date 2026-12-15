//! The **triangles** of a polygon: the ear-clipping, and nothing else.
//!
//! A face in the model is a face in the file: a polygon of any number of
//! corners. The triangles of it are **derived**, and this module is the
//! derivation. The same derivation is used for every container, so two
//! files that say the same shape say the same triangles.
//!
//! The derivation is the **ear-clipping**: a corner of a polygon whose
//! triangle holds no other corner of the polygon is an **ear**, and an
//! ear is cut off and the polygon is one corner smaller. A polygon of
//! three corners is already a triangle.
//!
//! The winding of the triangles is the winding of the polygon: the
//! corners come out in the order the file gave them.

use crate::{Corner, Error, MAX_MESH_FACE_CORNERS};

/// The triangles of one face, as triples of **corner** indices.
pub(crate) fn polygon(positions: &[[f64; 3]], corners: &[Corner]) -> Result<Vec<[u32; 3]>, Error> {
    if corners.len() < 3 {
        return Err(Error::Malformed(format!("a face has {} corners", corners.len())));
    }
    if corners.len() > MAX_MESH_FACE_CORNERS {
        return Err(Error::TooLarge { what: "corners in one face", limit: MAX_MESH_FACE_CORNERS });
    }
    let count = corners.len();
    let mut points = Vec::with_capacity(count);
    for corner in corners {
        let position = positions.get(corner.position as usize).ok_or_else(|| {
            Error::Malformed(format!("the position {} is not in the mesh", corner.position))
        })?;
        points.push(*position);
    }
    if count == 3 {
        return Ok(vec![[0, 1, 2]]);
    }

    // The **normal** of the polygon says which way it faces, and which
    // pair of axes it is flat in.
    let normal = newell(&points);
    if length(normal) < 1e-12 {
        return Err(Error::Malformed("a face has no area".to_string()));
    }
    let (first, second) = flat_axes(normal);
    let flat: Vec<(f64, f64)> = points.iter().map(|p| (p[first], p[second])).collect();

    // The **winding** of the polygon, in the plane it is flat in.
    let mut area = 0.0;
    for index in 0..count {
        let (x0, y0) = flat[index];
        let (x1, y1) = flat[(index + 1) % count];
        area += x0 * y1 - x1 * y0;
    }
    let counter_clockwise = area > 0.0;

    let mut alive: Vec<usize> = (0..count).collect();
    let mut out: Vec<[u32; 3]> = Vec::with_capacity(count - 2);
    let mut rounds = 0usize;
    while alive.len() > 3 {
        rounds += 1;
        if rounds > count * count {
            return Err(Error::Malformed("a face could not be triangulated".to_string()));
        }
        let size = alive.len();
        let mut cut = None;
        for step in 0..size {
            let previous = alive[(step + size - 1) % size];
            let current = alive[step];
            let next = alive[(step + 1) % size];
            if !is_ear(&flat, &alive, previous, current, next, counter_clockwise) {
                continue;
            }
            cut = Some((previous, current, next));
            break;
        }
        let Some((previous, current, next)) = cut else {
            return Err(Error::Malformed("a face could not be triangulated".to_string()));
        };
        out.push([previous as u32, current as u32, next as u32]);
        alive.retain(|corner| *corner != current);
    }
    out.push([alive[0] as u32, alive[1] as u32, alive[2] as u32]);
    Ok(out)
}

/// The **Newell normal** of a polygon: the normal that says which way
/// the polygon faces, without a square root of a determinant.
fn newell(points: &[[f64; 3]]) -> [f64; 3] {
    let mut normal = [0.0f64; 3];
    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        normal[0] += (current[1] - next[1]) * (current[2] + next[2]);
        normal[1] += (current[2] - next[2]) * (current[0] + next[0]);
        normal[2] += (current[0] - next[0]) * (current[1] + next[1]);
    }
    normal
}

/// The **length** of a vector.
fn length(vector: [f64; 3]) -> f64 {
    (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt()
}

/// The two axes a polygon is **flat** in: the two the normal is
/// smallest in.
fn flat_axes(normal: [f64; 3]) -> (usize, usize) {
    let x = normal[0].abs();
    let y = normal[1].abs();
    let z = normal[2].abs();
    if x >= y && x >= z {
        (1, 2)
    } else if y >= z {
        (0, 2)
    } else {
        (0, 1)
    }
}

/// The **cross** of two edges in the plane, as a number.
fn cross(flat: &[(f64, f64)], a: usize, b: usize, c: usize) -> f64 {
    let (ax, ay) = flat[a];
    let (bx, by) = flat[b];
    let (cx, cy) = flat[c];
    (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
}

/// Whether the corner is an **ear**: convex, and its triangle holds no
/// other corner of the polygon.
fn is_ear(
    flat: &[(f64, f64)],
    alive: &[usize],
    previous: usize,
    current: usize,
    next: usize,
    counter_clockwise: bool,
) -> bool {
    let turn = cross(flat, previous, current, next);
    if turn == 0.0 {
        return false;
    }
    if counter_clockwise && turn < 0.0 {
        return false;
    }
    if !counter_clockwise && turn > 0.0 {
        return false;
    }
    let sign = if turn > 0.0 { 1.0 } else { -1.0 };
    for corner in alive {
        if *corner == previous || *corner == current || *corner == next {
            continue;
        }
        let first = cross(flat, previous, current, *corner);
        let second = cross(flat, current, next, *corner);
        let third = cross(flat, next, previous, *corner);
        if first * sign >= 0.0 && second * sign >= 0.0 && third * sign >= 0.0 {
            return false;
        }
    }
    true
}
