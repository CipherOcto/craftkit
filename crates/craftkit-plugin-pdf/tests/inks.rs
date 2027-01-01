//! The **inks** a document names: every separation and `DeviceN`
//! colorant, and the pages whose resources name it.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-inks-{name}-{}", std::process::id()))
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

/// A file of two pages: the first names a separation, the second a
/// `DeviceN` through a form, and the catalog names an ink no page draws.
fn a_file_with_inks() -> Vec<u8> {
    a_file(&[
        (
            1,
            "<< /Type /Catalog /Pages 2 0 R /CS0 [/Separation /Unused /DeviceGray 9 0 R] >>".to_string(),
        ),
        (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /ColorSpace << /CS1 [/Separation /SpotRed /DeviceCMYK 8 0 R] >> >> >>"
                .to_string(),
        ),
        (
            4,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm 5 0 R >> >> >>"
                .to_string(),
        ),
        (
            5,
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << /ColorSpace << /CS2 [/DeviceN [/SpotBlue /Cyan] /DeviceRGB 8 0 R] >> >> /Length 0 >>\nstream\n\nendstream"
                .to_string(),
        ),
        (8, "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [1 0 0 0] /N 1 >>".to_string()),
    ])
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str, bytes: Vec<u8>) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, bytes).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **ink** of a name, from the report.
fn ink_of<'a>(outcome: &'a Json, name: &str) -> &'a Json {
    outcome["inks"]
        .as_array()
        .expect("the inks are a list")
        .iter()
        .find(|ink| ink["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("the ink `{name}` is listed: {outcome}"))
}

/// The inks a document names are listed with their pages.
#[test]
fn the_inks_of_a_document_are_listed_with_their_pages() {
    let mut session = session();
    load(&mut session, "listed", a_file_with_inks());
    let outcome = session.execute("pdf.preflight.inks", &json!({})).expect("the inks are listed");
    assert_eq!(outcome.data["complete"], json!(true), "the read is complete");
    let inks = outcome.data["inks"].as_array().expect("the inks are a list");
    let red = ink_of(&outcome.data, "SpotRed");
    assert_eq!(red["process"], json!(false), "SpotRed is a spot ink");
    assert_eq!(red["alternates"], json!(["DeviceCMYK"]), "and names its alternate");
    assert_eq!(red["pages"], json!([3]), "and the page whose resources name it");
    let blue = ink_of(&outcome.data, "SpotBlue");
    assert_eq!(blue["pages"], json!([4]), "the DeviceN through a form is on the second page");
    let cyan = ink_of(&outcome.data, "Cyan");
    assert_eq!(cyan["process"], json!(true), "Cyan is a process ink");
    let unused = ink_of(&outcome.data, "Unused");
    assert_eq!(unused["pages"], json!([]), "an ink no page draws has no pages");
    let first = inks.first().expect("there is an ink");
    assert_eq!(first["name"], json!("Cyan"), "the process inks come first");
    assert!(inks.iter().all(|ink| ink["name"] != json!("All")), "All is not an ink");
}

/// A document that names no ink names none.
#[test]
fn a_document_that_names_no_ink_names_none() {
    let mut session = session();
    let bytes = a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_string()),
    ]);
    load(&mut session, "none", bytes);
    let outcome = session.execute("pdf.preflight.inks", &json!({})).expect("the inks are listed");
    assert_eq!(outcome.data["count"], json!(0), "there are no inks");
    assert_eq!(outcome.data["inks"], json!([]), "and the list is empty");
}

/// The report changes nothing.
#[test]
fn the_report_changes_nothing() {
    let mut session = session();
    load(&mut session, "readonly", a_file_with_inks());
    let before = session.revision();
    session.execute("pdf.preflight.inks", &json!({})).expect("the inks are listed");
    assert_eq!(session.revision(), before, "the report changes nothing");
}
