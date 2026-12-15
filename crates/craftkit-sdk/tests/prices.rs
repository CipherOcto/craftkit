//! The **price table**: what a generation costs, as data.
//!
//! The table is rows of data the kit carries; a model the table has no
//! price for is refused by name, and the estimate is the row's price times
//! the number of units asked for.

use craftkit_sdk::prices::{ModelPrice, PRICES};

/// The table **has a price for every row**, and a model the table does
/// not name has none.
#[test]
fn the_table_has_a_price_for_every_row() {
    assert!(!PRICES.is_empty(), "the table has rows");
    for row in PRICES {
        assert!(!row.model.trim().is_empty(), "a row names its model");
        assert!(row.cents > 0, "a row's unit costs something");
        assert!(row.max_units > 0, "a row says the most units it is charged for");
        let found = ModelPrice::lookup(row.model).expect("the row is found by its name");
        assert_eq!(found.model, row.model, "and it is the same row");
    }
    assert!(ModelPrice::lookup("nothing.at-all").is_none(), "a model the table does not name has no price");
}

/// The estimate is **the row's price times the units**.
#[test]
fn the_estimate_is_the_price_times_the_units() {
    let row = ModelPrice::lookup("image.standard").expect("the table prices image.standard");
    assert_eq!(row.kind, "image", "what it makes");
    assert_eq!(row.unit, "image", "what it is counted in");
    assert!(!row.counted_in_seconds(), "an image model is not counted in seconds");
    assert_eq!(row.estimate(1).expect("one image is estimated"), row.cents, "one unit costs the row's cents");
    assert_eq!(
        row.estimate(4).expect("four images are estimated"),
        row.cents * 4,
        "four units cost four times"
    );
}

/// A model counted in **seconds** says so, and its estimate is per second.
#[test]
fn a_model_counted_in_seconds_says_so() {
    let row = ModelPrice::lookup("video.standard").expect("the table prices video.standard");
    assert!(row.counted_in_seconds(), "a video model is counted in seconds");
    assert_eq!(row.unit, "second", "its unit is the second");
    let one = row.estimate(1).expect("one second is estimated");
    let ten = row.estimate(10).expect("ten seconds are estimated");
    assert_eq!(ten, one * 10, "ten seconds cost ten times one");
}

/// A number of units **outside the row's bounds** is refused by name, not
/// clamped.
#[test]
fn a_number_of_units_outside_the_bounds_is_refused() {
    let row = ModelPrice::lookup("image.standard").expect("the table prices image.standard");
    let error = row.estimate(0).expect_err("a generation of zero units is not a generation");
    assert!(error.contains("1 to"), "the refusal says the bounds: {error}");
    let error = row.estimate(row.max_units + 1).expect_err("past the most units the row is charged for");
    assert!(error.contains("1 to"), "the refusal says the bounds: {error}");
    assert!(row.estimate(row.max_units).is_ok(), "the bound itself is allowed");
}
