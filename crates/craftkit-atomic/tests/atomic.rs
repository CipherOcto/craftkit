//! A file is **replaced atomically**, or not at all.

use std::path::PathBuf;

use craftkit_atomic::{Error, MAX_ATOMIC_ATTEMPTS, MAX_ATOMIC_TEMP_BYTES, replace, replace_with, temp_name};

/// A **folder** of this test's own, so that the files do not mix.
fn a_folder(name: &str) -> PathBuf {
    craftkit_scratch::dir(&format!("craftkit-v2-atomic-{name}-{}", std::process::id()))
        .expect("the folder is made")
}

/// The **files** a folder holds, and nothing else.
fn the_files(folder: &PathBuf) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder)
        .expect("the folder is read")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    out.sort();
    out
}

/// A file is replaced, and the new bytes are the bytes of the file.
#[test]
fn a_file_is_replaced() {
    let folder = a_folder("replace");
    let path = folder.join("settings.txt");
    std::fs::write(&path, b"the old contents").expect("the file is written");
    replace(&path, b"the new contents").expect("the file is replaced");
    let bytes = std::fs::read(&path).expect("the file is read");
    assert_eq!(bytes, b"the new contents", "the file holds the new bytes");
}

/// The **stage** file is taken away, and nothing is left beside the
/// file.
#[test]
fn no_stage_file_is_left_behind() {
    let folder = a_folder("stage");
    let path = folder.join("settings.txt");
    replace(&path, b"the contents").expect("the file is written");
    assert_eq!(the_files(&folder), vec!["settings.txt".to_string()], "only the file is there");
}

/// A write that **fails** leaves the file alone, and takes the stage
/// file away.
#[test]
fn a_write_that_fails_leaves_the_file_alone() {
    let folder = a_folder("failure");
    let path = folder.join("settings.txt");
    std::fs::write(&path, b"the old contents").expect("the file is written");
    let outcome = replace_with(&path, |_| Err(std::io::Error::other("the writer said no")));
    assert!(outcome.is_err(), "the replacement is refused");
    let bytes = std::fs::read(&path).expect("the file is read");
    assert_eq!(bytes, b"the old contents", "and the file is the file that was there");
    assert_eq!(the_files(&folder), vec!["settings.txt".to_string()], "and no stage file is left");
}

/// The **stage** file is in the same folder as the file it replaces.
#[test]
fn the_stage_file_is_beside_the_file() {
    let folder = a_folder("beside");
    let path = folder.join("settings.txt");
    replace(&path, b"the contents").expect("the file is written");
    let name = temp_name(&path, 0);
    assert!(name.starts_with('.'), "the stage file has a mark in front of it: {name}");
    assert!(name.ends_with(".tmp"), "and an end of its own: {name}");
    assert!(name.contains("settings.txt"), "and the name of the file is in it: {name}");
}

/// A file that is **there already** is not written through: the writer
/// tries another name.
#[test]
fn a_stage_file_that_is_there_is_not_written_through() {
    let folder = a_folder("taken");
    let path = folder.join("settings.txt");
    let taken = folder.join(temp_name(&path, 0));
    std::fs::write(&taken, b"somebody else's stage file").expect("the stage file is written");
    replace(&path, b"the contents").expect("the file is written");
    let bytes = std::fs::read(&taken).expect("the stage file is read");
    assert_eq!(bytes, b"somebody else's stage file", "the stage file that was there is untouched");
    let bytes = std::fs::read(&path).expect("the file is read");
    assert_eq!(bytes, b"the contents", "and the file holds the new bytes");
}

/// A file that cannot be replaced is an **error**, and the error says
/// what happened.
#[test]
fn a_file_that_cannot_be_replaced_is_an_error() {
    let folder = a_folder("nowhere");
    let path = folder.join("no-such-folder").join("settings.txt");
    match replace(&path, b"the contents") {
        Err(Error::Io(_)) => {}
        other => panic!("the replacement is refused, and it was {other:?}"),
    }
}

/// The **bounds** of the crate are the bounds it says they are.
#[test]
fn the_bounds_of_the_crate_are_named() {
    let bytes = MAX_ATOMIC_TEMP_BYTES;
    let attempts = MAX_ATOMIC_ATTEMPTS;
    assert!(bytes > 0, "a stage file has a name");
    assert!(attempts > 0, "and the writer tries more than once");
}
