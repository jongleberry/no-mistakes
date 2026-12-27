//! Python and PHP plans for helper files, and Python import roots.

use crate::common::{fixture, run, stdout};
use serde_json::Value;
use std::path::Path;

#[path = "python_scope.rs"]
mod scope;
#[path = "python_templates.rs"]
mod templates;

/// Graph queries take no `--config`, so another package list is tried on a copy
/// of the saved layout that has it as its own configuration.
fn query(root: &Path, config: &str, args: &[&str]) -> String {
    let copy = crate::saved_fixture::materialize_path(root);
    if config != DEFAULT {
        std::fs::copy(root.join(config), copy.path().join(DEFAULT)).unwrap();
    }
    let mut full = args.to_vec();
    full.extend(["--root", copy.path().to_str().unwrap()]);
    let output = run(&full);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout(&output)
}

pub(super) fn plan(root: &Path, config: &str, changed: &str, extra: &[&str]) -> Value {
    let mut args = vec!["tests", "plan", "python", "--format", "json"];
    args.extend(["--changed-file", changed]);
    args.extend(extra);
    serde_json::from_str(&query(root, config, &args)).unwrap()
}

pub(super) fn selected(plan: &Value) -> Vec<&str> {
    let tests = plan["selected_tests"].as_array().unwrap();
    tests
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

/// The plan must be traced: a fallback could select the same files by luck.
fn assert_traced(root: &Path, config: &str, changed: &str, expected: &[&str]) {
    let plan = plan(root, config, changed, &[]);
    assert_eq!(selected(&plan), expected, "{config} {changed}");
    assert_eq!(plan["fallback_triggered"], false, "{config} {changed}");
}

fn paths(root: &Path, config: &str, command: &str, file: &str) -> Vec<String> {
    let output = query(root, config, &[command, file, "--format", "paths"]);
    let mut files: Vec<String> = output.lines().map(str::to_owned).collect();
    files.sort();
    files
}

pub(super) const DEFAULT: &str = ".no-mistakes.yml";
/// A module of the `unlisted` layout that its test imports.
const UNLISTED: &str = "services/api/app/db.py";

pub(super) fn layout(name: &str) -> std::path::PathBuf {
    fixture("python-import-roots").join(name)
}

#[test]
fn changed_python_helpers_select_the_tests_that_use_them() {
    let root = fixture("python-test-helpers");
    for (changed, expected) in [
        ("tests/conftest.py", &["tests/test_orders.py"][..]),
        ("tests/api/conftest.py", &["tests/api/test_api.py"]),
        // An automatic fixture.
        ("tests/hooks/conftest.py", &["tests/hooks/test_clock.py"]),
        (
            "tests/factories.py",
            &[
                "tests/api/test_api.py",
                "tests/forms/annotated.py",
                "tests/forms/attached.py",
                "tests/forms/computed.py",
                "tests/forms/unpacked.py",
                "tests/forms/updated.py",
                "tests/generated.py",
                "tests/test_cart.py",
            ],
        ),
        // Files that hold, inherit, re-export or generate tests stay tests.
        (
            "tests/cases.py",
            &["tests/cases.py", "tests/exported.py", "tests/forms/starred.py", "tests/test_listed.py"],
        ),
        ("tests/scenarios.py", &["tests/scenarios.py"]),
        ("tests/data.py", &["tests/test_data.py"]),
        // Nothing is proven about a file that does not parse.
        ("legacy/tests/broken.py", &["legacy/tests/broken.py"]),
    ] {
        assert_traced(&root, DEFAULT, changed, expected);
    }
}

#[test]
fn django_mounted_routes_and_gaps() {
    let root = fixture("issue-9903");
    for (client, mounted) in [("client/mounted.ts", true), ("client/unmounted.ts", false)] {
        let files = paths(&root, DEFAULT, "dependencies", client);
        assert_eq!(files.iter().any(|p| p == "app/shop/inner_urls.py"), mounted, "{files:?}");
    }
    let filtered = query(&root, DEFAULT, &["server", "routes", "--filter", "app/shop/inner_urls.py", "--format", "json"]);
    let child: Vec<Value> = serde_json::from_str(&filtered).unwrap();
    assert_eq!(child.len(), 1, "{filtered}");
    assert_eq!(child[0]["route"], "/inner/detail");
    let edges = query(&root, DEFAULT, &["server", "edges", "--format", "json"]);
    let links: Vec<Value> = serde_json::from_str(&edges).unwrap();
    assert!(links.iter().any(|link| link["from"] == "client/order.ts" && link["to"] == "/orders/*" && link["kind"] == "client-call"), "{edges}");
    let output = run(&["server", "routes", "--root", root.to_str().unwrap(), "--format", "json"]);
    assert!(output.status.success());
    let routes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    let mut paths = routes.iter().map(|row| {
        (row["route"].as_str().unwrap(), row["line"].as_u64().unwrap())
    }).collect::<Vec<_>>();
    paths.sort_unstable();
    assert_eq!(paths, [
        ("/inner/detail", 1), ("/legacy", 3), ("/orders", 2),
        ("/orders/*", 2), ("/signup", 2),
    ]);
    let warnings = String::from_utf8_lossy(&output.stderr);
    for line in 2..=4 {
        assert!(warnings.contains(&format!("dynamic_urls.py:{line}: Unresolved")), "{warnings}");
    }
}

#[test]
fn django_reports_unresolved_mounts_and_patterns() {
    let root = fixture("issue-9903").join("extra");
    let output = run(&["server", "routes", "--root", root.to_str().unwrap(), "--format", "json"]);
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{warnings}");
    assert!(warnings.contains("cyclic Django include"), "{warnings}");
    for line in [6, 7, 10] {
        assert!(warnings.contains(&format!("app/urls.py:{line}: Unresolved")), "{warnings}");
    }
    let dependencies = paths(&root, DEFAULT, "dependencies", "app/urls.py");
    for file in ["app/child.py", "app/views.py"] {
        assert!(dependencies.iter().any(|path| path == file), "{dependencies:?}");
    }
    assert!(warnings.contains("Unresolved Django URL pattern"), "{warnings}");
    let routes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert!(warnings.contains("Unresolved Django include: app.extra_urls"), "{warnings}");
    let http = paths(&root, DEFAULT, "dependencies", "detail.ts");
    assert!(http.iter().any(|p| p == "app/nested.py"), "{http:?}");
    for location in ["indexed.py:2", "cycle_a.py:1", "cycle_b.py:2", "imported.py:1", "aliases.py:10",
        "wrapped.py:3", "wrapped.py:5", "wrapped.py:8", "wrapped.py:9", "wrapped.py:12", "wrapped.py:15"] {
        assert!(warnings.contains(location), "{warnings}");
    }
    let deps = run(&["dependencies", "detail.ts", "--root", root.to_str().unwrap(), "--format", "json"]);
    assert!(String::from_utf8_lossy(&deps.stderr).contains("django-route-unresolved"), "{deps:?}");
    let report = plan(&root, DEFAULT, "app/wrapped.py", &[]);
    assert!(report.to_string().contains("django-route-unresolved"), "{report}");
    assert!(selected(&report).contains(&"app/test_routes.py"), "{report}");
    assert_eq!(routes.len(), 25, "{routes:?}");
    for path in ["/a/hello", "/b/hello", "/extra", "/health", "/ready", "/decorator", "/named", "/v1/nested",
        "/worker", "/added", "/extended", "/more", "/items", "/items/*", "/remote", "/remote/*",
        "/initial", "/after", "/through", "/plain", "/local", "/namespaced/hello", "/independent", "/published/health", "/slice"] {
        assert!(routes.iter().any(|row| row["route"] == path), "{routes:?}");
    }
}

/// A statement that can define, inherit or bind a test keeps the file a test.
#[test]
fn python_files_that_may_hold_tests_are_still_planned() {
    let root = fixture("python-test-helpers");
    for form in [
        "annotated", "attached", "borrowed", "branch", "computed", "decorated", "mixin", "starred",
        "unpacked", "updated",
    ] {
        let file = format!("tests/forms/{form}.py");
        assert_traced(&root, DEFAULT, &file, &[&file]);
    }
    // `python_functions = ["check_*"]`: no default name proves anything.
    // `toml` has the same options in a `pytest.toml`.
    for name in ["custom", "toml"] {
        let root = fixture(&format!("python-test-helpers/{name}"));
        assert_traced(&root, DEFAULT, "shop.py", &["tests/totals.py"]);
    }
}

#[test]
fn untraced_python_helpers_fall_back_to_the_package_tests() {
    let root = fixture("python-test-helpers");
    for changed in ["shop/tests/seeds.py", "tests/__init__.py"] {
        let plan = plan(&root, DEFAULT, changed, &[]);
        assert_eq!(plan["fallback_triggered"], true, "{changed}");
        let files = selected(&plan);
        assert!(files.contains(&"tests/forms/decorated.py"), "{files:?}");
        assert!(files.contains(&"tests/hooks/test_clock.py"), "{files:?}");
        assert!(files.contains(&"shop/tests/test_shop.py"), "{files:?}");
        for support in ["conftest.py", "factories.py", "fixtures.py", "seeds.py", "__init__.py"] {
            assert!(!files.iter().any(|file| file.ends_with(support)));
        }
    }
}

#[test]
fn python_helper_plans_keep_the_requested_scope() {
    let root = fixture("python-test-helpers");
    let changed = "tests/factories.py";
    let excluded = plan(&root, "scoped.yml", changed, &["--environment", "scoped"]);
    assert_eq!(
        selected(&excluded),
        [
            "tests/forms/annotated.py",
            "tests/forms/attached.py",
            "tests/forms/computed.py",
            "tests/forms/unpacked.py",
            "tests/forms/updated.py",
            "tests/generated.py",
            "tests/test_cart.py"
        ]
    );
    let included = plan(&root, DEFAULT, changed, &["--include-glob", "tests/api/**"]);
    assert_eq!(selected(&included), ["tests/api/test_api.py"]);
}

#[test]
fn changed_php_helper_selects_the_test_that_uses_it() {
    let root = fixture("php-test-helpers");
    let changed = "tests/Support/CartFactory.php";
    let args = ["tests", "plan", "php", "--format", "paths"];
    let output = query(&root, DEFAULT, &[&args[..], &["--changed-file", changed]].concat());
    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        [changed, "tests/Unit/CartTest.php"]
    );
}

#[test]
fn src_layout_imports_resolve_for_every_package_list() {
    let root = layout("src-layout");
    let pricing = "src/shop/pricing.py";
    for config in [DEFAULT, "listed.yml", "package.yml"] {
        assert_traced(
            &root,
            config,
            pricing,
            &[
                "src/shop/tests/test_rounding.py",
                "tests/test_cart.py",
                "tests/test_pricing.py",
            ],
        );
        assert_traced(&root, config, "src/shop/cart.py", &["tests/test_cart.py"]);
        // `import redis` in cart.py is the library, not src/shop/redis.py.
        assert_traced(&root, config, "src/shop/redis.py", &["tests/test_redis.py"]);
        assert_eq!(
            paths(&root, config, "dependents", pricing),
            [
                "src/shop/cart.py",
                "src/shop/tests/test_rounding.py",
                "tests/test_cart.py",
                "tests/test_pricing.py"
            ]
        );
        assert_eq!(
            paths(&root, config, "dependencies", "tests/test_cart.py"),
            ["src/shop/cart.py", pricing]
        );
    }
}

#[test]
fn namespace_and_flat_packages_resolve() {
    let root = layout("namespace");
    for config in [DEFAULT, "package.yml"] {
        let expected = ["tests/test_cart.py"];
        assert_traced(&root, config, "src/shop/pricing.py", &expected);
        assert!(paths(&root, config, "dependents", "src/shop/redis.py").is_empty());
    }
    let root = layout("flat");
    let expected = ["shop/tests/test_inner.py", "tests/test_cart.py"];
    assert_traced(&root, DEFAULT, "shop/pricing.py", &expected);
    assert_traced(&root, DEFAULT, "shop/cart.py", &["tests/test_cart.py"]);
    assert_eq!(
        paths(&root, DEFAULT, "dependencies", "tests/test_cart.py"),
        ["shop/cart.py", "shop/pricing.py"]
    );
}

#[test]
fn services_resolve_their_own_modules_and_shared_libraries() {
    let root = layout("monorepo");
    let money = "libs/core/acme_core/money.py";
    let api_test = "services/api/tests/test_views.py";
    assert_traced(
        &root,
        DEFAULT,
        money,
        &["libs/core/tests/test_money.py", api_test],
    );
    assert_traced(&root, DEFAULT, "services/api/settings.py", &[api_test]);
    // Both services own an `app` package. Each one's import stays inside it.
    let worker_test = "services/worker/tests/test_worker.py";
    assert_traced(&root, DEFAULT, "services/api/app/views.py", &[api_test]);
    assert_traced(&root, DEFAULT, "services/worker/app/views.py", &[worker_test]);
    // The API's `db` is defined in its own `app/__init__.py`.
    assert!(paths(&root, DEFAULT, "dependents", "services/worker/app/db.py").is_empty());
    // `celery` in the API is the library, not the worker's celery.py.
    assert!(paths(&root, DEFAULT, "dependents", "services/worker/celery.py").is_empty());
    assert_eq!(
        paths(&root, DEFAULT, "dependencies", api_test),
        [money, "services/api/app/views.py", "services/api/settings.py"]
    );
}

#[test]
fn a_shared_namespace_resolves_across_packages() {
    assert_traced(
        &layout("shared-namespace"),
        DEFAULT,
        "libs/core/acme/core/money.py",
        &["services/api/tests/test_views.py"],
    );
}

#[test]
fn unproven_python_imports_are_reported_instead_of_guessed() {
    let root = layout("monorepo");
    let ambiguous = plan(&root, DEFAULT, "libs/core/acme_core/money.py", &[]);
    let warnings = ambiguous["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{ambiguous}");
    assert_eq!(warnings[0]["type"], "python-import-unresolved");
    assert_eq!(warnings[0]["file"], "libs/core/tests/test_contract.py");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.contains("`services/api/app/views.py` and `services/worker/app/views.py`"));

    let root = layout("unlisted");
    let changed = "services/api/app/db.py";
    let unlisted = plan(&root, DEFAULT, changed, &[]);
    let warning = &unlisted["warnings"][0];
    assert_eq!(warning["type"], "python-import-unresolved");
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("Add `services/api` to `tests.python.packages`"));
    assert_eq!(unlisted["fallback_triggered"], true);

    // Another listed service with the same module is not the target.
    let partial = layout("partial");
    assert_eq!(
        paths(&partial, DEFAULT, "dependents", "services/worker/app/db.py"),
        ["services/worker/tests/test_worker_db.py"]
    );

    // The advice works.
    let test = "services/api/tests/test_db.py";
    assert_traced(&root, "listed.yml", changed, &[test]);
    let listed = plan(&root, "listed.yml", changed, &[]);
    assert_eq!(listed["warnings"], serde_json::json!([]));
}

/// The report of one command names the import exactly once: in its `warnings`,
/// or on stderr when it has no such field.
fn assert_unresolved(root: &Path, args: &[&str], in_warnings: bool) {
    let output = run(&[args, &["--root", root.to_str().unwrap()]].concat());
    let count = |text: &str| text.matches("python-import-unresolved").count();
    let (report, printed) = (stdout(&output), String::from_utf8_lossy(&output.stderr));
    let expected = if in_warnings { (1, 0) } else { (0, 1) };
    assert_eq!((count(&report), count(&printed)), expected, "{args:?}: {report}{printed}");
}

#[test]
fn a_plan_without_a_framework_reports_unresolved_python_imports() {
    let args = ["tests", "plan", "--changed-file", UNLISTED, "--format", "json"];
    assert_unresolved(&layout("unlisted"), &args, true);
}

#[test]
fn a_direct_test_owner_plan_reports_unresolved_python_imports() {
    let args = ["tests", "plan", "python", "--direct-test-owner", "--format", "json"];
    let args = [&args[..], &["--changed-file", UNLISTED]].concat();
    assert_unresolved(&layout("unlisted"), &args, true);
}

#[test]
fn plans_of_other_frameworks_report_unresolved_python_imports() {
    for framework in ["go", "php", "vitest"] {
        let args = ["tests", "plan", framework, "--changed-file", UNLISTED, "--format", "json"];
        assert_unresolved(&layout("unlisted"), &args, true);
    }
}

#[test]
fn tests_why_prints_unresolved_python_imports() {
    let test = "services/api/tests/test_db.py";
    let args = ["tests", "why", test, "--changed", UNLISTED];
    assert_unresolved(&layout("unlisted"), &args, false);
    assert_unresolved(&layout("unlisted"), &["dependents", UNLISTED], false);
}

#[test]
fn impacted_checks_reports_unresolved_python_imports_once() {
    let root = layout("unlisted");
    let args = ["impacted-checks", UNLISTED, "--format", "json"];
    assert_unresolved(&root, &args, true);
    // `entrypoints` alone builds the graph, without a plan.
    let entrypoints = ["--generic-only", "--config", "entrypoints.yml"];
    assert_unresolved(&root, &[&args[..], &entrypoints].concat(), true);
}

/// A format without a place for warnings prints them on stderr.
#[test]
fn every_report_format_shows_unresolved_python_imports() {
    let root = layout("outside");
    let root = root.to_str().unwrap();
    let changed = "backend/app/db.py";
    let plan = ["tests", "plan", "--changed-file", changed, "--root", root, "--format"];
    let checks = ["impacted-checks", changed, "--root", root, "--format"];
    let reports = [
        (&plan[..], &["json", "markdown", "md", "explain"][..], &["paths", "commands"][..]),
        (&checks[..], &["json", "yml", "md", "human"][..], &["paths"][..]),
    ];
    for (args, in_report, on_stderr) in reports {
        for format in in_report.iter().chain(on_stderr) {
            let output = run(&[args, &[*format]].concat());
            assert!(output.status.success(), "{args:?} {format}: {output:?}");
            let shows = |text: &str| {
                ["`app` is in `backend`", "`ledger` is in `services/billing`"]
                    .map(|gap| text.matches(gap).count())
            };
            let (report, printed) = (stdout(&output), String::from_utf8_lossy(&output.stderr));
            let expected = if on_stderr.contains(format) { ([0, 0], [1, 1]) } else { ([1, 1], [0, 0]) };
            assert_eq!((shows(&report), shows(&printed)), expected, "{args:?} {format}: {report}{printed}");
        }
    }
}

/// The importers are outside the folders that hold the modules. A library with
/// the name of a repository file stays out of the report.
#[test]
fn an_import_from_outside_an_unlisted_folder_is_reported() {
    let root = layout("outside");
    let changed = "backend/app/db.py";
    let warnings = &plan(&root, DEFAULT, changed, &[])["warnings"];
    let found: Vec<_> = warnings.as_array().unwrap().iter().map(|warning| {
        let message = warning["message"].as_str().unwrap();
        (warning["file"].as_str().unwrap(), message.split(',').next().unwrap())
    }).collect();
    assert_eq!(
        found,
        [
            ("tests/test_app.py", "`app` is in `backend`"),
            ("tests/test_ledger.py", "`ledger` is in `services/billing`"),
        ]
    );
    // The advice works, and leaves nothing to report.
    for (changed, test) in [
        ("backend/app/__init__.py", "tests/test_app.py"),
        (changed, "tests/test_db.py"),
        ("services/billing/src/ledger/entries.py", "tests/test_ledger.py"),
    ] {
        assert_traced(&root, "listed.yml", changed, &[test]);
        let plan = plan(&root, "listed.yml", changed, &[]);
        assert_eq!(plan["warnings"], serde_json::json!([]));
    }
}

/// `tests/conftest.py` has a hook and calls the Go route over HTTP.
#[test]
fn an_unknown_conftest_does_not_widen_a_go_plan() {
    let root = fixture("python-test-helpers/mixed");
    let go = super::plan("go", &root, "orders/orders.go");
    assert_eq!(selected(&go), ["orders/orders_test.go"]);
    assert_eq!(go["fallback_triggered"], false);
    let why = ["dependents", "orders/orders.go", "--format", "paths"];
    let dependents = query(&root, DEFAULT, &why);
    assert!(dependents.lines().any(|file| file == "tests/conftest.py"));
}

/// Vitest runs in full for `tests/**`, except for changed Python tests.
#[test]
fn ignored_changed_python_tests_include_their_helpers() {
    let root = fixture("python-test-helpers/mixed");
    for (changed, vitest) in [
        ("tests/conftest.py", false),
        ("tests/test_orders.py", false),
        ("tests/orders.json", true),
    ] {
        let report = query(&root, DEFAULT, &["impacted-checks", changed, "--format", "json"]);
        assert_eq!(report.contains("web/cart.test.ts"), vitest, "{changed}: {report}");
    }
}
