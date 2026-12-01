//! The **colours** of a document: the preflight report says what they
//! are.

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
    let path =
        craftkit_scratch::dir(&format!("craftkit-v2-pdfpreflightcolour-{name}-{}", std::process::id()))
            .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **file** of the objects given.
fn a_file(objects: &[(u32, String)]) -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (number, body) in objects {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) as usize + 1;
    file.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for number in 1..size {
        let offset = objects.iter().position(|(held, _)| *held == number as u32).map(|at| offsets[at]);
        match offset {
            Some(offset) => file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes()),
            None => file.extend_from_slice(b"0000000000 65535 f\r\n"),
        }
    }
    file.extend_from_slice(b"trailer\n<< /Size ");
    file.extend_from_slice(size.to_string().as_bytes());
    file.extend_from_slice(b" /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// A file that paints in **red, green and blue**, names an **ICCBased**
/// colour space, holds a picture in **CMYK**, and has an **output
/// intent**.
fn a_coloured_file() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R /OutputIntents [6 0 R] >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /ColorSpace [/ICCBased 5 0 R] >> /Contents 4 0 R >>"
                .to_string(),
        ),
        (4, "<< /Length 11 >>\nstream\n1 0 0 rg\nendstream".to_string()),
        (5, "<< /N 3 /Length 0 >>".to_string()),
        (6, "<< /S /GTS_PDFA1 /DestOutputProfile 5 0 R >>".to_string()),
        (
            7,
            "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceCMYK /Length 0 >>"
                .to_string(),
        ),
    ])
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str, file: Vec<u8>) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **colours** of the document, as the command says them.
fn colours(session: &mut Session) -> Json {
    let outcome = session.execute("pdf.preflight.colour", &json!({})).expect("the colours are said");
    outcome.data.clone()
}

/// The **colours** of a document are said.
#[test]
fn the_colours_of_a_document_are_said() {
    let mut session = session();
    load(&mut session, "colours", a_coloured_file());
    let said = colours(&mut session);
    assert_eq!(
        said["device"],
        json!(["DeviceRGB", "DeviceCMYK"]),
        "and the device colours the document paints in are said"
    );
    assert_eq!(said["spaces"], json!(["ICCBased", "DeviceCMYK"]), "and the colour spaces it names are said");
    assert_eq!(said["intent"]["subtype"], json!("GTS_PDFA1"), "and the output intent is said");
    assert_eq!(said["intent"]["components"], json!(3), "and how many colours the profile has");
}

/// A document with **no colours** says so.
#[test]
fn a_document_with_no_colours_says_so() {
    let mut session = session();
    load(
        &mut session,
        "plain",
        a_file(&[
            (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
            (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
            (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string()),
        ]),
    );
    let said = colours(&mut session);
    assert_eq!(said["device"], json!([]), "and the document paints in no device colour");
    assert_eq!(said["spaces"], json!([]), "and it names no colour space");
    assert_eq!(said["intent"], Json::Null, "and it has no output intent");
}

/// The colours the **preflight** says are the colours the document
/// paints in.
#[test]
fn the_colours_the_preflight_says_are_the_colours_the_document_paints_in() {
    let mut session = session();
    load(&mut session, "preflight", a_coloured_file());
    let outcome = session.execute("pdf.preflight", &json!({})).expect("the file is checked");
    assert_eq!(outcome.data["colour"]["rgb"], json!(true), "and the preflight says the same");
    assert_eq!(outcome.data["colour"]["cmyk"], json!(true), "and the same about CMYK");
}
