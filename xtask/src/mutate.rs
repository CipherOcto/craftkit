//! `cargo xtask mutate` — the **code mutation** instrument.
//!
//! # What it is
//!
//! A test suite that has never failed on a broken program has never been
//! shown to catch anything. So this command **breaks the code on purpose**:
//! one small replacement in one source file — a condition flipped, a clamp
//! taken away, a guard opened — and then the package's own test is run. The
//! mutant is **killed** when the test fails; it **survives** when the test
//! passes with the code broken.
//!
//! The table is explicit and small: every row says the file, the text that is
//! replaced, what it is replaced with, the package whose tests must catch it,
//! the test, and one line about what was broken. A row is changed like any
//! other table of the tree's, and a test beside this command holds every row
//! to the source: the text it replaces must occur in its file exactly once.
//!
//! # Why the machine's rule keeps it on CI
//!
//! Every mutant runs a package's tests, so the whole table is a run of the
//! test suites — minutes on a desk and more on a fresh cache. The tree's
//! rule is that an expensive job belongs on a CI runner, and the workflow's
//! `mutation` job runs this command by name. The `lists` gate checks that
//! the job is there, because this command is a gate and is not a phase of
//! `ci`.
//!
//! # How it changes a file, and how it puts it back
//!
//! The file is read, the one occurrence is replaced, and the bytes are
//! written back before cargo is started; after cargo exits — with a failure,
//! a success, or no process at all — the original bytes are written back and
//! read again to prove they are what they were. The command does not use a
//! second copy of the tree: the source is the source the package's build
//! cache is keyed to. A process killed in the middle of a run is the one case
//! the tool cannot cover, and the tree is a git checkout, so the file comes
//! back with `git checkout -- <file>`.
//!
//! # What a run is not
//!
//! A mutation that makes the file **not compile** is not a test catching the
//! bug: cargo exits non-zero without a test failing. The command tells that
//! outcome apart from a failed test and reports it as a mutant that could
//! not be run. So the rows of the table must keep the code compiling, and the
//! command says so when one does not.

use std::path::Path;

/// One mutation: a piece of source replaced on purpose.
pub struct Mutant {
    /// The file, relative to the root of the tree.
    pub file: &'static str,
    /// The exact text that is replaced; it must occur exactly once.
    pub from: &'static str,
    /// What replaces it.
    pub to: &'static str,
    /// The package whose tests must catch the mutation.
    pub package: &'static str,
    /// The test that must fail; cargo's filter matches the name.
    pub test: &'static str,
    /// What the mutation breaks, in one line.
    pub breaks: &'static str,
}

/// The mutants the tree tests itself against, in order.
///
/// The table starts with small packages whose suites are quick, one mutant
/// for each kind of guard the kit leans on: a name made safe, a checkbox's
/// tick, an icon drawn inside its square, and the camera's zoom cap.
pub const MUTANTS: &[Mutant] = &[
    Mutant {
        file: "crates/craftkit-scratch/src/lib.rs",
        from: ".map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '-' })",
        to: ".map(|c| c)",
        package: "craftkit-scratch",
        test: "a_name_cannot_reach_out_of_the_scratch",
        breaks: "a scratch name is not made safe, so a slash reaches out of the scratch",
    },
    Mutant {
        file: "crates/craftkit-ui/src/widgets.rs",
        from: "    if checked {\n        marks.push(Mark::Path {",
        to: "    if !checked {\n        marks.push(Mark::Path {",
        package: "craftkit-ui",
        test: "a_checkbox_draws_a_tick_only_when_it_is_checked",
        breaks: "a checkbox draws its tick in the wrong state",
    },
    Mutant {
        file: "crates/craftkit-ui/src/icons.rs",
        from: "\"plus\" => vec![stroke(&[(0.2, 0.5), (0.8, 0.5)], false), stroke(&[(0.5, 0.2), (0.5, 0.8)], false)],",
        to: "\"plus\" => vec![stroke(&[(0.2, 0.5), (1.8, 0.5)], false), stroke(&[(0.5, 0.2), (0.5, 0.8)], false)],",
        package: "craftkit-ui",
        test: "every_icon_the_tree_draws_is_a_square_of_paths",
        breaks: "the plus icon is drawn outside its square",
    },
    Mutant {
        file: "crates/craftkit-sdk/src/camera.rs",
        from: "    zoom.clamp(Camera::MIN_ZOOM, Camera::MAX_ZOOM)",
        to: "    zoom",
        package: "craftkit-sdk",
        test: "the_zoom_is_capped_at_both_ends",
        breaks: "the camera's zoom is no longer capped",
    },
];

/// Replace `from` with `to` in `text`, when it occurs exactly once.
///
/// Zero occurrences and more than one are both errors: a mutant that applies
/// to nothing is a table row about a code that has moved on, and one that
/// applies to two places is a mutation of something nobody chose.
pub fn apply(text: &str, from: &str, to: &str) -> Result<String, String> {
    if from.is_empty() {
        return Err("the text to replace is empty".to_string());
    }
    if from == to {
        return Err("the replacement is the same as the text it replaces".to_string());
    }
    let places = text.matches(from).count();
    if places == 0 {
        return Err(format!("the text `{from}` is not in the file"));
    }
    if places > 1 {
        return Err(format!("the text `{from}` occurs {places} times, and a mutant must be one place"));
    }
    Ok(text.replacen(from, to, 1))
}

/// Run the **mutation** instrument, or list the mutants.
///
/// `--list` prints the table and runs nothing; `--offline` is passed to cargo
/// so a desk without a network can run the same table.
pub fn run(root: &Path, args: &[String]) -> Result<crate::Outcome, String> {
    let list = args.iter().any(|a| a == "--list");
    let offline = args.iter().any(|a| a == "--offline");
    crate::step("mutate");
    if list {
        for mutant in MUTANTS {
            println!("   {:<16} {:<36} {}", mutant.package, mutant.file, mutant.breaks);
        }
        println!("   {} mutant(s)", MUTANTS.len());
        return Ok(crate::Outcome::Ran);
    }
    let mut survived = 0usize;
    let mut refused = 0usize;
    for mutant in MUTANTS {
        match one(root, mutant, offline) {
            Ok(true) => println!("   killed    {} — {}", mutant.file, mutant.breaks),
            Ok(false) => {
                println!(
                    "   SURVIVED  {} — the tests of `{}` passed with the mutation: {}",
                    mutant.file, mutant.package, mutant.breaks
                );
                survived += 1;
            }
            Err(why) => {
                println!("   refused   {} — {why}", mutant.file);
                refused += 1;
            }
        }
    }
    if survived == 0 && refused == 0 {
        println!("   ok — {} mutant(s), every one killed by a test", MUTANTS.len());
        Ok(crate::Outcome::Ran)
    } else {
        Err(format!(
            "{} mutant(s) survived and {} could not be run, out of {}",
            survived,
            refused,
            MUTANTS.len()
        ))
    }
}

/// Apply one mutant, run its test, and **put the file back**.
///
/// `Ok(true)` is a mutant a test killed; `Ok(false)` is one that survived;
/// `Err` is a mutant that could not be applied, or a run in which cargo
/// failed without a test failing (a mutation that does not compile).
fn one(root: &Path, mutant: &Mutant, offline: bool) -> Result<bool, String> {
    let path = root.join(mutant.file);
    let original =
        std::fs::read_to_string(&path).map_err(|e| format!("could not read `{}`: {e}", mutant.file))?;
    let mutated = apply(&original, mutant.from, mutant.to)?;
    std::fs::write(&path, &mutated).map_err(|e| format!("could not write `{}`: {e}", mutant.file))?;
    let outcome = run_test(root, mutant, offline);
    // **Put the file back before anything else**, whether the run worked or not.
    let restored = std::fs::write(&path, &original);
    let back = std::fs::read_to_string(&path).unwrap_or_default();
    if back != original {
        return Err(format!("`{}` was NOT restored to what it was: {restored:?}", mutant.file));
    }
    let output = outcome?;
    if output.ok() {
        return Ok(false);
    }
    let text = output.all();
    // A failing run is the **expected** outcome here, and its capture files
    // are not evidence anyone kept: the mutant is killed and the report says
    // so. They are removed so a mutation run does not litter.
    for kept in &output.kept {
        let _ = std::fs::remove_file(kept);
    }
    if text.contains("test result: FAILED") || text.contains("error: test failed") {
        Ok(true)
    } else {
        Err(format!("cargo failed without a test failing; the mutant may not compile:\n{text}"))
    }
}

/// Run the mutant's test.
fn run_test(root: &Path, mutant: &Mutant, offline: bool) -> Result<crate::Output, String> {
    let mut cargo_args: Vec<&str> = vec!["test", "--profile", crate::profile(), "--package", mutant.package];
    if offline {
        cargo_args.push("--offline");
    }
    cargo_args.push(mutant.test);
    let mut nice_args: Vec<&str> = vec!["-n", "15", "cargo"];
    nice_args.extend(cargo_args.iter().copied());
    match crate::command("nice", &nice_args, root) {
        Ok(output) => Ok(output),
        Err(_) => crate::command("cargo", &cargo_args, root),
    }
}
