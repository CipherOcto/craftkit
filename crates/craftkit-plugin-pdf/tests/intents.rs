//! The **rendering intents** a document names, checked against the four of
//! ISO 32000-1 Table 70.

use craftkit_sdk::serde_json::{Value as Json, json};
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

/// A directory of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-intents-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file of the given **objects**, numbered from one.
fn a_file(objects: &[(u32, String)]) -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (number, body) in objects {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    file.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table_at}\n%%EOF\n", objects.len() + 1)
            .as_bytes(),
    );
    file
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str, file: &[u8]) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// A file of one page with the given content and resources.
fn a_page_file(content: &str, resources: &str, extra: &[(u32, String)]) -> Vec<u8> {
    let mut objects = vec![
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << {resources} >> /Contents 4 0 R >>"
            ),
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
    ];
    objects.extend(extra.iter().cloned());
    a_file(&objects)
}

/// The check, as the command reads it.
fn check(session: &mut Session) -> Json {
    let outcome = session.execute("pdf.preflight.intents", &json!({})).expect("the intents are checked");
    outcome.data.clone()
}

/// The **four intents** are accepted everywhere they are named.
#[test]
fn the_four_intents_are_accepted() {
    let mut session = session();
    let content = "BT /F1 12 Tf 1 0 0 1 72 700 Tm (hello) Tj ET\n/Perceptual ri";
    let file = a_page_file(
        content,
        "/Font << /F1 5 0 R >> /ExtGState << /GS1 6 0 R >>",
        &[
            (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
            (6, "<< /Type /ExtGState /RI /Saturation >>".to_string()),
            (
                7,
                "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8 /Intent /RelativeColorimetric /Length 0 >>\nstream\n\nendstream"
                    .to_string(),
            ),
        ],
    );
    load(&mut session, "valid", &file);
    let report = check(&mut session);
    assert_eq!(report["valid"], json!(true), "the intents are valid: {report}");
    assert_eq!(report["intents"]["content"], json!([]), "and nothing is named");
    assert_eq!(report["intents"]["image"], json!([]), "as invalid");
    assert_eq!(report["intents"]["gstate"], json!([]), "anywhere");
    assert_eq!(report["complete"], json!(true), "and none of the walk was cut");
}

/// A `ri` operator that names an unknown intent is reported by name.
#[test]
fn an_unknown_content_intent_is_reported() {
    let mut session = session();
    let content = "BT /F1 12 Tf 1 0 0 1 72 700 Tm (hello) Tj ET\n/Wobble ri";
    let file = a_page_file(
        content,
        "/Font << /F1 5 0 R >>",
        &[(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string())],
    );
    load(&mut session, "content", &file);
    let report = check(&mut session);
    assert_eq!(report["valid"], json!(false), "the intent is not one of the four");
    assert_eq!(report["intents"]["content"], json!(["Wobble"]), "the name is reported: {report}");
    assert_eq!(report["intents"]["content_not_name"], json!(false), "and it was a name");
}

/// An image's `/Intent` and a graphics state's `/RI` are checked.
#[test]
fn image_and_gstate_intents_are_checked() {
    let mut session = session();
    let content = "BT /F1 12 Tf 1 0 0 1 72 700 Tm (hello) Tj ET";
    let file = a_page_file(
        content,
        "/Font << /F1 5 0 R >> /ExtGState << /GS1 6 0 R >>",
        &[
            (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
            (6, "<< /Type /ExtGState /RI /Wrong >>".to_string()),
            (
                7,
                "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8 /Intent /Fuzzy /Length 0 >>\nstream\n\nendstream"
                    .to_string(),
            ),
        ],
    );
    load(&mut session, "images", &file);
    let report = check(&mut session);
    assert_eq!(report["valid"], json!(false), "the document has invalid intents");
    assert_eq!(report["intents"]["image"], json!(["Fuzzy"]), "the image intent is reported: {report}");
    assert_eq!(report["intents"]["gstate"], json!(["Wrong"]), "and the graphics state intent");
}

/// A value that is **not a name** is reported as such.
#[test]
fn an_intent_that_is_not_a_name_is_reported() {
    let mut session = session();
    let content = "BT /F1 12 Tf 1 0 0 1 72 700 Tm (hello) Tj ET\n(Wobble) ri";
    let file = a_page_file(
        content,
        "/Font << /F1 5 0 R >>",
        &[(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string())],
    );
    load(&mut session, "notname", &file);
    let report = check(&mut session);
    assert_eq!(report["valid"], json!(false), "a number is not an intent");
    assert_eq!(report["intents"]["content_not_name"], json!(true), "the report says so: {report}");
}

/// An **inline image's** `/Intent` is checked.
#[test]
fn an_inline_image_intent_is_checked() {
    let mut session = session();
    let content = "q BI /W 1 /H 1 /CS /G /BPC 8 /Intent /InlineWrong ID \u{0} EI Q";
    let file = a_page_file(
        content,
        "/Font << /F1 5 0 R >>",
        &[(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string())],
    );
    load(&mut session, "inline", &file);
    let report = check(&mut session);
    assert_eq!(report["intents"]["image"], json!(["InlineWrong"]), "the inline intent is reported: {report}");
}
