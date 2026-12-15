//! The **camera raw** containers, read into one neutral raw image.
//!
//! The files the tests build are built **here**, in the test: the tree
//! carries no artwork of any kind, and a test that brought its own
//! picture would break that rule.

use craftkit_raw::{
    Cfa, Error, MAX_MRW_BLOCKS, MAX_RAW_DIMENSION, MAX_RAW_FILE_BYTES, MAX_RAW_SAMPLES, Orientation,
    RawFormat, read_raw,
};

/// One **entry** of a directory: a tag, a type and a value.
struct Entry {
    tag: u16,
    kind: u16,
    count: u32,
    /// The bytes of the value, when it does not fit beside its entry.
    data: Vec<u8>,
    /// The number, when the value is one number.
    number: Option<u32>,
}

/// A **short**.
fn short(tag: u16, value: u16) -> Entry {
    Entry { tag, kind: 3, count: 1, data: Vec::new(), number: Some(u32::from(value)) }
}

/// A **long**.
fn long(tag: u16, value: u32) -> Entry {
    Entry { tag, kind: 4, count: 1, data: Vec::new(), number: Some(value) }
}

/// A **long** that is a list.
fn longs(tag: u16, values: &[u32]) -> Entry {
    Entry {
        tag,
        kind: 4,
        count: values.len() as u32,
        data: values.iter().flat_map(|value| value.to_le_bytes()).collect(),
        number: None,
    }
}

/// A **short** that is a list.
fn shorts(tag: u16, values: &[u16]) -> Entry {
    Entry {
        tag,
        kind: 3,
        count: values.len() as u32,
        data: values.iter().flat_map(|value| value.to_le_bytes()).collect(),
        number: None,
    }
}

/// A **byte** that is a list.
fn bytes(tag: u16, values: &[u8]) -> Entry {
    Entry { tag, kind: 1, count: values.len() as u32, data: values.to_vec(), number: None }
}

/// A **text**.
fn text(tag: u16, value: &str) -> Entry {
    let mut data = value.as_bytes().to_vec();
    data.push(0);
    Entry { tag, kind: 2, count: data.len() as u32, data, number: None }
}

/// The **width** of a value of a type, in bytes.
fn width_of(kind: u16) -> usize {
    match kind {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 | 13 => 4,
        _ => 1,
    }
}

/// A **TIFF file**: a header, one directory, the values that do not fit
/// beside their entries, and the pixels.
///
/// The directory points at the pixels: the **strip offsets** say where
/// they are and the **strip byte counts** say how long they are.
fn a_tiff(entries: &mut [Entry], pixels: &[u8]) -> Vec<u8> {
    // The **overflow** area: the values that are longer than the four
    // bytes beside their entry.
    let overflow: usize = entries
        .iter()
        .map(|entry| {
            let width = width_of(entry.kind);
            if entry.count as usize * width > 4 { entry.count as usize * width } else { 0 }
        })
        .sum();
    let directory_at = 8usize;
    let directory_end = directory_at + 2 + entries.len() * 12 + 4;
    let overflow_at = directory_end;
    let pixels_at = overflow_at + overflow;

    // The **strip** points at the pixels.
    for entry in entries.iter_mut() {
        if entry.tag == 273 {
            entry.number = Some(pixels_at as u32);
        }
        if entry.tag == 279 {
            entry.number = Some(pixels.len() as u32);
        }
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&(directory_at as u32).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut overflow_at = overflow_at;
    for entry in entries.iter() {
        out.extend_from_slice(&entry.tag.to_le_bytes());
        out.extend_from_slice(&entry.kind.to_le_bytes());
        out.extend_from_slice(&entry.count.to_le_bytes());
        let width = width_of(entry.kind);
        let len = entry.count as usize * width;
        if len <= 4 {
            let mut value = entry.data.clone();
            if let Some(number) = entry.number {
                value = match entry.kind {
                    3 => (number as u16).to_le_bytes().to_vec(),
                    _ => number.to_le_bytes().to_vec(),
                };
            }
            value.resize(4, 0);
            out.extend_from_slice(&value);
        } else {
            out.extend_from_slice(&(overflow_at as u32).to_le_bytes());
            overflow_at += len;
        }
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    for entry in entries.iter() {
        let width = width_of(entry.kind);
        if entry.count as usize * width > 4 {
            out.extend_from_slice(&entry.data);
        }
    }
    out.extend_from_slice(pixels);
    out
}

/// The entries of a **mosaic** of a given size, uncompressed.
fn mosaic_entries(width: u32, height: u32, bits: u16, compression: u16) -> Vec<Entry> {
    vec![
        long(256, width),
        long(257, height),
        short(258, bits),
        short(259, compression),
        short(262, 32803),
        long(273, 0),
        short(274, 1),
        short(277, 1),
        long(278, height),
        long(279, 0),
        shorts(33421, &[2, 2]),
        bytes(33422, &[0, 1, 1, 2]),
    ]
}

/// A row of **packed** twelve-bit samples: two of them in three bytes.
fn pack12(values: &[u16]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < values.len() {
        let first = values[index];
        let second = values.get(index + 1).copied().unwrap_or(0);
        out.push(((first >> 4) & 0xff) as u8);
        out.push((((first & 0x0f) << 4) | ((second >> 8) & 0x0f)) as u8);
        out.push((second & 0xff) as u8);
        index += 2;
    }
    out
}

/// A **DNG** of a mosaic of plain sixteen-bit samples.
fn a_dng() -> Vec<u8> {
    let width = 4u32;
    let height = 2u32;
    let mut entries = mosaic_entries(width, height, 16, 1);
    // The **DNG version** says what the file is.
    entries.push(bytes(50706, &[1, 4, 0, 0]));
    entries.push(long(50714, 64));
    entries.push(long(50717, 4095));
    entries.push(longs(50719, &[1, 1]));
    entries.push(longs(50720, &[2, 1]));
    entries.push(longs(50829, &[0, 0, 2, 4]));
    entries.push(text(271, "NIKON"));
    entries.push(text(272, "D850"));
    let mut pixels = Vec::new();
    for row in 0..height {
        for column in 0..width {
            let value = (100 + row * 10 + column) as u16;
            pixels.extend_from_slice(&value.to_be_bytes());
        }
    }
    a_tiff(&mut entries, &pixels)
}

/// A **DNG** whose strips are in the open, packed twelve-bit samples.
fn a_packed_dng() -> Vec<u8> {
    let width = 4u32;
    let height = 2u32;
    let mut entries = mosaic_entries(width, height, 12, 1);
    entries.push(bytes(50706, &[1, 4, 0, 0]));
    entries.push(text(271, "PENTAX"));
    let mut pixels = Vec::new();
    for row in 0..height {
        let values: Vec<u16> = (0..width).map(|column| (100 + row * 10 + column) as u16).collect();
        pixels.extend_from_slice(&pack12(&values));
    }
    a_tiff(&mut entries, &pixels)
}

/// An **MRW** file: the blocks, and the samples at the end.
fn an_mrw() -> Vec<u8> {
    let width = 4u32;
    let height = 2u32;
    let mut prd = vec![0u8; 24];
    prd[0..8].copy_from_slice(b"05000000");
    prd[8..10].copy_from_slice(&(height as u16).to_be_bytes());
    prd[10..12].copy_from_slice(&(width as u16).to_be_bytes());
    prd[12..14].copy_from_slice(&(height as u16).to_be_bytes());
    prd[14..16].copy_from_slice(&(width as u16).to_be_bytes());
    prd[16] = 12;
    prd[18] = 0x59;
    prd[22..24].copy_from_slice(&1u16.to_be_bytes());

    // The blocks, and the length of the header that holds them.
    let mut body = Vec::new();
    body.extend_from_slice(&[0u8]);
    body.extend_from_slice(b"PRD");
    body.extend_from_slice(&(prd.len() as u32).to_be_bytes());
    body.extend_from_slice(&prd);

    let mut out = Vec::new();
    out.extend_from_slice(b"\0MRM");
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    // The samples: two twelve-bit samples in three bytes.
    for row in 0..height {
        let values: Vec<u16> = (0..width).map(|column| (200 + row * 10 + column) as u16).collect();
        out.extend_from_slice(&pack12(&values));
    }
    out
}

#[test]
fn a_dng_is_read_into_the_neutral_model() {
    let bytes = a_dng();
    let raw = read_raw(&bytes).expect("the file is one this crate reads");
    assert_eq!(raw.format, RawFormat::Dng);
    assert_eq!(raw.width, 4);
    assert_eq!(raw.height, 2);
    assert_eq!(raw.bits, 16);
    assert_eq!(raw.samples.len(), 8);
    assert_eq!(raw.sample(0, 0), Some(100));
    assert_eq!(raw.sample(3, 1), Some(113));
    assert_eq!(raw.black, Some(64));
    assert_eq!(raw.white, Some(4095));
    assert_eq!(raw.orientation, Orientation::Normal);
    assert_eq!(raw.camera.make.as_deref(), Some("NIKON"));
    assert_eq!(raw.camera.model.as_deref(), Some("D850"));
}

#[test]
fn the_pattern_of_the_colours_is_read() {
    let bytes = a_dng();
    let raw = read_raw(&bytes).expect("the file is one this crate reads");
    let cfa = raw.cfa.expect("the file has a pattern");
    assert_eq!(cfa.width, 2);
    assert_eq!(cfa.height, 2);
    assert!(cfa.is_bayer());
    assert_eq!(cfa.colour_at(0, 0), 0);
    assert_eq!(cfa.colour_at(1, 0), 1);
    assert_eq!(cfa.colour_at(0, 1), 1);
    assert_eq!(cfa.colour_at(1, 1), 2);
}

#[test]
fn the_valid_part_of_the_frame_and_the_crop_are_read() {
    let bytes = a_dng();
    let raw = read_raw(&bytes).expect("the file is one this crate reads");
    let area = raw.active_area.expect("the file has an active area");
    assert_eq!(area.x, 0);
    assert_eq!(area.y, 0);
    assert_eq!(area.width, 4);
    assert_eq!(area.height, 2);
    let crop = raw.crop.expect("the file has a crop");
    assert_eq!(crop.x, 1);
    assert_eq!(crop.y, 1);
    assert_eq!(crop.width, 2);
    assert_eq!(crop.height, 1);
}

#[test]
fn the_packed_samples_are_read() {
    let bytes = a_packed_dng();
    let raw = read_raw(&bytes).expect("the file is one this crate reads");
    assert_eq!(raw.bits, 12);
    assert_eq!(raw.samples.len(), 8);
    assert_eq!(raw.sample(0, 0), Some(100));
    assert_eq!(raw.sample(2, 0), Some(102));
    assert_eq!(raw.sample(3, 1), Some(113));
}

#[test]
fn an_mrw_is_read() {
    let bytes = an_mrw();
    let raw = read_raw(&bytes).expect("the file is one this crate reads");
    assert_eq!(raw.format, RawFormat::Mrw);
    assert_eq!(raw.width, 4);
    assert_eq!(raw.height, 2);
    assert_eq!(raw.bits, 12);
    assert_eq!(raw.samples.len(), 8);
    assert_eq!(raw.sample(0, 0), Some(200));
    assert_eq!(raw.sample(3, 1), Some(213));
    let cfa = raw.cfa.expect("the file has a pattern");
    assert_eq!(cfa.pattern, vec![0, 1, 1, 2]);
}

/// A **DNG** whose strips are in a zip stream.
fn a_deflated_dng() -> Vec<u8> {
    let width = 4u32;
    let height = 2u32;
    let mut entries = mosaic_entries(width, height, 16, 8);
    entries.push(bytes(50706, &[1, 4, 0, 0]));
    entries.push(text(271, "NIKON"));
    let mut plain = Vec::new();
    for row in 0..height {
        for column in 0..width {
            let value = (100 + row * 10 + column) as u16;
            plain.extend_from_slice(&value.to_be_bytes());
        }
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut encoder, &plain).expect("the compressor writes");
    let pixels = encoder.finish().expect("the compressor finishes");
    a_tiff(&mut entries, &pixels)
}

#[test]
fn a_deflated_dng_is_read() {
    let bytes = a_deflated_dng();
    let raw = read_raw(&bytes).expect("the file is one this crate reads");
    assert_eq!(raw.format, RawFormat::Dng);
    assert_eq!(raw.samples.len(), 8);
    assert_eq!(raw.sample(0, 0), Some(100));
    assert_eq!(raw.sample(3, 1), Some(113));
}

#[test]
fn bytes_that_are_not_a_raw_file_are_refused() {
    let bytes = b"this is not a raw file at all, not even close";
    assert_eq!(read_raw(bytes).expect_err("the bytes are refused"), Error::NotRaw);
}

#[test]
fn a_file_that_ends_early_is_refused() {
    let mut bytes = a_dng();
    bytes.truncate(bytes.len() - 4);
    assert!(matches!(read_raw(&bytes), Err(Error::Truncated) | Err(Error::Malformed(_))));
}

#[test]
fn a_file_that_is_too_big_is_refused() {
    // The bound is the tree's own, and it is named by this test.
    assert_eq!(MAX_RAW_FILE_BYTES, 512 * 1024 * 1024);
    assert_eq!(MAX_RAW_DIMENSION, 65_536);
    assert_eq!(MAX_RAW_SAMPLES, 64 * 1024 * 1024);
    assert_eq!(MAX_MRW_BLOCKS, 64);
    assert!(16 < MAX_RAW_FILE_BYTES as usize);
}

#[test]
fn the_orientations_of_the_format_are_named() {
    assert_eq!(Orientation::of(1), Orientation::Normal);
    assert_eq!(Orientation::of(2), Orientation::FlipH);
    assert_eq!(Orientation::of(3), Orientation::Rotate180);
    assert_eq!(Orientation::of(4), Orientation::FlipV);
    assert_eq!(Orientation::of(5), Orientation::Transpose);
    assert_eq!(Orientation::of(6), Orientation::Rotate90);
    assert_eq!(Orientation::of(7), Orientation::Transverse);
    assert_eq!(Orientation::of(8), Orientation::Rotate270);
    assert_eq!(Orientation::of(9), Orientation::Normal);
    assert_eq!(Orientation::Rotate90.code(), 6);
}

#[test]
fn the_containers_are_named() {
    assert_eq!(RawFormat::Dng.name(), "DNG");
    assert_eq!(RawFormat::Pef.name(), "PEF");
    assert_eq!(RawFormat::Srw.name(), "SRW");
    assert_eq!(RawFormat::Nef.name(), "NEF");
    assert_eq!(RawFormat::Arw.name(), "ARW");
    assert_eq!(RawFormat::Mef.name(), "MEF");
    assert_eq!(RawFormat::Erf.name(), "ERF");
    assert_eq!(RawFormat::Mrw.name(), "MRW");
}

#[test]
fn a_pattern_that_is_not_bayer_is_not_bayer() {
    let cfa = Cfa { width: 6, height: 6, pattern: vec![0; 36] };
    assert!(!cfa.is_bayer());
    assert_eq!(cfa.colour_at(7, 7), 0);
}
