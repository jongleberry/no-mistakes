//! Plans for a test helper that a diff deletes while tests still use it.

use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

/// Rails needs no rule of its own. The other languages come first.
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

/// The deleted helper of a language, and the test in `billing` that uses it too.
const SHARED: [(&str, &str, &str); 5] = [
    (
        "php",
        "php/shop/tests/Support/CartFactory.php",
        "php/billing/tests/Unit/InvoiceTest.php",
    ),
    (
        "java",
        "java/shop/src/test/java/com/example/shop/CartFixtures.java",
        "java/billing/src/test/java/com/example/billing/InvoiceTest.java",
    ),
    (
        "kotlin",
        "kotlin/shop/src/test/kotlin/com/example/shop/CartFixtures.kt",
        "kotlin/billing/src/test/kotlin/com/example/billing/InvoiceTest.kt",
    ),
    (
        "elixir",
        "elixir/shop/test/support/cart_factory.ex",
        "elixir/billing/test/invoice_test.exs",
    ),
    (
        "dart",
        "dart/shop/test/support/cart_factory.dart",
        "dart/billing/test/invoice_test.dart",
    ),
];

const TWO_PACKAGES: &str = ".no-mistakes.yml";
const ONE_PACKAGE: &str = "one-package.yml";

fn plan(language: &str, diff: &str) -> Value {
    plan_with(language, diff, TWO_PACKAGES, &[])
}

fn plan_with(language: &str, diff: &str, config: &str, args: &[&str]) -> Value {
    let root = fixture("deleted-test-helpers");
    let diff = root.join("diffs").join(diff);
    let config = root.join(config);
    let mut full = vec![
        "tests",
        "plan",
        language,
        "--root",
        root.to_str().unwrap(),
        "--config",
        config.to_str().unwrap(),
        "--diff",
        diff.to_str().unwrap(),
        "--format",
        "json",
    ];
    full.extend(args);
    let output = run(&full);
    assert!(output.status.success(), "{language}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(plan: &Value) -> Vec<&str> {
    let tests = plan["selected_tests"].as_array().unwrap();
    let files = tests.iter().map(|test| test["test_file"].as_str().unwrap());
    files.collect()
}

fn unaccounted(plan: &Value) -> Vec<&str> {
    let files = plan["unaccounted_changed_files"].as_array();
    let files = files.into_iter().flatten();
    files.map(|file| file.as_str().unwrap()).collect()
}

fn assert_falls_back(language: &str, diff: &str, test: &str) {
    let plan = plan(language, diff);
    assert_eq!(plan["fallback_triggered"], true, "{diff}");
    assert_eq!(selected(&plan), [test], "{diff}");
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
    let mocks = plan("dart", "dart-mocks.diff");
    assert_eq!(mocks["fallback_triggered"], false, "dart: dart-mocks.diff");
    assert_eq!(mocks["selected_tests"], json!([]), "dart: dart-mocks.diff");
}

/// The plan leaves out a test of another package, so it has to say so.
#[test]
fn a_plan_lists_a_deleted_helper_that_another_package_can_use() {
    for (language, helper, _) in SHARED {
        let diff = format!("{language}.diff");
        let plan = plan(language, &diff);
        assert_eq!(unaccounted(&plan), [helper], "{language}");

        // The filter leaves `billing` out, so its tests were not looked at either.
        let filter = ["--include-glob", "*/shop/**"];
        let plan = plan_with(language, &diff, TWO_PACKAGES, &filter);
        assert_eq!(unaccounted(&plan), [helper], "{language}: filter");
    }
}

#[test]
fn the_unaccounted_fallback_reaches_users_in_every_package() {
    for ((language, helper, other), (_, own)) in SHARED.into_iter().zip(LANGUAGES) {
        let diff = format!("{language}.diff");
        for config in [TWO_PACKAGES, ONE_PACKAGE] {
            let limited = ["--environment", "ci", "--limit-files", "1"];
            let plan = plan_with(language, &diff, config, &limited);
            assert_eq!(selected(&plan), [other, own], "{language}: {config}");
            assert_eq!(unaccounted(&plan), [helper], "{language}: {config}");
        }
        let plan = plan_with(language, &diff, TWO_PACKAGES, &["--environment", "ci"]);
        assert_eq!(selected(&plan), [other, own], "{language}");
    }
}

/// With one package, the fallback reaches every test, unless a limit cuts the list.
#[test]
fn a_deleted_helper_is_accounted_for_when_every_test_runs() {
    for ((language, helper, other), (_, own)) in SHARED.into_iter().zip(LANGUAGES) {
        let diff = format!("{language}.diff");
        let whole = plan_with(language, &diff, ONE_PACKAGE, &[]);
        assert_eq!(selected(&whole), [other, own], "{language}");
        assert!(unaccounted(&whole).is_empty(), "{language}: {whole}");

        let cut = plan_with(language, &diff, ONE_PACKAGE, &["--limit-files", "1"]);
        assert_eq!(selected(&cut).len(), 1, "{language}");
        assert_eq!(unaccounted(&cut), [helper], "{language}: limit");
    }
}
