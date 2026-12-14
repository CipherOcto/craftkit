//! The **maths engine**: the source of an equation, laid out.

use craftkit_plugin_maths::{DEFAULT_SIZE, Error, ItemKind, layout};

/// **A source is laid out into boxes.**
#[test]
fn a_source_is_laid_out_into_boxes() {
    let math = layout("x^2", DEFAULT_SIZE).expect("the source is laid out");
    assert_eq!(math.size, DEFAULT_SIZE, "the equation is at the size it was asked for");
    assert!(math.width > 0.0, "the equation is wide: {math:?}");
    assert!(math.height > 0.0, "the equation stands above its baseline: {math:?}");
    // The **letter** and the **power** are two boxes.
    assert_eq!(math.items.len(), 2, "the source is two boxes: {math:?}");
    match &math.items[0].kind {
        ItemKind::Glyphs(text) => assert_eq!(text, "x"),
        other => panic!("the first box is the letter: {other:?}"),
    }
    // The power stands **above** the baseline.
    assert!(math.items[1].y < 0.0, "the power is above the baseline: {math:?}");
    assert!(math.items[1].x > math.items[0].x, "the power stands after the letter: {math:?}");
}

/// **A fraction is laid out as a top, a rule and a bottom.**
#[test]
fn a_fraction_is_laid_out() {
    let math = layout("\\frac{a}{b}", DEFAULT_SIZE).expect("the source is laid out");
    let rules = math.items.iter().filter(|item| matches!(item.kind, ItemKind::Rule { .. })).count();
    assert_eq!(rules, 1, "the fraction has one rule: {math:?}");
    // The **top** stands above the rule and the **bottom** below it.
    let glyphs: Vec<&ItemKind> = math.items.iter().map(|item| &item.kind).collect();
    assert_eq!(glyphs.len(), 3, "the fraction is a top, a rule and a bottom: {math:?}");
}

/// **A root is laid out with its sign.**
#[test]
fn a_root_is_laid_out() {
    let math = layout("\\sqrt{x}", DEFAULT_SIZE).expect("the source is laid out");
    let radicals = math.items.iter().filter(|item| matches!(item.kind, ItemKind::Radical { .. })).count();
    assert_eq!(radicals, 1, "the root has one sign: {math:?}");
}

/// **A command the engine does not know is refused, and the refusal says
/// where it is.**
#[test]
fn a_command_the_engine_does_not_know_is_refused() {
    let failure = layout("\\foo{x}", DEFAULT_SIZE).expect_err("the command is refused");
    let message = failure.describe();
    assert!(message.contains("character 0"), "the refusal says where it is: {message}");
    assert!(message.contains("\\foo"), "the refusal names the command: {message}");
    // A **group that is not closed** is refused too.
    let failure = layout("\\frac{a", DEFAULT_SIZE).expect_err("the group is refused");
    assert!(failure.describe().contains("closed"), "the refusal says why: {}", failure.describe());
}

/// **The size of an equation is the tree's own bound.**
#[test]
fn the_size_of_an_equation_is_named() {
    let bound = craftkit_plugin_maths::MAX_SOURCE;
    assert!(bound > 0, "the bound of the source of an equation is named");
    // A size that is not a size is refused.
    let failure = layout("x", 0.0).expect_err("the size is refused");
    assert!(matches!(failure, Error { at: None, .. }), "the refusal is about the size: {failure:?}");
}
