//! The **enhanced** metafile: the modern container, and its records.
//!
//! An enhanced metafile is a list of **records**, and every record says
//! what it is and how long it is: a type, a size, and a payload. The
//! first record is the **header**, and it says the size of the frame,
//! the size of the device and the number of the records that follow.
//!
//! This reader plays the records that **draw**, and it counts the ones
//! that do not.

use crate::canvas::Canvas;
use crate::{
    Align, Colour, Error, Font, MAX_META_COORD, MAX_METAFILE_OBJECTS, MAX_METAFILE_RECORDS, Seg, Stroke,
};

/// The signature of an enhanced metafile: ` EMF`.
const SIGNATURE: u32 = 0x464D_4520;

/// The points in an inch.
const POINTS_PER_INCH: f64 = 72.0;

/// The hundredths of a millimetre in an inch.
const MM100_PER_INCH: f64 = 2540.0;

/// The record types this reader plays.
const EMR_HEADER: u32 = 1;
const EMR_POLYBEZIER: u32 = 2;
const EMR_POLYLINE: u32 = 3;
const EMR_POLYGON: u32 = 4;
const EMR_POLYBEZIERTO: u32 = 5;
const EMR_EOF: u32 = 14;
const EMR_SETMAPMODE: u32 = 17;
const EMR_SETBKMODE: u32 = 18;
const EMR_SETTEXTALIGN: u32 = 22;
const EMR_SETTEXTCOLOR: u32 = 24;
const EMR_MOVETOEX: u32 = 27;
const EMR_LINETO: u32 = 54;
const EMR_SETCLIPRECT: u32 = 29;
const EMR_INTERSECTCLIPRECT: u32 = 30;
const EMR_SAVEDC: u32 = 33;
const EMR_RESTOREDC: u32 = 34;
const EMR_SETWORLDTRANSFORM: u32 = 35;
const EMR_MODIFYWORLDTRANSFORM: u32 = 36;
const EMR_SELECTOBJECT: u32 = 37;
const EMR_CREATEPEN: u32 = 38;
const EMR_CREATEBRUSHINDIRECT: u32 = 39;
const EMR_DELETEOBJECT: u32 = 40;
const EMR_ELLIPSE: u32 = 42;
const EMR_RECTANGLE: u32 = 43;
const EMR_ROUNDRECT: u32 = 44;
const EMR_ARC: u32 = 45;
const EMR_CHORD: u32 = 46;
const EMR_PIE: u32 = 47;
const EMR_BEGINPATH: u32 = 59;
const EMR_ENDPATH: u32 = 60;
const EMR_CLOSEFIGURE: u32 = 61;
const EMR_FILLPATH: u32 = 62;
const EMR_STROKEANDFILLPATH: u32 = 63;
const EMR_STROKEPATH: u32 = 64;
const EMR_ABORTPATH: u32 = 68;
const EMR_BITBLT: u32 = 76;
const EMR_STRETCHDIBITS: u32 = 81;
const EMR_ALPHABLEND: u32 = 114;
const EMR_EXTCREATEFONTINDIRECT: u32 = 82;
const EMR_EXTTEXTOUTW: u32 = 84;
const EMR_POLYBEZIER16: u32 = 85;
const EMR_POLYPOLYGON: u32 = 86;
const EMR_POLYLINE16: u32 = 87;
const EMR_POLYGON16: u32 = 88;
const EMR_POLYPOLYGON16: u32 = 90;
const EMR_EXTCREATEPEN: u32 = 95;

/// Whether the bytes are an **enhanced** metafile.
pub fn is_emf(bytes: &[u8]) -> bool {
    bytes.len() >= 44 && read_u32(bytes, 0) == Some(EMR_HEADER) && read_u32(bytes, 40) == Some(SIGNATURE)
}

/// Read an enhanced metafile.
pub fn read(bytes: &[u8]) -> Result<crate::Picture, Error> {
    let header_size =
        read_u32(bytes, 4).ok_or_else(|| Error::BadHeader("the header is short".to_string()))? as usize;
    if header_size < 88 || header_size > bytes.len() {
        return Err(Error::BadHeader(format!("the header says {header_size} bytes")));
    }
    let bounds = rect(bytes, 8)?;
    let frame = rect(bytes, 24)?;
    let device = (read_i32(bytes, 72).unwrap_or(0), read_i32(bytes, 76).unwrap_or(0));
    let millimetres = (read_i32(bytes, 80).unwrap_or(0), read_i32(bytes, 84).unwrap_or(0));

    let mut canvas = Canvas::new();
    let (frame_width, frame_height) = if frame[2] > frame[0] && frame[3] > frame[1] {
        (frame[2] - frame[0], frame[3] - frame[1])
    } else {
        (bounds[2] - bounds[0], bounds[3] - bounds[1])
    };
    canvas.picture.width = (frame_width as f64 * POINTS_PER_INCH / MM100_PER_INCH) as f32;
    canvas.picture.height = (frame_height as f64 * POINTS_PER_INCH / MM100_PER_INCH) as f32;

    // The **logical unit**: what a coordinate of a drawing means. In the
    // text mode it is a pixel of the device, and the device says how big
    // a pixel is; in every other mode it is a hundredth of a millimetre.
    let mut logical = POINTS_PER_INCH / MM100_PER_INCH;
    let mut transform = [1.0f64, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut objects: Vec<Object> = Vec::new();
    let mut font = Font { family: String::new(), height: 12.0, weight: 400, italic: false };
    let mut align = Align::Left;
    let mut records = 0usize;
    let mut at = header_size;

    while at + 8 <= bytes.len() {
        let kind = read_u32(bytes, at).ok_or_else(|| Error::Malformed("a record has no type".to_string()))?;
        let size = read_u32(bytes, at + 4)
            .ok_or_else(|| Error::Malformed("a record has no size".to_string()))? as usize;
        if size < 8 || at + size > bytes.len() {
            canvas.truncate();
            break;
        }
        records += 1;
        if records > MAX_METAFILE_RECORDS {
            return Err(Error::TooLarge { what: "records", limit: MAX_METAFILE_RECORDS });
        }
        let record = &bytes[at + 8..at + size];
        match kind {
            EMR_EOF => {
                at = bytes.len();
                break;
            }
            EMR_SETMAPMODE => {
                let map_mode = read_u32(record, 0).unwrap_or(1);
                if map_mode == 1 && device.1 > 0 && millimetres.1 > 0 {
                    let pixels = device.1 as f64;
                    let millimetres = millimetres.1 as f64;
                    logical = (millimetres / 25.4 * POINTS_PER_INCH) / pixels;
                }
            }
            EMR_SETBKMODE | EMR_DELETEOBJECT => {}
            EMR_SETTEXTALIGN => {
                align = match read_u32(record, 0).unwrap_or(0) {
                    2 => Align::Right,
                    6 => Align::Center,
                    _ => Align::Left,
                };
            }
            EMR_SETTEXTCOLOR => {
                let colour = read_u32(record, 0).unwrap_or(0);
                canvas.set_text_colour(Colour::from_ref(colour));
            }
            EMR_SAVEDC => canvas.save()?,
            EMR_RESTOREDC => canvas.restore(),
            EMR_SETWORLDTRANSFORM | EMR_MODIFYWORLDTRANSFORM => {
                if let Some(matrix) = transform_of(record) {
                    if kind == EMR_SETWORLDTRANSFORM {
                        transform = matrix;
                    } else {
                        transform = multiply(transform, matrix);
                    }
                }
            }
            EMR_SELECTOBJECT => {
                let index = read_u32(record, 0).unwrap_or(0) as usize;
                match objects.get(index.saturating_sub(1)) {
                    Some(Object::Pen(pen)) => canvas.set_pen(pen.clone()),
                    Some(Object::Brush(brush)) => canvas.set_brush(*brush),
                    Some(Object::Font(held)) => font = held.clone(),
                    None => {}
                }
            }
            EMR_CREATEPEN => {
                let style = read_u32(record, 0).unwrap_or(0);
                let width = read_i32(record, 4).unwrap_or(0) as f64;
                let colour = read_u32(record, 12).unwrap_or(0);
                let pen = pen_of(style, width, colour);
                objects.push(Object::Pen(pen));
                if objects.len() > MAX_METAFILE_OBJECTS {
                    return Err(Error::TooLarge { what: "objects", limit: MAX_METAFILE_OBJECTS });
                }
            }
            EMR_EXTCREATEPEN => {
                let style = read_u32(record, 4).unwrap_or(0);
                let width = read_i32(record, 8).unwrap_or(0) as f64;
                let colour = read_u32(record, 16).unwrap_or(0);
                let mut pen = pen_of(style, width, colour);
                let off_style = read_u32(record, 24).unwrap_or(0) as usize;
                let count = read_u32(record, 28).unwrap_or(0) as usize;
                if count > 0 && off_style + count * 4 <= record.len() {
                    for index in 0..count {
                        let dash = read_u32(record, off_style + index * 4).unwrap_or(0) as f64;
                        pen.dash.push((dash / 1000.0) as f32);
                    }
                }
                objects.push(Object::Pen(pen));
                if objects.len() > MAX_METAFILE_OBJECTS {
                    return Err(Error::TooLarge { what: "objects", limit: MAX_METAFILE_OBJECTS });
                }
            }
            EMR_CREATEBRUSHINDIRECT => {
                let style = read_u32(record, 0).unwrap_or(0);
                let colour = read_u32(record, 4).unwrap_or(0);
                let brush = if style == 1 { None } else { Some(Colour::from_ref(colour)) };
                objects.push(Object::Brush(brush));
                if objects.len() > MAX_METAFILE_OBJECTS {
                    return Err(Error::TooLarge { what: "objects", limit: MAX_METAFILE_OBJECTS });
                }
            }
            EMR_EXTCREATEFONTINDIRECT => {
                let height = read_i32(record, 4).unwrap_or(0) as f64;
                let weight = read_i32(record, 20).unwrap_or(400) as u16;
                let italic = read_u8(record, 24).unwrap_or(0) != 0;
                let mut name = String::new();
                for index in 0..32 {
                    let unit = read_u16(record, 32 + index * 2).unwrap_or(0);
                    if unit == 0 {
                        break;
                    }
                    if let Some(character) = char::from_u32(unit as u32) {
                        name.push(character);
                    }
                }
                font = Font { family: name, height: height.abs() as f32, weight, italic };
                objects.push(Object::Font(font.clone()));
                if objects.len() > MAX_METAFILE_OBJECTS {
                    return Err(Error::TooLarge { what: "objects", limit: MAX_METAFILE_OBJECTS });
                }
            }
            EMR_MOVETOEX => {
                let point = logical_point(record, 0, logical, transform);
                canvas.move_to(point)?;
            }
            EMR_LINETO => {
                let point = logical_point(record, 0, logical, transform);
                canvas.line_to(point)?;
            }
            EMR_POLYLINE | EMR_POLYLINE16 => {
                let segs = polyline(record, logical, transform);
                if canvas.path_is_open() {
                    canvas.append(segs)?;
                } else {
                    canvas.draw_shape(segs, false, true, false)?;
                }
            }
            EMR_POLYGON | EMR_POLYGON16 => {
                let mut segs = polyline(record, logical, transform);
                segs.push(Seg::Close);
                if canvas.path_is_open() {
                    canvas.append(segs)?;
                } else {
                    canvas.draw_shape(segs, true, true, false)?;
                }
            }
            EMR_POLYBEZIER | EMR_POLYBEZIER16 => {
                let segs = beziers(record, logical, transform);
                if canvas.path_is_open() {
                    canvas.append(segs)?;
                } else {
                    canvas.draw_shape(segs, false, true, false)?;
                }
            }
            EMR_POLYBEZIERTO => {
                let count = read_u32(record, 0).unwrap_or(0) as usize;
                let start = canvas.current();
                for index in 0..count / 2 {
                    let control = logical_point(record, 4 + index * 16, logical, transform);
                    let end = logical_point(record, 12 + index * 16, logical, transform);
                    canvas.cubic_to([
                        (start.0 + control.0, start.1 + control.1),
                        (control.0, control.1),
                        end,
                    ])?;
                }
            }
            EMR_POLYPOLYGON | EMR_POLYPOLYGON16 => {
                let segs = polygons(record, logical, transform);
                canvas.draw_shape(segs, true, true, false)?;
            }
            EMR_ELLIPSE | EMR_RECTANGLE | EMR_ROUNDRECT | EMR_ARC | EMR_CHORD | EMR_PIE => {
                let shape = physical_shape(kind, record);
                canvas.draw_shape(shape, true, true, false)?;
            }
            EMR_BEGINPATH => canvas.begin_path(),
            EMR_ENDPATH => canvas.end_path(),
            EMR_CLOSEFIGURE => canvas.close_figure()?,
            EMR_FILLPATH => canvas.fill_path(polymode(record))?,
            EMR_STROKEANDFILLPATH => canvas.fill_and_stroke_path(polymode(record))?,
            EMR_STROKEPATH => canvas.stroke_path()?,
            EMR_ABORTPATH => canvas.abort_path(),
            EMR_SETCLIPRECT => {
                let rect = rect(record, 0)?;
                let mode = read_u32(record, 16).unwrap_or(0);
                if mode == 0 {
                    canvas.set_clip(Some(physical_rect(rect)))?;
                }
            }
            EMR_INTERSECTCLIPRECT => {
                let rect = rect(record, 0)?;
                canvas.set_clip(Some(physical_rect(rect)))?;
            }
            EMR_BITBLT | EMR_STRETCHDIBITS | EMR_ALPHABLEND => {
                // A picture the tree cannot draw: it is counted, and it
                // is not an error.
                canvas.drop_image();
            }
            EMR_EXTTEXTOUTW => {
                let text = read_text(bytes, at, size)?;
                let reference = logical_point(record, 28, logical, transform);
                canvas.draw_text(text, reference.0, reference.1, font.clone(), align)?;
            }
            _ => canvas.skip(),
        }
        at += size;
    }
    if at < bytes.len() {
        canvas.truncate();
    }
    Ok(canvas.picture)
}

/// An **object** of the file: a pen, a brush or a font.
#[derive(Clone, Debug)]
enum Object {
    /// A pen.
    Pen(Stroke),
    /// A brush.
    Brush(Option<Colour>),
    /// A font.
    Font(Font),
}

/// The **pen** a record describes.
fn pen_of(style: u32, width: f64, colour: u32) -> Stroke {
    let mut pen = Stroke { colour: Colour::from_ref(colour), ..Stroke::default() };
    // The width of a pen in a metafile is in hundredths of a millimetre.
    pen.width = (width * POINTS_PER_INCH / MM100_PER_INCH) as f32;
    if pen.width <= 0.0 {
        pen.width = 1.0;
    }
    if style == 5 {
        // A pen that draws nothing: it is kept, and it draws nothing.
        pen.width = 0.0;
    }
    pen
}

/// The **fill rule** a record names.
fn polymode(record: &[u8]) -> bool {
    // The mode is the fill mode and the winding rule together: 1 is
    // the alternate rule, and the rest are the winding rule.
    read_u32(record, 0).unwrap_or(0) == 1
}

/// The **transform** a record carries: six numbers.
fn transform_of(record: &[u8]) -> Option<[f64; 6]> {
    let mut out = [0.0f64; 6];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = read_f32(record, index * 4)? as f64;
    }
    Some(out)
}

/// The product of two transforms.
fn multiply(first: [f64; 6], second: [f64; 6]) -> [f64; 6] {
    let (a, b, c, d, e, f) = (first[0], first[1], first[2], first[3], first[4], first[5]);
    let (g, h, i, j, k, l) = (second[0], second[1], second[2], second[3], second[4], second[5]);
    [a * g + b * h, a * i + b * j, c * g + d * h, c * i + d * j, e * g + f * h + k, e * i + f * j + l]
}

/// A point of a **logical** record, in points.
fn logical_point(record: &[u8], at: usize, logical: f64, transform: [f64; 6]) -> (f32, f32) {
    let x = read_i32(record, at).unwrap_or(0) as f64;
    let y = read_i32(record, at + 4).unwrap_or(0) as f64;
    let moved_x = transform[0] * x + transform[2] * y + transform[4];
    let moved_y = transform[1] * x + transform[3] * y + transform[5];
    (point(moved_x * logical), point(moved_y * logical))
}

/// A **point** of the picture, held inside its bounds.
fn point(value: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(-MAX_META_COORD, MAX_META_COORD) as f32
}

/// A **rectangle** of the file, in hundredths of a millimetre.
fn rect(bytes: &[u8], at: usize) -> Result<[i32; 4], Error> {
    let mut out = [0i32; 4];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = read_i32(bytes, at + index * 4)
            .ok_or_else(|| Error::Malformed("a rectangle is short".to_string()))?;
    }
    Ok(out)
}

/// A **rectangle** of the file, in points.
fn physical_rect(rect: [i32; 4]) -> [f32; 4] {
    [
        rect[0] as f32 * POINTS_PER_INCH as f32 / MM100_PER_INCH as f32,
        rect[1] as f32 * POINTS_PER_INCH as f32 / MM100_PER_INCH as f32,
        rect[2] as f32 * POINTS_PER_INCH as f32 / MM100_PER_INCH as f32,
        rect[3] as f32 * POINTS_PER_INCH as f32 / MM100_PER_INCH as f32,
    ]
}

/// The **segments** of a polyline: a move and the lines that follow.
fn polyline(record: &[u8], logical: f64, transform: [f64; 6]) -> Vec<Seg> {
    let count = read_u32(record, 0).unwrap_or(0) as usize;
    let mut segs = Vec::with_capacity(count + 1);
    for index in 0..count {
        let at = 4 + index * 8;
        let (x, y) = logical_point(record, at, logical, transform);
        if index == 0 {
            segs.push(Seg::Move(x, y));
        } else {
            segs.push(Seg::Line(x, y));
        }
    }
    segs
}

/// The **segments** of a set of curves.
fn beziers(record: &[u8], logical: f64, transform: [f64; 6]) -> Vec<Seg> {
    let count = read_u32(record, 0).unwrap_or(0) as usize;
    let mut segs = Vec::new();
    for index in 0..count / 3 {
        let at = 4 + index * 24;
        let first = logical_point(record, at, logical, transform);
        let second = logical_point(record, at + 8, logical, transform);
        let third = logical_point(record, at + 16, logical, transform);
        if index == 0 {
            segs.push(Seg::Move(first.0, first.1));
        }
        segs.push(Seg::Cubic(first.0, first.1, second.0, second.1, third.0, third.1));
    }
    segs
}

/// The **segments** of a set of polygons.
fn polygons(record: &[u8], logical: f64, transform: [f64; 6]) -> Vec<Seg> {
    let count = read_u32(record, 0).unwrap_or(0) as usize;
    let mut counts = Vec::with_capacity(count);
    let mut at = 4 + count * 4;
    for index in 0..count {
        let value = read_u32(record, 4 + index * 4).unwrap_or(0) as usize;
        counts.push(value);
        at += value * 8;
    }
    let mut segs = Vec::new();
    for size in counts {
        for index in 0..size {
            let (x, y) = logical_point(record, at, logical, transform);
            if index == 0 {
                segs.push(Seg::Move(x, y));
            } else {
                segs.push(Seg::Line(x, y));
            }
            at += 8;
        }
        segs.push(Seg::Close);
    }
    segs
}

/// The **segments** of a shape that the file gave as a rectangle.
fn physical_shape(kind: u32, record: &[u8]) -> Vec<Seg> {
    let rect = match rect(record, 0) {
        Ok(rect) => rect,
        Err(_) => return Vec::new(),
    };
    let rect = physical_rect(rect);
    let (left, top, right, bottom) = (rect[0], rect[1], rect[2], rect[3]);
    match kind {
        EMR_RECTANGLE => vec![
            Seg::Move(left, top),
            Seg::Line(right, top),
            Seg::Line(right, bottom),
            Seg::Line(left, bottom),
            Seg::Close,
        ],
        EMR_ELLIPSE => {
            // The ellipse is four curves, and the tree draws it as the
            // quarter of a circle each.
            let (cx, cy) = ((left + right) / 2.0, (top + bottom) / 2.0);
            let (rx, ry) = ((right - left) / 2.0, (bottom - top) / 2.0);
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
        EMR_ROUNDRECT => {
            let width = right - left;
            let height = bottom - top;
            let radius =
                (read_i32(record, 16).unwrap_or(0) as f32 / 2.0).min(width / 2.0).min(height / 2.0).max(0.0);
            let k = 0.552_284_8;
            let mut segs = vec![
                Seg::Move(left + radius, top),
                Seg::Line(right - radius, top),
                Seg::Cubic(
                    right - radius + radius * k,
                    top,
                    right,
                    top + radius - radius * k,
                    right,
                    top + radius,
                ),
                Seg::Line(right, bottom - radius),
                Seg::Cubic(
                    right,
                    bottom - radius + radius * k,
                    right - radius + radius * k,
                    bottom,
                    right - radius,
                    bottom,
                ),
                Seg::Line(left + radius, bottom),
                Seg::Cubic(
                    left + radius - radius * k,
                    bottom,
                    left,
                    bottom - radius + radius * k,
                    left,
                    bottom - radius,
                ),
                Seg::Line(left, top + radius),
                Seg::Cubic(
                    left,
                    top + radius - radius * k,
                    left + radius - radius * k,
                    top,
                    left + radius,
                    top,
                ),
                Seg::Close,
            ];
            segs.truncate(segs.len());
            segs
        }
        EMR_ARC | EMR_CHORD | EMR_PIE => {
            let start = read_f32(record, 16).unwrap_or(0.0);
            let end = read_f32(record, 20).unwrap_or(0.0);
            let steps = 16;
            let (cx, cy) = ((left + right) / 2.0, (top + bottom) / 2.0);
            let (rx, ry) = ((right - left) / 2.0, (bottom - top) / 2.0);
            let mut segs = Vec::with_capacity(steps + 1);
            for step in 0..=steps {
                let angle = start + (end - start) * step as f32 / steps as f32;
                let x = cx + rx * angle.cos();
                let y = cy + ry * angle.sin();
                if step == 0 {
                    segs.push(Seg::Move(x, y));
                } else {
                    segs.push(Seg::Line(x, y));
                }
            }
            if kind != EMR_ARC {
                segs.push(Seg::Close);
            }
            segs
        }
        _ => Vec::new(),
    }
}

/// The **text** of a text record.
fn read_text(bytes: &[u8], at: usize, size: usize) -> Result<String, Error> {
    let record = &bytes[at + 8..at + size];
    let chars = read_u32(record, 36).unwrap_or(0) as usize;
    let offset = read_u32(record, 40).unwrap_or(0) as usize;
    // The offset of the string is counted from the **start** of the
    // record, and not from the start of its payload.
    if chars == 0 || offset == 0 || at + offset + chars * 2 > at + size {
        return Ok(String::new());
    }
    let mut out = String::new();
    for index in 0..chars {
        let unit = read_u16(bytes, at + offset + index * 2).unwrap_or(0);
        if let Some(character) = char::from_u32(unit as u32) {
            out.push(character);
        }
    }
    Ok(out)
}

/// A **byte** of a record.
fn read_u8(bytes: &[u8], at: usize) -> Option<u8> {
    bytes.get(at).copied()
}

/// A **number** of two bytes.
fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let slice = bytes.get(at..at + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

/// A **number** of four bytes.
fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// A **number** of four bytes, signed.
fn read_i32(bytes: &[u8], at: usize) -> Option<i32> {
    let slice = bytes.get(at..at + 4)?;
    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// A **number** of four bytes, a float.
fn read_f32(bytes: &[u8], at: usize) -> Option<f32> {
    let slice = bytes.get(at..at + 4)?;
    Some(f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
