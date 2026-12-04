//! The **anchor** of the fx battery: the one name that keeps its items
//! linked into the program.
//!
//! A plugin registers itself by putting a `#[used]` static in its own
//! object code, and the linker decides whether that object code is in
//! the program. On most targets the linker keeps it; on
//! `wasm32-unknown-unknown` it does not, and it does not say so: the
//! program starts, the registry is empty, and nothing is wrong
//! anywhere.
//!
//! So the plugin names **one** thing — its anchor — and the anchor
//! names the plugin's items. An item that is not named in the anchor
//! may be dropped by the linker, silently, and only on the browser.
//!
//! This battery's anchor had fallen behind its commands: the commands
//! of the first wave, and the shape command, were never added to it.
//! The test says the anchor names **every** item of the battery, so
//! that it cannot fall behind again.

use craftkit_sdk::Ecosystem;

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_fx::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the fx battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// Every item of the battery is in its **anchor**.
///
/// The anchor is the battery's list of the items that must not be
/// dropped: its commands, its kinds of node, its evaluators, its panel
/// and its layer. An item that is missing from it is an item that the
/// linker may drop.
#[test]
fn every_item_of_the_battery_is_in_its_anchor() {
    let ecosystem = ecosystem();
    let commands = ecosystem.commands.all().iter().filter(|spec| spec.area == "fx").count();
    let kinds = ecosystem.kinds.all().iter().filter(|spec| spec.layer == "fx").count();
    let evaluators = ecosystem.evaluators.all().iter().filter(|spec| spec.layer == "fx").count();
    let panels = ecosystem.panels.all().iter().filter(|spec| spec.layer == "fx").count();
    let layers = ecosystem.layers.all().iter().filter(|spec| spec.id == "fx").count();
    let items = commands + kinds + evaluators + panels + layers;
    assert_eq!(ANCHOR.len(), items, "the anchor names {} of the battery's {items} items", ANCHOR.len());
}

/// The battery has **commands** in its anchor: an anchor of nothing
/// but kinds would keep nothing that anybody may run.
#[test]
fn the_anchor_names_the_commands_of_the_battery() {
    let ecosystem = ecosystem();
    let commands = ecosystem.commands.all().iter().filter(|spec| spec.area == "fx").count();
    assert!(commands > 0, "the battery has commands");
    assert!(
        ANCHOR.len() >= commands,
        "the anchor names {} items and the battery has {commands} commands",
        ANCHOR.len()
    );
}
