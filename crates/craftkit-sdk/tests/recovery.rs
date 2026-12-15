//! **The recovery list**: what can be recovered, and the discard.
//!
//! The list names every saved copy that is there and nothing else; a copy
//! that is discarded is gone from the list and the others are untouched;
//! and a copy that is missing is reported as missing rather than as an
//! error that stops the listing.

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

/// Write one copy into the folder and answer its path.
fn autosave(session: &mut Session, folder: &str, name: &str) -> String {
    let outcome = session
        .execute("doc.autosave.write", &json!({ "folder": folder, "name": name }))
        .expect("the copy is written");
    outcome.data["path"].as_str().expect("the answer names the copy").to_string()
}

/// The names in a listing, in the order given.
fn names(list: &craftkit_sdk::serde_json::Value) -> Vec<String> {
    list["copies"]
        .as_array()
        .expect("the listing has copies")
        .iter()
        .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// The list names **every saved copy that is there and nothing else**.
#[test]
fn the_list_names_every_copy_and_nothing_else() {
    let mut session = session();
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-recovery-list-{}", std::process::id()))
        .expect("the folder is made");
    let folder = directory.to_string_lossy().to_string();
    autosave(&mut session, &folder, "second");
    autosave(&mut session, &folder, "first");
    std::fs::write(directory.join("notes.txt"), b"not a copy").expect("the other file is written");
    let outcome =
        session.execute("doc.recovery.list", &json!({ "folder": folder })).expect("the list is read");
    assert_eq!(names(&outcome.data), vec!["first", "second"], "every copy, in the order of their names");
    assert_eq!(outcome.data["count"], json!(2), "and nothing else is counted");
    assert_eq!(outcome.data["missing"], json!(0), "and every copy is there");
    for entry in outcome.data["copies"].as_array().expect("the listing has copies") {
        assert_eq!(entry["missing"], json!(false), "a copy that is there is not missing");
        assert_eq!(entry["document"], json!("untitled"), "the entry says which document it holds");
    }
}

/// A **discarded copy is gone from the list**, and the others are untouched.
#[test]
fn a_discarded_copy_is_gone_and_the_others_are_untouched() {
    let mut session = session();
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-recovery-discard-{}", std::process::id()))
        .expect("the folder is made");
    let folder = directory.to_string_lossy().to_string();
    let first = autosave(&mut session, &folder, "first");
    let second = autosave(&mut session, &folder, "second");
    let second_bytes = std::fs::read(&second).expect("the second copy is on disk");
    let outcome = session
        .execute("doc.recovery.discard", &json!({ "path": first }))
        .expect("the first copy is discarded");
    assert_eq!(outcome.data["name"], json!("first"), "the answer names the discarded copy");
    assert!(!std::path::Path::new(&first).exists(), "the discarded copy is gone from the disk");
    let list = session.execute("doc.recovery.list", &json!({ "folder": folder })).expect("the list is read");
    assert_eq!(names(&list.data), vec!["second"], "only the other copy is in the list");
    assert_eq!(
        std::fs::read(&second).expect("the second copy is still on disk"),
        second_bytes,
        "and it is untouched"
    );
    // Discarding a copy that is not there, and a file that is not a copy,
    // are refused by name.
    let error = session
        .execute("doc.recovery.discard", &json!({ "path": first }))
        .expect_err("a copy that is already gone cannot be discarded again");
    assert!(error.to_string().contains("there is no saved copy"), "the refusal says what is wrong: {error}");
    let notes = directory.join("notes.txt");
    std::fs::write(&notes, b"not a copy").expect("the other file is written");
    let error = session
        .execute("doc.recovery.discard", &json!({ "path": notes.to_string_lossy() }))
        .expect_err("a file that is not a copy is not discarded");
    assert!(error.to_string().contains("not a saved copy"), "the refusal says what is wrong: {error}");
    assert!(notes.exists(), "the file that is not a copy is untouched");
}

/// A **copy that is missing is reported as missing**, and the other copies
/// are still listed.
#[test]
fn a_copy_that_is_missing_is_reported_and_does_not_stop_the_list() {
    let mut session = session();
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-recovery-missing-{}", std::process::id()))
        .expect("the folder is made");
    let folder = directory.to_string_lossy().to_string();
    autosave(&mut session, &folder, "whole");
    let gone = directory.join("gone.autosave.json");
    #[cfg(unix)]
    {
        // A link to a file that is not there: the name is in the folder and
        // the copy's bytes are missing.
        std::os::unix::fs::symlink(directory.join("no-such-file"), &gone).expect("the link is made");
    }
    #[cfg(not(unix))]
    {
        // A directory named like a copy: it is in the folder and cannot be
        // read as a copy.
        std::fs::create_dir(&gone).expect("the directory is made");
    }
    let outcome = session
        .execute("doc.recovery.list", &json!({ "folder": folder }))
        .expect("the list is read even though a copy is missing");
    assert_eq!(names(&outcome.data), vec!["gone", "whole"], "both entries are listed");
    assert_eq!(outcome.data["missing"], json!(1), "one copy is missing");
    let entries = outcome.data["copies"].as_array().expect("the listing has copies");
    let broken =
        entries.iter().find(|entry| entry["name"] == json!("gone")).expect("the missing copy is listed");
    assert_eq!(broken["missing"], json!(true), "the missing copy says so");
    assert!(broken["error"].as_str().is_some_and(|message| !message.is_empty()), "and says why");
    let whole =
        entries.iter().find(|entry| entry["name"] == json!("whole")).expect("the whole copy is listed");
    assert_eq!(whole["missing"], json!(false), "the copy that is there is not missing");
    assert_eq!(whole["document"], json!("untitled"), "and still says which document it holds");
}

/// A **folder that does not exist has no copies**, and the listing says so
/// rather than failing.
#[test]
fn a_folder_that_does_not_exist_has_no_copies() {
    let mut session = session();
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-recovery-empty-{}", std::process::id()))
        .expect("the folder is made");
    let folder = directory.join("never-used").to_string_lossy().to_string();
    let outcome =
        session.execute("doc.recovery.list", &json!({ "folder": folder })).expect("the list is read");
    assert_eq!(outcome.data["count"], json!(0), "there are no copies");
    assert_eq!(names(&outcome.data), Vec::<String>::new(), "and the listing is empty");
}
