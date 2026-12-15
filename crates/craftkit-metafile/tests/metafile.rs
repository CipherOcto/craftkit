//! A **metafile**, read and written into one neutral vector picture.
//!
//! The files the tests build are built **here**, in the test: the tree
//! carries no artwork of any kind, and a test that brought its own
//! picture would break that rule.

use craftkit_metafile::{
    Colour, Error, MAX_META_CLIP_RECTS, MAX_META_COORD, MAX_META_DASH_ENTRIES, MAX_META_TEXT_CHARS,
    MAX_METAFILE_BYTES, MAX_METAFILE_ITEMS, MAX_METAFILE_OBJECTS, MAX_METAFILE_PATH_OPS,
    MAX_METAFILE_RECORDS, MAX_METAFILE_STACK, Metafile, Picture, Seg, Stroke,
};

/// One **record** of an enhanced metafile: its type, its size and its
/// payload.
fn record(kind: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&((payload.len() + 8) as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// The **header** of an enhanced metafile.
fn emf_header(body_len: usize, records: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&88u32.to_le_bytes());
    for value in [0i32, 0, 1000, 1000] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    for value in [0i32, 0, 2540, 2540] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&0x464D_4520u32.to_le_bytes());
    out.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    out.extend_from_slice(&((88 + body_len) as u32).to_le_bytes());
    out.extend_from_slice(&records.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&100i32.to_le_bytes());
    out.extend_from_slice(&100i32.to_le_bytes());
    out.extend_from_slice(&254i32.to_le_bytes());
    out.extend_from_slice(&254i32.to_le_bytes());
    out
}

/// The bytes of an enhanced metafile with one polyline in it.
fn an_emf() -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&3u32.to_le_bytes());
    for (x, y) in [(0i32, 0i32), (2540, 0), (2540, 2540)] {
        payload.extend_from_slice(&x.to_le_bytes());
        payload.extend_from_slice(&y.to_le_bytes());
    }
    let body = record(3, &payload);
    let mut out = emf_header(body.len() + 20, 3);
    out.extend_from_slice(&body);
    out.extend_from_slice(&record(14, &[0u8; 12]));
    out
}

/// The bytes of a placeable metafile with one polygon in it.
fn a_wmf() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0x9AC6_CDD7u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    for value in [0i16, 0, 1000, 1000] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&1440u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    // The standard header, of nine words.
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&9u16.to_le_bytes());
    out.extend_from_slice(&0x0300u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    // The standard header is nine words, and the last of them is
    // padding.
    out.extend_from_slice(&0u16.to_le_bytes());
    // The polygon: three points.
    let mut payload = Vec::new();
    payload.extend_from_slice(&3u16.to_le_bytes());
    for (x, y) in [(0i16, 0i16), (1000, 0), (1000, 1000)] {
        payload.extend_from_slice(&x.to_le_bytes());
        payload.extend_from_slice(&y.to_le_bytes());
    }
    out.extend_from_slice(&(((payload.len() + 6) / 2) as u16).to_le_bytes());
    out.extend_from_slice(&0x0324u16.to_le_bytes());
    out.extend_from_slice(&payload);
    // The end of the file.
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// An **enhanced** metafile is read into the picture.
#[test]
fn an_emf_is_read() {
    let bytes = an_emf();
    assert!(Metafile::is_metafile(&bytes), "the file is a metafile");
    let picture = Metafile::read(&bytes).expect("the file is read");
    assert_eq!(picture.items.len(), 1, "the file holds one item");
    assert!((picture.width - 72.0).abs() < 0.01, "the canvas is the frame, in points");
    match &picture.items[0] {
        craftkit_metafile::Item::Path { segs, fill, stroke, .. } => {
            assert_eq!(segs.len(), 3, "the polyline is three segments");
            assert_eq!(segs[0], Seg::Move(0.0, 0.0), "the first is a move");
            assert_eq!(segs[2], Seg::Line(72.0, 72.0), "and the last is a line");
            assert!(fill.is_none(), "a polyline is not filled");
            assert!(stroke.is_some(), "and it is stroked");
        }
        other => panic!("the item is a path, and it was {other:?}"),
    }
}

/// A file that is **not** a metafile is refused by name.
#[test]
fn a_file_that_is_not_a_metafile_is_refused() {
    let bytes = b"this is not a metafile, and it never was";
    match Metafile::read(bytes) {
        Err(Error::NotMetafile) => {}
        other => panic!("the file is refused, and it was {other:?}"),
    }
}

/// A **placeable** metafile of the older kind is read into the picture.
#[test]
fn a_wmf_is_read() {
    let bytes = a_wmf();
    let picture = Metafile::read(&bytes).expect("the file is read");
    assert_eq!(picture.items.len(), 1, "the file holds one item");
    match &picture.items[0] {
        craftkit_metafile::Item::Path { segs, fill, .. } => {
            assert_eq!(segs.len(), 3, "the polygon is three segments");
            assert_eq!(segs[2], Seg::Line(50.0, 50.0), "and the points are in points");
            assert!(fill.is_some(), "a polygon is filled");
        }
        other => panic!("the item is a path, and it was {other:?}"),
    }
}

/// A record the reader does not play is **counted**, and the rest of
/// the file is still read.
#[test]
fn a_record_that_is_not_played_is_counted() {
    let bytes = an_emf();
    // A record of a kind this crate does not know, put before the end.
    let mut body = Vec::new();
    body.extend_from_slice(&999u32.to_le_bytes());
    body.extend_from_slice(&8u32.to_le_bytes());
    let mut out = emf_header(body.len() + 100, 4);
    out.extend_from_slice(&body);
    out.extend_from_slice(&bytes[88..]);
    let picture = Metafile::read(&out).expect("the file is read");
    assert_eq!(picture.skipped_records, 1, "the record is counted");
    assert_eq!(picture.items.len(), 1, "and the rest of the file is read");
}

/// A file that **ends early** says so, and keeps what came before.
#[test]
fn a_file_that_ends_early_says_so() {
    let mut bytes = an_emf();
    bytes.truncate(bytes.len() - 30);
    let picture = Metafile::read(&bytes).expect("the file is read");
    assert!(picture.truncated, "the file says it ended early");
}

/// A picture written out is read back as the picture that went in.
#[test]
fn a_picture_written_out_is_read_back() {
    let picture = Picture {
        width: 10.0,
        height: 5.0,
        items: vec![craftkit_metafile::Item::Path {
            segs: vec![
                Seg::Move(0.0, 0.0),
                Seg::Line(10.0, 0.0),
                Seg::Line(10.0, 5.0),
                Seg::Line(0.0, 5.0),
                Seg::Close,
            ],
            fill: Some(Colour { r: 255, g: 0, b: 0, a: 255 }),
            stroke: Some(Stroke { colour: Colour::BLACK, width: 1.0, ..Stroke::default() }),
            even_odd: false,
        }],
        ..Picture::default()
    };
    let bytes = Metafile::write(&picture).expect("the picture is written");
    assert!(Metafile::is_metafile(&bytes), "the file is a metafile");
    let back = Metafile::read(&bytes).expect("the file is read");
    assert_eq!(back.items.len(), 1, "the file holds one item");
    match &back.items[0] {
        craftkit_metafile::Item::Path { segs, fill, stroke, .. } => {
            assert_eq!(segs.len(), 5, "the path has its five segments");
            assert_eq!(segs[4], Seg::Close, "and the last one closes it");
            assert_eq!(fill, &Some(Colour { r: 255, g: 0, b: 0, a: 255 }), "the colour is kept");
            assert!(stroke.is_some(), "and the stroke is kept");
        }
        other => panic!("the item is a path, and it was {other:?}"),
    }
    assert!((back.width - 10.0).abs() < 0.1, "and the canvas is the canvas");
}

/// The **text** of a metafile is read, in the font the file names.
#[test]
fn the_text_of_a_file_is_read() {
    // The font: its name, and its height.
    let mut font = Vec::new();
    font.extend_from_slice(&1u32.to_le_bytes());
    font.extend_from_slice(&(-24i32).to_le_bytes());
    for _ in 0..3 {
        font.extend_from_slice(&0i32.to_le_bytes());
    }
    font.extend_from_slice(&400i32.to_le_bytes());
    font.extend_from_slice(&[1u8, 0, 0, 0, 0, 0, 0, 0]);
    let mut name = Vec::new();
    for character in "Testface".chars() {
        name.extend_from_slice(&(character as u16).to_le_bytes());
    }
    name.resize(128, 0);
    font.extend_from_slice(&name);
    let font = record(82, &font);

    // The text: its box, its scales, its reference point, its string.
    let words: Vec<u16> = "Hello".encode_utf16().collect();
    let mut text = Vec::new();
    for value in [0i32, 0, 100, 100] {
        text.extend_from_slice(&value.to_le_bytes());
    }
    text.extend_from_slice(&1u32.to_le_bytes());
    text.extend_from_slice(&1.0f32.to_le_bytes());
    text.extend_from_slice(&1.0f32.to_le_bytes());
    for value in [10i32, 20] {
        text.extend_from_slice(&value.to_le_bytes());
    }
    text.extend_from_slice(&(words.len() as u32).to_le_bytes());
    // The offset of the string is counted from the start of the record.
    text.extend_from_slice(&((8 + 68) as u32).to_le_bytes());
    text.extend_from_slice(&0u32.to_le_bytes());
    for value in [0i32, 0, 100, 100] {
        text.extend_from_slice(&value.to_le_bytes());
    }
    text.extend_from_slice(&0u32.to_le_bytes());
    let mut string = Vec::new();
    for word in &words {
        string.extend_from_slice(&word.to_le_bytes());
    }
    text.extend_from_slice(&string);
    let text = record(84, &text);

    let mut body = font;
    body.extend_from_slice(&text);
    let mut out = emf_header(body.len() + 20, 3);
    out.extend_from_slice(&body);
    out.extend_from_slice(&record(14, &[0u8; 12]));
    let picture = Metafile::read(&out).expect("the file is read");
    assert_eq!(picture.items.len(), 1, "the file holds one item");
    match &picture.items[0] {
        craftkit_metafile::Item::Text { text, font, .. } => {
            assert_eq!(text, "Hello", "the words are the words of the file");
            assert_eq!(font.family, "Testface", "and the font is the font of the file");
            assert_eq!(font.height, 24.0, "and its height is its height");
        }
        other => panic!("the item is a text, and it was {other:?}"),
    }
}

/// A **picture** the tree cannot draw is counted, and is not an error.
#[test]
fn a_picture_the_tree_cannot_draw_is_counted() {
    let body = record(81, &[0u8; 16]);
    let mut out = emf_header(body.len() + 20, 3);
    out.extend_from_slice(&body);
    out.extend_from_slice(&record(14, &[0u8; 12]));
    let picture = Metafile::read(&out).expect("the file is read");
    assert_eq!(picture.dropped_images, 1, "the picture is counted");
    assert_eq!(picture.items.len(), 0, "and it is not an item");
}

/// The **bounds** of the crate are the bounds it says they are.
#[test]
fn the_bounds_of_the_crate_are_named() {
    let bytes = MAX_METAFILE_BYTES;
    let records = MAX_METAFILE_RECORDS;
    let items = MAX_METAFILE_ITEMS;
    let objects = MAX_METAFILE_OBJECTS;
    let segments = MAX_METAFILE_PATH_OPS;
    let states = MAX_METAFILE_STACK;
    let clips = MAX_META_CLIP_RECTS;
    let dashes = MAX_META_DASH_ENTRIES;
    let characters = MAX_META_TEXT_CHARS;
    let coord = MAX_META_COORD;
    assert!(bytes > 0, "a file may hold something");
    assert!(records > 0 && items > 0 && objects > 0, "and so may a record, an item and an object");
    assert!(segments > 0 && states > 0, "a path and a stack may hold something");
    assert!(clips > 0 && dashes > 0, "and so may a clip and a dash");
    assert!(characters > 0, "and so may a text");
    assert!(coord > 0.0, "and a point may be somewhere");
}
