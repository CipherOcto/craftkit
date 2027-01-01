//! A length typed as a drawing writes it is parsed into a typed length,
//! and an unknown notation is refused by name.
//!
//! The notation picks the unit, so `55 5/8"` is 55.625 inches and
//! `4'-7 1/2"` is four feet and seven and a half inches, while a bare
//! number is in the tree's own unit, the millimetre.

use craftkit_numeric::{Length, LengthError, MAX_LENGTH_TEXT};

/// `text` parsed, or a panic saying why it was refused.
fn ok(text: &str) -> Length {
    Length::parse(text).unwrap_or_else(|error| panic!("{text:?} should parse: {error}"))
}

/// Two lengths agree within a millionth.
fn near(one: f64, two: f64) -> bool {
    (one - two).abs() < 1e-6
}

/// Inches with a fraction read as written.
#[test]
fn inches_with_a_fraction_read_as_written() {
    assert!(near(ok("55 5/8\"").as_inches(), 55.625));
    assert!(near(ok("5/8\"").as_inches(), 0.625));
    assert!(near(ok("7 1/2 in").as_inches(), 7.5));
    assert!(near(ok("3 inches").as_inches(), 3.0));
}

/// Feet and inches, with a hyphen, a space or nothing between them.
#[test]
fn feet_and_inches_with_hyphen_space_or_nothing_between() {
    for text in ["4'-7 1/2\"", "4' 7 1/2\"", "4'7 1/2\""] {
        assert!(near(ok(text).as_feet(), 4.625), "{text:?} gave {}", ok(text).as_feet());
    }
    assert!(near(ok("4'-7.5\"").as_feet(), 4.625));
}

/// Feet alone name feet.
#[test]
fn feet_alone() {
    for text in ["12'", "12 ft", "12 feet"] {
        assert!(near(ok(text).as_feet(), 12.0), "{text:?}");
    }
}

/// Metric suffixes, and `mm` is not `m`.
#[test]
fn metric_suffixes_and_mm_is_not_m() {
    assert!(near(ok("1200mm").as_millimetres(), 1200.0));
    assert!(near(ok("1.2 m").as_millimetres(), 1200.0));
    assert!(near(ok("30 CM").as_millimetres(), 300.0));
    assert!(near(ok("1.5 km").as_millimetres(), 1_500_000.0));
    assert!(near(ok("1,200mm").as_millimetres(), 1200.0));
}

/// Yards and miles are lengths too.
#[test]
fn yards_and_miles() {
    for text in ["2 yd", "2 yard", "2 yards"] {
        assert!(near(ok(text).as_inches(), 72.0), "{text}");
    }
    for text in ["2 mi", "2 mile", "2 miles"] {
        assert!(near(ok(text).as_inches(), 126_720.0), "{text}");
    }
}

/// A bare number is in millimetres, the tree's unit.
#[test]
fn a_bare_number_is_in_millimetres() {
    assert!(near(ok("55.625").as_millimetres(), 55.625));
    assert!(near(ok("55 5/8").as_millimetres(), 55.625));
}

/// Typographic primes and curly quotes mean feet and inches.
#[test]
fn typographic_quotes_mean_feet_and_inches() {
    assert!(near(ok("55 5/8\u{2033}").as_inches(), 55.625));
    assert!(near(ok("55 5/8\u{201D}").as_inches(), 55.625));
    assert!(near(ok("4\u{2032}-7 1/2\u{2033}").as_feet(), 4.625));
    assert!(near(ok("4\u{2019}-7 1/2\u{201D}").as_feet(), 4.625));
}

/// An inch part of twelve or more is refused, not carried into the feet.
#[test]
fn an_inch_part_of_12_or_more_is_refused_not_carried() {
    match Length::parse("4'-15\"") {
        Err(LengthError::InchesOutOfRange { inches, .. }) => assert!(near(inches, 15.0)),
        other => panic!("expected InchesOutOfRange, got {other:?}"),
    }
}

/// Zero, negative and zero denominators are refused by name.
#[test]
fn zero_negative_and_zero_denominators_are_refused_by_name() {
    for text in ["0", "-5", "0 mm", "-4'"] {
        assert!(matches!(Length::parse(text), Err(LengthError::NotPositive { .. })), "{text}");
    }
    assert!(matches!(Length::parse("5/0\""), Err(LengthError::ZeroDenominator { .. })));
    assert_eq!(Length::parse("   "), Err(LengthError::Empty));
}

/// Unreadable text is refused rather than guessed at.
#[test]
fn unreadable_text_is_refused_rather_than_guessed() {
    for text in
        ["abc", "5 5", "\"", "1/2/3", "55 5/8 furlongs", "inf", "NaN m", "infinity\"", "1e400 mm", "5'6'7\""]
    {
        assert!(Length::parse(text).is_err(), "{text:?} should not have parsed");
    }
    for text in ["inf", "NaN m", "infinity\""] {
        assert!(matches!(Length::parse(text), Err(LengthError::Unrecognised { .. })), "{text:?}");
    }
    let message = Length::parse("abc").map(|_| ()).unwrap_err().to_string();
    assert!(message.contains("55 5/8") && message.contains("1200mm"), "{message}");
    assert!(message.contains("abc"), "the refusal names the input: {message}");
}

/// A sign or a second hyphen with feet and inches is refused.
#[test]
fn a_sign_or_a_second_hyphen_with_feet_and_inches_is_refused() {
    for text in ["-0'-6\"", "+4'-6\"", "4'--3\"", "4'--0\"", "4'-+3\"", "4'- -3\""] {
        assert!(
            matches!(Length::parse(text), Err(LengthError::Unrecognised { .. })),
            "{text:?} gave {:?}",
            Length::parse(text)
        );
    }
}

/// A length past any drawing is refused by name.
#[test]
fn a_length_past_any_drawing_is_refused_by_name() {
    for text in ["1e300 ft", "2e9 mm", "1000000001"] {
        assert!(
            matches!(Length::parse(text), Err(LengthError::TooLarge { .. })),
            "{text:?} gave {:?}",
            Length::parse(text)
        );
    }
    assert!(near(ok("1e9 mm").as_millimetres(), 1e9));
}

/// Long or multibyte input is refused without panicking, at the cap.
#[test]
fn long_or_multibyte_input_is_refused_without_panicking() {
    assert_eq!(MAX_LENGTH_TEXT, 64, "the cap is the one the error names");
    let long = "9".repeat(MAX_LENGTH_TEXT + 1);
    assert_eq!(Length::parse(&long), Err(LengthError::TooLong));
    let at_the_cap = "9".repeat(MAX_LENGTH_TEXT);
    assert!(matches!(Length::parse(&at_the_cap), Err(LengthError::TooLarge { .. })));
    for text in ["é'", "'é", "5 é/8\"", "\u{2033}\u{2032}", "ü mm", "/", "'", "-'-\""] {
        assert!(Length::parse(text).is_err(), "{text:?}");
    }
}

/// A hyphen after the feet needs inches after it.
#[test]
fn a_hyphen_after_the_feet_needs_inches_after_it() {
    for text in ["12'-", "12' -", "12'- "] {
        assert!(
            matches!(Length::parse(text), Err(LengthError::Unrecognised { .. })),
            "{text:?} gave {:?}",
            Length::parse(text)
        );
    }
    assert!(near(ok("12'").as_feet(), 12.0));
    assert!(near(ok("12'-6\"").as_inches(), 150.0));
}

/// A no-break space before the fraction reads like a space.
#[test]
fn a_no_break_space_before_the_fraction_reads_like_a_space() {
    for text in ["55\u{a0}5/8\"", "55\u{2009}5/8 in"] {
        assert!(near(ok(text).as_inches(), 55.625), "{text:?}");
    }
}

/// A sign inside a mixed number or under the bar is refused.
#[test]
fn a_sign_inside_a_mixed_number_or_under_the_bar_is_refused() {
    for text in ["-0 1/2\"", "-1 3/2\"", "1 -1/2\"", "+1 1/2\"", "-1/-2\"", "1/+2"] {
        assert!(
            matches!(Length::parse(text), Err(LengthError::Unrecognised { .. })),
            "{text:?} gave {:?}",
            Length::parse(text)
        );
    }
    assert!(near(ok("1 1/2\"").as_inches(), 1.5));
}

/// A comma counts only between whole groups of three.
#[test]
fn a_comma_counts_only_between_whole_groups_of_three() {
    for text in ["1,2mm", "1,5 m", "12,00", "1,2345 mm", ",100mm", "100,mm", "1.2,5 mm", "1,,200mm"] {
        assert!(
            matches!(Length::parse(text), Err(LengthError::Unrecognised { .. })),
            "{text:?} gave {:?}",
            Length::parse(text)
        );
    }
    assert!(near(ok("1,200mm").as_millimetres(), 1200.0));
    assert!(near(ok("12,345,678.5").as_millimetres(), 12_345_678.5));
}
