//! The **TIFF** container, read and written.
//!
//! A picture written out by the tree is a picture read back by it: the
//! round trip is the test, and it is the test the format is worth.
//!
//! The files the tests build are built **here**, in the test, out of
//! the tree's own writer and a few numbers — the tree carries no
//! artwork of any kind, and a test that brought its own picture would
//! break that rule.

use craftkit_tiff::{
    ByteOrder, Error, FieldType, MAX_TIFF_CHUNKS, MAX_TIFF_DEPTH, MAX_TIFF_DIRECTORIES, MAX_TIFF_ENTRIES,
    MAX_TIFF_PIXELS, MAX_TIFF_VALUE_BYTES, Raster, Tiff, Value, WriteOptions, write,
};

/// A raster of that size, with the samples counting up.
fn raster_of(width: u32, height: u32, channels: u8) -> Raster {
    let count = width as usize * height as usize * channels as usize;
    Raster::new(width, height, channels, (0..count).map(|index| (index % 251) as u8).collect())
}

/// A classic little-endian file with the directories given.
///
/// Every directory is a table of entries, and the tables are written
/// one after another: the table first, and then the values that do not
/// fit beside their entries. The file says where the next directory
/// of the chain is, and the answer is the place of the table that
/// follows.
///
/// The **places** of the directories are answered too, so that a test
/// may point a directory at another one.
fn file_of_directories(directories: &[Vec<(u16, Value)>]) -> (Vec<u8>, Vec<u64>) {
    let order = ByteOrder::Little;
    // The **layout**: the table of each directory, and the values that
    // follow it. The places are worked out first, because a directory
    // may point at another one.
    let mut places: Vec<u64> = Vec::with_capacity(directories.len());
    let mut at = 8u64;
    for entries in directories {
        places.push(at);
        let table = 2 + entries.len() as u64 * 12 + 4;
        let mut values = 0u64;
        for (_, value) in entries {
            let mut bytes = Vec::new();
            value.encode(order, &mut bytes);
            if bytes.len() <= 4 {
                continue;
            }
            if (at + table + values) % 2 == 1 {
                values += 1;
            }
            values += bytes.len() as u64;
        }
        at += table + values;
    }
    // And the file itself.
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for (index, entries) in directories.iter().enumerate() {
        let table_at = places[index];
        while out.len() as u64 != table_at {
            out.push(0);
        }
        let table_size = 2 + entries.len() as u64 * 12 + 4;
        let mut values_at = table_at + table_size;
        let mut offsets: Vec<u64> = Vec::with_capacity(entries.len());
        let mut bodies: Vec<(u64, Vec<u8>)> = Vec::with_capacity(entries.len());
        for (_, value) in entries {
            let mut bytes = Vec::new();
            value.encode(order, &mut bytes);
            if bytes.len() <= 4 {
                offsets.push(0);
                continue;
            }
            if values_at % 2 == 1 {
                values_at += 1;
            }
            offsets.push(values_at);
            let length = bytes.len() as u64;
            bodies.push((values_at, bytes));
            values_at += length;
        }
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        for (at, (tag, value)) in entries.iter().enumerate() {
            out.extend_from_slice(&tag.to_le_bytes());
            out.extend_from_slice(&value.field_type().code().to_le_bytes());
            out.extend_from_slice(&(value.count() as u32).to_le_bytes());
            if offsets[at] == 0 {
                let mut inline = Vec::new();
                value.encode(order, &mut inline);
                inline.resize(4, 0);
                out.extend_from_slice(&inline);
            } else {
                out.extend_from_slice(&(offsets[at] as u32).to_le_bytes());
            }
        }
        let next = places.get(index + 1).copied().unwrap_or(0);
        out.extend_from_slice(&(next as u32).to_le_bytes());
        for (at, body) in bodies {
            let at = at as usize;
            while out.len() < at {
                out.push(0);
            }
            out.extend_from_slice(&body);
        }
    }
    out[4..8].copy_from_slice(&(places[0] as u32).to_le_bytes());
    (out, places)
}

/// A classic little-endian file whose directories **nest**: each one
/// names the directory under it, and the chain of them is as deep as
/// the caller says.
fn nested_file(depth: usize) -> Vec<u8> {
    let mut places: Vec<u64> = Vec::with_capacity(depth);
    let mut at = 8u64;
    for _ in 0..depth {
        places.push(at);
        at += 2 + 2 * 12 + 4;
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for (index, _) in places.iter().enumerate() {
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&craftkit_tiff::tags::IMAGE_WIDTH.to_le_bytes());
        out.extend_from_slice(&FieldType::Long.code().to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&craftkit_tiff::tags::SUB_IFDS.to_le_bytes());
        out.extend_from_slice(&FieldType::Long.code().to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        let next = places.get(index + 1).copied().unwrap_or(0);
        out.extend_from_slice(&(next as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out[4..8].copy_from_slice(&(places[0] as u32).to_le_bytes());
    out
}

/// A classic little-endian file with one directory.
fn file_of(entries: &[(u16, Value)]) -> Vec<u8> {
    file_of_directories(&[entries.to_vec()]).0
}

/// The entries of a picture of that size.
fn entries_of(width: u32, height: u32, channels: u16) -> Vec<(u16, Value)> {
    vec![
        (craftkit_tiff::tags::IMAGE_WIDTH, Value::Long(vec![width])),
        (craftkit_tiff::tags::IMAGE_LENGTH, Value::Long(vec![height])),
        (craftkit_tiff::tags::BITS_PER_SAMPLE, Value::Short(vec![8; channels as usize])),
        (craftkit_tiff::tags::COMPRESSION, Value::Short(vec![1])),
        (craftkit_tiff::tags::PHOTOMETRIC, Value::Short(vec![if channels == 1 { 1 } else { 2 }])),
        (craftkit_tiff::tags::SAMPLES_PER_PIXEL, Value::Short(vec![channels])),
        (craftkit_tiff::tags::PLANAR_CONFIGURATION, Value::Short(vec![1])),
        (craftkit_tiff::tags::STRIP_OFFSETS, Value::Long(vec![0])),
        (craftkit_tiff::tags::STRIP_BYTE_COUNTS, Value::Long(vec![0])),
    ]
}

/// A picture written out and read back is the picture that went in.
#[test]
fn a_picture_written_out_is_read_back() {
    let raster = raster_of(5, 4, 3);
    let bytes = write(&raster, &WriteOptions::default()).expect("the picture is written");
    let tiff = Tiff::read(&bytes).expect("the file is read");
    assert!(!tiff.big, "the file is a classic one");
    assert_eq!(tiff.directories.len(), 1, "there is one directory: {:?}", tiff.directories.len());
    let image = tiff.image(0).expect("the picture is there");
    assert_eq!(image.width, 5, "the width is the width");
    assert_eq!(image.height, 4, "the height is the height");
    assert_eq!(image.samples_per_pixel, 3, "three samples a pixel");
    let read = image.decode(&bytes).expect("the pixels are read");
    assert_eq!(read.samples, raster.samples, "the pixels are the pixels");
}

/// The **BigTIFF** file is read and written too.
#[test]
fn a_big_tiff_is_read_back() {
    let raster = raster_of(3, 2, 1);
    let options = WriteOptions { big: true, ..WriteOptions::default() };
    let bytes = write(&raster, &options).expect("the picture is written");
    let tiff = Tiff::read(&bytes).expect("the file is read");
    assert!(tiff.big, "the file is a BigTIFF");
    let image = tiff.image(0).expect("the picture is there");
    let read = image.decode(&bytes).expect("the pixels are read");
    assert_eq!(read.samples, raster.samples, "the pixels are the pixels");
}

/// The **big-endian** file is read and written too.
#[test]
fn a_big_endian_file_is_read_back() {
    let raster = raster_of(4, 3, 4);
    let options = WriteOptions { order: ByteOrder::Big, ..WriteOptions::default() };
    let bytes = write(&raster, &options).expect("the picture is written");
    let tiff = Tiff::read(&bytes).expect("the file is read");
    assert_eq!(tiff.order, ByteOrder::Big, "the file says which way round it is");
    let image = tiff.image(0).expect("the picture is there");
    let read = image.decode(&bytes).expect("the pixels are read");
    assert_eq!(read.samples, raster.samples, "the pixels are the pixels");
}

/// Bytes that are not a TIFF file are refused by name.
#[test]
fn a_file_that_is_not_a_tiff_is_refused() {
    let error = Tiff::read(b"not a tiff at all").expect_err("the file is refused");
    assert!(matches!(error, Error::NotTiff), "the refusal says what it is: {error}");
    assert!(!Tiff::is_tiff(b"not a tiff at all"), "and it is not one");
}

/// A file that **ends** in the middle of something is refused.
#[test]
fn a_file_that_ends_early_is_refused() {
    let raster = raster_of(4, 4, 3);
    let bytes = write(&raster, &WriteOptions::default()).expect("the picture is written");
    let cut = &bytes[..bytes.len() / 2];
    let error = Tiff::read(cut).expect_err("the file is refused");
    assert!(matches!(error, Error::Truncated(_)), "the refusal says where it ends: {error}");
}

/// The **chain** of directories is walked: the second directory of the
/// file is read as well as the first.
#[test]
fn the_chain_of_directories_is_walked() {
    let mut first = entries_of(2, 2, 1);
    first.push((craftkit_tiff::tags::DOCUMENT_NAME, Value::Ascii("first".to_string())));
    let mut second = entries_of(2, 2, 1);
    second.push((craftkit_tiff::tags::DOCUMENT_NAME, Value::Ascii("second".to_string())));
    let (file, _) = file_of_directories(&[first, second]);
    let tiff = Tiff::read(&file).expect("the file is read");
    assert_eq!(tiff.directories.len(), 2, "there are two directories: {:?}", tiff.directories.len());
    assert_eq!(
        tiff.directories[1].text(craftkit_tiff::tags::DOCUMENT_NAME),
        Some("second"),
        "and the second is the second"
    );
}

/// A value that does **not fit** beside its entry is read from where
/// the entry says it is.
#[test]
fn a_value_beside_no_entry_is_read() {
    let entries = vec![
        (craftkit_tiff::tags::IMAGE_WIDTH, Value::Long(vec![7])),
        (craftkit_tiff::tags::IMAGE_LENGTH, Value::Long(vec![9])),
        (craftkit_tiff::tags::DOCUMENT_NAME, Value::Ascii("a long name indeed".to_string())),
    ];
    let bytes = file_of(&entries);
    let tiff = Tiff::read(&bytes).expect("the file is read");
    let directory = &tiff.directories[0];
    assert_eq!(
        directory.text(craftkit_tiff::tags::DOCUMENT_NAME),
        Some("a long name indeed"),
        "the text is the text"
    );
}

/// The **Exif** and **GPS** pointers are followed.
#[test]
fn the_exif_and_gps_pointers_are_followed() {
    let exif = vec![(craftkit_tiff::tags::DOCUMENT_NAME, Value::Ascii("exif".to_string()))];
    let gps = vec![(craftkit_tiff::tags::DOCUMENT_NAME, Value::Ascii("gps".to_string()))];
    let mut first = entries_of(1, 1, 1);
    first.push((craftkit_tiff::tags::EXIF_IFD, Value::Long(vec![0])));
    first.push((craftkit_tiff::tags::GPS_IFD, Value::Long(vec![0])));
    // The places of the directories are the same whether the pointers
    // are there or not: the pointers are longs either way.
    let (_, places) = file_of_directories(&[first.clone(), exif.clone(), gps.clone()]);
    let mut pointed = first.clone();
    let exif_at = pointed.len() - 2;
    let gps_at = pointed.len() - 1;
    pointed[exif_at] = (craftkit_tiff::tags::EXIF_IFD, Value::Long(vec![places[1] as u32]));
    pointed[gps_at] = (craftkit_tiff::tags::GPS_IFD, Value::Long(vec![places[2] as u32]));
    let (file, _) = file_of_directories(&[pointed, exif, gps]);
    let tiff = Tiff::read(&file).expect("the file is read");
    let directory = &tiff.directories[0];
    let exif_directory = directory.exif.as_ref().expect("the Exif directory is there");
    assert_eq!(
        exif_directory.text(craftkit_tiff::tags::DOCUMENT_NAME),
        Some("exif"),
        "the Exif directory is read"
    );
    let gps_directory = directory.gps.as_ref().expect("the GPS directory is there");
    assert_eq!(
        gps_directory.text(craftkit_tiff::tags::DOCUMENT_NAME),
        Some("gps"),
        "the GPS directory is read"
    );
}

/// A picture in **several strips** is read back whole.
#[test]
fn a_picture_of_several_strips_is_read_back() {
    let raster = raster_of(4, 5, 3);
    let options = WriteOptions { rows_per_strip: 2, ..WriteOptions::default() };
    let bytes = write(&raster, &options).expect("the picture is written");
    let tiff = Tiff::read(&bytes).expect("the file is read");
    let image = tiff.image(0).expect("the picture is there");
    assert_eq!(image.chunks.len(), 3, "five rows in strips of two is three pieces: {:?}", image.chunks);
    let read = image.decode(&bytes).expect("the pixels are read");
    assert_eq!(read.samples, raster.samples, "the pixels are the pixels");
}

/// A file with an entry whose **type** the tree does not know is read
/// and not refused: the entry is skipped and the rest of the file is
/// read.
#[test]
fn a_file_with_an_unknown_tag_is_read() {
    let mut entries = entries_of(2, 2, 1);
    entries.push((craftkit_tiff::tags::STRIP_OFFSETS, Value::Long(vec![0])));
    entries.push((craftkit_tiff::tags::STRIP_BYTE_COUNTS, Value::Long(vec![0])));
    // An entry of a type the format does not have: 99 is nothing.
    entries.push((60000, Value::Short(vec![1])));
    let mut bytes = file_of(&entries);
    // The type of the last entry is 99, which is not a type.
    let count = entries.len() as u16;
    let at = 8 + 2 + (count as usize - 1) * 12 + 2;
    bytes[at..at + 2].copy_from_slice(&99u16.to_le_bytes());
    let tiff = Tiff::read(&bytes).expect("the file is read");
    assert_eq!(tiff.directories.len(), 1, "the file is read: {:?}", tiff.directories.len());
    assert_eq!(
        tiff.directories[0].number(craftkit_tiff::tags::IMAGE_WIDTH),
        Some(2.0),
        "and the picture in it is read"
    );
}

/// A file whose directories **nest** past the depth is refused by
/// name.
#[test]
fn a_file_past_the_depth_bound_is_refused() {
    let bytes = nested_file(MAX_TIFF_DEPTH + 2);
    let error = Tiff::read(&bytes).expect_err("the file is refused");
    assert!(matches!(error, Error::Limit(_)), "the refusal names the bound: {error}");
}

/// A file with **more directories** than the bound allows is refused by
/// name.
#[test]
fn a_file_past_the_directory_bound_is_refused() {
    let mut directories = Vec::new();
    for _ in 0..=MAX_TIFF_DIRECTORIES {
        directories.push(vec![(craftkit_tiff::tags::DOCUMENT_NAME, Value::Ascii("x".to_string()))]);
    }
    let (bytes, _) = file_of_directories(&directories);
    let error = Tiff::read(&bytes).expect_err("the file is refused");
    assert!(matches!(error, Error::Limit(_)), "the refusal names the bound: {error}");
}

/// A directory with **more entries** than the bound allows is cut at
/// the bound and not refused: the entries that are read are the
/// entries there are.
#[test]
fn a_directory_past_the_entry_bound_is_cut() {
    let mut entries = entries_of(2, 2, 1);
    for _ in 0..MAX_TIFF_ENTRIES {
        entries.push((craftkit_tiff::tags::DOCUMENT_NAME, Value::Ascii("y".to_string())));
    }
    let bytes = file_of(&entries);
    let tiff = Tiff::read(&bytes).expect("the file is read");
    assert_eq!(
        tiff.directories[0].number(craftkit_tiff::tags::IMAGE_WIDTH),
        Some(2.0),
        "the picture in it is read"
    );
    assert!(
        tiff.directories[0].entries.len() <= MAX_TIFF_ENTRIES,
        "and the entries are cut at the bound: {}",
        tiff.directories[0].entries.len()
    );
}

/// A picture of **more pieces** than the bound allows is refused by
/// name.
#[test]
fn a_picture_past_the_piece_bound_is_refused() {
    let strips = MAX_TIFF_CHUNKS + 1;
    let mut entries = vec![
        (craftkit_tiff::tags::IMAGE_WIDTH, Value::Long(vec![1])),
        (craftkit_tiff::tags::IMAGE_LENGTH, Value::Long(vec![strips as u32])),
        (craftkit_tiff::tags::BITS_PER_SAMPLE, Value::Short(vec![8])),
        (craftkit_tiff::tags::COMPRESSION, Value::Short(vec![1])),
        (craftkit_tiff::tags::PHOTOMETRIC, Value::Short(vec![1])),
        (craftkit_tiff::tags::SAMPLES_PER_PIXEL, Value::Short(vec![1])),
        (craftkit_tiff::tags::ROWS_PER_STRIP, Value::Long(vec![1])),
        (craftkit_tiff::tags::STRIP_OFFSETS, Value::Long(vec![0; strips])),
        (craftkit_tiff::tags::STRIP_BYTE_COUNTS, Value::Long(vec![0; strips])),
    ];
    let last = entries.len() - 1;
    entries[last] = (craftkit_tiff::tags::STRIP_BYTE_COUNTS, Value::Long(vec![0; strips]));
    let bytes = file_of(&entries);
    let tiff = Tiff::read(&bytes).expect("the file is read");
    let error = tiff.image(0).expect_err("the picture is refused");
    assert!(matches!(error, Error::Limit(_)), "the refusal names the bound: {error}");
}

/// The **bytes** of the values of a file are past the bound when the
/// file says so, and the file is refused.
#[test]
fn a_file_past_the_value_bound_is_refused() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"II");
    bytes.extend_from_slice(&42u16.to_le_bytes());
    bytes.extend_from_slice(&8u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&craftkit_tiff::tags::DOCUMENT_NAME.to_le_bytes());
    bytes.extend_from_slice(&FieldType::Ascii.code().to_le_bytes());
    bytes.extend_from_slice(&u32::MAX.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    let error = Tiff::read(&bytes).expect_err("the file is refused");
    assert!(matches!(error, Error::Limit(_)), "the refusal names the bound: {error}");
    assert!(error.to_string().contains("value bytes"), "and the refusal says which bound: {error}");
    assert!(bytes.len() < MAX_TIFF_VALUE_BYTES, "and the file is small: {}", bytes.len());
}

/// The **pixels** of a picture are past the bound when the picture says
/// so, and the picture is refused.
#[test]
fn a_picture_past_the_pixel_bound_is_refused() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"II");
    bytes.extend_from_slice(&42u16.to_le_bytes());
    bytes.extend_from_slice(&8u32.to_le_bytes());
    bytes.extend_from_slice(&4u16.to_le_bytes());
    bytes.extend_from_slice(&craftkit_tiff::tags::IMAGE_WIDTH.to_le_bytes());
    bytes.extend_from_slice(&FieldType::Long.code().to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&u32::MAX.to_le_bytes());
    bytes.extend_from_slice(&craftkit_tiff::tags::IMAGE_LENGTH.to_le_bytes());
    bytes.extend_from_slice(&FieldType::Long.code().to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&u32::MAX.to_le_bytes());
    bytes.extend_from_slice(&craftkit_tiff::tags::STRIP_OFFSETS.to_le_bytes());
    bytes.extend_from_slice(&FieldType::Long.code().to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&craftkit_tiff::tags::STRIP_BYTE_COUNTS.to_le_bytes());
    bytes.extend_from_slice(&FieldType::Long.code().to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    let tiff = Tiff::read(&bytes).expect("the file is read");
    let image = tiff.image(0).expect("the picture is there");
    let error = image.decode(&bytes).expect_err("the picture is refused");
    assert!(matches!(error, Error::Limit(_)), "the refusal names the bound: {error}");
    assert!(error.to_string().contains("pixel count"), "and says which bound: {error}");
    assert!(image.pixels() > MAX_TIFF_PIXELS, "and the picture is past the bound: {}", image.pixels());
}

/// A picture whose samples are **not eight bits** is refused by name.
#[test]
fn a_picture_of_sixteen_bits_is_refused() {
    let mut entries = entries_of(2, 2, 1);
    entries.retain(|(tag, _)| *tag != craftkit_tiff::tags::BITS_PER_SAMPLE);
    entries.push((craftkit_tiff::tags::BITS_PER_SAMPLE, Value::Short(vec![16])));
    let bytes = file_of(&entries);
    let tiff = Tiff::read(&bytes).expect("the file is read");
    let image = tiff.image(0).expect("the picture is there");
    let error = image.decode(&bytes).expect_err("the picture is refused");
    assert!(error.to_string().contains("eight bits"), "the refusal says why: {error}");
}
