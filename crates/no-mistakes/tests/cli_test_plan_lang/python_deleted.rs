//! Python plans for deleted files below a `tests/` folder.

use super::super::python::{plan, selected};
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

const PACKAGE_TESTS: [&str; 3] = [
    "shop/tests/cases.py",
    "shop/tests/test_cart.py",
    "shop/tests/test_prices.py",
];

fn plan_diff(name: &str) -> Value {
    let root = fixture("python-test-helpers/deleted");
    let diff = root.join("diffs").join(name);
    let output = run(&[
        "tests",
        "plan",
        "python",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{name}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

/// `billing` is another package, so its test stays out.
#[test]
fn a_deleted_nested_helper_falls_back_to_the_tests_of_its_package() {
    for diff in ["helper.diff", "conftest.diff", "moved.diff"] {
        let plan = plan_diff(diff);
        assert_eq!(plan["fallback_triggered"], true, "{diff}");
        assert_eq!(selected(&plan), PACKAGE_TESTS, "{diff}");
    }
}

#[test]
fn a_deleted_test_or_a_helper_outside_the_packages_falls_back_to_nothing() {
    for diff in ["test.diff", "suffixed.diff", "django.diff", "outside.diff"] {
        let plan = plan_diff(diff);
        assert_eq!(plan["fallback_triggered"], false, "{diff}");
        assert_eq!(plan["selected_tests"], json!([]), "{diff}");
    }
}

/// `cases.py` holds tests and still exists. Leaving it out is what `exclude` asks for.
#[test]
fn an_excluded_test_with_another_name_is_not_taken_for_a_deleted_helper() {
    let root = fixture("python-test-helpers/deleted");
    let scoped = ["--environment", "scoped"];
    let plan = plan(&root, "scoped.yml", "shop/tests/cases.py", &scoped);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["selected_tests"], json!([]));
}
