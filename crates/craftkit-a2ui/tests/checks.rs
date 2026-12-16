//! The **check rules** — `@checks`, evaluated against the data model.

use craftkit_a2ui::checks::{self, Severity};
use craftkit_a2ui::model::Model;
use craftkit_a2ui::serde_json::json;

/// A model with a few values.
fn model() -> Model {
    let mut model = Model::new();
    model.set("/email", json!("ada@example.com")).expect("the value is written");
    model.set("/count", json!(3)).expect("the value is written");
    model.set("/flag", json!(true)).expect("the value is written");
    model
}

/// A **rule that holds** evaluates to a passing `ValidationResult`.
#[test]
fn a_rule_that_holds_evaluates_to_a_passing_result() {
    let model = model();
    let rule = json!({
        "condition": { "@call": "required", "args": { "value": { "@path": "/email" } } },
    });
    let result = checks::evaluate(&model, &rule).expect("the rule evaluates");
    assert!(result.valid);
    assert!(result.holds());
    assert_eq!(result.severity, Severity::Error);
    assert_eq!(result.json()["valid"], json!(true));
    // A binding to a boolean is a condition too.
    let rule = json!({ "condition": { "@path": "/flag" } });
    assert!(checks::evaluate(&model, &rule).expect("the rule evaluates").valid);
    // And a rule that names every validation function holds.
    for condition in [
        json!({ "@call": "email", "args": { "value": { "@path": "/email" } } }),
        json!({ "@call": "regex", "args": { "value": "1234567890", "pattern": "^\\d{10}$" } }),
        json!({ "@call": "length", "args": { "value": { "@path": "/email" }, "min": 3, "max": 40 } }),
        json!({ "@call": "numeric", "args": { "value": { "@path": "/count" }, "min": 1, "max": 5 } }),
        json!({
            "@call": "and",
            "args": { "values": [
                { "@call": "required", "args": { "value": { "@path": "/email" } } },
                { "@call": "not", "args": { "value": false } },
            ]}
        }),
        json!({
            "@call": "or",
            "args": { "values": [ false, { "@call": "required", "args": { "value": 1 } } ] }
        }),
    ] {
        let rule = json!({ "condition": condition });
        let result = checks::evaluate(&model, &rule).expect("the rule evaluates");
        assert!(result.valid, "{condition} holds");
    }
}

/// A **rule that fails** evaluates to a failing `ValidationResult`, and the
/// rule's own `message` is the fallback.
#[test]
fn a_rule_that_fails_evaluates_to_a_failing_result() {
    let model = model();
    let rule = json!({
        "condition": { "@call": "required", "args": { "value": { "@path": "/missing" } } },
        "message": "the email is required",
    });
    let result = checks::evaluate(&model, &rule).expect("the rule evaluates");
    assert!(!result.valid);
    assert!(!result.holds());
    assert_eq!(result.message.as_deref(), Some("the email is required"));
    assert_eq!(result.severity, Severity::Error);
    assert_eq!(result.json()["message"], json!("the email is required"));
    // A failing function gives a failing result.
    let rule = json!({
        "condition": { "@call": "email", "args": { "value": "not-an-email" } },
        "message": "not an email",
    });
    assert!(!checks::evaluate(&model, &rule).expect("the rule evaluates").valid);
    let rule = json!({
        "condition": { "@call": "regex", "args": { "value": "12345", "pattern": "^\\d{10}$" } },
    });
    assert!(!checks::evaluate(&model, &rule).expect("the rule evaluates").valid);
    let rule = json!({
        "condition": { "@call": "length", "args": { "value": "ab", "min": 3 } },
    });
    assert!(!checks::evaluate(&model, &rule).expect("the rule evaluates").valid);
    let rule = json!({
        "condition": { "@call": "numeric", "args": { "value": "many" } },
    });
    assert!(!checks::evaluate(&model, &rule).expect("the rule evaluates").valid);
    let rule = json!({
        "condition": { "@call": "and", "args": { "values": [ true, false ] } },
        "message": "both",
    });
    let result = checks::evaluate(&model, &rule).expect("the rule evaluates");
    assert!(!result.valid);
    assert_eq!(result.message.as_deref(), Some("both"));
}

/// A validation result the model holds is kept with its own code, message
/// and severity.
#[test]
fn a_validation_result_keeps_its_own_fields() {
    let mut model = model();
    model
        .set(
            "/verdict",
            json!({ "valid": false, "code": "EXPIRED_CARD", "message": "expired", "severity": "warning" }),
        )
        .expect("the value is written");
    let rule = json!({ "condition": { "@path": "/verdict" }, "message": "fallback" });
    let result = checks::evaluate(&model, &rule).expect("the rule evaluates");
    assert!(!result.valid);
    assert_eq!(result.code.as_deref(), Some("EXPIRED_CARD"));
    assert_eq!(result.message.as_deref(), Some("expired"), "the result's own message wins");
    assert_eq!(result.severity, Severity::Warning);
}

/// A **failing check disables its control**: a component's checks all
/// hold, or it is not enabled.
#[test]
fn a_failing_check_disables_its_button() {
    let model = model();
    let enabled = json!({
        "component": "Button",
        "id": "b1",
        "child": "t1",
        "@checks": [
            { "condition": { "@call": "required", "args": { "value": { "@path": "/email" } } } },
        ],
    });
    assert!(checks::enabled_of(&model, &enabled).expect("the checks evaluate"));
    assert!(checks::failure_of(&model, &enabled).expect("the checks evaluate").is_none());
    let disabled = json!({
        "component": "Button",
        "id": "b1",
        "child": "t1",
        "@checks": [
            { "condition": { "@call": "required", "args": { "value": { "@path": "/email" } } } },
            {
                "condition": { "@call": "required", "args": { "value": { "@path": "/missing" } } },
                "message": "the button's value is required",
            },
        ],
    });
    assert!(!checks::enabled_of(&model, &disabled).expect("the checks evaluate"));
    let failure =
        checks::failure_of(&model, &disabled).expect("the checks evaluate").expect("there is a failure");
    assert_eq!(failure.message.as_deref(), Some("the button's value is required"));
    // A component with no checks at all is enabled.
    assert!(checks::enabled_of(&model, &json!({ "component": "Button", "id": "b1" })).expect("no checks"));
}

/// A **malformed rule is refused rather than ignored**.
#[test]
fn a_malformed_rule_is_refused() {
    let model = model();
    for rule in [
        json!("not a rule"),
        json!(7),
        json!({}),
        json!({ "condition": "text" }),
        json!({ "condition": 1 }),
        json!({ "condition": true }),
        json!({ "condition": { "@path": "/title" }, "other": 1 }),
        json!({ "condition": { "@path": "/a", "extra": 1 } }),
        json!({ "condition": { "@path": 7 } }),
        json!({ "condition": { "@path": "/bad~2" } }),
        json!({ "condition": { "@call": "" } }),
        json!({ "condition": { "@call": "required", "args": {} } }),
        json!({ "condition": { "@call": "required", "args": { "value": 1, "extra": 2 } } }),
        json!({ "condition": { "@call": "required", "args": 7 } }),
        json!({ "condition": { "@call": "required", "args": { "value": 1 }, "catalogId": "https://example.com/x.json" } }),
        json!({ "condition": { "@call": "somethingElse", "args": {} } }),
        json!({ "condition": { "@call": "@index", "args": {} } }),
        json!({ "condition": { "@call": "formatString", "args": { "value": "x" } } }),
        json!({ "condition": { "@call": "regex", "args": { "value": "x", "pattern": "(?:" } } }),
        json!({ "condition": { "@call": "regex", "args": { "value": "x", "pattern": "[a-" } } }),
        json!({ "condition": { "@call": "regex", "args": { "value": "x", "pattern": "{2}" } } }),
        json!({ "condition": { "@call": "regex", "args": { "value": "x", "pattern": "a{5,2}" } } }),
        json!({ "condition": { "@call": "length", "args": { "value": "x", "min": "many" } } }),
        json!({ "condition": { "@call": "and", "args": { "values": 1 } } }),
        json!({ "condition": { "@path": "/missing" }, "message": 7 }),
    ] {
        let error = checks::evaluate(&model, &rule).expect_err("the rule is refused");
        assert!(!error.is_empty(), "{rule} is refused with a reason");
    }
}

/// A **check list** that is not a list, or an entry that is malformed, is
/// refused.
#[test]
fn a_malformed_check_list_is_refused() {
    assert!(checks::rules(&json!({})).is_err());
    assert!(checks::rules(&json!(["not a rule"])).is_err());
    let too_many: Vec<_> =
        (0..=checks::MAX_CHECK_RULES).map(|_| json!({ "condition": { "@path": "/flag" } })).collect();
    assert!(checks::rules(&json!(too_many)).is_err());
}

/// The **coercion table** is the specification's: a value in a boolean
/// position becomes one.
#[test]
fn the_coercion_table_is_the_specifications() {
    let model = model();
    let cases: &[(&str, bool)] =
        &[("true", true), ("TRUE", true), ("false", false), ("hello", false), ("", false)];
    for (text, expected) in cases {
        let rule = json!({
            "condition": { "@call": "not", "args": { "value": text } },
        });
        let result = checks::evaluate(&model, &rule).expect("the rule evaluates");
        assert_eq!(result.valid, !*expected, "the text `{text}` coerces to {expected}");
    }
    for (number, expected) in [(0, false), (7, true)] {
        let rule = json!({
            "condition": { "@call": "not", "args": { "value": number } },
        });
        let result = checks::evaluate(&model, &rule).expect("the rule evaluates");
        assert_eq!(result.valid, !expected, "the number {number} coerces to {expected}");
    }
    // A validation result in a boolean position is its `valid`.
    let rule = json!({
        "condition": { "@call": "not", "args": { "value": { "valid": false } } },
    });
    assert!(checks::evaluate(&model, &rule).expect("the rule evaluates").valid);
}

/// A binding inside a check rule that is **not there** is nothing, and its
/// coercion is false — not an error — so `required` can ask about a value
/// that has not been written.
#[test]
fn a_missing_binding_is_nothing_in_a_check() {
    let model = model();
    let rule = json!({
        "condition": { "@call": "required", "args": { "value": { "@path": "/not/written" } } },
        "message": "nothing there",
    });
    let result = checks::evaluate(&model, &rule).expect("the rule evaluates");
    assert!(!result.valid);
    assert_eq!(result.message.as_deref(), Some("nothing there"));
}

/// The **pattern language** matches the common subset, and a pattern that
/// nests calls too deeply or is too expensive is refused.
#[test]
fn the_pattern_language_is_bounded() {
    let model = model();
    let matches = |pattern: &str, value: &str| {
        let rule = json!({
            "condition": { "@call": "regex", "args": { "value": value, "pattern": pattern } },
        });
        checks::evaluate(&model, &rule).expect("the pattern is read").valid
    };
    assert!(matches("^[a-z]+$", "abc"));
    assert!(!matches("^[a-z]+$", "abc1"));
    assert!(matches("^\\d{10}$", "1234567890"));
    assert!(matches("^\\w+@\\w+\\.\\w+$", "ada@example.com"));
    assert!(matches("cat|dog", "a dog"));
    assert!(matches("a?b*c+", "abbbc"));
    assert!(matches("^[^0-9]+$", "letters only"));
    assert!(!matches("(a|b)+c", "abx"));
    assert!(!matches("^a{3}$", "aa"));
    let rule = json!({
        "condition": { "@call": "regex", "args": { "value": "x", "pattern": "(?i)x" } },
    });
    let error = checks::evaluate(&model, &rule).expect_err("the group syntax is refused");
    assert!(error.contains("group syntax"), "{error}");
    // A call nested past the cap is refused, not evaluated.
    let mut deep = json!({ "@call": "required", "args": { "value": true } });
    for _ in 0..checks::MAX_CHECK_DEPTH {
        deep = json!({ "@call": "not", "args": { "value": deep } });
    }
    let rule = json!({ "condition": deep });
    let error = checks::evaluate(&model, &rule).expect_err("the depth is refused");
    assert!(error.contains("deeper"), "{error}");
}

/// Every **bound** the module promises is its number, and each one is
/// enforced with a refusal rather than a loop.
#[test]
fn the_bounds_are_what_the_module_says() {
    assert_eq!(checks::MAX_CHECK_DEPTH, 16);
    assert_eq!(checks::MAX_CHECK_RULES, 64);
    assert_eq!(checks::MAX_PATTERN_CHARS, 256);
    assert_eq!(checks::MAX_PATTERN_INPUT, 4096);
    assert_eq!(checks::MAX_PATTERN_REPEAT, 1024);
    assert_eq!(checks::MAX_PATTERN_WORK, 100_000);
    let model = model();
    // A pattern longer than the bound is refused.
    let long = "a".repeat(checks::MAX_PATTERN_CHARS + 1);
    let rule = json!({ "condition": { "@call": "regex", "args": { "value": "a", "pattern": long } } });
    let error = checks::evaluate(&model, &rule).expect_err("the pattern is refused");
    assert!(error.contains("longer than"), "{error}");
    // A value longer than the bound is refused.
    let value = "a".repeat(checks::MAX_PATTERN_INPUT + 1);
    let rule = json!({ "condition": { "@call": "regex", "args": { "value": value, "pattern": "a" } } });
    let error = checks::evaluate(&model, &rule).expect_err("the value is refused");
    assert!(error.contains("longer than"), "{error}");
    // A repeat count past the bound is refused.
    let pattern = format!("a{{{}}}", checks::MAX_PATTERN_REPEAT + 1);
    let rule = json!({ "condition": { "@call": "regex", "args": { "value": "a", "pattern": pattern } } });
    let error = checks::evaluate(&model, &rule).expect_err("the repeat is refused");
    assert!(error.contains("more than"), "{error}");
    // A pattern that does too much work stops with a refusal rather than
    // looping: repeated `a*` pieces over a long text exceed the step bound.
    let rule = json!({
        "condition": {
            "@call": "regex",
            "args": { "value": "a".repeat(64), "pattern": "a*a*a*a*a*a*a*a*b" }
        }
    });
    let error = checks::evaluate(&model, &rule).expect_err("the work is refused");
    assert!(error.contains("expensive"), "{error}");
}
