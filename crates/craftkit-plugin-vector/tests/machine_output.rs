//! The **machine-output languages**: a drawing written for a machine.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

use craftkit_plugin_vector::{
    Dialect, MAX_MACHINE_COORD, MAX_MACHINE_PASSES, MAX_MACHINE_PATHS, MAX_MACHINE_POINTS, MAX_MACHINE_POWER,
    MILLIMETRES_PER_POINT,
};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-machine-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **rectangle** of ten by ten.
fn a_rectangle(session: &mut Session) {
    session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the rectangle is added");
}

/// The **program** a drawing is written as.
fn the_program(session: &mut Session, name: &str, dialect: &str) -> String {
    let directory = directory(name);
    let path = format!("{directory}/program");
    session
        .execute("vector.machine.output.export", &json!({ "path": path, "dialect": dialect }))
        .expect("the program is written");
    std::fs::read_to_string(&path).expect("the file is there")
}

/// A drawing is written as a **Grbl** program: the header, the moves
/// and the end.
#[test]
fn a_drawing_is_written_as_grbl() {
    let mut session = session();
    a_rectangle(&mut session);
    let program = the_program(&mut session, "grbl", "grbl");
    assert!(program.starts_with("G21 ; millimetres"), "the units come first: {program}");
    assert!(program.contains("G90 ; absolute coordinates"), "and the coordinates: {program}");
    assert!(program.contains("G17 ; the XY plane"), "and the plane: {program}");
    assert!(program.contains("G0 X0.0000 Y0.0000"), "the head moves to the start: {program}");
    assert!(program.contains("M4 S800"), "and the beam is on: {program}");
    assert!(program.contains("G1 X"), "and the cut is a G1: {program}");
    assert!(program.contains("M5 ; the beam is off"), "and the beam is off again: {program}");
    assert!(program.trim_end().ends_with("G0 X0 Y0 ; back to the origin"), "and it goes home: {program}");
}

/// The head is **never** moved with the beam on: a rapid is a `G0`, and
/// a `G0` happens with the beam off.
#[test]
fn the_head_is_never_moved_with_the_beam_on() {
    let mut session = session();
    a_rectangle(&mut session);
    let program = the_program(&mut session, "beam", "grbl");
    let mut lit = false;
    for line in program.lines() {
        if line.starts_with("M4") {
            lit = true;
        }
        if line.starts_with("G0") {
            assert!(!lit, "the head is moved with the beam off: {program}");
        }
        if line.starts_with("M5") {
            lit = false;
        }
    }
}

/// A drawing is written as an **HP-GL** program.
#[test]
fn a_drawing_is_written_as_hpgl() {
    let mut session = session();
    a_rectangle(&mut session);
    let program = the_program(&mut session, "hpgl", "hpgl");
    assert!(program.starts_with("IN;"), "the program begins: {program}");
    assert!(program.contains("SP1;"), "and takes a pen: {program}");
    assert!(program.contains("PU"), "and moves with the pen up: {program}");
    assert!(program.contains("PD"), "and draws with it down: {program}");
    assert!(program.trim_end().ends_with("SP0;"), "and gives the pen back: {program}");
}

/// A drawing is written as a **DMPL** program.
#[test]
fn a_drawing_is_written_as_dmpl() {
    let mut session = session();
    a_rectangle(&mut session);
    let program = the_program(&mut session, "dmpl", "dmpl");
    assert!(program.starts_with(";:"), "the program begins: {program}");
    assert!(program.contains("EC1"), "and says its resolution: {program}");
    assert!(program.contains("U"), "and moves: {program}");
    assert!(program.contains("D"), "and cuts: {program}");
    assert!(program.trim_end().ends_with("@"), "and ends: {program}");
}

/// A drawing is written as a **GP-GL** program, and every command of it
/// ends with the byte of its own.
#[test]
fn a_drawing_is_written_as_gpgl() {
    let mut session = session();
    a_rectangle(&mut session);
    let program = the_program(&mut session, "gpgl", "gpgl");
    assert!(program.contains('M'), "the head moves: {program}");
    assert!(program.contains('D'), "and draws: {program}");
    for command in program.split('\u{3}') {
        if command.trim().is_empty() {
            continue;
        }
        assert!(!command.contains('\n'), "a command is one line: {command}");
    }
}

/// The name of a language that the tree does not write is refused.
#[test]
fn a_language_that_is_not_written_is_refused() {
    let mut session = session();
    a_rectangle(&mut session);
    let directory = directory("unknown");
    let path = format!("{directory}/program");
    let outcome = session.execute("vector.machine.output.export", &json!({ "path": path, "dialect": "svg" }));
    assert!(outcome.is_err(), "the language is refused");
}

/// A drawing with **no path** in it is refused: a program with nothing
/// in it is not a program.
#[test]
fn a_drawing_with_no_path_is_refused() {
    let mut session = session();
    let directory = directory("empty");
    let path = format!("{directory}/program");
    let outcome =
        session.execute("vector.machine.output.export", &json!({ "path": path, "dialect": "grbl" }));
    assert!(outcome.is_err(), "the drawing is refused");
}

/// The **names** of the languages are the names the tree knows.
#[test]
fn the_names_of_the_languages_are_the_names_the_tree_knows() {
    assert_eq!(Dialect::parse("grbl"), Some(Dialect::Grbl), "grbl is a language");
    assert_eq!(Dialect::parse("G-Code"), Some(Dialect::Grbl), "and so is g-code");
    assert_eq!(Dialect::parse("hpgl"), Some(Dialect::Hpgl), "hpgl is a language");
    assert_eq!(Dialect::parse("dmpl"), Some(Dialect::Dmpl), "dmpl is a language");
    assert_eq!(Dialect::parse("gpgl"), Some(Dialect::Gpgl), "gpgl is a language");
    assert_eq!(Dialect::parse("svg"), None, "and svg is not");
}

/// The **bounds** of the battery are the bounds it says they are.
#[test]
fn the_bounds_of_the_battery_are_named() {
    let paths = MAX_MACHINE_PATHS;
    let points = MAX_MACHINE_POINTS;
    let passes = MAX_MACHINE_PASSES;
    let power = MAX_MACHINE_POWER;
    let coord = MAX_MACHINE_COORD;
    let millimetre = MILLIMETRES_PER_POINT;
    assert!(paths > 0 && points > 0, "a program may hold something");
    assert!(passes > 0 && power > 0, "and it may be cut more than once");
    assert!(coord > 0.0, "and a point may be somewhere");
    assert!(millimetre > 0.0, "and a point of the drawing is a millimetre or so");
}
