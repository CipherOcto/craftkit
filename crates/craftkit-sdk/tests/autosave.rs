//! **The autosave**: the document is written down without being asked.
//!
//! The copy is a document the tree can read back, its write is whole or
//! nothing, and a path that cannot be written is refused rather than
//! swallowed.

use craftkit_sdk::format::read_document;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The ecosystem: the SDK's own commands, formats and migrations.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the SDK's contributions.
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

/// The autosave **writes the document**, and the written copy **reads back
/// as the same document**.
#[test]
fn the_autosave_writes_the_document_and_the_copy_reads_back() {
    let mut session = session();
    session
        .execute("doc.asset.add", &json!({ "path": "sounds/kick.wav", "kind": "audio" }))
        .expect("the document has an asset");
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-autosave-{}", std::process::id()))
        .expect("the folder is made");
    let folder = directory.to_string_lossy().to_string();
    let outcome = session
        .execute("doc.autosave.write", &json!({ "folder": folder, "name": "draft" }))
        .expect("the document is autosaved");
    let path = outcome.data["path"].as_str().expect("the answer names the copy").to_string();
    assert!(path.ends_with("draft.autosave.json"), "the copy is named after the copy's name: {path}");
    assert_eq!(outcome.data["name"], json!("draft"), "the answer says the name");
    assert_eq!(outcome.data["document"], json!(session.document().name), "and the document's name");
    let bytes = std::fs::read(&path).expect("the copy is on disk");
    assert_eq!(bytes.len() as u64, outcome.data["bytes"].as_u64().expect("the answer counts the bytes"));
    let value: craftkit_sdk::serde_json::Value =
        craftkit_sdk::serde_json::from_slice(&bytes).expect("the copy is JSON");
    let read_back = read_document(&value, session.formats(), session.migrations())
        .expect("the copy reads back as a document");
    assert_eq!(read_back.to_json(), session.document().to_json(), "the copy says what the document said");
}

/// The copy's name is the **document's own name** when the caller does not
/// give one.
#[test]
fn the_copy_is_named_after_the_document_when_no_name_is_given() {
    let mut session = session();
    let document_name = session.document().name.clone();
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-autosave-named-{}", std::process::id()))
        .expect("the folder is made");
    let folder = directory.to_string_lossy().to_string();
    let outcome = session
        .execute("doc.autosave.write", &json!({ "folder": folder }))
        .expect("the document is autosaved");
    assert_eq!(outcome.data["name"], json!(document_name), "the copy takes the document's name");
    let path = outcome.data["path"].as_str().expect("the answer names the copy");
    assert!(
        path.ends_with(&format!("{document_name}.autosave.json")),
        "the copy is named after the document: {path}"
    );
}

/// An **interrupted write leaves the previous copy whole**, and never a
/// half file: a failed write beside the copy does not change the copy, and
/// a second autosave replaces it whole.
#[test]
fn an_interrupted_write_leaves_the_previous_copy_whole() {
    let mut session = session();
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-autosave-whole-{}", std::process::id()))
        .expect("the folder is made");
    let folder = directory.to_string_lossy().to_string();
    session
        .execute("doc.autosave.write", &json!({ "folder": folder, "name": "draft" }))
        .expect("the first copy is written");
    let path = directory.join("draft.autosave.json");
    let first = std::fs::read(&path).expect("the copy is on disk");
    // An interrupted replacement: the stage is written half, and the writer
    // then fails. The copy must keep the bytes it had.
    let interrupted = craftkit_atomic::replace_with(&path, |file| {
        use std::io::Write;
        file.write_all(b"half a document")?;
        Err(std::io::Error::other("the program stopped the write"))
    });
    assert!(interrupted.is_err(), "the interrupted write fails");
    let after = std::fs::read(&path).expect("the copy is still on disk");
    assert_eq!(after, first, "the previous copy is whole and untouched");
    let value: craftkit_sdk::serde_json::Value =
        craftkit_sdk::serde_json::from_slice(&after).expect("the copy is JSON");
    read_document(&value, session.formats(), session.migrations())
        .expect("the previous copy still reads back");
    // A second autosave of a changed document replaces the copy whole.
    session
        .execute("doc.asset.add", &json!({ "path": "sounds/snare.wav", "kind": "audio" }))
        .expect("the document changes");
    session
        .execute("doc.autosave.write", &json!({ "folder": folder, "name": "draft" }))
        .expect("the second copy is written");
    let second = std::fs::read(&path).expect("the new copy is on disk");
    assert_ne!(second, first, "the copy changed with the document");
    let value: craftkit_sdk::serde_json::Value =
        craftkit_sdk::serde_json::from_slice(&second).expect("the new copy is JSON");
    let read_back =
        read_document(&value, session.formats(), session.migrations()).expect("the new copy reads back");
    assert_eq!(read_back.to_json(), session.document().to_json(), "the new copy is the changed document");
}

/// A **path that cannot be written is refused**, not swallowed, and so is
/// a name that is not one file's name.
#[test]
fn a_path_that_cannot_be_written_is_refused() {
    let mut session = session();
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-autosave-refuse-{}", std::process::id()))
        .expect("the folder is made");
    let file = directory.join("not-a-folder");
    std::fs::write(&file, b"this is a file").expect("the blocking file is written");
    let error = session
        .execute("doc.autosave.write", &json!({ "folder": file.to_string_lossy(), "name": "draft" }))
        .expect_err("a file is not a folder the autosave can write into");
    assert!(error.to_string().contains("cannot be made"), "the refusal says what is wrong: {error}");
    let folder = directory.to_string_lossy().to_string();
    let error = session
        .execute("doc.autosave.write", &json!({ "folder": folder, "name": "../escape" }))
        .expect_err("a name is one part of a file name, not a path");
    assert!(error.to_string().contains("not a name"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("doc.autosave.write", &json!({ "folder": folder, "name": "  " }))
        .expect_err("a copy has a name");
    assert!(error.to_string().contains("has a name"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("doc.autosave.write", &json!({ "folder": "  ", "name": "draft" }))
        .expect_err("a copy goes into a folder");
    assert!(error.to_string().contains("a folder"), "the refusal says what is wrong: {error}");
}
