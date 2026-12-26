//! Plans for a changed `conftest.py`, and for a file it imports.

use super::{fixture, plan, selected_files};
use std::path::{Path, PathBuf};

fn layout(name: &str) -> PathBuf {
    fixture("python-fixture-users").join(name)
}

fn assert_traced(root: &Path, changed: &str, expected: &[&str]) {
    let plan = plan("python", root, changed);
    assert_eq!(selected_files(&plan), expected, "{changed}");
    assert_eq!(plan["fallback_triggered"], false, "{changed}");
    assert_eq!(plan["warnings"], serde_json::json!([]), "{changed}");
}

fn assert_falls_back(root: &Path, changed: &str, expected: &[&str]) {
    let plan = plan("python", root, changed);
    assert_eq!(plan["fallback_triggered"], true, "{changed}");
    assert_eq!(selected_files(&plan), expected, "{changed}");
}

#[test]
fn a_file_behind_a_conftest_selects_every_kind_of_user() {
    let root = layout("shop");
    let users = [
        "tests/test_mode.py",
        "tests/test_orders.py",
        "tests/test_uses.py",
    ];
    assert_traced(&root, "src/shop/db.py", &users);
    assert_traced(&root, "tests/conftest.py", &users);
    assert_traced(&root, "src/shop/prices.py", &["unit/test_prices.py"]);
}

#[test]
fn a_root_conftest_selects_every_kind_of_user_in_its_package() {
    assert_traced(
        &layout("root"),
        "conftest.py",
        &[
            "tests/test_mode.py",
            "tests/test_user.py",
            "tests/test_uses.py",
        ],
    );
}

#[test]
fn every_place_of_a_usefixtures_mark_is_followed() {
    assert_traced(
        &layout("forms"),
        "marks/conftest.py",
        &[
            "marks/test_class.py",
            "marks/test_class_mark.py",
            "marks/test_function.py",
            "marks/test_method.py",
            "marks/test_module_mark.py",
            "marks/test_module_marks.py",
            "marks/test_unittest.py",
        ],
    );
}

#[test]
fn automatic_fixtures_apply_below_their_definition() {
    let root = layout("forms");
    let nested = "automatic/nested/test_nested.py";
    assert_traced(
        &root,
        "automatic/conftest.py",
        &[nested, "automatic/test_plain.py"],
    );
    // Only the automatic fixture asks for `zone`, which this file overrides.
    assert_traced(&root, "automatic/nested/conftest.py", &[nested]);
    assert_traced(
        &root,
        "local/conftest.py",
        &["local/test_class.py", "local/test_module.py"],
    );
}

#[test]
fn a_conftest_with_unknown_users_falls_back_to_its_package() {
    let root = layout("unknown");
    for package in [
        "alias",
        "base",
        "branched",
        "broken",
        "calls",
        "conditional",
        "decorated",
        "django",
        "effects",
        "factory",
        "hookplugin",
        "hooks",
        "imported",
        "importedauto",
        "importedhook",
        "importedname",
        "lookup",
        "marker",
        "maybe",
        "namesake",
        "naming",
        "params",
        "plugins",
        "reexported",
        "reexportedplugin",
        "renamedimport",
        "star",
    ] {
        let tests = ["test_other.py", "test_param.py"].map(|name| format!("{package}/{name}"));
        let changed = format!("{package}/conftest.py");
        assert_falls_back(&root, &changed, &[&tests[0], &tests[1]]);
    }
    // The names above are not used here, and `broken` lies in another folder.
    let clean = plan("python", &root, "clean/conftest.py");
    assert_eq!(selected_files(&clean), ["clean/test_param.py"]);
    assert_eq!(clean["fallback_triggered"], false);
    // An ordinary decorator from a library does not make a helper a provider.
    let strategies = plan("python", &root, "clean/tests/strategies.py");
    assert_eq!(selected_files(&strategies), ["clean/tests/test_orders.py"]);
    assert_eq!(strategies["fallback_triggered"], false);
}

/// Only the unused `celery_config` asks for `broker_url`, and a plugin can use
/// both. The reason names the file whose users are not known.
#[test]
fn a_fixture_that_no_test_asks_for_may_serve_a_plugin() {
    let root = layout("unknown");
    let tests = ["chain/test_param.py", "chain/worker/test_other.py"];
    assert_falls_back(&root, "chain/worker/conftest.py", &tests);
    assert_falls_back(&root, "chain/conftest.py", &tests);
    let plan = plan("python", &root, "django/conftest.py");
    assert_eq!(
        plan["fallback_reason"],
        "python source impact for `django/conftest.py` could not be determined because not every \
         test that uses `django/conftest.py` is known; falling back to discovered python tests"
    );
}

#[test]
fn a_file_behind_a_conftest_of_another_package_runs_both_packages() {
    let root = layout("packages");
    let changed = "libs/core/acme_core/money.py";
    assert_falls_back(
        &root,
        changed,
        &[
            "libs/core/tests/test_money.py",
            "services/api/tests/test_orders.py",
        ],
    );
    let reason = plan("python", &root, changed)["fallback_reason"].to_string();
    assert!(
        reason.contains("`services/api/tests/conftest.py`"),
        "{reason}"
    );
}

/// The changed file reaches one test directly. That does not prove the tests
/// behind the `conftest.py` or the plugin that also imports it.
#[test]
fn a_file_behind_unknown_users_falls_back_although_a_test_is_traced() {
    let root = layout("unknown");
    for (changed, package) in [
        ("branched/shared.py", "branched"),
        ("calls/app.py", "calls"),
        ("factory/shared.py", "factory"),
        ("hookplugin/clock.py", "hookplugin"),
        ("hookplugin/timing.py", "hookplugin"),
        ("plugins/ledger.py", "plugins"),
        ("imported/shared.py", "imported"),
        ("importedhook/hooks.py", "importedhook"),
        ("reexported/resets.py", "reexported"),
        ("reexportedplugin/resets.py", "reexportedplugin"),
    ] {
        let tests = ["test_other.py", "test_param.py"].map(|name| format!("{package}/{name}"));
        assert_falls_back(&root, changed, &[&tests[0], &tests[1]]);
    }
}

#[test]
fn a_use_of_any_fixture_leaves_no_conftest_traced() {
    for name in ["any-config", "any-factory", "any-lookup", "any-mark", "any-toml"] {
        assert_falls_back(
            &layout(name),
            "conftest.py",
            &["test_other.py", "test_param.py"],
        );
    }
    assert_falls_back(
        &layout("renamed"),
        "tests/conftest.py",
        &["tests/test_other.py", "tests/test_param.py"],
    );
}

/// `shop/testing.py` computes a fixture name. That says nothing about the root
/// `conftest.py`, but a change of the file itself can reach any test.
#[test]
fn a_computed_name_outside_the_test_paths_concerns_only_its_file() {
    let root = layout("computed");
    let ticket = "tests/test_ticket.py";
    assert_traced(&root, "conftest.py", &[ticket]);
    assert_traced(&root, "shop/prices.py", &[ticket]);
    let tests = ["tests/test_empty.py", "tests/test_other.py", ticket];
    assert_falls_back(&root, "shop/testing.py", &tests);
}

#[test]
fn an_untested_plugin_triggers_full_suite_fallback_when_allowed() {
    let root = layout("untested-plugin");
    let run_with = |flag: &str| -> serde_json::Value {
        let output = crate::common::run(&[
            "tests",
            "plan",
            "python",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "app/db.py",
            "--global-config-fallback",
            flag,
            "--format",
            "json",
        ]);
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str(&crate::common::stdout(&output)).unwrap()
    };

    let full = run_with("true");
    assert_eq!(full["fallback_triggered"], true, "{full}");
    assert_eq!(
        selected_files(&full),
        ["app/test_app.py", "billing/test_billing.py"],
        "{full}"
    );
    let reason = full["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("shared/"), "{reason}");

    let scoped = run_with("false");
    assert_eq!(selected_files(&scoped), ["app/test_app.py"], "{scoped}");
}
