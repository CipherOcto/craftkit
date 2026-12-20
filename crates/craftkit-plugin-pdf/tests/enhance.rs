//! A page can be **enhanced** — deskewed, denoised, binarized — and
//! the enhanced page is what is written.
//!
//! The picture of the page is what is enhanced, and it is written back
//! into the document.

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
fn a_session() -> Session {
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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-enhance-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// The **size** of the picture of the page.
const SIZE: usize = 64;

/// The **pixels** of the picture of the page: a line that is not
/// straight, and one speck of noise.
fn pixels() -> Vec<u8> {
    let mut out: Vec<u8> = vec![0xff; SIZE * SIZE];
    // The **line**: it is nearly horizontal, and it steps one pixel
    // every sixteen columns.
    for x in 0..SIZE {
        let line = x / 16;
        for dy in 0..3usize {
            let y = line + dy;
            if y < SIZE {
                out[y * SIZE + x] = 0x00;
            }
        }
    }
    // The **speck** of noise: one black pixel in a white field.
    out[10 * SIZE + 40] = 0x00;
    out
}

/// A file with **one page** that draws a picture — unless the file is
/// told to hold no picture at all.
fn a_file(with_picture: bool) -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    let content = "q 100 0 0 100 0 0 cm /Im1 Do Q";
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            if with_picture {
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
                 /Resources << /XObject << /Im1 5 0 R >> >> >>"
                    .to_string()
            } else {
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string()
            },
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    // The **picture**: sixty-four by sixty-four, in gray.
    if with_picture {
        let picture = pixels();
        offsets.push(file.len());
        file.extend_from_slice(
            format!(
                "5 0 obj\n<< /Type /XObject /Subtype /Image /Width {SIZE} /Height {SIZE} \
                 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length {} >>\nstream\n",
                picture.len()
            )
            .as_bytes(),
        );
        file.extend_from_slice(&picture);
        file.extend_from_slice(b"\nendstream\nendobj\n");
    }
    let table_at = file.len();
    let size = offsets.len() + 1;
    file.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n").as_bytes());
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load the file into the document, and give the **page** and the
/// **directory** it is in.
fn a_document(session: &mut Session, name: &str) -> (u64, String) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file(true)).expect("the file is written");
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
    (page, directory)
}

/// The **pixels** of the picture of the page, as they are written.
fn pixels_of(session: &Session) -> Vec<u8> {
    let node = session
        .document()
        .walk()
        .find(|node| {
            node.kind == "pdf.stream"
                && node.data["entries"]
                    .as_array()
                    .map(|entries| {
                        entries.iter().any(|entry| {
                            let Some(pair) = entry.as_array() else { return false };
                            pair.first().and_then(|key| key.as_str()) == Some("Subtype")
                                && pair.get(1).and_then(|value| value.as_str()) == Some("Image")
                        })
                    })
                    .unwrap_or(false)
        })
        .expect("the picture is there");
    let path = node.stream.clone().expect("the picture has a file");
    std::fs::read(path).expect("the picture is there")
}

/// A binarized picture carries two tones.
#[test]
fn a_binarized_picture_carries_two_tones() {
    let mut session = a_session();
    let (page, _directory) = a_document(&mut session, "binarize");
    let outcome = session
        .execute("pdf.page.enhance", &json!({ "page": page, "what": "binarize" }))
        .expect("the picture is enhanced");
    assert_eq!(outcome.data["changed"], json!(1), "the picture is enhanced: {outcome:?}");
    let pixels = pixels_of(&session);
    assert_eq!(pixels.len(), SIZE * SIZE, "and it is the same size: {}", pixels.len());
    let tones: Vec<u8> = pixels.iter().copied().filter(|value| *value != 0xff && *value != 0x00).collect();
    assert!(tones.is_empty(), "and it carries two tones and nothing else: {tones:?}");
}

/// A denoised picture carries less noise.
#[test]
fn a_denoised_picture_carries_less_noise() {
    let mut session = a_session();
    let (page, _directory) = a_document(&mut session, "denoise");
    let before = pixels_of(&session);
    assert_eq!(before[10 * SIZE + 40], 0x00, "and the speck is there: {before:?}");
    session
        .execute("pdf.page.enhance", &json!({ "page": page, "what": "denoise" }))
        .expect("the picture is enhanced");
    let after = pixels_of(&session);
    assert_eq!(after[10 * SIZE + 40], 0xff, "and the speck is gone: {after:?}");
}

/// A deskewed picture is straight, and the angle is reported.
#[test]
fn a_deskewed_picture_is_straight() {
    let mut session = a_session();
    let (page, _directory) = a_document(&mut session, "deskew");
    let outcome = session
        .execute("pdf.page.enhance", &json!({ "page": page, "what": "deskew" }))
        .expect("the picture is enhanced");
    let angles = outcome.data["angles"].as_array().expect("the angle is reported");
    let angle = angles.first().and_then(|value| value.as_f64()).expect("the angle is there");
    // The **line** of the picture steps one pixel every sixteen
    // columns, and that is about four degrees.
    assert!((angle.abs() - 3.6).abs() < 1.2, "and the angle is the one that makes it straight: {angle}");
}

/// A file with **one page** that draws an image claiming more pixels
/// than the battery reads.
fn a_file_over_the_pixel_bound() -> Vec<u8> {
    let width = 8192u64;
    let height = craftkit_plugin_pdf::MAX_PDF_IMAGE_PIXELS / width + 1;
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
                 /ColorSpace /DeviceGray /BitsPerComponent 8 >>"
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

/// A picture past the pixel bound cannot be enhanced, and the refusal
/// names the bound.
#[test]
fn a_picture_over_the_pixel_bound_is_refused_by_name() {
    let mut session = a_session();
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
    let error = session
        .execute("pdf.page.enhance", &json!({ "page": page, "what": "denoise" }))
        .expect_err("the picture is refused");
    let message = error.to_string();
    assert!(message.contains("pixels"), "the refusal names the bound: {message}");
    assert!(
        message.contains(&craftkit_plugin_pdf::MAX_PDF_IMAGE_PIXELS.to_string()),
        "and the limit's number: {message}"
    );
}

/// A page with no picture cannot be enhanced, and it is refused.
#[test]
fn a_page_with_no_picture_cannot_be_enhanced() {
    let mut session = a_session();
    let directory = directory("nopicture");
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file(false)).expect("the file is written");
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
    let outcome = session.execute("pdf.page.enhance", &json!({ "page": page, "what": "denoise" }));
    assert!(outcome.is_err(), "the page is refused: {outcome:?}");
}
