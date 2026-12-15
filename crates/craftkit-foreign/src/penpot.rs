//! The **`.penpot`** container: the export Penpot writes, read from the
//! public description of the format.
//!
//! A Penpot export is a ZIP archive of JSON parts. `manifest.json` says
//! what the archive is (`penpot/export-files`), which **version** it is,
//! and which files it holds. Each file has a header part,
//! `files/<file>.json`, and its pages are `files/<file>/pages/<page>.json`.
//! The shapes of a page are parts of their own,
//! `files/<file>/pages/<page>/<shape>.json`, and a shape that holds
//! other shapes names them in its `shapes`.
//!
//! The page's **root frame** is the shape with the nil id, and it is what
//! holds the page's shapes. A shape that paints an image names a media
//! record, and a media record that is not in the archive is a hole in the
//! drawing, and a hole is reported.

use std::collections::BTreeMap;

use craftkit_zip::Package;
use serde_json::Value;

use crate::{
    Bounds, Container, Design, Error, MAX_FOREIGN_DEPTH, MAX_FOREIGN_NODES, MAX_FOREIGN_PAGES, Node,
    NodeKind, PENPOT_VERSION, Page, missing, number, read_json, text,
};

/// The manifest's `type`: what says the archive is a Penpot export.
const MANIFEST_TYPE: &str = "penpot/export-files";

/// The id of a page's **root frame**.
const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";

/// Read a `.penpot` export into the neutral model.
pub fn read_penpot(bytes: &[u8]) -> Result<Design, Error> {
    let mut package = Package::open(bytes).map_err(|error| Error::Malformed(error.to_string()))?;
    let mut total = 0u64;

    let Some(manifest) = read_json(&mut package, "manifest.json", &mut total)? else {
        return Err(Error::NotForeign("the archive holds no manifest.json".to_string()));
    };
    let Some(manifest) = manifest.as_object() else {
        return Err(Error::Malformed("manifest.json is not an object".to_string()));
    };
    if text(manifest, "type") != Some(MANIFEST_TYPE) {
        return Err(Error::NotForeign(format!(
            "the manifest says it is a {:?}, and not a Penpot export",
            text(manifest, "type").unwrap_or_default()
        )));
    }
    let version = manifest
        .get("version")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::UnknownVersion("the manifest does not say which version it is".to_string()))?;
    if version != PENPOT_VERSION {
        return Err(Error::UnknownVersion(format!(
            "the export is version {version}, and this reader knows version {PENPOT_VERSION}"
        )));
    }
    let Some(files) = manifest.get("files").and_then(Value::as_array) else {
        return Err(Error::Malformed("the manifest lists no files".to_string()));
    };
    if files.is_empty() {
        return Err(Error::Malformed("the manifest lists no files".to_string()));
    }

    let mut pages = Vec::new();
    let mut nodes = 0usize;
    for file in files {
        let Some(id) = file.get("id").and_then(Value::as_str) else {
            return Err(Error::Malformed("a file of the manifest has no id".to_string()));
        };
        let prefix = format!("files/{id}/pages/");
        // The parts of the archive, as the archive names them.
        let mut page_ids: Vec<String> = Vec::new();
        for name in package.names() {
            let name = craftkit_zip::normalize(name);
            let Some(rest) = name.strip_prefix(&prefix) else { continue };
            if !rest.ends_with(".json") || rest.contains('/') {
                continue;
            }
            page_ids.push(rest.trim_end_matches(".json").to_string());
        }
        page_ids.sort();
        page_ids.dedup();
        if page_ids.len() > MAX_FOREIGN_PAGES {
            return Err(Error::TooLarge(format!("the export holds more than {MAX_FOREIGN_PAGES} pages")));
        }
        for page_id in page_ids {
            let Some(page) = read_json(&mut package, &format!("{prefix}{page_id}.json"), &mut total)? else {
                return Err(missing(&format!("{prefix}{page_id}.json")));
            };
            let Some(page) = page.as_object() else {
                return Err(Error::Malformed(format!("the page {page_id} is not an object")));
            };
            let name = text(page, "name").unwrap_or(page_id.as_str()).to_string();
            let folder = format!("{prefix}{page_id}/");
            let file = format!("files/{id}/");
            let shapes = shapes_of_page(&mut package, &folder, &mut total)?;
            let roots = roots_of_page(&shapes);
            let mut children = Vec::new();
            for root in roots {
                children.push(shape_node(&shapes, &root, &folder, &file, &package, 1, &mut nodes)?);
            }
            pages.push(Page { name, nodes: children });
        }
    }

    Ok(Design { container: Container::Penpot, version, pages })
}

/// Every shape of a page, by its id.
fn shapes_of_page(
    package: &mut Package<'_>,
    folder: &str,
    total: &mut u64,
) -> Result<BTreeMap<String, Value>, Error> {
    let mut shapes = BTreeMap::new();
    let names: Vec<String> = package
        .names()
        .into_iter()
        .map(craftkit_zip::normalize)
        .filter(|name| name.starts_with(folder) && name.ends_with(".json"))
        .collect();
    for name in names {
        let Some(id) = name.strip_prefix(folder).and_then(|rest| rest.strip_suffix(".json")) else {
            continue;
        };
        let Some(shape) = read_json(package, &name, total)? else { continue };
        shapes.insert(id.to_string(), shape);
    }
    Ok(shapes)
}

/// The shapes a page shows at the top: the children of its **root
/// frame**, or — when the page has no root frame — the shapes no other
/// shape holds.
fn roots_of_page(shapes: &BTreeMap<String, Value>) -> Vec<String> {
    let mut held: Vec<String> = Vec::new();
    for shape in shapes.values() {
        if let Some(shape) = shape.as_object() {
            for child in children_of(shape) {
                held.push(child.to_string());
            }
        }
    }
    // The **root frame** is the page's own frame: it is what holds the
    // page's shapes, and it is a node like any other.
    if shapes.contains_key(ROOT_ID) {
        return vec![ROOT_ID.to_string()];
    }
    shapes.keys().filter(|id| !held.contains(&id.to_string())).cloned().collect()
}

/// The ids of the shapes a shape holds.
fn children_of(shape: &serde_json::Map<String, Value>) -> Vec<&str> {
    let Some(children) = shape.get("shapes").and_then(Value::as_array) else {
        return Vec::new();
    };
    children.iter().filter_map(|child| child.as_str()).collect()
}

/// The node a shape is.
fn shape_node(
    shapes: &BTreeMap<String, Value>,
    id: &str,
    folder: &str,
    file: &str,
    package: &Package<'_>,
    depth: usize,
    nodes: &mut usize,
) -> Result<Node, Error> {
    if depth > MAX_FOREIGN_DEPTH {
        return Err(Error::TooLarge(format!("the tree of shapes is deeper than {MAX_FOREIGN_DEPTH}")));
    }
    *nodes += 1;
    if *nodes > MAX_FOREIGN_NODES {
        return Err(Error::TooLarge(format!("the container holds more than {MAX_FOREIGN_NODES} nodes")));
    }
    let Some(shape) = shapes.get(id) else {
        return Err(missing(&format!("{folder}{id}.json")));
    };
    let Some(shape) = shape.as_object() else {
        return Err(Error::Malformed(format!("the shape {id} is not an object")));
    };

    let kind = kind_of(text(shape, "type").unwrap_or_default());
    let name = text(shape, "name").unwrap_or_default().to_string();
    let visible = !shape.get("hidden").and_then(Value::as_bool).unwrap_or(false);
    let opacity = number(shape, "opacity").unwrap_or(1.0);
    let bounds = bounds_of(shape);

    // A shape that paints an image names a media record: a record that
    // is not in the archive is a hole in the drawing.
    for key in ["fill_image", "stroke_image"] {
        if let Some(media) = shape
            .get(key)
            .and_then(Value::as_object)
            .and_then(|image| image.get("id"))
            .and_then(Value::as_str)
            && !has_media(package, file, media)
        {
            return Err(missing(&format!("the media record {media}")));
        }
    }

    let mut children = Vec::new();
    for child in children_of(shape) {
        children.push(shape_node(shapes, child, folder, file, package, depth + 1, nodes)?);
    }

    Ok(Node { kind, name, visible, opacity, bounds, children })
}

/// Whether the archive holds the media record of that id.
fn has_media(package: &Package<'_>, file: &str, id: &str) -> bool {
    let media = craftkit_zip::normalize(&format!("{file}media/{id}.json"));
    if package.has(&media) {
        return true;
    }
    let object = craftkit_zip::normalize(&format!("objects/{id}.json"));
    package.has(&object)
}

/// What kind of node a shape is.
///
/// A kind this model has no name for is kept by its own name, so that a
/// caller can say what it saw.
fn kind_of(kind: &str) -> NodeKind {
    match kind {
        "frame" => NodeKind::Frame,
        "group" => NodeKind::Group,
        "rect" | "circle" => NodeKind::Shape,
        "path" => NodeKind::Path,
        "text" => NodeKind::Text,
        "image" => NodeKind::Image,
        other => NodeKind::Other(other.to_string()),
    }
}

/// The box a shape is in.
fn bounds_of(shape: &serde_json::Map<String, Value>) -> Option<Bounds> {
    Some(Bounds {
        x: number(shape, "x")?,
        y: number(shape, "y")?,
        width: number(shape, "width")?,
        height: number(shape, "height")?,
    })
}
