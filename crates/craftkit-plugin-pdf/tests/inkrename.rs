//! The **renaming of a spot ink** across the document's colour spaces.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-inkrename-{name}-{}", std::process::id()))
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

/// A file whose page names one ink in a separation, a `DeviceN` and its
/// separation info.
fn a_file_with_spots() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /ColorSpace << /CS1 [/Separation /Spot1 /DeviceCMYK 5 0 R] /CS2 [/DeviceN [/Spot1 /Second] /DeviceRGB 5 0 R << /Colorants << /Spot1 << /Type /Colorant >> >> >>] /CS3 [/Separation /Existing /DeviceCMYK 5 0 R] >> >> /SeparationInfo << /Type /SeparationInfo /DeviceColorant /Spot1 >> >>"
                .to_string(),
        ),
        (5, "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [1 0 0 0] /N 1 >>".to_string()),
    ])
}

/// A file whose `DeviceN` space names both inks.
fn a_file_naming_both() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /ColorSpace << /CS1 [/DeviceN [/Spot1 /Spot2] /DeviceRGB 5 0 R] >> >> >>"
                .to_string(),
        ),
        (5, "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 0 0] /N 1 >>".to_string()),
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

/// Whether a value holds a string equal to a name.
fn holds(value: &Json, name: &str) -> bool {
    match value {
        Json::String(text) => text == name,
        Json::Array(list) => list.iter().any(|item| holds(item, name)),
        Json::Object(map) => map.values().any(|item| holds(item, name)),
        _ => false,
    }
}

/// The document as a whole, as one JSON value.
fn everything(session: &Session) -> Json {
    Json::Array(session.document().walk().map(|node| node.data.clone()).collect())
}

/// A spot ink is renamed everywhere, and the old name is gone.
#[test]
fn a_spot_ink_is_renamed_across_the_document() {
    let mut session = session();
    load(&mut session, "rename", a_file_with_spots());
    let outcome = session
        .execute("pdf.ink.rename", &json!({ "from": "Spot1", "to": "Spot2" }))
        .expect("the ink is renamed");
    assert_eq!(outcome.data["spaces"], json!(2), "the separation and the DeviceN both change");
    assert_eq!(outcome.data["merged"], json!(false), "Spot2 was not an ink of the file");
    let all = everything(&session);
    assert!(!holds(&all, "Spot1"), "the old name is gone from the document");
    let text = all.to_string();
    assert!(text.contains("Spot2"), "the new name is there");
    assert!(text.contains("\"DeviceColorant\",\"Spot2\""), "the separation info names it: {text}");
}

/// Renaming to an ink the file already names merges the two.
#[test]
fn renaming_to_an_existing_ink_merges_the_two() {
    let mut session = session();
    load(&mut session, "merge", a_file_with_spots());
    let outcome = session
        .execute("pdf.ink.rename", &json!({ "from": "Spot1", "to": "Existing" }))
        .expect("the ink is renamed");
    assert_eq!(outcome.data["merged"], json!(true), "Existing was already an ink");
    assert!(!holds(&everything(&session), "Spot1"), "the old name is gone");
}

/// A process ink cannot be renamed.
#[test]
fn a_process_ink_cannot_be_renamed() {
    let mut session = session();
    load(&mut session, "process", a_file_with_spots());
    let before = session.revision();
    let error = session
        .execute("pdf.ink.rename", &json!({ "from": "Cyan", "to": "Spot2" }))
        .expect_err("Cyan is a process ink");
    assert!(error.to_string().contains("process ink"), "the error says so: {error}");
    assert_eq!(session.revision(), before, "and nothing changed");
}

/// A DeviceN space naming both inks is refused and nothing changes.
#[test]
fn a_devicen_naming_both_inks_is_refused() {
    let mut session = session();
    load(&mut session, "both", a_file_naming_both());
    let before = session.revision();
    let error = session
        .execute("pdf.ink.rename", &json!({ "from": "Spot1", "to": "Spot2" }))
        .expect_err("the space names both inks");
    assert!(error.to_string().contains("names both"), "the error says so: {error}");
    assert_eq!(session.revision(), before, "and nothing changed");
}

/// A name that is not an ink is refused by name.
#[test]
fn a_name_that_is_not_an_ink_is_refused() {
    let mut session = session();
    load(&mut session, "reserved", a_file_with_spots());
    for (from, to, expected) in [
        ("Spot1", "All", "not inks"),
        ("Spot1", "Spot1", "already has that name"),
        ("", "Spot2", "not empty"),
    ] {
        let error = session
            .execute("pdf.ink.rename", &json!({ "from": from, "to": to }))
            .expect_err("the name is refused");
        assert!(error.to_string().contains(expected), "the error says {expected}: {error}");
    }
}
