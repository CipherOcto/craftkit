//! The **images of a page** are exported, and what is exported is what
//! the page holds.
//!
//! A JPEG is written as it is, every other image is decoded and written
//! as a PNG, and an image whose samples are not colours is not exported
//! at all: the tree does not write a picture it has not read.

use craftkit_plugin_pdf::MAX_PDF_IMAGE_PIXELS;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_pdf::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the pdf battery.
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

/// A **directory** of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-imageexport-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// The **bytes** of a JPEG: the tree writes them as they are, and it
/// does not read them.
fn jpeg_bytes() -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&[0xff, 0xd8, 0xff, 0xe0]);
    bytes.extend_from_slice(b"a picture that is not read");
    bytes.extend_from_slice(&[0xff, 0xd9]);
    bytes
}

/// A file with **two pages** of images.
///
/// The first page holds a gray image, a red-green-blue one, an image
/// whose samples are an index into a palette, and a form — and the form
/// holds a gray image of its own. The second page holds a JPEG.
fn a_file() -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    let content = "q 100 0 0 100 0 0 cm /Im1 Do Q";
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 10 0 R] /Count 2 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
             /Resources << /XObject << /Im1 5 0 R /Im2 6 0 R /Im3 7 0 R /Fm1 8 0 R >> >> >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    // The **gray image**: four by four, and every pixel of it is white.
    offsets.push(file.len());
    file.extend_from_slice(
        b"5 0 obj\n<< /Type /XObject /Subtype /Image /Width 4 /Height 4 \
          /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 16 >>\nstream\n",
    );
    file.extend_from_slice(&[0xff; 16]);
    file.extend_from_slice(b"\nendstream\nendobj\n");
    // The **red, green and blue image**: two pixels, one red and one
    // green.
    offsets.push(file.len());
    file.extend_from_slice(
        b"6 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 1 \
          /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length 6 >>\nstream\n",
    );
    file.extend_from_slice(&[0xff, 0x00, 0x00, 0x00, 0xff, 0x00]);
    file.extend_from_slice(b"\nendstream\nendobj\n");
    // The **indexed image**: its samples are indexes, and not colours.
    offsets.push(file.len());
    file.extend_from_slice(
        b"7 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 1 \
          /ColorSpace /Indexed /BitsPerComponent 8 /Length 2 >>\nstream\n",
    );
    file.extend_from_slice(&[0x00, 0x01]);
    file.extend_from_slice(b"\nendstream\nendobj\n");
    // The **form**, and the image it draws.
    offsets.push(file.len());
    file.extend_from_slice(
        b"8 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
          /Resources << /XObject << /Im4 9 0 R >> >> >>\nendobj\n",
    );
    // The **gray image of the form**: two by two, and every pixel of it
    // is black.
    offsets.push(file.len());
    file.extend_from_slice(
        b"9 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 2 \
          /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 4 >>\nstream\n",
    );
    file.extend_from_slice(&[0x00; 4]);
    file.extend_from_slice(b"\nendstream\nendobj\n");
    // The **second page**, and the JPEG it holds.
    offsets.push(file.len());
    file.extend_from_slice(
        b"10 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] \
          /Resources << /XObject << /Im5 11 0 R >> >> >>\nendobj\n",
    );
    // The **JPEG**: the bytes of it are written as they are.
    let jpeg = jpeg_bytes();
    offsets.push(file.len());
    file.extend_from_slice(
        format!(
            "11 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 1 \
             /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpeg.len()
        )
        .as_bytes(),
    );
    file.extend_from_slice(&jpeg);
    file.extend_from_slice(b"\nendstream\nendobj\n");
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 12\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 12 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load a file into the document, and give the **pages** it holds.
fn load(session: &mut Session, name: &str) -> (Vec<u64>, String) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let pages = session
        .document()
        .walk()
        .filter(|node| {
            node.data["entries"]
                .as_array()
                .map(|entries| {
                    entries.iter().any(|entry| {
                        let Some(pair) = entry.as_array() else { return false };
                        pair.first().and_then(|key| key.as_str()) == Some("Type")
                            && pair.get(1).and_then(|value| value.as_str()) == Some("Page")
                    })
                })
                .unwrap_or(false)
        })
        .map(|node| node.id)
        .collect();
    (pages, directory)
}

/// The **pixels** of a PNG file.
fn pixels_of(path: &str) -> (u32, u32, u8, Vec<u8>) {
    let bytes = std::fs::read(path).expect("the file is there");
    let limits = craftkit_png::Limits::default();
    let picture = craftkit_png::read(&bytes, &limits).expect("the file is a picture");
    (picture.width, picture.height, picture.channels, picture.samples)
}

/// The images of the first page are exported, and the image of the form
/// is one of them.
#[test]
fn the_images_of_a_page_are_exported() {
    let mut session = session();
    let (pages, directory) = load(&mut session, "images");
    let into = format!("{directory}/out");
    let outcome = session
        .execute("pdf.images.export", &json!({ "page": pages[0], "directory": into }))
        .expect("the images are exported");
    let exported = outcome.data["exported"].as_array().expect("the images are listed");
    assert_eq!(exported.len(), 3, "three images are exported: {outcome:?}");
    // The **name** of a file is derived: the page and the number of the
    // image on that page.
    let names: Vec<String> =
        exported.iter().map(|entry| entry["file"].as_str().unwrap_or_default().to_string()).collect();
    assert!(
        names.iter().any(|name| name.ends_with("page_1_image_1.png")),
        "the gray image is the first: {names:?}"
    );
    assert!(
        names.iter().any(|name| name.ends_with("page_1_image_4.png")),
        "and the image of the form is the fourth: {names:?}"
    );
    // The **gray image**: four by four, and every pixel of it is white.
    let gray = names.iter().find(|name| name.ends_with("page_1_image_1.png")).expect("it is there");
    let (width, height, channels, samples) = pixels_of(gray);
    assert_eq!((width, height, channels), (4, 4, 4), "and it is four by four: {gray}");
    assert!(
        samples.chunks(4).all(|pixel| pixel == [0xff, 0xff, 0xff, 0xff]),
        "and every pixel of it is white: {samples:?}"
    );
}

/// The **red, green and blue** of an image are the colours it holds.
#[test]
fn the_colours_of_an_image_are_the_colours_it_holds() {
    let mut session = session();
    let (pages, directory) = load(&mut session, "colours");
    let into = format!("{directory}/out");
    let outcome = session
        .execute("pdf.images.export", &json!({ "page": pages[0], "directory": into }))
        .expect("the images are exported");
    let exported = outcome.data["exported"].as_array().expect("the images are listed");
    let rgb = exported
        .iter()
        .find(|entry| entry["file"].as_str().unwrap_or_default().ends_with("page_1_image_2.png"))
        .expect("the picture is there");
    let path = rgb["file"].as_str().expect("it has a file");
    let (width, height, channels, samples) = pixels_of(path);
    assert_eq!((width, height, channels), (2, 1, 4), "and it is two by one: {path}");
    assert_eq!(
        &samples[0..8],
        &[0xff, 0x00, 0x00, 0xff, 0x00, 0xff, 0x00, 0xff],
        "and the pixels are red and green: {samples:?}"
    );
}

/// An image whose samples are **not colours** is not exported, and the
/// report says why.
#[test]
fn an_image_whose_samples_are_not_colours_is_not_exported() {
    let mut session = session();
    let (pages, directory) = load(&mut session, "indexed");
    let into = format!("{directory}/out");
    let outcome = session
        .execute("pdf.images.export", &json!({ "page": pages[0], "directory": into }))
        .expect("the images are exported");
    let skipped = outcome.data["skipped"].as_array().expect("the images are listed");
    assert_eq!(skipped.len(), 1, "one image is not exported: {outcome:?}");
    let reason = skipped[0]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("not colours"), "and the report says why: {reason}");
}

/// A **JPEG** is written as it is: byte for byte.
#[test]
fn a_jpeg_is_written_as_it_is() {
    let mut session = session();
    let (pages, directory) = load(&mut session, "jpeg");
    let into = format!("{directory}/out");
    let outcome = session
        .execute("pdf.images.export", &json!({ "page": pages[1], "directory": into }))
        .expect("the images are exported");
    let exported = outcome.data["exported"].as_array().expect("the images are listed");
    assert_eq!(exported.len(), 1, "one image is exported: {outcome:?}");
    let path = exported[0]["file"].as_str().expect("it has a file");
    assert!(path.ends_with("page_2_image_1.jpg"), "and it is a JPEG: {path}");
    let bytes = std::fs::read(path).expect("the file is there");
    assert_eq!(bytes, jpeg_bytes(), "and it is the bytes of the page: {bytes:?}");
}

/// Every page of the document is exported when no page is named.
#[test]
fn every_page_is_exported_when_no_page_is_named() {
    let mut session = session();
    let (_pages, directory) = load(&mut session, "every");
    let into = format!("{directory}/out");
    let outcome =
        session.execute("pdf.images.export", &json!({ "directory": into })).expect("the images are exported");
    let exported = outcome.data["exported"].as_array().expect("the images are listed");
    assert_eq!(exported.len(), 4, "four images are exported: {outcome:?}");
    let pages: Vec<i64> = exported.iter().filter_map(|entry| entry["page"].as_i64()).collect();
    assert_eq!(pages, vec![1, 1, 1, 2], "and they are of both pages: {pages:?}");
}

/// A file whose page draws an **image** that claims more pixels than
/// the battery reads.
fn a_file_over_the_pixel_bound() -> Vec<u8> {
    let width = 8192u64;
    let height = MAX_PDF_IMAGE_PIXELS / width + 1;
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    let content = "q 100 0 0 100 0 0 cm /Im1 Do Q";
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
             /Resources << /XObject << /Im1 5 0 R >> >> >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
        (
            5,
            format!(
                "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
                 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 1 >>\nstream\nx\nendstream"
            ),
        ),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 6\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// An image past the pixel bound is **not exported**, and the report
/// names the bound.
#[test]
fn an_image_over_the_pixel_bound_is_not_exported_and_says_so() {
    let mut session = session();
    let directory = directory("overpixels");
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file_over_the_pixel_bound()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let page = session
        .document()
        .walk()
        .find(|node| {
            node.data["entries"]
                .as_array()
                .map(|entries| {
                    entries.iter().any(|entry| {
                        let Some(pair) = entry.as_array() else { return false };
                        pair.first().and_then(|key| key.as_str()) == Some("Type")
                            && pair.get(1).and_then(|value| value.as_str()) == Some("Page")
                    })
                })
                .unwrap_or(false)
        })
        .map(|node| node.id)
        .expect("the page is there");
    let out = format!("{directory}/out");
    let outcome = session
        .execute("pdf.images.export", &json!({ "page": page, "directory": out }))
        .expect("the images are exported");
    let exported = outcome.data["exported"].as_array().expect("the images are listed");
    assert!(exported.is_empty(), "nothing is exported: {outcome:?}");
    let skipped = outcome.data["skipped"].as_array().expect("the images are listed");
    assert_eq!(skipped.len(), 1, "one image is not exported: {outcome:?}");
    let reason = skipped[0]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("pixels"), "the report names the bound: {reason}");
    assert!(reason.contains(&MAX_PDF_IMAGE_PIXELS.to_string()), "and the limit's number: {reason}");
}
