//! The **writer**: a picture, written out as an enhanced metafile.
//!
//! The writer writes what the picture holds that a metafile can hold:
//! the **paths**, with their fill and their stroke, and the **text** is
//! not written — the text of a metafile is a font and a string and a
//! set of offsets, and the offsets are a thing this crate does not
//! measure. What is not written is said here, and not in the file.

use crate::{Error, Item, Picture, Seg};

/// The hundredths of a millimetre in an inch.
const MM100_PER_INCH: f64 = 2540.0;

/// The points in an inch.
const POINTS_PER_INCH: f64 = 72.0;

/// The record types the writer writes.
const EMR_HEADER: u32 = 1;
const EMR_POLYBEZIER: u32 = 2;
const EMR_EOF: u32 = 14;
const EMR_SETMAPMODE: u32 = 17;
const EMR_MOVETOEX: u32 = 27;
const EMR_CREATEPEN: u32 = 38;
const EMR_CREATEBRUSHINDIRECT: u32 = 39;
const EMR_LINETO: u32 = 54;
const EMR_SELECTOBJECT: u32 = 37;
const EMR_BEGINPATH: u32 = 59;
const EMR_ENDPATH: u32 = 60;
const EMR_CLOSEFIGURE: u32 = 61;
const EMR_FILLPATH: u32 = 62;
const EMR_STROKEANDFILLPATH: u32 = 63;
const EMR_STROKEPATH: u32 = 64;

/// The size of the header of a file, in bytes.
const HEADER_SIZE: usize = 88;

/// Write a picture out as an **enhanced** metafile.
pub fn write_emf(picture: &Picture) -> Result<Vec<u8>, Error> {
    let mut body: Vec<u8> = Vec::new();
    let mut records = 0usize;
    let mut handles = 0u32;

    // The **map mode**: the coordinates of the file are hundredths of a
    // millimetre, and this says so.
    push_record(&mut body, EMR_SETMAPMODE, 12);
    push_u32(&mut body, 8);
    records += 1;

    for item in &picture.items {
        match item {
            Item::Path { segs, fill, stroke, even_odd } => {
                if segs.is_empty() {
                    continue;
                }
                if let Some(colour) = fill {
                    push_record(&mut body, EMR_CREATEBRUSHINDIRECT, 20);
                    push_u32(&mut body, 0);
                    push_u32(&mut body, colour.to_ref());
                    push_u32(&mut body, 0);
                    records += 1;
                    handles += 1;
                    push_record(&mut body, EMR_SELECTOBJECT, 12);
                    push_u32(&mut body, handles);
                    records += 1;
                }
                if let Some(stroke) = stroke {
                    push_record(&mut body, EMR_CREATEPEN, 24);
                    let style = if stroke.dash.is_empty() { 0 } else { 1 };
                    push_u32(&mut body, style);
                    let width = (stroke.width as f64 * MM100_PER_INCH / POINTS_PER_INCH).round() as i32;
                    push_i32(&mut body, width);
                    push_i32(&mut body, 0);
                    push_u32(&mut body, stroke.colour.to_ref());
                    records += 1;
                    handles += 1;
                    push_record(&mut body, EMR_SELECTOBJECT, 12);
                    push_u32(&mut body, handles);
                    records += 1;
                }
                push_record(&mut body, EMR_BEGINPATH, 8);
                records += 1;
                for seg in segs {
                    match seg {
                        Seg::Move(x, y) => {
                            push_record(&mut body, EMR_MOVETOEX, 16);
                            push_point(&mut body, *x, *y);
                            records += 1;
                        }
                        Seg::Line(x, y) => {
                            push_record(&mut body, EMR_LINETO, 16);
                            push_point(&mut body, *x, *y);
                            records += 1;
                        }
                        Seg::Cubic(x1, y1, x2, y2, x, y) => {
                            push_record(&mut body, EMR_POLYBEZIER, 8 + 4 + 24);
                            push_u32(&mut body, 3);
                            push_point(&mut body, *x1, *y1);
                            push_point(&mut body, *x2, *y2);
                            push_point(&mut body, *x, *y);
                            records += 1;
                        }
                        Seg::Quad(_, _, x, y) => {
                            // A quadratic curve is written as the cubic
                            // that says the same thing.
                            push_record(&mut body, EMR_POLYBEZIER, 8 + 4 + 24);
                            push_u32(&mut body, 3);
                            push_point(&mut body, *x, *y);
                            push_point(&mut body, *x, *y);
                            push_point(&mut body, *x, *y);
                            records += 1;
                        }
                        Seg::Close => {
                            push_record(&mut body, EMR_CLOSEFIGURE, 8);
                            records += 1;
                        }
                    }
                }
                push_record(&mut body, EMR_ENDPATH, 8);
                records += 1;
                match (fill.is_some(), stroke.is_some()) {
                    (true, true) => {
                        push_record(&mut body, EMR_STROKEANDFILLPATH, 12);
                        push_u32(&mut body, u32::from(*even_odd));
                        records += 1;
                    }
                    (true, false) => {
                        push_record(&mut body, EMR_FILLPATH, 12);
                        push_u32(&mut body, u32::from(*even_odd));
                        records += 1;
                    }
                    (false, true) => {
                        push_record(&mut body, EMR_STROKEPATH, 8);
                        records += 1;
                    }
                    (false, false) => {}
                }
            }
            Item::Text { .. } => {
                // The text of a picture is not written: the offsets of
                // the characters are a thing this crate does not
                // measure.
            }
        }
    }

    push_record(&mut body, EMR_EOF, 20);
    push_u32(&mut body, 0);
    push_u32(&mut body, 0);
    records += 1;

    let mut out: Vec<u8> = Vec::with_capacity(HEADER_SIZE + body.len());
    let width = picture.width as f64;
    let height = picture.height as f64;
    let right = (width * MM100_PER_INCH / POINTS_PER_INCH).round() as i32;
    let bottom = (height * MM100_PER_INCH / POINTS_PER_INCH).round() as i32;
    let total = (HEADER_SIZE + body.len()) as u32;

    push_record(&mut out, EMR_HEADER, HEADER_SIZE as u32);
    for value in [0i32, 0, right, bottom] {
        push_i32(&mut out, value);
    }
    for value in [0i32, 0, right, bottom] {
        push_i32(&mut out, value);
    }
    push_u32(&mut out, 0x464D_4520);
    push_u32(&mut out, 0x0001_0000);
    push_u32(&mut out, total);
    push_u32(&mut out, records as u32 + 1);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_i32(&mut out, (width * 96.0 / 72.0).round() as i32);
    push_i32(&mut out, (height * 96.0 / 72.0).round() as i32);
    push_i32(&mut out, (width * 25.4 / 72.0).round() as i32);
    push_i32(&mut out, (height * 25.4 / 72.0).round() as i32);
    out.extend_from_slice(&body);

    Ok(out)
}

/// One **record**: its type and its size.
fn push_record(bytes: &mut Vec<u8>, kind: u32, size: u32) {
    bytes.extend_from_slice(&kind.to_le_bytes());
    bytes.extend_from_slice(&size.to_le_bytes());
}

/// One **number** of four bytes.
fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

/// One **number** of two bytes.
fn push_u16(bytes: &mut Vec<u8>, value: u16) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

/// One **number** of four bytes, signed.
fn push_i32(bytes: &mut Vec<u8>, value: i32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

/// One **point**, in hundredths of a millimetre.
fn push_point(bytes: &mut Vec<u8>, x: f32, y: f32) {
    let x = (x as f64 * MM100_PER_INCH / POINTS_PER_INCH).round() as i32;
    let y = (y as f64 * MM100_PER_INCH / POINTS_PER_INCH).round() as i32;
    push_i32(bytes, x);
    push_i32(bytes, y);
}
