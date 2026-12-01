//! The **status** of a comment, its **lock**, and the **replies** that
//! answer it.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfcommentstatus-{name}-{}", std::process::id()))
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

/// A file of **one page** with a **note** on it.
fn a_file_with_a_note() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Annots [4 0 R] >>".to_string(),
        ),
        (
            4,
            "<< /Type /Annot /Subtype /Text /Rect [100 700 120 720] /Contents (the first note) /T (the reader) /NM (note-1) /P 3 0 R /F 4 >>"
                .to_string(),
        ),
    ])
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file_with_a_note()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **node** of the page with the given **object number**.
fn page_node(session: &Session, number: u64) -> u64 {
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|held| held.as_u64()) == Some(number))
        .expect("the node is there")
        .id
}

/// The **comments** of the document, as the command reads them.
fn comments(session: &mut Session) -> Vec<Json> {
    let outcome = session.execute("pdf.comment.read", &json!({})).expect("the comments are read");
    outcome.data["comments"].as_array().expect("the comments are a list").clone()
}

/// The comment that is the **note** of the file.
fn the_note(session: &mut Session) -> Json {
    comments(session)
        .into_iter()
        .find(|comment| comment["name"] == json!("note-1"))
        .expect("the note is there")
}

/// A comment can be **given a status**.
#[test]
fn a_comment_can_be_given_a_status() {
    let mut session = session();
    load(&mut session, "status");
    let note = the_note(&mut session);
    let comment = note["id"].as_u64().expect("the comment is a node");
    let outcome = session
        .execute("pdf.comment.status", &json!({ "comment": comment, "status": "Accepted" }))
        .expect("the comment is given the status");
    assert_eq!(outcome.data["status"], json!("Accepted"), "and the answer says the status");
    let note = the_note(&mut session);
    assert_eq!(note["status"], json!("Accepted"), "and the battery reads the status of the comment");
}

/// The status of a comment is the **latest** of its status replies.
#[test]
fn the_status_of_a_comment_is_the_latest_of_its_status_replies() {
    let mut session = session();
    load(&mut session, "latest");
    let note = the_note(&mut session);
    let comment = note["id"].as_u64().expect("the comment is a node");
    session
        .execute("pdf.comment.status", &json!({ "comment": comment, "status": "Accepted" }))
        .expect("the comment is given the status");
    session
        .execute("pdf.comment.status", &json!({ "comment": comment, "status": "Rejected" }))
        .expect("the comment is given the status");
    let note = the_note(&mut session);
    assert_eq!(note["status"], json!("Rejected"), "and the battery reads the latest status");
}

/// A status that is **not one of the five** is refused.
#[test]
fn a_status_that_is_not_one_of_the_five_is_refused() {
    let mut session = session();
    load(&mut session, "notastatus");
    let note = the_note(&mut session);
    let comment = note["id"].as_u64().expect("the comment is a node");
    let error = session
        .execute("pdf.comment.status", &json!({ "comment": comment, "status": "Perhaps" }))
        .expect_err("the status is not one of the five");
    assert!(error.to_string().contains("five the format names"), "and the error says why: {error}");
}

/// A comment can be **answered**.
#[test]
fn a_comment_can_be_answered() {
    let mut session = session();
    load(&mut session, "answered");
    let note = the_note(&mut session);
    let comment = note["id"].as_u64().expect("the comment is a node");
    let outcome = session
        .execute(
            "pdf.comment.reply",
            &json!({ "comment": comment, "text": "it is written", "author": "the other" }),
        )
        .expect("the comment is answered");
    let reply = outcome.data["reply"].as_u64().expect("the reply is a node");
    let note = the_note(&mut session);
    assert_eq!(note["replies"], json!(1), "and the battery reads one reply");
    // The reply names the comment it answers.
    let read = comments(&mut session);
    let answer = read.into_iter().find(|comment| comment["id"] == json!(reply)).expect("the reply is read");
    assert_eq!(answer["in_reply_to"], json!("note-1"), "and it answers the note");
    assert_eq!(answer["contents"], json!("it is written"), "and it says what it says");
    assert_eq!(answer["author"], json!("the other"), "and who said it");
}

/// A comment can be **locked**, and a locked comment refuses a change.
#[test]
fn a_comment_can_be_locked_and_a_locked_comment_refuses_a_change() {
    let mut session = session();
    load(&mut session, "locked");
    let note = the_note(&mut session);
    let comment = note["id"].as_u64().expect("the comment is a node");
    session
        .execute("pdf.comment.lock", &json!({ "comment": comment, "locked": true }))
        .expect("the comment is locked");
    let note = the_note(&mut session);
    assert_eq!(note["locked"], json!(true), "and the battery reads the comment as locked");
    let error = session
        .execute("pdf.comment.reply", &json!({ "comment": comment, "text": "it is written" }))
        .expect_err("a locked comment refuses every change");
    assert!(error.to_string().contains("is locked"), "and the error says why: {error}");
    let error = session
        .execute("pdf.comment.status", &json!({ "comment": comment, "status": "Accepted" }))
        .expect_err("a locked comment refuses every change");
    assert!(error.to_string().contains("is locked"), "and the error says why: {error}");
}

/// The lock itself may be **taken off**.
#[test]
fn the_lock_itself_may_be_taken_off() {
    let mut session = session();
    load(&mut session, "unlocked");
    let note = the_note(&mut session);
    let comment = note["id"].as_u64().expect("the comment is a node");
    session
        .execute("pdf.comment.lock", &json!({ "comment": comment, "locked": true }))
        .expect("the comment is locked");
    session
        .execute("pdf.comment.lock", &json!({ "comment": comment, "locked": false }))
        .expect("the comment is unlocked");
    let note = the_note(&mut session);
    assert_eq!(note["locked"], json!(false), "and the battery reads the comment as unlocked");
    session
        .execute("pdf.comment.reply", &json!({ "comment": comment, "text": "it is written" }))
        .expect("and the comment may be answered again");
}

/// A node that is **not a comment** is refused.
#[test]
fn a_node_that_is_not_a_comment_is_refused() {
    let mut session = session();
    load(&mut session, "notacomment");
    let page = page_node(&session, 3);
    let error = session
        .execute("pdf.comment.status", &json!({ "comment": page, "status": "Accepted" }))
        .expect_err("a page is not a comment");
    assert!(error.to_string().contains("is not a comment"), "and the error says why: {error}");
}
