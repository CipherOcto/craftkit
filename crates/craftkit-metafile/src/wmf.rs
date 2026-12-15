//! The older **metafile**: the WMF, in its placeable form and in its plain
//! form.
//!
//! A WMF is a list of records too, but a different kind: every record
//! says how many **words** it is and what its **function** is, and the
//! drawing commands are a list of function numbers. The placeable form
//! adds a header of twenty-two bytes that says the box of the picture
//! and how many of its units there are to the inch.

use crate::canvas::Canvas;
use crate::{Colour, Error, Item, MAX_META_COORD, MAX_METAFILE_OBJECTS, MAX_METAFILE_RECORDS, Seg, Stroke};

/// The key of a **placeable** metafile.
const PLACEABLE_KEY: u32 = 0x9AC6_CDD7;

/// The units to the inch of a file that says nothing: the twips.
const DEFAULT_UNITS_PER_INCH: f64 = 1440.0;

/// The points in an inch.
const POINTS_PER_INCH: f64 = 72.0;

/// The functions this reader plays.
const META_EOF: u16 = 0x0000;
const META_HEADER: u16 = 0x0001;
const META_SETBKMODE: u16 = 0x0102;
const META_SETMAPMODE: u16 = 0x0103;
const META_SETPOLYFILLMODE: u16 = 0x0106;
const META_SAVEDC: u16 = 0x001E;
const META_DELETEOBJECT: u16 = 0x01F0;
const META_SELECTOBJECT: u16 = 0x01FF;
const META_SETTEXTCOLOR: u16 = 0x0209;
const META_CREATEPENINDIRECT: u16 = 0x02FA;
const META_CREATEBRUSHINDIRECT: u16 = 0x02FC;
const META_LINETO: u16 = 0x0212;
const META_MOVETO: u16 = 0x0213;
const META_POLYGON: u16 = 0x0324;
const META_POLYLINE: u16 = 0x0325;
const META_POLYBEZIER: u16 = 0x032E;
const META_SETWINDOWORG: u16 = 0x020B;
const META_SETWINDOWEXT: u16 = 0x020C;
const META_SETVIEWPORTORG: u16 = 0x020D;
const META_SETVIEWPORTEXT: u16 = 0x020E;
const META_RECTANGLE: u16 = 0x041B;
const META_ELLIPSE: u16 = 0x0418;
const META_ARC: u16 = 0x0817;
const META_PIE: u16 = 0x081A;
const META_CHORD: u16 = 0x0830;
const META_SETCLIPRECT: u16 = 0x0415;
const META_INTERSECTCLIPRECT: u16 = 0x0416;
const META_POLYPOLYGON: u16 = 0x0538;
const META_ROUNDRECT: u16 = 0x061C;
const META_RESTOREDC: u16 = 0x0127;

/// Whether the bytes are a metafile of the older kind.
pub fn is_wmf(bytes: &[u8]) -> bool {
    if bytes.len() >= 4 && read_u32(bytes, 0) == Some(PLACEABLE_KEY) {
        return true;
    }
    bytes.len() >= 6
        && matches!(read_u16(bytes, 0), Some(1) | Some(2))
        && read_u16(bytes, 2) == Some(9)
        && matches!(read_u16(bytes, 4), Some(0x0100) | Some(0x0300))
}

/// Read a metafile of the older kind.
pub fn read(bytes: &[u8]) -> Result<crate::Picture, Error> {
    let mut at = 0usize;
    let mut units_per_inch = DEFAULT_UNITS_PER_INCH;
    let mut box_of_picture: Option<[i16; 4]> = None;
    if bytes.len() >= 20 && read_u32(bytes, 0) == Some(PLACEABLE_KEY) {
        let mut rect = [0i16; 4];
        for (index, slot) in rect.iter_mut().enumerate() {
            *slot = read_i16(bytes, 6 + index * 2).unwrap_or(0);
        }
        box_of_picture = Some(rect);
        let inch = read_u16(bytes, 14).unwrap_or(0);
        if inch > 0 {
            units_per_inch = inch as f64;
        }
        // The placeable header is twenty bytes, and it is followed by
        // the **standard** header of nine words; the records begin
        // after the two of them.
        at = 20 + 18;
    }
    let unit = POINTS_PER_INCH / units_per_inch;

    let mut canvas = Canvas::new();
    let mut objects: Vec<Object> = Vec::new();
    let mut records = 0usize;

    while at + 6 <= bytes.len() {
        let words = read_u16(bytes, at).unwrap_or(0) as usize;
        if words == 0 {
            canvas.truncate();
            break;
        }
        let size = words * 2;
        if at + size > bytes.len() {
            canvas.truncate();
            break;
        }
        let function = read_u16(bytes, at + 2).unwrap_or(0);
        let record = &bytes[at + 4..at + size];
        records += 1;
        if records > MAX_METAFILE_RECORDS {
            return Err(Error::TooLarge { what: "records", limit: MAX_METAFILE_RECORDS });
        }
        match function {
            META_EOF => {
                at = bytes.len();
                break;
            }
            META_HEADER | META_SETBKMODE | META_SETPOLYFILLMODE | META_DELETEOBJECT => {}
            META_SETMAPMODE => {}
            META_SETWINDOWORG | META_SETWINDOWEXT | META_SETVIEWPORTORG | META_SETVIEWPORTEXT => {}
            META_SETTEXTCOLOR => {
                let colour = read_u32(record, 0).unwrap_or(0);
                canvas.set_text_colour(Colour::from_ref(colour));
            }
            META_SAVEDC => canvas.save()?,
            META_RESTOREDC => canvas.restore(),
            META_SELECTOBJECT => {
                let index = read_u16(record, 0).unwrap_or(0) as usize;
                match objects.get(index.saturating_sub(1)) {
                    Some(Object::Pen(pen)) => canvas.set_pen(pen.clone()),
                    Some(Object::Brush(brush)) => canvas.set_brush(*brush),
                    None => {}
                }
            }
            META_CREATEPENINDIRECT => {
                let style = read_u16(record, 0).unwrap_or(0);
                let width = read_i16(record, 4).unwrap_or(0) as f64;
                let colour = read_u32(record, 8).unwrap_or(0);
                let mut pen = Stroke { colour: Colour::from_ref(colour), ..Stroke::default() };
                pen.width = (width * unit) as f32;
                if pen.width <= 0.0 {
                    pen.width = 1.0;
                }
                if style == 5 {
                    pen.width = 0.0;
                }
                objects.push(Object::Pen(pen));
                if objects.len() > MAX_METAFILE_OBJECTS {
                    return Err(Error::TooLarge { what: "objects", limit: MAX_METAFILE_OBJECTS });
                }
            }
            META_CREATEBRUSHINDIRECT => {
                let style = read_u32(record, 0).unwrap_or(0);
                let colour = read_u32(record, 4).unwrap_or(0);
                let brush = if style == 1 { None } else { Some(Colour::from_ref(colour)) };
                objects.push(Object::Brush(brush));
                if objects.len() > MAX_METAFILE_OBJECTS {
                    return Err(Error::TooLarge { what: "objects", limit: MAX_METAFILE_OBJECTS });
                }
            }
            META_MOVETO => {
                let point = point_of(record, 0, unit);
                canvas.move_to(point)?;
            }
            META_LINETO => {
                let point = point_of(record, 0, unit);
                canvas.line_to(point)?;
            }
            META_POLYGON => {
                let segs = polyline(record, unit);
                canvas.draw_shape(segs, true, true, false)?;
            }
            META_POLYLINE => {
                let segs = polyline(record, unit);
                canvas.draw_shape(segs, false, true, false)?;
            }
            META_POLYBEZIER => {
                let segs = beziers(record, unit);
                canvas.draw_shape(segs, false, true, false)?;
            }
            META_POLYPOLYGON => {
                let segs = polygons(record, unit);
                canvas.draw_shape(segs, true, true, false)?;
            }
            META_RECTANGLE => {
                let segs = rectangle(record, unit);
                canvas.draw_shape(segs, true, true, false)?;
            }
            META_ROUNDRECT => {
                let segs = rectangle(record, unit);
                canvas.draw_shape(segs, true, true, false)?;
            }
            META_ELLIPSE => {
                let segs = ellipse(record, unit);
                canvas.draw_shape(segs, true, true, false)?;
            }
            META_ARC | META_CHORD | META_PIE => {
                let segs = arc(record, unit, function == META_ARC);
                canvas.draw_shape(segs, function != META_ARC, true, false)?;
            }
            META_SETCLIPRECT => {
                let rect = rect_of(record, 0, unit);
                canvas.set_clip(Some(rect))?;
            }
            META_INTERSECTCLIPRECT => {
                let rect = rect_of(record, 0, unit);
                canvas.set_clip(Some(rect))?;
            }
            _ => canvas.skip(),
        }
        at += size;
    }
    if at < bytes.len() {
        canvas.truncate();
    }
    match box_of_picture {
        Some(rect) => {
            canvas.picture.width = ((rect[2] as f64 - rect[0] as f64) * unit) as f32;
            canvas.picture.height = ((rect[3] as f64 - rect[1] as f64) * unit) as f32;
        }
        None => {
            let (width, height) = bounds_of(&canvas.picture);
            canvas.picture.width = width as f32;
            canvas.picture.height = height as f32;
        }
    }
    Ok(canvas.picture)
}

/// An **object** of the file: a pen or a brush.
#[derive(Clone, Debug)]
enum Object {
    /// A pen.
    Pen(Stroke),
    /// A brush.
    Brush(Option<Colour>),
}

/// The **bounds** of the items of a picture, in points.
fn bounds_of(picture: &crate::Picture) -> (f64, f64) {
    let mut left = f64::MAX;
    let mut top = f64::MAX;
    let mut right = f64::MIN;
    let mut bottom = f64::MIN;
    let mut seen = false;
    for item in &picture.items {
        let points: Vec<(f32, f32)> = match item {
            Item::Path { segs, .. } => segs
                .iter()
                .filter_map(|seg| match seg {
                    Seg::Move(x, y) | Seg::Line(x, y) => Some((*x, *y)),
                    Seg::Quad(_, _, x, y) => Some((*x, *y)),
                    Seg::Cubic(_, _, _, _, x, y) => Some((*x, *y)),
                    Seg::Close => None,
                })
                .collect(),
            Item::Text { x, y, .. } => vec![(*x, *y)],
        };
        for (x, y) in points {
            seen = true;
            left = left.min(x as f64);
            top = top.min(y as f64);
            right = right.max(x as f64);
            bottom = bottom.max(y as f64);
        }
    }
    if !seen {
        return (0.0, 0.0);
    }
    (right - left, bottom - top)
}

/// A **point** of a record, in points.
fn point_of(record: &[u8], at: usize, unit: f64) -> (f32, f32) {
    let x = read_i16(record, at).unwrap_or(0) as f64;
    let y = read_i16(record, at + 2).unwrap_or(0) as f64;
    (held(x * unit), held(y * unit))
}

/// A **rectangle** of a record, in points.
fn rect_of(record: &[u8], at: usize, unit: f64) -> [f32; 4] {
    let left = read_i16(record, at).unwrap_or(0) as f64;
    let top = read_i16(record, at + 2).unwrap_or(0) as f64;
    let right = read_i16(record, at + 4).unwrap_or(0) as f64;
    let bottom = read_i16(record, at + 6).unwrap_or(0) as f64;
    [
        held(left.min(right) * unit),
        held(top.min(bottom) * unit),
        held(right.max(left) * unit),
        held(bottom.max(top) * unit),
    ]
}

/// The **segments** of a polyline.
fn polyline(record: &[u8], unit: f64) -> Vec<Seg> {
    let count = read_u16(record, 0).unwrap_or(0) as usize;
    let mut segs = Vec::with_capacity(count + 1);
    for index in 0..count {
        let point = point_of(record, 2 + index * 4, unit);
        if index == 0 {
            segs.push(Seg::Move(point.0, point.1));
        } else {
            segs.push(Seg::Line(point.0, point.1));
        }
    }
    segs
}

/// The **segments** of a set of curves.
fn beziers(record: &[u8], unit: f64) -> Vec<Seg> {
    let count = read_u16(record, 0).unwrap_or(0) as usize;
    let mut segs = Vec::new();
    for index in 0..count / 3 {
        let first = point_of(record, 2 + index * 12, unit);
        let second = point_of(record, 6 + index * 12, unit);
        let third = point_of(record, 10 + index * 12, unit);
        if index == 0 {
            segs.push(Seg::Move(first.0, first.1));
        }
        segs.push(Seg::Cubic(first.0, first.1, second.0, second.1, third.0, third.1));
    }
    segs
}

/// The **segments** of a set of polygons.
fn polygons(record: &[u8], unit: f64) -> Vec<Seg> {
    let count = read_u16(record, 0).unwrap_or(0) as usize;
    let mut counts = Vec::with_capacity(count);
    let mut at = 2 + count * 2;
    for index in 0..count {
        let value = read_u16(record, 2 + index * 2).unwrap_or(0) as usize;
        counts.push(value);
        at += value * 4;
    }
    let mut segs = Vec::new();
    for size in counts {
        for index in 0..size {
            let point = point_of(record, at, unit);
            if index == 0 {
                segs.push(Seg::Move(point.0, point.1));
            } else {
                segs.push(Seg::Line(point.0, point.1));
            }
            at += 4;
        }
        segs.push(Seg::Close);
    }
    segs
}

/// The **segments** of a rectangle.
fn rectangle(record: &[u8], unit: f64) -> Vec<Seg> {
    let rect = rect_of(record, 0, unit);
    vec![
        Seg::Move(rect[0], rect[1]),
        Seg::Line(rect[2], rect[1]),
        Seg::Line(rect[2], rect[3]),
        Seg::Line(rect[0], rect[3]),
        Seg::Close,
    ]
}

/// The **segments** of an ellipse.
fn ellipse(record: &[u8], unit: f64) -> Vec<Seg> {
    let rect = rect_of(record, 0, unit);
    let (cx, cy) = ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0);
    let (rx, ry) = ((rect[2] - rect[0]) / 2.0, (rect[3] - rect[1]) / 2.0);
    let k = 0.552_284_8;
    vec![
        Seg::Move(cx + rx, cy),
        Seg::Cubic(cx + rx, cy + ry * k, cx + rx * k, cy + ry, cx, cy + ry),
        Seg::Cubic(cx - rx * k, cy + ry, cx - rx, cy + ry * k, cx - rx, cy),
        Seg::Cubic(cx - rx, cy - ry * k, cx - rx * k, cy - ry, cx, cy - ry),
        Seg::Cubic(cx + rx * k, cy - ry, cx + rx, cy - ry * k, cx + rx, cy),
        Seg::Close,
    ]
}

/// The **segments** of an arc, a chord or a pie.
fn arc(record: &[u8], unit: f64, open: bool) -> Vec<Seg> {
    let rect = rect_of(record, 0, unit);
    let start = read_u16(record, 8).unwrap_or(0) as f64;
    let end = read_u16(record, 10).unwrap_or(0) as f64;
    let steps = 16;
    let (cx, cy) = ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0);
    let (rx, ry) = ((rect[2] - rect[0]) / 2.0, (rect[3] - rect[1]) / 2.0);
    let mut segs = Vec::with_capacity(steps + 1);
    for step in 0..=steps {
        let angle = (start + (end - start) * step as f64 / steps as f64).to_radians();
        let x = cx as f64 + rx as f64 * angle.cos();
        let y = cy as f64 + ry as f64 * angle.sin();
        if step == 0 {
            segs.push(Seg::Move(held(x), held(y)));
        } else {
            segs.push(Seg::Line(held(x), held(y)));
        }
    }
    if !open {
        segs.push(Seg::Close);
    }
    segs
}

/// A **point**, held inside its bounds.
fn held(value: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(-MAX_META_COORD, MAX_META_COORD) as f32
}

/// A **number** of two bytes.
fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let slice = bytes.get(at..at + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

/// A **number** of two bytes, signed.
fn read_i16(bytes: &[u8], at: usize) -> Option<i16> {
    read_u16(bytes, at).map(|value| value as i16)
}

/// A **number** of four bytes.
fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
