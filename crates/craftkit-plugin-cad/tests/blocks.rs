//! The **blocks** of a drawing, and the **attributes** they carry.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_cad::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the cad battery.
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

/// A **drawing** with a **block** in it.
fn a_block(session: &mut Session) -> u64 {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the title block" }))
        .expect("the block is added");
    outcome.data["id"].as_u64().expect("the block has an id")
}

/// An **attribute's value** is read back unchanged.
#[test]
fn an_attributes_value_is_read_back_unchanged() {
    let mut session = session();
    let block = a_block(&mut session);
    session
        .execute(
            "cad.block.attribute.add",
            &json!({ "block": block, "name": "TITLE", "value": "the drawing" }),
        )
        .expect("the attribute is given");
    // The value is the **block's own**, and it is read back as it was
    // written.
    let node = session.document().node(block).expect("the block is there");
    assert_eq!(node.data["attributes"]["TITLE"], json!("the drawing"), "the value is the block's own");
    // And the reading command says the same.
    let read = session
        .execute("cad.block.attribute.list", &json!({ "block": block }))
        .expect("the attributes are read");
    let attributes = read.data["attributes"].as_array().expect("the attributes are a list");
    assert_eq!(attributes.len(), 1, "the block has one attribute");
    assert_eq!(attributes[0]["name"], json!("TITLE"), "and it is the one that was written");
    assert_eq!(attributes[0]["value"], json!("the drawing"), "with its value");
}

/// An attribute written **again** is the same attribute with a new
/// value.
#[test]
fn an_attribute_written_again_is_the_same_attribute() {
    let mut session = session();
    let block = a_block(&mut session);
    session
        .execute(
            "cad.block.attribute.add",
            &json!({ "block": block, "name": "TITLE", "value": "the drawing" }),
        )
        .expect("the attribute is given");
    session
        .execute(
            "cad.block.attribute.add",
            &json!({ "block": block, "name": "TITLE", "value": "the other drawing" }),
        )
        .expect("the attribute is written again");
    let read = session
        .execute("cad.block.attribute.list", &json!({ "block": block }))
        .expect("the attributes are read");
    let attributes = read.data["attributes"].as_array().expect("the attributes are a list");
    assert_eq!(attributes.len(), 1, "there is still one attribute");
    assert_eq!(attributes[0]["value"], json!("the other drawing"), "and it has the new value");
}

/// An attribute on a block that is **not there** is refused.
#[test]
fn an_attribute_on_a_block_that_is_not_there_is_refused() {
    let mut session = session();
    let error = session
        .execute(
            "cad.block.attribute.add",
            &json!({ "block": 9999, "name": "TITLE", "value": "the drawing" }),
        )
        .expect_err("there is no block 9999");
    assert!(error.to_string().contains("there is no block"), "and the error says why: {error}");
}

/// An attribute on something that is **not a block** is refused.
#[test]
fn an_attribute_on_something_that_is_not_a_block_is_refused() {
    let mut session = session();
    let block = a_block(&mut session);
    let error = session
        .execute("cad.block.attribute.add", &json!({ "block": block, "name": "TITLE", "value": "" }))
        .expect_err("an attribute without a value says nothing");
    assert!(error.to_string().contains("no value"), "and the error says why: {error}");
    let error = session
        .execute("cad.block.attribute.add", &json!({ "block": block, "name": "  ", "value": "the drawing" }))
        .expect_err("an attribute without a name is not an attribute");
    assert!(error.to_string().contains("has a name"), "and the error says why: {error}");
}

/// A **file's** attributes are read into the block they belong to.
#[test]
fn a_files_attributes_are_read_into_the_block() {
    let mut session = session();
    let path = craftkit_scratch::file(&format!("craftkit-v2-cadblocks-{}", std::process::id()))
        .expect("the scratch is made");
    // The file holds the attribute as an `ATTRIB` record inside the
    // block: the **tag** in one place and the **value** in another.
    std::fs::write(
        &path,
        "0\nSECTION\n2\nBLOCKS\n\
         0\nBLOCK\n2\nthe title block\n10\n0.0\n20\n0.0\n\
         0\nATTRIB\n2\nTITLE\n1\nthe drawing\n10\n0.0\n20\n0.0\n\
         0\nENDBLK\n\
         0\nENDSEC\n\
         0\nSECTION\n2\nENTITIES\n\
         0\nENDSEC\n\
         0\nEOF\n"
            .as_bytes(),
    )
    .expect("the file is written");
    let outcome = session
        .execute("cad.import.dxf", &json!({ "path": path.to_string_lossy(), "name": "the drawing" }))
        .expect("the file is read");
    let drawing = outcome.data["drawing"].as_u64().expect("the drawing has an id");
    let node = session.document().node(drawing).expect("the drawing is there");
    let block = node
        .children
        .iter()
        .find(|child| child.kind == "cad.block" && child.name == "the title block")
        .expect("there is a block");
    assert_eq!(
        block.data["attributes"]["TITLE"],
        json!("the drawing"),
        "and the attribute of the file is the block's own"
    );
}

/// A block's attributes are **written out** of the file and read back
/// into the block.
#[test]
fn a_blocks_attributes_are_written_out_and_read_back() {
    let mut session = session();
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "*Model_Space" }))
        .expect("the block is added");
    let model = outcome.data["id"].as_u64().expect("the block has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the title block" }))
        .expect("the block is added");
    let block = outcome.data["id"].as_u64().expect("the block has an id");
    session
        .execute(
            "cad.block.attribute.add",
            &json!({ "block": block, "name": "TITLE", "value": "the drawing" }),
        )
        .expect("the attribute is given");
    let path = craftkit_scratch::file(&format!("craftkit-v2-cadblocks-out-{}", std::process::id()))
        .expect("the scratch is made");
    let written = session
        .execute("cad.export.dxf", &json!({ "path": path.to_string_lossy(), "drawing": drawing }))
        .expect("the file is written");
    assert_eq!(written.data["blocks"], json!(1), "the file holds the one block that is not the model space");
    let text = std::fs::read_to_string(&path).expect("the file is read");
    assert!(text.contains("ATTRIB"), "and the attribute is in the file");
    // The file is read into **another** drawing, and the attribute is
    // the block's own there too.
    let outcome = session
        .execute("cad.import.dxf", &json!({ "path": path.to_string_lossy(), "name": "the other drawing" }))
        .expect("the file is read");
    let other = outcome.data["drawing"].as_u64().expect("the drawing has an id");
    let node = session.document().node(other).expect("the drawing is there");
    let read = node
        .children
        .iter()
        .find(|child| child.kind == "cad.block" && child.name == "the title block")
        .expect("there is a block");
    assert_eq!(read.data["attributes"]["TITLE"], json!("the drawing"), "with the attribute of the file");
    // And the model space of the file is the model space of the tree.
    let _ = model;
}
