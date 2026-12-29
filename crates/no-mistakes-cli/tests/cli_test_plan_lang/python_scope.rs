//! Python helpers outside the requested scope, and as the target of a command.

use super::{layout, plan, selected, DEFAULT};
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

#[test]
fn python_run_test_only_skips_proven_helpers() {
    let root = fixture("python-run-test");
    let commands = |file: &str| {
        run(&["tests", "targets", "python", file, "--root", root.to_str().unwrap(), "--format", "commands"])
    };
    for file in [
        "tests/defined.py",
        "tests/imported.py",
    ] {
        let result = commands(file);
        assert_eq!(result.status.code(), Some(2), "{file}");
        assert_eq!(stdout(&result), "", "{file}");
        assert!(String::from_utf8_lossy(&result.stderr).contains("holds no tests"), "{file}");
    }
    for file in [
        "tests/assigned.py",
        "tests/annotated.py",
        "tests/unpacked.py",
        "tests/plain.py",
        "tests/restored.py",
        "tests/attribute.py",
        "tests/attached_import.py",
        "tests/setter.py",
        "tests/generated.py",
        "tests/imported_mixin.py",
        "tests/reexport.py",
        "tests/star.py",
        "tests/dynamic.py",
        "tests/default_value.py",
        "tests/unknown.py",
        "tests/direct.py",
        "tests/inherited.py",
        "tests/cases.py",
        "tests/decorated.py",
        "tests/meta.py",
    ] {
        let result = commands(file);
        assert!(result.status.success(), "{file}");
        assert_eq!(stdout(&result), format!("pytest {file}\n"));
    }
}

/// `include` and `exclude` choose the tests to run. A changed helper that they
/// leave out can still serve one of those tests.
#[test]
fn a_changed_python_helper_outside_the_scope_falls_back() {
    let hooks = fixture("python-test-helpers/mixed");
    let changed = "tests/conftest.py";
    let scoped = ["--environment", "scoped"];
    let glob = ["--include-glob", "tests/test_*.py"];
    for (config, scope) in [("excluded.yml", scoped), (DEFAULT, glob)] {
        let plan = plan(&hooks, config, changed, &scope);
        assert_eq!(plan["fallback_triggered"], true, "{plan}");
        assert_eq!(selected(&plan), ["tests/test_mode.py", "tests/test_orders.py"]);
    }

    // No test uses this helper, and only the tests in scope run for it.
    let helpers = fixture("python-test-helpers");
    let glob = ["--include-glob", "shop/tests/test_*.py"];
    let untraced = plan(&helpers, DEFAULT, "shop/tests/seeds.py", &glob);
    assert_eq!(untraced["fallback_triggered"], true, "{untraced}");
    assert_eq!(selected(&untraced), ["shop/tests/test_shop.py"]);
}

/// The configuration does not list `.`, so the modules lie in no listed folder.
#[test]
fn an_import_from_a_folder_outside_every_package_is_reported() {
    let root = layout("siblings");
    let changed = "libs/core/core/clock.py";
    let report = plan(&root, DEFAULT, changed, &[]);
    assert_eq!(selected(&report), ["services/api/tests/test_price.py"]);
    let warnings = report["warnings"].as_array().unwrap().iter();
    let found: Vec<_> = warnings
        .map(|warning| {
            assert_eq!(warning["type"], "python-import-unresolved");
            let message = warning["message"].as_str().unwrap();
            (warning["file"].as_str().unwrap(), message.split(" to `tests").next().unwrap())
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                "services/api/tests/test_invoice.py",
                "`billing` is in `services/billing`, which is not a configured import root, so no \
                 edge was added. Add `services/billing`"
            ),
            (
                "services/api/tests/test_price.py",
                "`shared` is at the repository root and in no configured package, so no edge was \
                 added. Add `shared`"
            ),
        ]
    );
    // The advice works, and leaves nothing to report.
    for (changed, test) in [
        ("services/billing/billing/ledger.py", "services/api/tests/test_invoice.py"),
        ("shared/money.py", "services/api/tests/test_price.py"),
    ] {
        let listed = plan(&root, "listed.yml", changed, &[]);
        assert_eq!(selected(&listed), [test], "{changed}");
        assert_eq!(listed["fallback_triggered"], false, "{changed}");
        assert_eq!(listed["warnings"], json!([]), "{changed}");
    }
}

/// `routers/users.py` has a relative import, which does not make `backend` the
/// name of a package.
#[test]
fn a_relative_import_keeps_the_top_level_modules_of_its_folder() {
    let root = layout("relative");
    for (changed, test) in [
        ("backend/config.py", "backend/tests/test_config.py"),
        ("backend/routers/deps.py", "backend/tests/test_users.py"),
    ] {
        let plan = plan(&root, DEFAULT, changed, &[]);
        assert_eq!(selected(&plan), [test], "{changed}");
        assert_eq!(plan["fallback_triggered"], false, "{changed}");
        assert_eq!(plan["warnings"], json!([]), "{changed}");
    }
}

/// `from config import settings` in one test, `from backend.config import settings`
/// in another. The bare name can also be a library, so it is said, not guessed.
#[test]
fn a_bare_import_beside_a_qualified_one_is_reported() {
    let report = plan(&layout("spellings"), DEFAULT, "backend/config.py", &[]);
    assert_eq!(selected(&report), ["backend/tests/test_prices.py"]);
    assert_eq!(
        report["warnings"],
        json!([{
            "type": "python-import-unresolved",
            "file": "backend/tests/test_config.py",
            "message": "`config` can be `backend/config.py` or a library, because other files \
                        import that folder as `backend`. So no edge was added. Write \
                        `backend.config` if you mean the file.",
        }])
    );
}

/// `addopts = --doctest-modules` in `shop/pytest.ini` also covers `conftest.py`.
#[test]
fn a_helper_with_doctests_is_a_test_where_pytest_runs_them() {
    let root = fixture("python-test-helpers/doctest");
    let user = "shop/tests/test_total.py";
    for (changed, expected) in [
        ("shop/tests/money.py", &["shop/tests/money.py", user][..]),
        ("shop/tests/conftest.py", &["shop/tests/conftest.py", user]),
        ("shop/tests/rows.py", &[user]),
        ("billing/tests/amounts.py", &["billing/tests/test_invoice.py"]),
    ] {
        let plan = plan(&root, DEFAULT, changed, &[]);
        assert_eq!(selected(&plan), expected, "{changed}");
        assert_eq!(plan["fallback_triggered"], false, "{changed}");
    }
    let args = ["tests", "targets", "python", "shop/tests/money.py", "--format", "commands"];
    let output = run(&[&args[..], &["--root", root.to_str().unwrap()]].concat());
    assert_eq!(stdout(&output), "pytest shop/tests/money.py\n");
}

#[test]
fn python_targets_have_no_command_for_a_file_without_tests() {
    let root = fixture("python-test-helpers");
    let targets = |file: &str, format: &str| {
        let root = root.to_str().unwrap();
        run(&["tests", "targets", "python", file, "--root", root, "--format", format])
    };
    for helper in ["tests/conftest.py", "tests/factories.py", "tests/fixtures.py"] {
        let report: Value = serde_json::from_str(&stdout(&targets(helper, "json"))).unwrap();
        assert_eq!(report["tests"], json!([]), "{helper}");
        let message = report["warnings"][0]["message"].as_str().unwrap();
        let expected = format!(
            "`{helper}` holds no tests. Run the tests that `tests plan python --changed-file \
             {helper}` selects"
        );
        assert_eq!(message, expected);
        let commands = targets(helper, "commands");
        assert!(!commands.status.success(), "{helper}");
        assert_eq!(stdout(&commands), "", "{helper}");
        assert!(String::from_utf8_lossy(&commands.stderr).contains(&expected));
    }
    // `cases.py` holds tests under another name; `decorated.py` uses an ordinary decorator.
    for test in ["tests/cases.py", "tests/forms/decorated.py", "tests/test_cart.py"] {
        assert_eq!(stdout(&targets(test, "commands")), format!("pytest {test}\n"));
    }
}

#[test]
fn python_case_helpers_and_inherited_methods() {
    let root = fixture("python-9975");
    super::assert_traced(&root, DEFAULT, "shop/pricing.py", &["tests/test_a.py"]);
    super::assert_traced(&root, DEFAULT, "tests/shared.py", &[
        "tests/child_assign.py", "tests/children.py", "tests/mixed.py", "tests/shared.py", "tests/test_imported.py",
    ]);
    for file in ["tests/child_context.py", "tests/child_loop.py", "tests/child_branch.py", "tests/child_assign.py", "tests/child_package.py", "tests/child_rebound.py", "tests/child_mutated.py", "tests/child_hooks.py", "tests/child_overlap.py", "tests/child_external.py", "tests/assigned.py", "tests/annotated.py", "tests/test_generated.py", "tests/test_imported.py", "tests/test_populated.py"] {
        let commands = super::query(&root, DEFAULT, &[
            "tests", "targets", "python", file, "--format", "commands",
        ]);
        assert_eq!(commands, format!("pytest {file}\n"));
    }
    for file in ["tests/base.py", "tests/test_setup.py", "tests/test_setup_chain.py", "tests/fakes.py", "tests/empty.py", "tests/empty_absolute.py", "tests/regular.py", "tests/qualified.py"] {
        let report: Value = serde_json::from_str(&super::query(&root, DEFAULT, &[
            "tests", "targets", "python", file, "--format", "json",
        ])).unwrap();
        assert_eq!(report["tests"], json!([]));
        assert_eq!(report["warnings"][0]["type"], "unmatched-test");
    }
}

#[test]
fn python_inheritance_skips_only_proven_empty_chains() {
    let root = fixture("python-inheritance");
    let commands = super::query(&root, DEFAULT, &[
        "tests", "plan", "python", "--full-suite-threshold=off",
        "--changed-file", "tests/test_local_empty.py",
        "--changed-file", "tests/child_outer.py",
        "--format", "commands",
    ]);
    assert_eq!(commands, concat!(
        "pytest tests/child_outer.py\n",
        "pytest tests/test_local_generated.py\n",
        "pytest tests/test_local_method.py\n",
        "pytest tests/test_local_mutated.py\n",
        "pytest tests/test_local_rebound.py\n",
        "pytest tests/test_local_run.py\n",
    ));
}

#[test]
fn python_inheritance_preserves_unnamed_setup_helpers() {
    let root = fixture("python-setup-chains");
    let report: Value = serde_json::from_str(&super::query(&root, DEFAULT, &[
        "tests", "targets", "python",
        "tests/base.py", "tests/setup.py", "tests/classmethod_setup.py", "tests/utilities.py",
        "tests/named_child.py", "--format", "json",
    ])).unwrap();
    assert_eq!(report["tests"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["tests"][0]["testFile"], "tests/named_child.py");
}

#[test]
fn python_inheritance_traces_changes_through_outer_package_aliases() {
    let root = fixture("python-outer-alias");
    super::assert_traced(
        &root,
        DEFAULT,
        "pkg/alternate/inner.py",
        &["tests/child_from.py", "tests/child_import.py"],
    );
    super::assert_traced(
        &root,
        DEFAULT,
        "deeper/alternate/inner/deep.py",
        &["tests/child_deep.py"],
    );
}

#[test]
fn python_inheritance_excludes_empty_children_even_during_fallback() {
    let root = fixture("python-outer-alias");
    for changed in ["ordinary/sub/inner.py", "unrelated/sub/inner.py"] {
        let report = plan(&root, DEFAULT, changed, &[]);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(report["warnings"], json!([]), "{changed}: {report}");
        assert_eq!(
            selected(&report),
            ["tests/child_deep.py", "tests/child_from.py", "tests/child_import.py"],
            "{changed}"
        );
    }
}

#[test]
fn python_inheritance_checks_the_package_named_by_relative_imports() {
    let root = fixture("python-relative-alias");
    super::assert_traced(
        &root,
        DEFAULT,
        "tests/outer/alternate/inner.py",
        &[
            "tests/outer/alternate/inner.py",
            "tests/outer/child.py",
            "tests/outer/nested/child.py",
        ],
    );

    // Re-exporting the same submodule leaves its empty base provably empty.
    let report = plan(&root, DEFAULT, "tests/clean/sub/inner.py", &[]);
    assert_eq!(report["warnings"], json!([]), "{report}");
    assert!(!selected(&report).contains(&"tests/clean/child.py"), "{report}");
}

#[test]
fn python_inheritance_checks_bindings_evaluated_at_definition_time() {
    let root = fixture("python-definition-alias");
    for package in ["body", "defaults"] {
        let changed = format!("tests/{package}/alternate/inner.py");
        let child = format!("tests/{package}/child.py");
        super::assert_traced(&root, DEFAULT, &child, &[&child]);
        let report = plan(&root, DEFAULT, &changed, &[]);
        assert!(selected(&report).contains(&child.as_str()), "{report}");
    }

    // Neither a class-local assignment nor a deferred function writes to the package.
    let report = plan(&root, DEFAULT, "tests/clean/sub/inner.py", &[]);
    assert!(!selected(&report).contains(&"tests/clean/child.py"), "{report}");
}
