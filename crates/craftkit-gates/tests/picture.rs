//! The rule that **a picture is read within a bound**, and that the gate
//! bites.
//!
//! A picture is **memory**: four bytes a pixel, and the pixels are read
//! before anybody knows how big the picture is. A file that says it is a
//! hundred thousand by a hundred thousand pixels is a bomb, and a program
//! that reads it takes the machine's memory first and says so afterwards.
//!
//! So the tree's rule is the one every other reader of a file from
//! outside already keeps: **the length is checked before the file is
//! read**, and the decoder is given a limit of the program's own.
//!
//! A gate that is only ever run on a good tree has never been shown to
//! **bite**, and a gate that cannot bite is a comment. So this file
//! breaks a tree on purpose — a picture decoded with no limit of its own,
//! and a file read without a bound — and says that the gate finds it.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use craftkit_gates::{DENY, check};

/// The root of this workspace.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("the root is there")
}

/// A tree in a temporary directory, so that it can be broken on purpose.
struct Tree {
    root: PathBuf,
}

impl Tree {
    /// A new tree, with a name of its own so that two tests do not fight
    /// over one directory.
    fn new(name: &str) -> Tree {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            craftkit_scratch::dir(&format!("craftkit-gates-picture-{}-{name}-{unique}", std::process::id()))
                .expect("the directory is made");
        Tree { root }
    }

    /// A crate in the tree, with a source of its own.
    fn crate_with_a_source(&self, body: &str) -> &Tree {
        let dir = self.root.join("crates").join("thing");
        std::fs::create_dir_all(dir.join("src")).expect("the directory is made");
        let manifest = "[package]\nname = \"thing\"\nversion = \"0.1.0\"\n";
        std::fs::write(dir.join("Cargo.toml"), manifest).expect("the manifest is written");
        let source = format!("{DENY}\n\n{body}\n");
        std::fs::write(dir.join("src").join("lib.rs"), source).expect("the source is written");
        self
    }
}

/// The findings of a rule, in a tree.
fn findings_of(root: &Path, rule: &str) -> Vec<String> {
    check(root).into_iter().filter(|finding| finding.rule == rule).map(|finding| finding.message).collect()
}

/// The tree of the workspace: every picture is read within a bound.
#[test]
fn every_picture_of_the_tree_is_read_within_a_bound() {
    let findings = findings_of(&root(), "picture");
    assert!(findings.is_empty(), "the gate found: {}", findings.join("\n     "));
}

/// A picture decoded with **no limit of its own** is caught: a decoder's
/// default limit is a limit on one call, and a picture is memory before
/// anybody knows how big it is.
#[test]
fn a_picture_decoded_without_a_limit_is_caught() {
    let tree = Tree::new("nolimit");
    tree.crate_with_a_source(
        "pub fn draw(bytes: &[u8]) -> Vec<u8> {\n    let picture = craftkit_png::read(bytes, \
         &craftkit_png::Limits::default()).expect(\"read\");\n    picture.samples\n}\n",
    );
    let findings = findings_of(&tree.root, "picture");
    assert_eq!(findings.len(), 1, "the gate found: {findings:?}");
    assert!(findings[0].contains("no limit of its own"), "the finding says: {}", findings[0]);
}

/// A picture decoded with a limit of its own is **not** caught.
#[test]
fn a_picture_decoded_within_a_limit_is_not_caught() {
    let tree = Tree::new("limit");
    tree.crate_with_a_source(
        "pub fn draw(bytes: &[u8]) -> Vec<u8> {\n    let mut limits = craftkit_png::Limits::default();\n    \
         limits.max_output = 1024;\n    let picture = craftkit_png::read(bytes, &limits).expect(\"read\");\n    \
         picture.samples\n}\n",
    );
    let findings = findings_of(&tree.root, "picture");
    assert!(findings.is_empty(), "the gate found: {}", findings.join("\n     "));
}

/// A file read **without a bound** is caught: the length is checked
/// before the file is read, and a file that is too big is refused before
/// a byte of it is read.
#[test]
fn a_file_read_without_a_bound_is_caught() {
    let tree = Tree::new("unbounded");
    tree.crate_with_a_source(
        "pub fn draw(path: &str) -> Vec<u8> {\n    let bytes = std::fs::read(path).expect(\"read\");\n    \
         let mut limits = craftkit_png::Limits::default();\n    limits.max_output = 1024;\n    \
         let picture = craftkit_png::read(&bytes, &limits).expect(\"read\");\n    picture.samples\n}\n",
    );
    let findings = findings_of(&tree.root, "picture");
    assert_eq!(findings.len(), 1, "the gate found: {findings:?}");
    assert!(findings[0].contains("without a bound"), "the finding says: {}", findings[0]);
}
