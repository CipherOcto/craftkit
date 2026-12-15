//! The **application pages** of the art battery are front ends over commands.
//!
//! The image-to-3D mesh, storyboard and moodboard pages add no command of
//! their own: they drive `art.generate` and `art.scene.add`, which the
//! battery already carries.

use craftkit_sdk::Ecosystem;

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_art::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the art battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// The commands the pages drive are **there**, and they are the art
/// battery's own.
#[test]
fn the_pages_drive_the_commands_that_are_already_there() {
    let ecosystem = ecosystem();
    for id in ["art.generate", "art.scene.add"] {
        let command = ecosystem
            .commands
            .get(id)
            .unwrap_or_else(|| panic!("the pages drive `{id}`, which is not linked in"));
        assert_eq!(command.layer, "art", "`{id}` is of the art layer");
    }
}

/// The pages add **no command of their own**.
///
/// A page that added a command would be a front end writing to the
/// document on its own terms; the rule is that a front end acts through
/// the registry, and these three pages are only pages.
#[test]
fn the_pages_add_no_command_of_their_own() {
    let ecosystem = ecosystem();
    let page_commands: Vec<&str> = ecosystem
        .commands
        .all()
        .iter()
        .map(|command| command.id)
        .filter(|id| id.starts_with("art.page") || id.contains("storyboard") || id.contains("moodboard"))
        .collect();
    assert!(page_commands.is_empty(), "the pages add no command, but these name a page: {page_commands:?}");
}
