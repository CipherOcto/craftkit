//! The **opacity of an image or placed artwork**: an `ExtGState` with
//! `CA` and `ca`, wrapped around the drawing in a `q` ... `Q` scope.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-imageopacity-{name}-{}", std::process::id()))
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

/// A file of **one page** that draws one image.
fn a_page_with_image() -> Vec<u8> {
    let content = "q 10 0 0 10 0 0 cm /Im1 Do Q\n";
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 5 0 R >> >> /Contents 4 0 R >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), content)),
        (
            5,
            "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 1 >>\nstream\nx\nendstream"
                .to_string(),
        ),
    ])
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_page_with_image()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **page** node.
fn page_of(session: &Session) -> u64 {
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|object| object.as_u64()) == Some(3))
        .expect("the page is there")
        .id
}

/// The **content** of the page, as written.
fn content_of(session: &Session) -> String {
    let stream = session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|object| object.as_u64()) == Some(4))
        .expect("the content stream is there");
    let path = stream.stream.clone().expect("the stream has bytes");
    std::fs::read_to_string(path).expect("the bytes are read")
}

/// The **graphics state** of a name, from the page's ExtGState resources.
fn state_of(session: &Session, state: &str) -> Json {
    let page = session.document().node(page_of(session)).expect("the page is there");
    fn find(value: &Json, name: &str) -> Option<Json> {
        match value {
            Json::Array(list) => {
                if list.first().and_then(|item| item.as_str()) == Some(name)
                    && list.get(1).is_some_and(|item| item.get("entries").is_some())
                {
                    return list.get(1).cloned();
                }
                list.iter().find_map(|item| find(item, name))
            }
            Json::Object(map) => map.values().find_map(|item| find(item, name)),
            _ => None,
        }
    }
    find(&page.data, state).unwrap_or_else(|| panic!("the state `{state}` is there"))
}

/// The **number** of an entry of a dictionary.
fn number_in(value: &Json, key: &str) -> Option<f64> {
    value.get("entries")?.as_array()?.iter().find_map(|pair| {
        let pair = pair.as_array()?;
        if pair.first()?.as_str()? == key { pair.get(1)?.as_f64() } else { None }
    })
}

/// The opacity is written as an ExtGState around the drawing.
#[test]
fn the_opacity_is_written_as_an_extgstate() {
    let mut session = session();
    load(&mut session, "set");
    let page = page_of(&session);
    let outcome = session
        .execute("pdf.image.opacity", &json!({ "page": page, "name": "Im1", "opacity": 0.5 }))
        .expect("the opacity is set");
    assert_eq!(outcome.data["state"], json!("PCAlpha"), "the state is PCAlpha");
    assert_eq!(outcome.data["draws"], json!(1), "one drawing is wrapped");
    let content = content_of(&session);
    assert!(content.contains("q\n/PCAlpha gs\n/Im1 Do\nQ"), "the drawing is wrapped: {content:?}");
    let state = state_of(&session, "PCAlpha");
    assert_eq!(number_in(&state, "CA"), Some(0.5), "CA is the opacity");
    assert_eq!(number_in(&state, "ca"), Some(0.5), "ca is the opacity");
}

/// A second call replaces the state of the existing scope.
#[test]
fn a_second_call_replaces_the_first() {
    let mut session = session();
    load(&mut session, "again");
    let page = page_of(&session);
    session
        .execute("pdf.image.opacity", &json!({ "page": page, "name": "Im1", "opacity": 0.5 }))
        .expect("the opacity is set");
    let outcome = session
        .execute("pdf.image.opacity", &json!({ "page": page, "name": "Im1", "opacity": 0.25 }))
        .expect("the opacity is set again");
    assert_eq!(outcome.data["state"], json!("PCAlpha1"), "a different value uses another state");
    let content = content_of(&session);
    assert_eq!(content.matches(" gs").count(), 1, "the scope is not nested: {content:?}");
    assert!(content.contains("/PCAlpha1 gs"), "and the new state is named: {content:?}");
    let state = state_of(&session, "PCAlpha1");
    assert_eq!(number_in(&state, "CA"), Some(0.25), "CA is the new opacity");
    assert_eq!(number_in(&state, "ca"), Some(0.25), "ca is the new opacity");
}

/// An opacity outside zero to one is refused.
#[test]
fn an_opacity_outside_zero_to_one_is_refused() {
    let mut session = session();
    load(&mut session, "range");
    let page = page_of(&session);
    let error = session
        .execute("pdf.image.opacity", &json!({ "page": page, "name": "Im1", "opacity": 2.0 }))
        .expect_err("two is not an opacity");
    assert!(error.to_string().contains("from 0 to 1"), "the error says so: {error}");
}

/// A name the page does not draw is refused.
#[test]
fn a_name_the_page_does_not_draw_is_refused() {
    let mut session = session();
    load(&mut session, "unknown");
    let page = page_of(&session);
    let error = session
        .execute("pdf.image.opacity", &json!({ "page": page, "name": "Im9", "opacity": 0.5 }))
        .expect_err("there is no such artwork");
    assert!(error.to_string().contains("names no XObject"), "the error says so: {error}");
}
