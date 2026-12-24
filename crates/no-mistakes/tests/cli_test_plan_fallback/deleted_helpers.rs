//! Plans for a test helper that a diff deletes while tests still use it.

use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

const LANGUAGES: [(&str, &str); 6] = [
    ("php", "php/shop/tests/Unit/CartTest.php"),
    (
        "java",
        "java/shop/src/test/java/com/example/shop/CartTest.java",
    ),
    (
        "kotlin",
        "kotlin/shop/src/test/kotlin/com/example/shop/CartTest.kt",
    ),
    ("elixir", "elixir/shop/test/cart_test.exs"),
    ("dart", "dart/shop/test/cart_test.dart"),
    ("rails", "rails/shop/spec/models/cart_spec.rb"),
];

fn plan(language: &str, diff: &str) -> Value {
    let root = fixture("deleted-test-helpers");
    let diff = root.join("diffs").join(diff);
    let output = run(&[
        "tests",
        "plan",
        language,
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{language}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn assert_falls_back(language: &str, diff: &str, test: &str) {
    let plan = plan(language, diff);
    assert_eq!(plan["fallback_triggered"], true, "{diff}");
    let selected = plan["selected_tests"].as_array().unwrap();
    let selected: Vec<_> = selected.iter().map(|test| &test["test_file"]).collect();
    assert_eq!(selected, [test], "{diff}");
}

/// `billing` is another package, so its test stays out.
#[test]
fn a_deleted_helper_falls_back_to_the_tests_of_its_package() {
    for (language, test) in LANGUAGES {
        assert_falls_back(language, &format!("{language}.diff"), test);
    }
    assert_falls_back(
        "elixir",
        "elixir-helper.diff",
        "elixir/shop/test/cart_test.exs",
    );
}

#[test]
fn a_deleted_test_or_a_helper_outside_the_packages_selects_nothing() {
    for (language, _) in LANGUAGES {
        for diff in [format!("{language}-test.diff"), "outside.diff".to_string()] {
            let plan = plan(language, &diff);
            assert_eq!(plan["fallback_triggered"], false, "{language}: {diff}");
            assert_eq!(plan["selected_tests"], json!([]), "{language}: {diff}");
        }
    }
}
