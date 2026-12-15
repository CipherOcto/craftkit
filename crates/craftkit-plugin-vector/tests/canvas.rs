//! The **drawing canvas** is a front end over the vector commands.
//!
//! The canvas adds no command of its own: the pen and the freehand tool
//! drive `vector.path.create` and `vector.path.freehand`, which the
//! battery already carries.

use craftkit_sdk::Ecosystem;

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// The commands the canvas drives are **there**, and they are the vector
/// battery's own.
#[test]
fn the_canvas_drives_the_commands_that_are_already_there() {
    let ecosystem = ecosystem();
    for id in ["vector.path.create", "vector.path.freehand"] {
        let command = ecosystem
            .commands
            .get(id)
            .unwrap_or_else(|| panic!("the canvas drives `{id}`, which is not linked in"));
        assert_eq!(command.layer, "vector", "`{id}` is of the vector layer");
    }
}

/// The canvas adds **no command of its own**.
///
/// A page that added a command would be a front end writing to the
/// document on its own terms; the rule is that a front end acts through
/// the registry, and the canvas is only a page.
#[test]
fn the_canvas_adds_no_command_of_its_own() {
    let ecosystem = ecosystem();
    let page_commands: Vec<&str> = ecosystem
        .commands
        .all()
        .iter()
        .map(|command| command.id)
        .filter(|id| id.starts_with("vector.page") || id.contains("canvas"))
        .collect();
    assert!(
        page_commands.is_empty(),
        "the canvas adds no command, but these name a page or a canvas: {page_commands:?}"
    );
}
