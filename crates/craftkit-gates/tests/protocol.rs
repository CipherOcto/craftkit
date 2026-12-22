//! Rule 11: **the doors' protocol tests are listed and name the change
//! that would break them**.
//!
//! The listing is checked both ways — a listed test that is not in the tree
//! is a finding, and a door's test that is not listed is a finding — and
//! the listing itself is held to its own shape: sorted, no file twice, and
//! a breaking change named for every row. The tests here break a tree on
//! purpose and watch the rule bite.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use craftkit_gates::{DENY, PROTOCOL_TESTS, ProtocolTest, check, protocol_test_findings};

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
            craftkit_scratch::dir(&format!("craftkit-gates-protocol-{}-{name}-{unique}", std::process::id()))
                .expect("the directory is made");
        Tree { root }
    }

    /// A door crate with one test file.
    fn door_with_a_test(&self, name: &str, test: &str) -> &Tree {
        let dir = self.root.join("crates").join(name);
        std::fs::create_dir_all(dir.join("src")).expect("the directory is made");
        std::fs::create_dir_all(dir.join("tests")).expect("the directory is made");
        let manifest = format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n");
        std::fs::write(dir.join("Cargo.toml"), manifest).expect("the manifest is written");
        std::fs::write(dir.join("src").join("lib.rs"), format!("{DENY}\n\npub fn answer() -> u8 {{ 42 }}\n"))
            .expect("the source is written");
        std::fs::write(dir.join("tests").join(test), "#[test]\nfn a_test() {}\n")
            .expect("the test is written");
        self
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The messages of one rule, in a listing's findings.
fn messages(findings: &[craftkit_gates::Finding]) -> Vec<String> {
    findings
        .iter()
        .filter(|finding| finding.rule == "protocol-test")
        .map(|finding| finding.message.clone())
        .collect()
}

/// The tree's own listing is satisfied: every door's test is listed, every
/// listed test is in the tree, and every row names a change.
#[test]
fn the_doors_protocol_tests_are_listed_and_name_their_breaking_change() {
    let findings = messages(&check(&root()));
    assert!(findings.is_empty(), "the rule found: {}", findings.join("\n     "));
    assert!(!PROTOCOL_TESTS.is_empty(), "the listing is not empty");
}

/// A door's test that is not listed is a finding.
#[test]
fn an_unlisted_door_test_is_caught() {
    let tree = Tree::new("unlisted");
    tree.door_with_a_test("craftkit-control", "extra.rs");
    let findings = messages(&protocol_test_findings(&tree.root, &[]));
    assert_eq!(findings.len(), 1, "the rule found: {findings:?}");
    assert!(findings[0].contains("crates/craftkit-control/tests/extra.rs"), "{}", findings[0]);
    assert!(findings[0].contains("not listed"), "{}", findings[0]);
}

/// A listed test that is not in the tree is a finding.
#[test]
fn a_listed_test_that_is_not_in_the_tree_is_caught() {
    let tree = Tree::new("missing");
    tree.door_with_a_test("craftkit-control", "channel.rs");
    let listing = [
        ProtocolTest {
            file: "crates/craftkit-control/tests/channel.rs",
            breaks: "a refusal becomes an answer",
        },
        ProtocolTest {
            file: "crates/craftkit-control/tests/missing.rs",
            breaks: "a refusal becomes an answer",
        },
    ];
    let findings = messages(&protocol_test_findings(&tree.root, &listing));
    assert!(
        findings.iter().any(|message| message.contains("not in the tree")),
        "the rule found: {findings:?}"
    );
    assert!(findings.iter().any(|message| message.contains("missing.rs")), "the rule found: {findings:?}");
}

/// A listed test with no breaking change named is a finding.
#[test]
fn a_listed_test_with_no_breaking_change_is_caught() {
    let tree = Tree::new("empty-name");
    tree.door_with_a_test("craftkit-control", "channel.rs");
    let listing = [ProtocolTest { file: "crates/craftkit-control/tests/channel.rs", breaks: "   " }];
    let findings = messages(&protocol_test_findings(&tree.root, &listing));
    assert!(
        findings.iter().any(|message| message.contains("names no change")),
        "the rule found: {findings:?}"
    );
}

/// A listing out of sorted order is a finding, and so is a file listed
/// twice.
#[test]
fn a_listing_out_of_order_or_with_a_file_twice_is_caught() {
    let tree = Tree::new("order");
    tree.door_with_a_test("craftkit-control", "a.rs");
    tree.door_with_a_test("craftkit-control", "b.rs");
    let out_of_order = [
        ProtocolTest { file: "crates/craftkit-control/tests/b.rs", breaks: "b changes" },
        ProtocolTest { file: "crates/craftkit-control/tests/a.rs", breaks: "a changes" },
    ];
    let findings = messages(&protocol_test_findings(&tree.root, &out_of_order));
    assert!(findings.iter().any(|message| message.contains("sorted order")), "the rule found: {findings:?}");
    let twice = [
        ProtocolTest { file: "crates/craftkit-control/tests/a.rs", breaks: "a changes" },
        ProtocolTest { file: "crates/craftkit-control/tests/a.rs", breaks: "a changes" },
    ];
    let findings = messages(&protocol_test_findings(&tree.root, &twice));
    assert!(findings.iter().any(|message| message.contains("listed twice")), "the rule found: {findings:?}");
}
