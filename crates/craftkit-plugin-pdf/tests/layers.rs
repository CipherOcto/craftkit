//! The **layers** of a file: one can be switched on and off, and what
//! the battery reads is what the document shows.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdflayers-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **layers** in it: one that is shown, one that is not,
/// and one that says how it is shown.
fn a_file() -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R /OCProperties 4 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string()),
        (4, "<< /OCGs [5 0 R 6 0 R 7 0 R] /D << /BaseState /ON /ON [5 0 R] /OFF [6 0 R] >> >>".to_string()),
        (5, "<< /Type /OCG /Name (the drawing) /Intent /View >>".to_string()),
        (6, "<< /Type /OCG /Name (the notes) /Intent /Design >>".to_string()),
        (7, "<< /Type /OCG /Name (the guide) /Usage << /View << /ViewState /OFF >> >> >>".to_string()),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 8\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **layers** of the file, as the command reads them.
fn layers_of(session: &mut Session) -> Vec<Json> {
    let outcome = session.execute("pdf.layers.read", &json!({})).expect("the layers are read");
    outcome.data["layers"].as_array().expect("the layers are a list").clone()
}

/// Whether the layer of that name is **shown**, as the battery reads it.
fn shown(session: &mut Session, name: &str) -> bool {
    layers_of(session)
        .into_iter()
        .find(|layer| layer["name"] == json!(name))
        .map(|layer| layer["visible"].as_bool().unwrap_or(false))
        .expect("the layer is there")
}

/// A layer can be **switched off**, and the battery reads it as hidden.
#[test]
fn a_layer_can_be_switched_off() {
    let mut session = session();
    load(&mut session, "off");
    assert!(shown(&mut session, "the drawing"), "and the layer is shown to begin with");
    let outcome = session
        .execute("pdf.layers.set", &json!({ "name": "the drawing", "visible": false }))
        .expect("the layer is switched off");
    assert_eq!(outcome.data["visible"], json!(false), "and the answer says the layer is hidden");
    assert!(!shown(&mut session, "the drawing"), "and the battery reads it as hidden");
}

/// A layer can be **switched on**, and the battery reads it as shown.
#[test]
fn a_layer_can_be_switched_on() {
    let mut session = session();
    load(&mut session, "on");
    assert!(!shown(&mut session, "the notes"), "and the layer is hidden to begin with");
    session
        .execute("pdf.layers.set", &json!({ "name": "the notes", "visible": true }))
        .expect("the layer is switched on");
    assert!(shown(&mut session, "the notes"), "and the battery reads it as shown");
}

/// The other layers are **left as they were**.
#[test]
fn the_other_layers_are_left_as_they_were() {
    let mut session = session();
    load(&mut session, "others");
    session
        .execute("pdf.layers.set", &json!({ "name": "the drawing", "visible": false }))
        .expect("the layer is switched off");
    assert!(!shown(&mut session, "the drawing"), "and the layer that was switched is hidden");
    assert!(!shown(&mut session, "the notes"), "and the other layer is as it was");
}

/// A layer that says **how it is shown** is refused.
#[test]
fn a_layer_that_says_how_it_is_shown_is_refused() {
    let mut session = session();
    load(&mut session, "usage");
    let error = session
        .execute("pdf.layers.set", &json!({ "name": "the guide", "visible": true }))
        .expect_err("the layer says how it is shown");
    assert!(error.to_string().contains("says how it is to be shown"), "and the error says why: {error}");
    assert!(!shown(&mut session, "the guide"), "and the layer is as the file says");
}

/// A layer that is **not there** is refused.
#[test]
fn a_layer_that_is_not_there_is_refused() {
    let mut session = session();
    load(&mut session, "missing");
    let error = session
        .execute("pdf.layers.set", &json!({ "name": "the other", "visible": true }))
        .expect_err("the file has no such layer");
    assert!(error.to_string().contains("no layer called"), "and the error says why: {error}");
}
