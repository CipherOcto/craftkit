//! The **mutation instrument** and its table.
//!
//! The command breaks the code on purpose and runs the package's own test,
//! so the table is a claim about the tree: that text is in that file once,
//! and that test catches it. A row that has drifted from the code is a
//! mutation of something nobody chose, so these tests hold every row to the
//! source and hold the command's wiring to the workflow.
//!
//! The mutants themselves are not run here: every one of them is a run of a
//! test suite, and the machine's rule keeps that on the CI runner. What is
//! checked here is the table and the way a file is changed and put back.

use std::path::{Path, PathBuf};

use xtask::mutate::{self, MUTANTS};

/// The root of the tree.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().expect("the root is there")
}

/// Whether a package of that name is in the tree.
fn package_is_in_the_tree(root: &Path, package: &str) -> bool {
    ["crates", "apps"].iter().any(|dir| root.join(dir).join(package).join("Cargo.toml").is_file())
}

#[test]
fn the_table_is_not_empty() {
    assert!(!MUTANTS.is_empty(), "the mutation instrument has no mutants");
}

#[test]
fn every_mutant_names_one_place_in_its_file() {
    let root = root();
    for mutant in MUTANTS {
        let path = root.join(mutant.file);
        assert!(path.is_file(), "{} does not exist", mutant.file);
        let text = std::fs::read_to_string(&path).expect("the file is readable");
        let places = text.matches(mutant.from).count();
        assert_eq!(
            places, 1,
            "the mutant `{}` on {} replaces text that occurs {places} time(s), and a mutant must \
             be one place",
            mutant.breaks, mutant.file
        );
        assert!(!mutant.from.is_empty(), "the mutant `{}` replaces nothing", mutant.breaks);
        assert_ne!(mutant.from, mutant.to, "the mutant `{}` changes nothing", mutant.breaks);
        assert!(!mutant.package.is_empty(), "the mutant `{}` names no package", mutant.breaks);
        assert!(
            package_is_in_the_tree(&root, mutant.package),
            "the mutant `{}` names the package `{}`, which is not in the tree",
            mutant.breaks,
            mutant.package
        );
        assert!(!mutant.test.trim().is_empty(), "the mutant `{}` names no test", mutant.breaks);
        assert!(!mutant.breaks.trim().is_empty(), "a mutant says nothing about what it breaks");
    }
}

#[test]
fn apply_replaces_exactly_one_occurrence() {
    let text = "a = 1;\nb = 2;\n";
    let changed = mutate::apply(text, "b = 2;", "b = 3;").expect("it occurs once");
    assert_eq!(changed, "a = 1;\nb = 3;\n");
}

#[test]
fn apply_refuses_text_that_is_not_there() {
    let error = mutate::apply("a = 1;\n", "b = 2;", "b = 3;").expect_err("it is not there");
    assert!(error.contains("not in the file"), "{error}");
}

#[test]
fn apply_refuses_text_that_is_in_two_places() {
    let error = mutate::apply("x\nx\n", "x", "y").expect_err("it occurs twice");
    assert!(error.contains("2 times"), "{error}");
}

#[test]
fn apply_refuses_an_empty_or_unchanged_replacement() {
    let empty = mutate::apply("x\n", "", "y").expect_err("empty");
    assert!(empty.contains("empty"), "{empty}");
    let same = mutate::apply("x\n", "x", "x").expect_err("same");
    assert!(same.contains("same"), "{same}");
}

#[test]
fn mutate_is_a_gate_the_workflow_runs_by_name() {
    assert!(
        xtask::COMMANDS.iter().any(|command| command.name == "mutate"),
        "`mutate` is not in the command table"
    );
    assert!(!xtask::is_gate("mutate"), "`mutate` would make `ci` run the suites a second time");
    assert!(
        !xtask::ci::PHASES.iter().any(|phase| phase.name == "mutate"),
        "`mutate` is a phase of `ci`, and every mutant runs a test suite"
    );
    let workflow =
        std::fs::read_to_string(root().join(".github/workflows/ci.yml")).expect("the workflow is there");
    assert!(
        workflow.contains("cargo xtask mutate"),
        "the workflow does not run `cargo xtask mutate`, so nothing runs the instrument"
    );
}
