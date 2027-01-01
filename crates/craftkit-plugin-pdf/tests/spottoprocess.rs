//! The **conversion of spot inks to process colour** through their tint
//! transforms.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-spots-{name}-{}", std::process::id()))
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

/// A file of **one page** that paints a tint of a spot ink.
fn a_page_with_spot(alternate: &str, function: &str, content: &str) -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /ColorSpace << /CS1 [/Separation /Spot /{alternate} 5 0 R] >> >> /Contents 4 0 R >>"
            ),
        ),
        (4, format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), content)),
        (5, function.to_string()),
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

/// The **colour space** of the resource, as written.
fn color_space_of(session: &Session) -> Json {
    let page = session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|object| object.as_u64()) == Some(3))
        .expect("the page is there");
    let value = page.data.clone();
    fn find(value: &Json) -> Option<Json> {
        match value {
            Json::Array(list) => {
                if list.first().and_then(|item| item.as_str()) == Some("CS1") {
                    return list.get(1).cloned();
                }
                list.iter().find_map(find)
            }
            Json::Object(map) => map.values().find_map(find),
            _ => None,
        }
    }
    find(&value).expect("the colour space is there")
}

/// A separation is replaced by its process colour and the content is
/// rewritten with the tint transform's values.
#[test]
fn a_spot_is_converted_to_process_at_its_tint() {
    let mut session = session();
    let function = "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [1 0 0 0] /N 1 >>";
    load(&mut session, "cmyk", a_page_with_spot("DeviceCMYK", function, "/CS1 cs 0.5 scn\n"));
    let outcome =
        session.execute("pdf.ink.spots", &json!({ "name": "Spot" })).expect("the spot is converted");
    assert_eq!(outcome.data["spaces"], json!(1), "one separation is replaced");
    assert_eq!(outcome.data["operators"], json!(1), "one operator is rewritten");
    assert_eq!(color_space_of(&session), json!("DeviceCMYK"), "the resource is the process space");
    let content = content_of(&session);
    assert!(content.contains("k\n"), "the fill becomes CMYK: {content:?}");
    assert!(content.contains("0.5 0 0 0 k"), "at the transform's values: {content:?}");
    assert!(!content.contains("scn"), "and the spot operator is gone");
}

/// The stroke colour space is rewritten too, in the capital operator.
#[test]
fn a_stroke_colour_is_converted_to_rgb() {
    let mut session = session();
    let function = "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 0 0] /N 1 >>";
    load(&mut session, "rgb", a_page_with_spot("DeviceRGB", function, "/CS1 CS 0.25 SCN\n"));
    session.execute("pdf.ink.spots", &json!({})).expect("the spot is converted");
    assert_eq!(color_space_of(&session), json!("DeviceRGB"));
    let content = content_of(&session);
    assert!(content.contains("0.25 0 0 RG"), "the stroke becomes RGB: {content:?}");
}

/// A named spot ink that is not there is refused.
#[test]
fn a_named_spot_that_is_not_there_is_refused() {
    let mut session = session();
    let function = "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [1 0 0 0] /N 1 >>";
    load(&mut session, "unknown", a_page_with_spot("DeviceCMYK", function, "/CS1 cs 0.5 scn\n"));
    let error =
        session.execute("pdf.ink.spots", &json!({ "name": "Other" })).expect_err("there is no such spot ink");
    assert!(error.to_string().contains("no spot ink"), "the error says so: {error}");
}

/// An alternate that is not a process colour space is refused when the
/// ink is named.
#[test]
fn an_alternate_that_is_not_process_is_refused() {
    let mut session = session();
    let function = "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >>";
    load(&mut session, "alternate", a_page_with_spot("CalRGB", function, "/CS1 cs 0.5 scn\n"));
    let before = session.revision();
    let error = session
        .execute("pdf.ink.spots", &json!({ "name": "Spot" }))
        .expect_err("CalRGB is not a process space");
    assert!(error.to_string().contains("not a process colour space"), "the error says so: {error}");
    assert_eq!(session.revision(), before, "and nothing changed");
}

/// A tint transform that gives the wrong number of values is refused.
#[test]
fn a_transform_that_gives_the_wrong_components_is_refused() {
    let mut session = session();
    let function = "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >>";
    load(&mut session, "components", a_page_with_spot("DeviceCMYK", function, "/CS1 cs 0.5 scn\n"));
    let error =
        session.execute("pdf.ink.spots", &json!({ "name": "Spot" })).expect_err("three values are not CMYK");
    assert!(error.to_string().contains("value(s)"), "the error says so: {error}");
}
