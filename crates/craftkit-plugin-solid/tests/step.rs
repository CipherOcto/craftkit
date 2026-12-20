//! The **STEP** exchange of a body: a body is written as a Part 21 file and
//! read back as the body it was.
//!
//! The plan's own proof: a body written as STEP reads back as the same body;
//! a STEP file that is not a body is refused; an export that cannot represent
//! the body is refused rather than written with a hole in it.

use std::path::PathBuf;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands linked into
/// the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_solid::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the solid battery.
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

/// A **solid document**.
fn a_document(session: &mut Session, name: &str) -> u64 {
    let outcome =
        session.execute("solid.document.add", &json!({ "name": name })).expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **feature** of a document, and its id.
fn a_feature(session: &mut Session, document: u64, kind: &str, name: &str, values: Json) -> u64 {
    let outcome = session
        .execute(
            "solid.feature.add",
            &json!({ "document": document, "kind": kind, "name": name, "values": values }),
        )
        .expect("the feature is added");
    outcome.data["id"].as_u64().expect("the feature has an id")
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// The plan's kind of a node.
fn kind_of(session: &Session, node: u64) -> String {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").kind.clone()
}

/// A body with the node ids taken out, so two documents' bodies compare.
fn comparable(body: &Json) -> Json {
    let mut copy = body.clone();
    if let Some(map) = copy.as_object_mut() {
        map.remove("document");
        if let Some(solids) = map.get_mut("solids").and_then(|solids| solids.as_array_mut()) {
            for solid in solids {
                if let Some(solid) = solid.as_object_mut() {
                    solid.remove("id");
                }
            }
        }
    }
    copy
}

/// A document's feature facts with the node ids taken out.
fn comparable_features(features: &Json) -> Json {
    let mut copy = features.clone();
    if let Some(items) = copy.as_array_mut() {
        for item in items {
            if let Some(item) = item.as_object_mut() {
                item.remove("id");
            }
        }
    }
    copy
}

/// A scratch path of this test's own.
fn a_path(name: &str) -> PathBuf {
    craftkit_scratch::file(name).expect("the scratch is made")
}

/// A file of this test's own, written with **text**.
fn a_file(name: &str, text: &str) -> String {
    let path = a_path(&format!("{name}-{}.step", std::process::id()));
    std::fs::write(&path, text).expect("the file is written");
    path.to_string_lossy().to_string()
}

/// A **STEP file** around a `DATA` section.
fn a_step(data: &str) -> String {
    let mut text = String::new();
    text.push_str("ISO-10303-21;\n");
    text.push_str("HEADER;\n");
    text.push_str("FILE_DESCRIPTION(('x'),'2;1');\n");
    text.push_str("FILE_NAME('x','1970-01-01T00:00:00',(''),(''),'','','');\n");
    text.push_str("FILE_SCHEMA(('CRAFTKIT_SOLID_1'));\n");
    text.push_str("ENDSEC;\n");
    text.push_str("DATA;\n");
    text.push_str(data);
    text.push('\n');
    text.push_str("ENDSEC;\n");
    text.push_str("END-ISO-10303-21;\n");
    text
}

/// A placement at the origin with its axes along `x`, `y` and `z`.
const PLACEMENT: &str = "#1=CARTESIAN_POINT('',(0.,0.,0.));\n#2=DIRECTION('',(0.,0.,1.));\n#3=DIRECTION('',(1.,0.,0.));\n#4=AXIS2_PLACEMENT_3D('',#1,#2,#3);\n";

/// The number of nodes of a kind in the document.
fn count_of(session: &Session, kind: &str) -> usize {
    session.document().walk().filter(|node| node.kind == kind).count()
}

/// A body written as STEP reads back as the same body, and writing it again
/// writes the same file.
#[test]
fn a_body_written_as_step_reads_back_as_the_same_body() {
    let mut session = session();
    let document = a_document(&mut session, "the part");
    a_feature(
        &mut session,
        document,
        "box",
        "block",
        json!({ "length": 10.0, "width": 20.0, "height": 5.0 }),
    );
    a_feature(
        &mut session,
        document,
        "cylinder",
        "pin",
        json!({ "radius": 2.0, "height": 10.0, "x": 3.0, "y": 4.0, "z": 5.0 }),
    );
    let original = session
        .execute("solid.body.rebuild", &json!({ "document": document }))
        .expect("the body rebuilds")
        .data;

    // Write the body as STEP.
    let path = a_path("part.step");
    let path_text = path.to_string_lossy().to_string();
    let outcome = session
        .execute("solid.step.export", &json!({ "document": document, "path": path_text }))
        .expect("the body is written");
    assert_eq!(outcome.data["path"], json!(path_text), "the answer names the file");
    assert_eq!(outcome.data["document"], json!(document), "and the document");
    assert_eq!(outcome.data["features"], json!(2), "and the two features");
    let bytes = outcome.data["bytes"].as_u64().expect("the bytes are a number") as usize;
    let text = std::fs::read_to_string(&path).expect("the file is written");
    assert_eq!(text.len(), bytes, "the answer counts the bytes that were written");
    assert!(text.starts_with("ISO-10303-21;"), "the file begins as a STEP file");
    assert!(text.contains("HEADER;"), "it has a header");
    assert!(text.contains("DATA;"), "and data");
    assert!(text.contains("BLOCK('block',"), "the box is a BLOCK: {text}");
    assert!(text.contains("RIGHT_CIRCULAR_CYLINDER('pin',"), "the cylinder is a RIGHT_CIRCULAR_CYLINDER");
    assert!(text.ends_with("END-ISO-10303-21;\n"), "and it ends as a STEP file");

    // The same body writes the same file.
    let again = a_path("again.step");
    let again_text = again.to_string_lossy().to_string();
    session
        .execute("solid.step.export", &json!({ "document": document, "path": again_text }))
        .expect("the body is written again");
    let written_again = std::fs::read_to_string(&again).expect("the second file is written");
    assert_eq!(text, written_again, "the same body writes the same file");

    // Read the file back as a new solid document.
    let imported = session
        .execute("solid.step.import", &json!({ "path": path_text, "name": "the read part" }))
        .expect("the file is read");
    let read = imported.data["document"].as_u64().expect("the document has an id");
    assert_eq!(imported.data["name"], json!("the read part"), "the document has the name it was given");
    assert_eq!(imported.data["features"], json!(2), "with the two features of the file");
    assert_eq!(kind_of(&session, read), "solid.document", "the read node is a solid document");
    let read_node = session.document().node(read).expect("the read document is in the tree");
    assert_eq!(read_node.name, "the read part", "and its name is on the node");

    // The read body is the same body: the same solids, the same volume, area
    // and bounds, and the same feature list.
    let back = session
        .execute("solid.body.rebuild", &json!({ "document": read }))
        .expect("the read body rebuilds")
        .data;
    assert_eq!(comparable(&original), comparable(&back), "the body reads back as the same body");
    assert_eq!(
        comparable_features(&facts_of(&session, document)["features"]),
        comparable_features(&facts_of(&session, read)["features"]),
        "and the feature list reads back as the same list"
    );

    // Writing the read body writes the same file again.
    let round = a_path("round.step");
    let round_text = round.to_string_lossy().to_string();
    session
        .execute("solid.step.export", &json!({ "document": read, "path": round_text }))
        .expect("the read body is written");
    let written_round = std::fs::read_to_string(&round).expect("the round-trip file is written");
    assert_eq!(text, written_round, "the read body writes the same file");

    // Without a name, the document is named after the file.
    let named =
        session.execute("solid.step.import", &json!({ "path": path_text })).expect("the file is read again");
    assert_eq!(named.data["name"], json!("part"), "the document is named after the file's stem");
    let read_again = named.data["document"].as_u64().expect("the document has an id");
    assert_eq!(kind_of(&session, read_again), "solid.document", "the second read is a solid document too");
}

/// A STEP file that is not a body is refused, and an export that cannot
/// represent the body writes nothing.
#[test]
fn a_step_file_that_is_not_a_body_is_refused_and_an_export_that_cannot_represent_the_body_writes_nothing() {
    let mut session = session();
    let empty = a_document(&mut session, "empty");
    let part = a_document(&mut session, "the part");
    let block = a_feature(
        &mut session,
        part,
        "box",
        "block",
        json!({ "length": 10.0, "width": 20.0, "height": 5.0 }),
    );

    // A document with no body is refused, and the file is not written.
    let empty_path = a_path("empty.step");
    let empty_text = empty_path.to_string_lossy().to_string();
    let refused = session
        .execute("solid.step.export", &json!({ "document": empty, "path": empty_text }))
        .expect_err("a document with no body cannot be exported");
    assert!(refused.to_string().contains("cannot be exported"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("needs at least one feature"), "and why: {refused}");
    assert!(!empty_path.exists(), "nothing was written");

    // A file that is already there is left whole when the export is refused.
    let kept_path = a_path("kept.step");
    let kept_text = kept_path.to_string_lossy().to_string();
    std::fs::write(&kept_path, "previous contents").expect("the previous file is written");
    let refused = session
        .execute("solid.step.export", &json!({ "document": empty, "path": kept_text }))
        .expect_err("a document with no body cannot be exported");
    assert!(refused.to_string().contains("cannot be exported"), "the refusal says: {refused}");
    assert_eq!(
        std::fs::read_to_string(&kept_path).expect("the previous file is still there"),
        "previous contents",
        "the previous file is left as it was"
    );

    // A path that cannot be written is refused, and nothing is left behind.
    let missing_directory = craftkit_scratch::dir("solid-step-missing").expect("the scratch dir is made");
    let unwritable = missing_directory.join("nowhere").join("body.step");
    let refused = session
        .execute("solid.step.export", &json!({ "document": part, "path": unwritable.to_string_lossy() }))
        .expect_err("a path that cannot be written is refused");
    assert!(refused.to_string().contains("cannot be written"), "the refusal says: {refused}");
    assert!(!unwritable.exists(), "nothing was written");

    // An empty path, a node that is not a document and a missing document are
    // refused.
    let refused = session
        .execute("solid.step.export", &json!({ "document": part, "path": "  " }))
        .expect_err("an empty path is refused");
    assert!(refused.to_string().contains("a file has a path"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.step.export",
            &json!({ "document": block, "path": a_path("x.step").to_string_lossy() }),
        )
        .expect_err("a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.step.export",
            &json!({ "document": 999_999, "path": a_path("y.step").to_string_lossy() }),
        )
        .expect_err("a missing document is refused");
    assert!(refused.to_string().contains("there is no document `999999`"), "the refusal says: {refused}");

    // The refused imports below write no document.
    let documents_before = count_of(&session, "solid.document");

    // A file that is not a STEP file.
    let path = a_file("plain", "hello, this is not a STEP file");
    let refused =
        session.execute("solid.step.import", &json!({ "path": path })).expect_err("not a STEP file");
    assert!(refused.to_string().contains("not a STEP file"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("ISO-10303-21"), "and names the opening line: {refused}");

    // A STEP file that ends without its closing line.
    let path = a_file("unfinished", "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\n");
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("no end line");
    assert!(refused.to_string().contains("does not end"), "the refusal says: {refused}");

    // A STEP file with no DATA section.
    let path = a_file("nodata", "ISO-10303-21;\nHEADER;\nENDSEC;\nEND-ISO-10303-21;\n");
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("no data");
    assert!(refused.to_string().contains("holds no DATA section"), "the refusal says: {refused}");

    // A STEP file with no solid in it.
    let path = a_file("nobody", &a_step("#1=CARTESIAN_POINT('',(0.,0.,0.));"));
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("no solid");
    assert!(refused.to_string().contains("not a STEP body"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("holds no solid"), "and says what is missing: {refused}");

    // An entity this reader does not build is refused by name.
    let path =
        a_file("unknown", &a_step("#1=CARTESIAN_POINT('',(0.,0.,0.));\n#2=ADVANCED_FACE('',(),#1,.T.);"));
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("unknown entity");
    assert!(refused.to_string().contains("`ADVANCED_FACE`"), "the refusal names the entity: {refused}");
    assert!(refused.to_string().contains("BLOCK"), "and the entities a body is: {refused}");

    // A malformed statement, a repeated entity number and a missing reference
    // are refused by name.
    let path = a_file("malformed", &a_step("#1 CARTESIAN_POINT('',(0.,0.,0.));"));
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("malformed");
    assert!(refused.to_string().contains("has no `=`"), "the refusal says: {refused}");
    let path =
        a_file("repeated", &a_step("#1=CARTESIAN_POINT('',(0.,0.,0.));\n#1=CARTESIAN_POINT('',(1.,0.,0.));"));
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("repeated id");
    assert!(refused.to_string().contains("defines `#1` twice"), "the refusal says: {refused}");
    let path = a_file("noref", &a_step("#5=BLOCK('box',#9,1.,1.,1.);"));
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("missing ref");
    assert!(refused.to_string().contains("`#9`"), "the refusal names the reference: {refused}");
    assert!(refused.to_string().contains("is not in the file"), "and says it is not there: {refused}");

    // A rotated placement is refused: a feature has a place and no rotation.
    let rotated = "#1=CARTESIAN_POINT('',(0.,0.,0.));\n#2=DIRECTION('',(0.,0.,1.));\n#3=DIRECTION('',(0.,1.,0.));\n#4=AXIS2_PLACEMENT_3D('',#1,#2,#3);\n#5=BLOCK('box',#4,1.,1.,1.);";
    let path = a_file("rotated", &a_step(rotated));
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("rotated");
    assert!(refused.to_string().contains("is rotated"), "the refusal says: {refused}");

    // A solid whose length is zero, whose name is empty, or whose name is
    // repeated is refused by name.
    let path = a_file("zero", &a_step(&format!("{PLACEMENT}#5=BLOCK('box',#4,0.,1.,1.);")));
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("zero length");
    assert!(refused.to_string().contains("above zero"), "the refusal says: {refused}");
    let path = a_file("unnamed", &a_step(&format!("{PLACEMENT}#5=BLOCK('',#4,1.,1.,1.);")));
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("no name");
    assert!(refused.to_string().contains("has no name"), "the refusal says: {refused}");
    let path = a_file(
        "twins",
        &a_step(&format!("{PLACEMENT}#5=BLOCK('box',#4,1.,1.,1.);\n#6=BLOCK('box',#4,2.,1.,1.);")),
    );
    let refused = session.execute("solid.step.import", &json!({ "path": path })).expect_err("two names");
    assert!(refused.to_string().contains("two solids named `box`"), "the refusal says: {refused}");

    // A file that is not there and an empty path are refused.
    let missing = a_path(&format!("absent-{}.step", std::process::id()));
    let refused = session
        .execute("solid.step.import", &json!({ "path": missing.to_string_lossy() }))
        .expect_err("a file that is not there is refused");
    assert!(refused.to_string().contains("cannot be read"), "the refusal says: {refused}");
    let refused = session.execute("solid.step.import", &json!({ "path": " " })).expect_err("empty path");
    assert!(refused.to_string().contains("a file has a path"), "the refusal says: {refused}");

    // Not one of the refused imports wrote a document.
    assert_eq!(count_of(&session, "solid.document"), documents_before, "no refused import wrote a document");
}
