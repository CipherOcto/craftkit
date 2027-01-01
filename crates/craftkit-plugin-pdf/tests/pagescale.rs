//! The **scaling of a page**: its contents, boxes, annotations,
//! destinations and measure factors move to the new size.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pagescale-{name}-{}", std::process::id()))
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

/// A **page** with content, an annotation, a destination and a measure.
fn a_page(filter: &str) -> Vec<u8> {
    let content = "0 0 10 10 re f\n";
    let stream = format!("<< /Length {}{} >>\nstream\n{}\nendstream", content.len(), filter, content);
    a_file(&[
        (
            1,
            "<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [(here) [3 0 R /XYZ 10 20 0]] >> >> >>"
                .to_string(),
        ),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Annots [5 0 R] /Measure << /Type /Measure /Subtype /XY /X << /R 2 >> /Y << /R 4 >> >> >>"
                .to_string(),
        ),
        (4, stream),
        (5, "<< /Type /Annot /Subtype /StrikeOut /Rect [10 20 30 40] /P 3 0 R >>".to_string()),
    ])
}

/// Load a file into the document, and answer the page's node id.
fn load(session: &mut Session, name: &str, filter: &str) -> u64 {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_page(filter)).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    session
        .document()
        .walk()
        .find(|node| {
            entries_of(session, node.id)
                .iter()
                .any(|(key, value)| key == "Type" && value.as_str() == Some("Page"))
        })
        .expect("the page is there")
        .id
}

/// The **entries** of a node.
fn entries_of(session: &Session, node: u64) -> Vec<(String, Json)> {
    let data = &session.document().node(node).expect("the node is there").data;
    data.get("entries")
        .and_then(|list| list.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|entry| {
                    let pair = entry.as_array()?;
                    Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.clone()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The node with an **object number**.
fn node_of(session: &Session, number: u64) -> u64 {
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|held| held.as_u64()) == Some(number))
        .expect("the object is there")
        .id
}

/// The **entry** of a node, by its key.
fn entry_of(session: &Session, node: u64, key: &str) -> Json {
    entries_of(session, node)
        .into_iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
        .unwrap_or(Json::Null)
}

/// The **coordinates** of the `XYZ` destination of a value.
fn find_destination(value: &Json) -> Option<Vec<f64>> {
    match value {
        Json::Array(list) => {
            if list.get(1).and_then(|form| form.as_str()) == Some("XYZ") {
                return Some(list[2..].iter().filter_map(|item| item.as_f64()).collect());
            }
            list.iter().find_map(find_destination)
        }
        Json::Object(map) => map.values().find_map(find_destination),
        _ => None,
    }
}

/// The **numbers** of a value that is a list of numbers.
fn numbers_of(value: &Json) -> Vec<f64> {
    value
        .as_array()
        .expect("a list of numbers")
        .iter()
        .map(|number| number.as_f64().expect("a number"))
        .collect()
}

/// Stretch: the two axes are scaled apart, and everything moves.
#[test]
fn a_page_can_be_stretched_to_a_new_size() {
    let mut session = session();
    let page = load(&mut session, "stretch", "");
    let outcome = session
        .execute("pdf.page.scale", &json!({ "page": page, "width": 400, "height": 200, "mode": "stretch" }))
        .expect("the page is scaled");
    assert_eq!(
        outcome.data["matrix"],
        json!([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]),
        "the matrix is two on both axes"
    );
    assert_eq!(
        numbers_of(&entry_of(&session, page, "MediaBox")),
        vec![0.0, 0.0, 400.0, 200.0],
        "the media box is the new size"
    );
    // The content stream starts with the matrix.
    let content = session.document().node(page).and_then(|node| node.stream.clone());
    let _ = content;
    let stream_node = node_of(&session, 4);
    let path = session
        .document()
        .node(stream_node)
        .expect("the stream is there")
        .stream
        .clone()
        .expect("the stream has bytes");
    let bytes = std::fs::read_to_string(path).expect("the content is read");
    assert!(bytes.starts_with("2 0 0 2 0 0 cm\n"), "the content is scaled: {bytes:?}");
    // The annotation moves with it.
    let annotation = node_of(&session, 5);
    assert_eq!(
        numbers_of(&entry_of(&session, annotation, "Rect")),
        vec![20.0, 40.0, 60.0, 80.0],
        "the annotation's rectangle moves"
    );
    // The destination moves with it, and the zoom stays.
    let catalog = node_of(&session, 1);
    let names = entry_of(&session, catalog, "Names");
    let destination = find_destination(&names).expect("the destination is there");
    assert_eq!(
        destination,
        vec![20.0, 40.0, 0.0],
        "the destination coordinates are scaled and the zoom is not"
    );
    // The measure factors are divided by the scale of their axis.
    let measure = entry_of(&session, page, "Measure");
    let measure_entries =
        measure.get("entries").and_then(|entries| entries.as_array()).expect("the measure has entries");
    let axis = |name: &str| -> f64 {
        measure_entries
            .iter()
            .find_map(|entry| {
                let pair = entry.as_array()?;
                if pair.first()?.as_str()? != name {
                    return None;
                }
                let inner = pair.get(1)?.get("entries")?.as_array()?;
                inner.iter().find_map(|entry| {
                    let pair = entry.as_array()?;
                    if pair.first()?.as_str()? != "R" {
                        return None;
                    }
                    pair.get(1)?.as_f64()
                })
            })
            .expect("the axis has a ratio")
    };
    assert_eq!(axis("X"), 1.0, "the x ratio is divided by the x scale");
    assert_eq!(axis("Y"), 2.0, "the y ratio is divided by the y scale");
}

/// Fit: the page keeps its proportions, inside the new size.
#[test]
fn a_page_can_be_fitted_to_a_new_size() {
    let mut session = session();
    let page = load(&mut session, "fit", "");
    let outcome = session
        .execute("pdf.page.scale", &json!({ "page": page, "width": 400, "height": 400 }))
        .expect("the page is scaled");
    assert_eq!(outcome.data["mode"], json!("fit"), "the default mode is fit");
    assert_eq!(outcome.data["matrix"], json!([2.0, 0.0, 0.0, 2.0, 0.0, 100.0]), "it is centred");
    assert_eq!(numbers_of(&entry_of(&session, page, "MediaBox")), vec![0.0, 0.0, 400.0, 400.0]);
}

/// A mode that is not one of the three is refused by name.
#[test]
fn a_mode_that_is_not_one_of_the_three_is_refused() {
    let mut session = session();
    let page = load(&mut session, "mode", "");
    let error = session
        .execute("pdf.page.scale", &json!({ "page": page, "width": 400, "height": 200, "mode": "wobble" }))
        .expect_err("there is no such mode");
    assert!(error.to_string().contains("not a mode of scaling"), "the error says so: {error}");
    assert!(error.to_string().contains("fit, fill, stretch"), "and names the modes: {error}");
}

/// A filtered content stream is refused: its bytes are not the content.
#[test]
fn a_filtered_content_stream_is_refused() {
    let mut session = session();
    let page = load(&mut session, "filtered", " /Filter /ASCIIHexDecode");
    let error = session
        .execute("pdf.page.scale", &json!({ "page": page, "width": 400, "height": 200 }))
        .expect_err("the stream is filtered");
    assert!(error.to_string().contains("filtered"), "the error says so: {error}");
}

/// A size that is not a page is refused.
#[test]
fn a_size_smaller_than_a_point_is_refused() {
    let mut session = session();
    let page = load(&mut session, "small", "");
    let error = session
        .execute("pdf.page.scale", &json!({ "page": page, "width": 0.5, "height": 200 }))
        .expect_err("that is smaller than a point");
    assert!(error.to_string().contains("at least one point"), "the error says so: {error}");
}

/// A node that is not a page is refused.
#[test]
fn a_node_that_is_not_a_page_is_refused() {
    let mut session = session();
    let _page = load(&mut session, "notapage", "");
    let annotation = node_of(&session, 5);
    let error = session
        .execute("pdf.page.scale", &json!({ "page": annotation, "width": 400, "height": 200 }))
        .expect_err("that is not a page");
    assert!(error.to_string().contains("not a page"), "the error says so: {error}");
}
