//! The **layered image file**, read and written.
//!
//! The files the tests build are built **here**, in the test: the tree
//! carries no artwork of any kind, and a test that brought its own
//! picture would break that rule.

use craftkit_psd::{
    Blend, ColourMode, Compression, Document, Error, Image, Layer, MAX_PSD_CHANNELS, MAX_PSD_DIMENSION,
    MAX_PSD_FILE_BYTES, MAX_PSD_LAYERS, MAX_PSD_RESOURCES, Version, read_psd, write_psd,
};
use flate2::Compression as ZlibLevel;
use flate2::write::ZlibEncoder;
use std::io::Write;

/// The **header** of a file.
fn header(version: Version, channels: u16, width: u32, height: u32, depth: u16, mode: u16) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"8BPS");
    out.extend_from_slice(&(if version.is_psb() { 2u16 } else { 1u16 }).to_le_bytes());
    out.extend_from_slice(&[0u8; 6]);
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&depth.to_le_bytes());
    out.extend_from_slice(&mode.to_le_bytes());
    out
}

/// A row of **packed** samples: a run of plain bytes.
fn pack(row: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < row.len() {
        let count = (row.len() - at).min(128);
        out.push((count - 1) as u8);
        out.extend_from_slice(&row[at..at + count]);
        at += count;
    }
    out
}

/// The **picture** of a flat file: the channels, one after the other.
fn flat_picture(channels: &[Vec<u8>], width: u32, height: u32, depth: u16) -> Vec<u8> {
    let mut out = Vec::new();
    let bytes = depth as usize / 8;
    let row_bytes = width as usize * bytes;
    out.extend_from_slice(&0u16.to_le_bytes());
    for channel in channels {
        for row in 0..height as usize {
            let start = row * row_bytes;
            out.extend_from_slice(&channel[start..start + row_bytes]);
        }
    }
    out
}

/// The **packed** picture of a flat file: the length of every row of
/// every channel, and then the rows themselves.
fn packed_picture(channels: &[Vec<u8>], width: u32, height: u32) -> Vec<u8> {
    let mut rows: Vec<Vec<u8>> = Vec::new();
    for channel in channels {
        for row in 0..height as usize {
            let start = row * width as usize;
            rows.push(pack(&channel[start..start + width as usize]));
        }
    }
    let mut out = Vec::new();
    out.extend_from_slice(&1u16.to_le_bytes());
    for row in &rows {
        out.extend_from_slice(&(row.len() as u16).to_le_bytes());
    }
    for row in &rows {
        out.extend_from_slice(row);
    }
    out
}

/// A **file with no layers**: the header, empty sections, and the
/// picture.
fn a_flat_file(
    version: Version,
    channels: &[Vec<u8>],
    width: u32,
    height: u32,
    depth: u16,
    mode: u16,
) -> Vec<u8> {
    let mut out = header(version, channels.len() as u16, width, height, depth, mode);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    match version {
        Version::Psd => out.extend_from_slice(&0u32.to_le_bytes()),
        Version::Psb => out.extend_from_slice(&0u64.to_le_bytes()),
    }
    out.extend_from_slice(&flat_picture(channels, width, height, depth));
    out
}

/// The **record** of one layer, with its channels of samples.
fn a_layer(name: &str, bounds: [i32; 4], channels: &[(i16, Vec<u8>)]) -> (Vec<u8>, Vec<u8>) {
    let mut record = Vec::new();
    for value in bounds {
        record.extend_from_slice(&value.to_le_bytes());
    }
    record.extend_from_slice(&(channels.len() as u16).to_le_bytes());
    for (id, samples) in channels {
        record.extend_from_slice(&id.to_le_bytes());
        record.extend_from_slice(&((samples.len() + 2) as u32).to_le_bytes());
    }
    record.extend_from_slice(b"8BIM");
    record.extend_from_slice(b"norm");
    record.extend_from_slice(&255u8.to_le_bytes());
    record.extend_from_slice(&0u8.to_le_bytes());
    record.extend_from_slice(&0u8.to_le_bytes());
    record.extend_from_slice(&0u8.to_le_bytes());

    // The **extra**: the mask, the blending ranges, the name and no
    // blocks.
    let mut extra = Vec::new();
    extra.extend_from_slice(&0u32.to_le_bytes());
    extra.extend_from_slice(&0u32.to_le_bytes());
    let name_bytes = name.as_bytes();
    extra.push(name_bytes.len() as u8);
    extra.extend_from_slice(name_bytes);
    let padded = (name_bytes.len() + 1).div_ceil(4) * 4;
    extra.extend(std::iter::repeat_n(0u8, padded - 1 - name_bytes.len()));
    record.extend_from_slice(&(extra.len() as u32).to_le_bytes());
    record.extend_from_slice(&extra);

    let mut pixels = Vec::new();
    for (_, samples) in channels {
        pixels.extend_from_slice(&0u16.to_le_bytes());
        pixels.extend_from_slice(samples);
    }
    (record, pixels)
}

/// A **file with one layer**.
fn a_file_with_a_layer() -> Vec<u8> {
    let mut out = header(Version::Psd, 3, 4, 2, 8, 3);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    let (record, pixels) = a_layer("Mark", [0, 0, 2, 4], &[(0, vec![10, 20, 30, 40, 50, 60, 70, 80])]);
    let info = record.len() + pixels.len();
    out.extend_from_slice(&(info as u32).to_le_bytes());
    out.extend_from_slice(&(info as u32).to_le_bytes());
    out.extend_from_slice(&record);
    out.extend_from_slice(&pixels);

    // The **flattened** picture.
    let red = vec![1u8; 8];
    let green = vec![2u8; 8];
    let blue = vec![3u8; 8];
    out.extend_from_slice(&flat_picture(&[red, green, blue], 4, 2, 8));
    out
}

#[test]
fn the_header_is_read() {
    let bytes = a_flat_file(Version::Psd, &[vec![0u8; 4]], 2, 2, 8, 1);
    let document = read_psd(&bytes).expect("the file is one this crate reads");
    assert_eq!(document.version, Version::Psd);
    assert_eq!(document.width, 2);
    assert_eq!(document.height, 2);
    assert_eq!(document.depth, 8);
    assert_eq!(document.colour_mode, ColourMode::Grey);
    assert!(document.layers.is_empty());
}

#[test]
fn the_flat_picture_is_read() {
    let bytes = a_flat_file(Version::Psd, &[vec![7u8; 4], vec![9u8; 4]], 2, 2, 8, 3);
    let document = read_psd(&bytes).expect("the file is one this crate reads");
    let composite = document.composite.expect("the file holds a picture");
    assert_eq!(composite.width, 2);
    assert_eq!(composite.height, 2);
    assert_eq!(composite.channels.len(), 2);
    assert_eq!(composite.channels[0], vec![7u8; 4]);
    assert_eq!(composite.channels[1], vec![9u8; 4]);
}

#[test]
fn a_layer_is_read_with_its_box_and_its_pixels() {
    let bytes = a_file_with_a_layer();
    let document = read_psd(&bytes).expect("the file is one this crate reads");
    assert_eq!(document.layers.len(), 1);
    let layer = &document.layers[0];
    assert_eq!(layer.name, "Mark");
    assert_eq!(layer.bounds.top, 0);
    assert_eq!(layer.bounds.left, 0);
    assert_eq!(layer.bounds.bottom, 2);
    assert_eq!(layer.bounds.right, 4);
    assert_eq!(layer.opacity, 255);
    assert_eq!(layer.blend, Blend::Normal);
    assert!(layer.visible);
    assert!(!layer.clipping);
    let channel = layer.channel(0).expect("the layer has the red channel");
    assert_eq!(channel.samples, vec![10, 20, 30, 40, 50, 60, 70, 80]);
    assert!(layer.channel(1).is_none());
}

#[test]
fn the_packed_compression_is_read() {
    let width = 4u32;
    let height = 2u32;
    let mut out = header(Version::Psd, 1, width, height, 8, 1);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&packed_picture(&[vec![1, 2, 3, 4, 5, 6, 7, 8]], width, height));
    let document = read_psd(&out).expect("the file is one this crate reads");
    let composite = document.composite.expect("the file holds a picture");
    assert_eq!(composite.channels[0], vec![1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn the_zip_compression_is_read() {
    let width = 4u32;
    let height = 2u32;
    let mut out = header(Version::Psd, 1, width, height, 8, 1);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    let plain = vec![1u8, 2, 3, 4, 5, 6, 7, 8];
    let mut encoder = ZlibEncoder::new(Vec::new(), ZlibLevel::default());
    encoder.write_all(&plain).expect("the compressor writes");
    let zipped = encoder.finish().expect("the compressor finishes");
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&zipped);
    let document = read_psd(&out).expect("the file is one this crate reads");
    let composite = document.composite.expect("the file holds a picture");
    assert_eq!(composite.channels[0], plain);
}

#[test]
fn the_large_form_is_read() {
    let bytes = a_flat_file(Version::Psb, &[vec![0u8; 4]], 2, 2, 8, 1);
    let document = read_psd(&bytes).expect("the file is one this crate reads");
    assert_eq!(document.version, Version::Psb);
    assert!(document.version.is_psb());
}

#[test]
fn a_file_that_is_not_one_is_refused() {
    let bytes = b"not a layered image file at all";
    assert_eq!(read_psd(bytes).expect_err("the bytes are refused"), Error::NotPsd);
}

#[test]
fn a_file_that_ends_early_is_refused() {
    let mut bytes = a_flat_file(Version::Psd, &[vec![0u8; 4]], 2, 2, 8, 1);
    bytes.truncate(bytes.len() - 3);
    assert_eq!(read_psd(&bytes).expect_err("the file is refused"), Error::Truncated);
}

#[test]
fn a_depth_that_is_not_read_is_refused() {
    let mut bytes = header(Version::Psd, 1, 2, 2, 32, 1);
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    assert!(matches!(read_psd(&bytes).expect_err("the depth is refused"), Error::Unsupported(_)));
}

#[test]
fn a_compression_that_is_not_read_is_refused() {
    let mut bytes = a_flat_file(Version::Psd, &[vec![0u8; 4]], 2, 2, 8, 1);
    // The **compression** of the picture is the first number of it.
    let at = 26 + 4 + 4 + 4;
    bytes[at..at + 2].copy_from_slice(&9u16.to_le_bytes());
    assert!(matches!(read_psd(&bytes).expect_err("the compression is refused"), Error::Unsupported(_)));
}

#[test]
fn a_picture_that_is_too_wide_is_refused() {
    let bytes = a_flat_file(Version::Psd, &[vec![0u8; 4]], 2, 2, 8, 1);
    let mut big = bytes.clone();
    big[18..22].copy_from_slice(&(MAX_PSD_DIMENSION + 1).to_le_bytes());
    assert!(matches!(read_psd(&big).expect_err("the width is refused"), Error::TooLarge { .. }));
}

#[test]
fn a_flat_file_is_written_and_read_back() {
    let document = Document {
        version: Version::Psd,
        width: 2,
        height: 2,
        depth: 8,
        colour_mode: ColourMode::Rgb,
        layers: Vec::new(),
        composite: Some(Image {
            width: 2,
            height: 2,
            channels: vec![vec![1, 2, 3, 4], vec![5, 6, 7, 8], vec![9, 10, 11, 12]],
        }),
        resources: 0,
    };
    let bytes = write_psd(&document).expect("the document is one this crate writes");
    let back = read_psd(&bytes).expect("the file it wrote is one this crate reads");
    assert_eq!(back.version, Version::Psd);
    assert_eq!(back.width, 2);
    assert_eq!(back.height, 2);
    assert_eq!(back.colour_mode, ColourMode::Rgb);
    let composite = back.composite.expect("the file it wrote holds a picture");
    assert_eq!(composite.channels[0], vec![1, 2, 3, 4]);
    assert_eq!(composite.channels[2], vec![9, 10, 11, 12]);
    assert!(back.layers.is_empty());
}

#[test]
fn the_large_form_is_written_and_read_back() {
    let document = Document {
        version: Version::Psb,
        width: 1,
        height: 1,
        depth: 8,
        colour_mode: ColourMode::Grey,
        layers: Vec::new(),
        composite: Some(Image { width: 1, height: 1, channels: vec![vec![42]] }),
        resources: 0,
    };
    let bytes = write_psd(&document).expect("the document is one this crate writes");
    let back = read_psd(&bytes).expect("the file it wrote is one this crate reads");
    assert_eq!(back.version, Version::Psb);
    let composite = back.composite.expect("the file it wrote holds a picture");
    assert_eq!(composite.channels[0], vec![42]);
}

#[test]
fn the_writer_writes_no_layers() {
    let document = Document {
        version: Version::Psd,
        width: 1,
        height: 1,
        depth: 8,
        colour_mode: ColourMode::Grey,
        layers: vec![Layer {
            name: "Mark".to_string(),
            bounds: crate_bounds(),
            opacity: 255,
            blend: Blend::Normal,
            visible: true,
            clipping: false,
            channels: Vec::new(),
        }],
        composite: Some(Image { width: 1, height: 1, channels: vec![vec![7]] }),
        resources: 3,
    };
    let bytes = write_psd(&document).expect("the document is one this crate writes");
    let back = read_psd(&bytes).expect("the file it wrote is one this crate reads");
    assert!(back.layers.is_empty());
    assert_eq!(back.resources, 0);
}

/// The **box** of a layer in the writer's test.
fn crate_bounds() -> craftkit_psd::Rect {
    craftkit_psd::Rect { top: 0, left: 0, bottom: 1, right: 1 }
}

#[test]
fn a_document_without_a_picture_is_refused() {
    let document = Document {
        version: Version::Psd,
        width: 1,
        height: 1,
        depth: 8,
        colour_mode: ColourMode::Grey,
        layers: Vec::new(),
        composite: None,
        resources: 0,
    };
    assert!(matches!(write_psd(&document).expect_err("the document is refused"), Error::Unsupported(_)));
}

#[test]
fn a_picture_whose_channels_do_not_match_its_mode_is_refused() {
    let document = Document {
        version: Version::Psd,
        width: 1,
        height: 1,
        depth: 8,
        colour_mode: ColourMode::Rgb,
        layers: Vec::new(),
        composite: Some(Image { width: 1, height: 1, channels: vec![vec![1], vec![2]] }),
        resources: 0,
    };
    assert!(matches!(write_psd(&document).expect_err("the document is refused"), Error::Malformed(_)));
}

#[test]
fn a_mode_that_needs_colour_mode_data_is_refused() {
    let document = Document {
        version: Version::Psd,
        width: 1,
        height: 1,
        depth: 8,
        colour_mode: ColourMode::Indexed,
        layers: Vec::new(),
        composite: Some(Image { width: 1, height: 1, channels: vec![vec![1]] }),
        resources: 0,
    };
    assert!(matches!(write_psd(&document).expect_err("the document is refused"), Error::Unsupported(_)));
}

#[test]
fn a_channel_that_is_the_wrong_size_is_refused() {
    let document = Document {
        version: Version::Psd,
        width: 2,
        height: 2,
        depth: 8,
        colour_mode: ColourMode::Grey,
        layers: Vec::new(),
        composite: Some(Image { width: 2, height: 2, channels: vec![vec![1, 2, 3]] }),
        resources: 0,
    };
    assert!(matches!(write_psd(&document).expect_err("the document is refused"), Error::Malformed(_)));
}

#[test]
fn the_compression_of_the_format_is_named() {
    assert_eq!(Compression::of(0), Compression::Raw);
    assert_eq!(Compression::of(1), Compression::Rle);
    assert_eq!(Compression::of(2), Compression::Zip);
    assert_eq!(Compression::of(3), Compression::ZipPrediction);
    assert_eq!(Compression::of(9), Compression::Unknown(9));
}

#[test]
fn the_colour_modes_of_the_format_are_named() {
    assert_eq!(ColourMode::of(0), ColourMode::Bitmap);
    assert_eq!(ColourMode::of(1), ColourMode::Grey);
    assert_eq!(ColourMode::of(2), ColourMode::Indexed);
    assert_eq!(ColourMode::of(3), ColourMode::Rgb);
    assert_eq!(ColourMode::of(4), ColourMode::Cmyk);
    assert_eq!(ColourMode::of(7), ColourMode::Multichannel);
    assert_eq!(ColourMode::of(8), ColourMode::Duotone);
    assert_eq!(ColourMode::of(9), ColourMode::Lab);
    assert_eq!(ColourMode::of(11), ColourMode::Unknown(11));
}

#[test]
fn the_bounds_of_the_crate_are_the_bounds_it_publishes() {
    assert_eq!(MAX_PSD_FILE_BYTES, 256 * 1024 * 1024);
    assert_eq!(MAX_PSD_DIMENSION, 300_000);
    assert_eq!(MAX_PSD_CHANNELS, 56);
    assert_eq!(MAX_PSD_LAYERS, 4096);
    assert_eq!(MAX_PSD_RESOURCES, 4096);
}
