//! The **IGES 5.3** exchange of a body: a body is written as an IGES 5.3
//! fixed-format file and read back as the body it was.
//!
//! The plan's own proof: a body written as IGES 5.3 reads back as the same
//! body; an IGES file of the wrong version is refused.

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
    let path = a_path(&format!("{name}-{}.igs", std::process::id()));
    std::fs::write(&path, text).expect("the file is written");
    path.to_string_lossy().to_string()
}

/// The number of nodes of a kind in the document.
fn count_of(session: &Session, kind: &str) -> usize {
    session.document().walk().filter(|node| node.kind == kind).count()
}

/// A line of the fixed format: its data columns and its section letter.
fn section_of(line: &str) -> Option<char> {
    line.chars().nth(72)
}

/// The same file with its Global section changed: **from** must be in the
/// concatenated Global data, and the data is put back into the same number of
/// lines.
fn with_global(text: &str, from: &str, to: &str) -> String {
    let lines: Vec<String> = text.split('\n').filter(|line| !line.is_empty()).map(str::to_string).collect();
    let mut data = String::new();
    for line in &lines {
        if section_of(line) == Some('G') {
            data.extend(line.chars().take(72));
        }
    }
    assert!(data.contains(from), "the Global section holds `{from}`: {data}");
    let changed: Vec<char> = data.replacen(from, to, 1).chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut chunk = 0usize;
    for line in &lines {
        if section_of(line) == Some('G') {
            let piece: String = changed.iter().skip(chunk * 72).take(72).collect();
            chunk += 1;
            out.push(format!("{piece:<72}G{chunk:>7}"));
        } else {
            out.push(line.clone());
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// The same file with the first line whose section is `section` changed in
/// column 73 to `letter`.
fn with_section_letter(text: &str, section: char, letter: char) -> String {
    let mut out = String::new();
    let mut changed = false;
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        if !changed && section_of(line) == Some(section) {
            let chars: Vec<char> = line.chars().collect();
            let mut rebuilt: String = chars.iter().take(72).collect();
            rebuilt.push(letter);
            rebuilt.extend(chars.iter().skip(73));
            out.push_str(&rebuilt);
            changed = true;
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    assert!(changed, "a line of section {section} is in the file");
    out
}

/// The same file with the last parameter line's entity pointer changed.
fn with_last_p_owner(text: &str, owner: &str) -> String {
    let lines: Vec<String> = text.split('\n').filter(|line| !line.is_empty()).map(str::to_string).collect();
    let last = lines.iter().rposition(|line| section_of(line) == Some('P')).expect("a parameter line");
    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index == last {
            let chars: Vec<char> = line.chars().collect();
            let start: String = chars.iter().take(64).collect();
            let tail: String = chars.iter().skip(72).collect();
            out.push_str(&format!("{start}{owner:>8}"));
            out.push_str(&tail);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// The same file with its last solid removed: its two directory lines and
/// its parameter line.
fn without_last_solid(text: &str) -> String {
    let lines: Vec<String> = text.split('\n').filter(|line| !line.is_empty()).map(str::to_string).collect();
    let d_lines: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| section_of(line) == Some('D'))
        .map(|(index, _)| index)
        .collect();
    let p_lines: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| section_of(line) == Some('P'))
        .map(|(index, _)| index)
        .collect();
    let drop_d = d_lines.get(d_lines.len().saturating_sub(2)..).unwrap_or(&[]);
    let drop_p = p_lines.last().copied();
    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        if drop_d.contains(&index) || Some(index) == drop_p {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// A body written as IGES 5.3 reads back as the same body, and writing it
/// again writes the same file.
#[test]
fn a_body_written_as_iges_reads_back_as_the_same_body() {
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

    // Write the body as IGES 5.3.
    let path = a_path("part.igs");
    let path_text = path.to_string_lossy().to_string();
    let outcome = session
        .execute("solid.iges.export", &json!({ "document": document, "path": path_text }))
        .expect("the body is written");
    assert_eq!(outcome.data["path"], json!(path_text), "the answer names the file");
    assert_eq!(outcome.data["document"], json!(document), "and the document");
    assert_eq!(outcome.data["features"], json!(2), "and the two features");
    assert_eq!(outcome.data["entities"], json!(4), "and the four entities they are written as");
    let bytes = outcome.data["bytes"].as_u64().expect("the bytes are a number") as usize;
    let text = std::fs::read_to_string(&path).expect("the file is written");
    assert_eq!(text.len(), bytes, "the answer counts the bytes that were written");

    // Every line is eighty columns and carries a section letter in column 73.
    let mut start = 0usize;
    let mut global = 0usize;
    let mut directory = 0usize;
    let mut parameter = 0usize;
    let mut terminate = 0usize;
    for line in text.lines() {
        assert_eq!(line.chars().count(), 80, "the line is eighty columns: {line}");
        match section_of(line) {
            Some('S') => start += 1,
            Some('G') => global += 1,
            Some('D') => directory += 1,
            Some('P') => parameter += 1,
            Some('T') => terminate += 1,
            other => panic!("the section letter is {other:?} in {line}"),
        }
    }
    assert_eq!(start, 1, "one Start section line");
    assert!(global >= 1, "a Global section");
    assert_eq!(directory, 8, "two lines per entity for the four entities");
    assert!(parameter >= 4, "at least one parameter line per entity");
    assert_eq!(terminate, 1, "one Terminate section line");
    assert!(text.contains("     406"), "the Name property is a 406 entity");
    assert!(text.contains("     150"), "the box is a Block (150) entity");
    assert!(text.contains("     154"), "the cylinder is a Right Circular Cylinder (154) entity");
    assert!(text.contains("5Hblock"), "the box's name is a Hollerith string");
    assert!(text.contains("3Hpin"), "the cylinder's name is a Hollerith string");

    // The same body writes the same file.
    let again = a_path("again.igs");
    let again_text = again.to_string_lossy().to_string();
    session
        .execute("solid.iges.export", &json!({ "document": document, "path": again_text }))
        .expect("the body is written again");
    let written_again = std::fs::read_to_string(&again).expect("the second file is written");
    assert_eq!(text, written_again, "the same body writes the same file");

    // Read the file back as a new solid document.
    let imported = session
        .execute("solid.iges.import", &json!({ "path": path_text, "name": "the read part" }))
        .expect("the file is read");
    let read = imported.data["document"].as_u64().expect("the document has an id");
    assert_eq!(imported.data["name"], json!("the read part"), "the document has the name it was given");
    assert_eq!(imported.data["features"], json!(2), "with the two features of the file");
    assert_eq!(kind_of(&session, read), "solid.document", "the read node is a solid document");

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
    let round = a_path("round.igs");
    let round_text = round.to_string_lossy().to_string();
    session
        .execute("solid.iges.export", &json!({ "document": read, "path": round_text }))
        .expect("the read body is written");
    let written_round = std::fs::read_to_string(&round).expect("the round-trip file is written");
    assert_eq!(text, written_round, "the read body writes the same file");

    // Without a name, the document is named after the file.
    let named =
        session.execute("solid.iges.import", &json!({ "path": path_text })).expect("the file is read again");
    assert_eq!(named.data["name"], json!("part"), "the document is named after the file's stem");
    let read_again = named.data["document"].as_u64().expect("the document has an id");
    assert_eq!(kind_of(&session, read_again), "solid.document", "the second read is a solid document too");
}

/// An IGES file of the wrong version is refused, and an export that cannot
/// represent the body writes nothing.
#[test]
fn an_iges_file_of_the_wrong_version_is_refused_and_an_export_that_cannot_represent_the_body_writes_nothing()
{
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
    let good_path = a_path("good.igs");
    session
        .execute("solid.iges.export", &json!({ "document": part, "path": good_path.to_string_lossy() }))
        .expect("the single box is written");
    let good = std::fs::read_to_string(&good_path).expect("the single box file is there");

    // A document with no body is refused, and the file is not written.
    let empty_path = a_path("empty.igs");
    let refused = session
        .execute("solid.iges.export", &json!({ "document": empty, "path": empty_path.to_string_lossy() }))
        .expect_err("a document with no body cannot be exported");
    assert!(refused.to_string().contains("cannot be exported"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("needs at least one feature"), "and why: {refused}");
    assert!(!empty_path.exists(), "nothing was written");

    // A file that is already there is left whole when the export is refused.
    let kept_path = a_path("kept.igs");
    std::fs::write(&kept_path, "previous contents").expect("the previous file is written");
    let refused = session
        .execute("solid.iges.export", &json!({ "document": empty, "path": kept_path.to_string_lossy() }))
        .expect_err("a document with no body cannot be exported");
    assert!(refused.to_string().contains("cannot be exported"), "the refusal says: {refused}");
    assert_eq!(
        std::fs::read_to_string(&kept_path).expect("the previous file is still there"),
        "previous contents",
        "the previous file is left as it was"
    );

    // A path that cannot be written is refused, and nothing is left behind.
    let missing_directory = craftkit_scratch::dir("solid-iges-missing").expect("the scratch dir is made");
    let unwritable = missing_directory.join("nowhere").join("body.igs");
    let refused = session
        .execute("solid.iges.export", &json!({ "document": part, "path": unwritable.to_string_lossy() }))
        .expect_err("a path that cannot be written is refused");
    assert!(refused.to_string().contains("cannot be written"), "the refusal says: {refused}");
    assert!(!unwritable.exists(), "nothing was written");

    // An empty path, a node that is not a document and a missing document are
    // refused.
    let refused = session
        .execute("solid.iges.export", &json!({ "document": part, "path": "  " }))
        .expect_err("an empty path is refused");
    assert!(refused.to_string().contains("a file has a path"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.iges.export",
            &json!({ "document": block, "path": a_path("x.igs").to_string_lossy() }),
        )
        .expect_err("a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.iges.export",
            &json!({ "document": 999_999, "path": a_path("y.igs").to_string_lossy() }),
        )
        .expect_err("a missing document is refused");
    assert!(refused.to_string().contains("there is no document `999999`"), "the refusal says: {refused}");

    // The good file reads.
    let path = a_file("goodcopy", &good);
    session.execute("solid.iges.import", &json!({ "path": path })).expect("the good file reads");

    // The refused imports below write no document.
    let documents_before = count_of(&session, "solid.document");

    // A file that is not an IGES file, or is a STEP file.
    let path = a_file("plain", "hello, this is not an IGES file");
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("not IGES");
    assert!(refused.to_string().contains("not an IGES 5.3 file"), "the refusal says: {refused}");
    let path = a_file("step", "ISO-10303-21;\nHEADER;\nENDSEC;\n");
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("a STEP file");
    assert!(refused.to_string().contains("not an IGES 5.3 file"), "the refusal says: {refused}");

    // An IGES file of the wrong version is refused by name.
    let wrong_version = with_global(&good, "11,0,15H", "10,0,15H");
    let path = a_file("version", &wrong_version);
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("wrong version");
    assert!(refused.to_string().contains("not IGES 5.3"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("`10`"), "and names the version: {refused}");

    // An IGES file in another unit is refused, and so is one at another scale.
    let wrong_units = with_global(&good, ",2,2HMM,", ",1,2HIN,");
    let path = a_file("units", &wrong_units);
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("wrong units");
    assert!(refused.to_string().contains("millimetres"), "the refusal says: {refused}");
    let wrong_scale = with_global(&good, ",1.,2,2HMM,", ",2.,2,2HMM,");
    let path = a_file("scale", &wrong_scale);
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("wrong scale");
    assert!(refused.to_string().contains("scale"), "the refusal says: {refused}");

    // A line with another section letter, and a binary or compressed file,
    // are refused.
    let path = a_file("letter", &with_section_letter(&good, 'P', 'X'));
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("bad section");
    assert!(refused.to_string().contains("section column"), "the refusal says: {refused}");
    let path = a_file("binary", &with_section_letter(&good, 'P', 'B'));
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("binary IGES");
    assert!(refused.to_string().contains("B format"), "the refusal says: {refused}");
    let path = a_file("compressed", &with_section_letter(&good, 'P', 'C'));
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("compressed");
    assert!(refused.to_string().contains("C format"), "the refusal says: {refused}");

    // A parameter line that belongs to another entity, or a file with no
    // solid, is refused.
    let path = a_file("owner", &with_last_p_owner(&good, "       1"));
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("wrong owner");
    assert!(refused.to_string().contains("belongs to `#1`"), "the refusal says: {refused}");
    let path = a_file("nosolid", &without_last_solid(&good));
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("no solid");
    assert!(refused.to_string().contains("holds no solid"), "the refusal says: {refused}");

    // An entity this reader does not build is refused by name.
    let unknown = good.replace("     406", "     116").replace("406,", "116,");
    let path = a_file("unknown", &unknown);
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("unknown entity");
    assert!(refused.to_string().contains("`116`"), "the refusal names the entity: {refused}");
    assert!(refused.to_string().contains("Block (150)"), "and what a body is: {refused}");

    // A solid whose length is zero, whose axes are rotated, whose name is
    // empty or whose name is repeated is refused by name.
    let zero = good.replace("150,10.,20.,5.,", "150,0.0,20.,5.,");
    let path = a_file("zero", &zero);
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("zero length");
    assert!(refused.to_string().contains("above zero"), "the refusal says: {refused}");
    let rotated = good.replace("1.,0.,0.,0.,0.,1.,0,1,1;", "1.,0.,0.,0.,1.,0.,0,1,1;");
    let path = a_file("rotated", &rotated);
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("rotated");
    assert!(refused.to_string().contains("is rotated"), "the refusal says: {refused}");
    let unnamed = good.replace("5Hblock", "5H     ");
    let path = a_file("unnamed", &unnamed);
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("no name");
    assert!(refused.to_string().contains("has no name"), "the refusal says: {refused}");

    // Two solids of the same name: export a box and a cylinder, then give the
    // cylinder the box's name.
    let pair = a_document(&mut session, "pair");
    a_feature(&mut session, pair, "box", "block", json!({ "length": 10.0, "width": 20.0, "height": 5.0 }));
    a_feature(&mut session, pair, "cylinder", "frame", json!({ "radius": 2.0, "height": 10.0 }));
    let pair_path = a_path("pair.igs");
    session
        .execute("solid.iges.export", &json!({ "document": pair, "path": pair_path.to_string_lossy() }))
        .expect("the pair is written");
    let pair_text = std::fs::read_to_string(&pair_path).expect("the pair file is there");
    let twins = pair_text.replace("5Hframe", "5Hblock");
    let path = a_file("twins", &twins);
    let refused = session.execute("solid.iges.import", &json!({ "path": path })).expect_err("two names");
    assert!(refused.to_string().contains("two solids named `block`"), "the refusal says: {refused}");

    // A file that is not there and an empty path are refused.
    let missing = a_path(&format!("absent-{}.igs", std::process::id()));
    let refused = session
        .execute("solid.iges.import", &json!({ "path": missing.to_string_lossy() }))
        .expect_err("a file that is not there is refused");
    assert!(refused.to_string().contains("cannot be read"), "the refusal says: {refused}");
    let refused = session.execute("solid.iges.import", &json!({ "path": " " })).expect_err("empty path");
    assert!(refused.to_string().contains("a file has a path"), "the refusal says: {refused}");

    // Not one of the refused imports wrote a document.
    // The pair document above is the one document the good commands added.
    assert_eq!(
        count_of(&session, "solid.document"),
        documents_before + 1,
        "no refused import wrote a document"
    );
}
