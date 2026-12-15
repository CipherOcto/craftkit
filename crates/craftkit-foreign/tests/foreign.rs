//! The **foreign design containers**: another tool's own design file,
//! read into one neutral model.
//!
//! The containers here are built in this file: the parts are laid out as
//! the formats say, and the JSON is what those tools write.

use craftkit_foreign::{
    Container, Error, MAX_FOREIGN_DEPTH, MAX_FOREIGN_JSON_BYTES, MAX_FOREIGN_JSON_TOTAL, MAX_FOREIGN_NODES,
    MAX_FOREIGN_PAGES, MAX_SKETCH_FORMAT, MIN_SKETCH_APP, NodeKind, container_of, read_container,
    read_penpot, read_sketch,
};

/// A **part** of a package, as it is written.
#[derive(Clone)]
struct Part {
    name: String,
    data: Vec<u8>,
}

/// A package of those parts, written by hand.
///
/// The parts are **stored**, not compressed: a reader of a package is
/// tested against packages that were written by somebody else, and the
/// compression is the package reader's own business.
fn a_package(parts: &[Part]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    for part in parts {
        let name = part.name.as_bytes();
        let method = 0u16;
        let body = part.data.clone();
        let checksum = craftkit_zip::crc32(&part.data);
        let offset = out.len() as u32;
        // The **local header**.
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&checksum.to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(part.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(&body);
        // The **directory entry**.
        directory.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&method.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&checksum.to_le_bytes());
        directory.extend_from_slice(&(body.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(part.data.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u32.to_le_bytes());
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(name);
    }
    let directory_at = out.len() as u32;
    out.extend_from_slice(&directory);
    // The **end of the directory**.
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    out.extend_from_slice(&(directory.len() as u32).to_le_bytes());
    out.extend_from_slice(&directory_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// A part of a package.
fn a_part(name: &str, data: &str) -> Part {
    Part { name: name.to_string(), data: data.as_bytes().to_vec() }
}

/// A **Sketch** file: a meta, a document and a page.
fn a_sketch(extra: &[Part]) -> Vec<u8> {
    let mut parts = vec![
        a_part("meta.json", r#"{"appVersion":"83.0","version":139,"build":190000}"#),
        a_part("document.json", r#"{"pages":[{"_ref":"pages/one"}]}"#),
        a_part(
            "pages/one.json",
            r#"{"_class":"page","name":"First","layers":[
                {"_class":"artboard","name":"Board","frame":{"x":0,"y":0,"width":100,"height":50},
                 "layers":[{"_class":"shape","name":"Box","frame":{"x":1,"y":2,"width":3,"height":4},
                            "isVisible":true,"opacity":0.5},
                           {"_class":"text","name":"Words","frame":{"x":0,"y":0,"width":9,"height":9},
                            "opacity":1.0},
                           {"_class":"bitmap","name":"Picture","image":{"_ref":"images/pic.png"}}]},
                {"_class":"group","name":"Loose","layers":[]},
                {"_class":"shapePath","name":"Line","frame":{"x":0,"y":0,"width":1,"height":1},
                 "isVisible":true},
                {"_class":"slice","name":"Odd","layers":[]}]}"#,
        ),
    ];
    parts.extend_from_slice(extra);
    a_package(&parts)
}

/// A **Penpot** export: a manifest, a file, a page and its shapes.
fn a_penpot(extra: &[Part]) -> Vec<u8> {
    let file = "11111111-1111-1111-1111-111111111111";
    let page = "22222222-2222-2222-2222-222222222222";
    let root = "00000000-0000-0000-0000-000000000000";
    let shape = "33333333-3333-3333-3333-333333333333";
    let mut parts = vec![
        a_part(
            "manifest.json",
            &format!(
                r#"{{"type":"penpot/export-files","version":1,"files":[{{"id":"{file}","name":"Design"}}]}}"#
            ),
        ),
        a_part(&format!("files/{file}.json"), r#"{"id":"x","version":1}"#),
        a_part(&format!("files/{file}/pages/{page}.json"), r#"{"id":"p","name":"Canvas","index":0}"#),
        a_part(
            &format!("files/{file}/pages/{page}/{root}.json"),
            r#"{"id":"r","type":"frame","name":"Root","x":0,"y":0,"width":10,"height":10,
                "shapes":["33333333-3333-3333-3333-333333333333"]}"#,
        ),
        a_part(
            &format!("files/{file}/pages/{page}/{shape}.json"),
            r#"{"id":"s","type":"rect","name":"Square","x":1,"y":2,"width":3,"height":4,
                "hidden":true,"opacity":0.25}"#,
        ),
    ];
    parts.extend_from_slice(extra);
    a_package(&parts)
}

/// A Sketch file is read into the neutral model.
#[test]
fn a_sketch_file_is_read_into_the_neutral_model() {
    let bytes = a_sketch(&[a_part("images/pic.png", "not really a picture")]);
    let design = read_sketch(&bytes).expect("the file is read");
    assert_eq!(design.container, Container::Sketch);
    assert_eq!(design.version, 139);
    assert_eq!(design.pages.len(), 1);
    let page = &design.pages[0];
    assert_eq!(page.name, "First");
    assert_eq!(page.nodes.len(), 4);

    let board = &page.nodes[0];
    assert_eq!(board.kind, NodeKind::Frame);
    assert_eq!(board.name, "Board");
    assert_eq!(board.children.len(), 3);
    let bounds = board.bounds.expect("the board has a box");
    assert_eq!(bounds.width, 100.0);

    let box_shape = &board.children[0];
    assert_eq!(box_shape.kind, NodeKind::Shape);
    assert_eq!(box_shape.name, "Box");
    assert!(box_shape.visible);
    assert_eq!(box_shape.opacity, 0.5);
    let bounds = box_shape.bounds.expect("the box has a box");
    assert_eq!((bounds.x, bounds.y, bounds.width, bounds.height), (1.0, 2.0, 3.0, 4.0));

    assert_eq!(board.children[1].kind, NodeKind::Text);
    assert_eq!(board.children[2].kind, NodeKind::Image);

    // A kind the model has no name for is kept by its own name.
    assert_eq!(page.nodes[1].kind, NodeKind::Group);
    assert_eq!(page.nodes[2].kind, NodeKind::Path);
    assert_eq!(page.nodes[3].kind, NodeKind::Other("slice".to_string()));
}

/// The container of a file is known by what it holds.
#[test]
fn the_container_is_known_by_what_it_holds() {
    assert_eq!(container_of(&a_sketch(&[])), Some(Container::Sketch));
    assert_eq!(container_of(&a_penpot(&[])), Some(Container::Penpot));
    assert_eq!(container_of(b"not a package at all"), None);
}

/// The reader of either container reads either container.
#[test]
fn the_reader_of_a_container_reads_either_container() {
    let sketch = read_container(&a_sketch(&[a_part("images/pic.png", "not really a picture")]))
        .expect("the Sketch file is read");
    assert_eq!(sketch.container, Container::Sketch);
    let penpot = read_container(&a_penpot(&[])).expect("the Penpot export is read");
    assert_eq!(penpot.container, Container::Penpot);
}

/// A Penpot export is read into the neutral model.
#[test]
fn a_penpot_export_is_read_into_the_neutral_model() {
    let design = read_penpot(&a_penpot(&[])).expect("the export is read");
    assert_eq!(design.container, Container::Penpot);
    assert_eq!(design.version, 1);
    assert_eq!(design.pages.len(), 1);
    let page = &design.pages[0];
    assert_eq!(page.name, "Canvas");
    assert_eq!(page.nodes.len(), 1);

    let root = &page.nodes[0];
    assert_eq!(root.kind, NodeKind::Frame);
    assert_eq!(root.name, "Root");
    assert_eq!(root.children.len(), 1);

    let square = &root.children[0];
    assert_eq!(square.kind, NodeKind::Shape);
    assert_eq!(square.name, "Square");
    assert!(!square.visible);
    assert_eq!(square.opacity, 0.25);
    let bounds = square.bounds.expect("the square has a box");
    assert_eq!((bounds.x, bounds.y, bounds.width, bounds.height), (1.0, 2.0, 3.0, 4.0));
}

/// A container that names a file the archive does not hold is refused.
#[test]
fn a_container_naming_a_file_it_does_not_hold_is_refused() {
    let bytes = a_sketch(&[]);
    let error = read_sketch(&bytes).expect_err("the picture is missing");
    assert!(matches!(error, Error::MissingFile(_)), "{error:?}");
    assert!(error.to_string().contains("images/pic.png"), "{error}");
}

/// A page of a document that is not in the archive is refused too.
#[test]
fn a_page_that_is_not_in_the_archive_is_refused() {
    let parts = vec![
        a_part("meta.json", r#"{"appVersion":"83.0","version":139}"#),
        a_part("document.json", r#"{"pages":[{"_ref":"pages/one"}]}"#),
    ];
    let bytes = a_package(&parts);
    let error = read_sketch(&bytes).expect_err("the page is missing");
    assert!(matches!(error, Error::MissingFile(_)), "{error:?}");
}

/// A version the reader does not know is refused, and not guessed at.
#[test]
fn an_unknown_version_is_refused() {
    let parts = vec![
        a_part("meta.json", r#"{"appVersion":"83.0","version":140}"#),
        a_part("document.json", r#"{"pages":[]}"#),
    ];
    let bytes = a_package(&parts);
    let error = read_sketch(&bytes).expect_err("the version is unknown");
    assert!(matches!(error, Error::UnknownVersion(_)), "{error:?}");
    assert!(error.to_string().contains("140"), "{error}");
}

/// A file saved by a Sketch older than this reader knows is refused.
#[test]
fn a_file_too_old_to_read_is_refused() {
    let parts = vec![
        a_part("meta.json", r#"{"appVersion":"47.0","version":120}"#),
        a_part("document.json", r#"{"pages":[]}"#),
    ];
    let bytes = a_package(&parts);
    let error = read_sketch(&bytes).expect_err("the file is too old");
    assert!(matches!(error, Error::UnknownVersion(_)), "{error:?}");
    assert!(error.to_string().contains("47"), "{error}");
}

/// A Penpot export of a version the reader does not know is refused.
#[test]
fn a_penpot_export_of_an_unknown_version_is_refused() {
    let mut parts = vec![a_part("manifest.json", r#"{"type":"penpot/export-files","version":2,"files":[]}"#)];
    parts.push(a_part("other.json", "{}"));
    let bytes = a_package(&parts);
    let error = read_penpot(&bytes).expect_err("the version is unknown");
    assert!(matches!(error, Error::UnknownVersion(_)), "{error:?}");
}

/// Bytes that are not a container are refused.
#[test]
fn bytes_that_are_not_a_container_are_refused() {
    let error = read_container(b"not a package at all").expect_err("these are not a container");
    assert!(matches!(error, Error::NotForeign(_)), "{error:?}");
}

/// A Penpot shape that names a media record the archive does not hold is
/// refused too.
#[test]
fn a_penpot_shape_naming_a_media_record_it_does_not_hold_is_refused() {
    let file = "11111111-1111-1111-1111-111111111111";
    let page = "22222222-2222-2222-2222-222222222222";
    let root = "00000000-0000-0000-0000-000000000000";
    let shape = "33333333-3333-3333-3333-333333333333";
    let parts = vec![
        a_part(
            "manifest.json",
            &format!(
                r#"{{"type":"penpot/export-files","version":1,"files":[{{"id":"{file}","name":"Design"}}]}}"#
            ),
        ),
        a_part(&format!("files/{file}/pages/{page}.json"), r#"{"name":"Canvas"}"#),
        a_part(
            &format!("files/{file}/pages/{page}/{root}.json"),
            &format!(r#"{{"id":"r","type":"frame","shapes":["{shape}"]}}"#),
        ),
        a_part(
            &format!("files/{file}/pages/{page}/{shape}.json"),
            r#"{"id":"s","type":"image","name":"Picture","fill_image":{"id":"missing"}}"#,
        ),
    ];
    let bytes = a_package(&parts);
    let error = read_penpot(&bytes).expect_err("the media record is missing");
    assert!(matches!(error, Error::MissingFile(_)), "{error:?}");
}

/// A media record the archive does hold is not a refusal.
#[test]
fn a_media_record_the_archive_holds_is_read() {
    let file = "11111111-1111-1111-1111-111111111111";
    let page = "22222222-2222-2222-2222-222222222222";
    let root = "00000000-0000-0000-0000-000000000000";
    let shape = "33333333-3333-3333-3333-333333333333";
    let parts = vec![
        a_part(
            "manifest.json",
            &format!(
                r#"{{"type":"penpot/export-files","version":1,"files":[{{"id":"{file}","name":"Design"}}]}}"#
            ),
        ),
        a_part(&format!("files/{file}/pages/{page}.json"), r#"{"name":"Canvas"}"#),
        a_part(
            &format!("files/{file}/pages/{page}/{root}.json"),
            &format!(r#"{{"id":"r","type":"frame","shapes":["{shape}"]}}"#),
        ),
        a_part(
            &format!("files/{file}/pages/{page}/{shape}.json"),
            r#"{"id":"s","type":"image","name":"Picture","fill_image":{"id":"media"}}"#,
        ),
        a_part(&format!("files/{file}/media/media.json"), r#"{"id":"media","name":"Picture"}"#),
    ];
    let bytes = a_package(&parts);
    let design = read_penpot(&bytes).expect("the export is read");
    let picture = &design.pages[0].nodes[0].children[0];
    assert_eq!(picture.kind, NodeKind::Image);
    assert_eq!(picture.name, "Picture");
}

/// The bounds of this crate are the tree's, and they are named here.
#[test]
fn the_bounds_are_the_trees() {
    assert_eq!(MAX_FOREIGN_JSON_BYTES, 64 * 1024 * 1024);
    assert_eq!(MAX_FOREIGN_JSON_TOTAL, 512 * 1024 * 1024);
    assert_eq!(MAX_FOREIGN_PAGES, 1000);
    assert_eq!(MAX_FOREIGN_NODES, 2_000_000);
    assert_eq!(MAX_FOREIGN_DEPTH, 256);
    assert_eq!(MAX_SKETCH_FORMAT, 139);
    assert_eq!(MIN_SKETCH_APP, 48);
}
