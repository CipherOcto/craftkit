//! The **`.sketch`** container: the file Sketch writes, read from the
//! public description of the format.
//!
//! A `.sketch` file is a ZIP archive. `meta.json` says which version of
//! Sketch saved it and which **format version** the file is. `document.json`
//! says which pages the document has, in order. Each page is its own
//! part, `pages/<id>.json`, and holds the tree of layers of that page.
//! The images a layer points at are parts of the archive too, under
//! `images/`.
//!
//! Every object carries its kind in `_class`, so the reader knows what a
//! layer is without guessing. A file saved by a Sketch older than 48 —
//! when the text was not plain JSON — is **refused**, and so is a file
//! whose format version this reader does not know.

use craftkit_zip::Package;
use serde_json::Value;

use crate::{
    Bounds, Container, Design, Error, MAX_FOREIGN_DEPTH, MAX_FOREIGN_NODES, MAX_FOREIGN_PAGES,
    MAX_SKETCH_FORMAT, MIN_SKETCH_APP, Node, NodeKind, Page, missing, number, read_json, text,
};

/// Read a `.sketch` file into the neutral model.
pub fn read_sketch(bytes: &[u8]) -> Result<Design, Error> {
    let mut package = Package::open(bytes).map_err(|error| Error::Malformed(error.to_string()))?;
    let mut total = 0u64;

    let Some(meta) = read_json(&mut package, "meta.json", &mut total)? else {
        return Err(Error::NotForeign("the archive holds no meta.json".to_string()));
    };
    let Some(meta) = meta.as_object() else {
        return Err(Error::Malformed("meta.json is not an object".to_string()));
    };

    // The **format version** is the file's own: a version this reader
    // does not know is refused, and not guessed at.
    let version = meta.get("version").and_then(Value::as_u64).ok_or_else(|| {
        Error::UnknownVersion("the file does not say which format version it is".to_string())
    })?;
    if version > MAX_SKETCH_FORMAT {
        return Err(Error::UnknownVersion(format!(
            "the file is in format version {version}, and this reader knows up to {MAX_SKETCH_FORMAT}"
        )));
    }
    // The **version of Sketch** that saved it: an older one wrote the
    // text as something other than JSON.
    let app = app_major(meta);
    let Some(app) = app else {
        return Err(Error::UnknownVersion(
            "the file does not say which version of Sketch saved it".to_string(),
        ));
    };
    if app < MIN_SKETCH_APP {
        return Err(Error::UnknownVersion(format!(
            "the file was saved by Sketch {app}, and this reader knows Sketch {MIN_SKETCH_APP} and newer"
        )));
    }

    let Some(document) = read_json(&mut package, "document.json", &mut total)? else {
        return Err(Error::NotForeign("the archive holds no document.json".to_string()));
    };
    let Some(document) = document.as_object() else {
        return Err(Error::Malformed("document.json is not an object".to_string()));
    };
    let Some(refs) = document.get("pages").and_then(Value::as_array) else {
        return Err(Error::Malformed("the document lists no pages".to_string()));
    };
    if refs.len() > MAX_FOREIGN_PAGES {
        return Err(Error::TooLarge(format!("the document lists more than {MAX_FOREIGN_PAGES} pages")));
    }

    let mut pages = Vec::new();
    let mut nodes = 0usize;
    for reference in refs {
        let Some(id) = reference.get("_ref").and_then(Value::as_str) else {
            return Err(Error::Malformed("a page of the document has no reference".to_string()));
        };
        let Some(id) = id.strip_prefix("pages/") else {
            return Err(Error::Malformed(format!("the document points at {id}, which is not a page of it")));
        };
        let id = id.strip_suffix(".json").unwrap_or(id);
        let Some(page) = read_json(&mut package, &format!("pages/{id}.json"), &mut total)? else {
            return Err(missing(&format!("pages/{id}.json")));
        };
        let Some(page) = page.as_object() else {
            return Err(Error::Malformed(format!("the page {id} is not an object")));
        };
        let name = text(page, "name").unwrap_or_default().to_string();
        let mut children = Vec::new();
        if let Some(layers) = page.get("layers").and_then(Value::as_array) {
            for layer in layers {
                children.push(layer_node(layer, &package, 1, &mut nodes)?);
            }
        }
        pages.push(Page { name, nodes: children });
    }

    Ok(Design { container: Container::Sketch, version, pages })
}

/// The **major version** of the Sketch that saved the file
/// (`"50.2"` → 50).
fn app_major(meta: &serde_json::Map<String, Value>) -> Option<u32> {
    let app = text(meta, "appVersion")?;
    app.split('.').next()?.trim().parse().ok()
}

/// The node a layer is.
fn layer_node(layer: &Value, package: &Package<'_>, depth: usize, nodes: &mut usize) -> Result<Node, Error> {
    if depth > MAX_FOREIGN_DEPTH {
        return Err(Error::TooLarge(format!("the tree of layers is deeper than {MAX_FOREIGN_DEPTH}")));
    }
    *nodes += 1;
    if *nodes > MAX_FOREIGN_NODES {
        return Err(Error::TooLarge(format!("the container holds more than {MAX_FOREIGN_NODES} nodes")));
    }
    let Some(layer) = layer.as_object() else {
        return Err(Error::Malformed("a layer is not an object".to_string()));
    };

    let class = text(layer, "_class").unwrap_or_default();
    let kind = kind_of(class);
    let name = text(layer, "name").unwrap_or_default().to_string();
    let visible = layer.get("isVisible").and_then(Value::as_bool).unwrap_or(true);
    let opacity = number(layer, "opacity").unwrap_or(1.0);
    let bounds = layer.get("frame").and_then(bounds_of);

    // A layer that points at an image names a part of the archive: a
    // part that is not there is a hole in the drawing, and a hole is
    // reported.
    if let Some(reference) = layer
        .get("image")
        .and_then(Value::as_object)
        .and_then(|image| image.get("_ref"))
        .and_then(Value::as_str)
        && !package.has(reference)
    {
        return Err(missing(reference));
    }

    let mut children = Vec::new();
    if let Some(layers) = layer.get("layers").and_then(Value::as_array) {
        for child in layers {
            children.push(layer_node(child, package, depth + 1, nodes)?);
        }
    }

    Ok(Node { kind, name, visible, opacity, bounds, children })
}

/// What kind of node a layer is.
///
/// A kind this model has no name for is kept by its own name, so that a
/// caller can say what it saw.
fn kind_of(class: &str) -> NodeKind {
    match class {
        "artboard" | "symbolMaster" => NodeKind::Frame,
        "group" | "shapeGroup" => NodeKind::Group,
        "shape" => NodeKind::Shape,
        "shapePath" => NodeKind::Path,
        "text" => NodeKind::Text,
        "bitmap" => NodeKind::Image,
        other => NodeKind::Other(other.to_string()),
    }
}

/// The box a layer is in.
fn bounds_of(frame: &Value) -> Option<Bounds> {
    let frame = frame.as_object()?;
    Some(Bounds {
        x: number(frame, "x")?,
        y: number(frame, "y")?,
        width: number(frame, "width")?,
        height: number(frame, "height")?,
    })
}
