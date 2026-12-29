use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/tests-plan-lockfile")
        .join(name)
}

fn copy_dir_all(src: &std::path::Path, dst: &std::path::Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let ty = entry.file_type().unwrap();
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()));
        } else {
            std::fs::copy(entry.path(), dst.join(entry.file_name())).unwrap();
        }
    }
}

fn setup_git_repo(root: &std::path::Path) {
    Command::new("git")
        .args(["init", "-b", "main"])
        .current_dir(root)
        .output()
        .unwrap();
    for (k, v) in [("user.email", "test@test.com"), ("user.name", "Test")] {
        Command::new("git")
            .args(["config", k, v])
            .current_dir(root)
            .output()
            .unwrap();
    }
    Command::new("git")
        .args(["add", "-A"])
        .current_dir(root)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "initial"])
        .current_dir(root)
        .output()
        .unwrap();
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

// Framework-plan targeted tracing: a Playwright plan where a lockfile bump to
// `lodash` (which IS imported by src/utils.ts, which IS imported by e2e/utils.spec.ts)
// results in targeted selection of only that spec — not the unrelated.spec.ts.
// Before this change, any parseable lockfile diff unconditionally fell back to the full
// suite for framework plans; now BFS seeds from NodeId::Module("lodash") correctly
// narrows the selection.
#[test]
fn tests_plan_framework_playwright_lockfile_traceable_dep_selects_targeted_specs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    copy_dir_all(
        &fixture_dir("framework-plan-lockfile-traceable/initial"),
        root,
    );
    setup_git_repo(root);

    std::fs::copy(
        fixture_dir("framework-plan-lockfile-traceable/after-pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();

    let output = Command::new(bin())
        .args([
            "tests",
            "plan",
            "playwright",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "pnpm-lock.yaml",
            "--base",
            "HEAD",
            "--json",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        !plan["fallback_triggered"].as_bool().unwrap(),
        "traceable package bump must not fall back: {plan:?}"
    );
    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    assert!(
        selected.iter().any(|f| f.contains("utils.spec")),
        "utils.spec.ts must be selected (lodash → src/utils.ts → e2e/utils.spec.ts): {selected:?}"
    );
    assert!(
        !selected.iter().any(|f| f.contains("unrelated")),
        "unrelated.spec.ts must NOT be selected (no lodash import): {selected:?}"
    );
}

// Framework-plan untraceable fallback: a Playwright plan where the lockfile bumps
// `typescript` (a tooling dep with no import-graph path to any test spec) triggers
// a full-suite fallback only when --global-config-fallback=true is set.
// Without the flag no fallback fires and the plan has zero selected tests (the package
// is simply untraceable but not a hard error).
#[test]
fn tests_plan_framework_playwright_lockfile_untraceable_dep_falls_back_with_flag() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    copy_dir_all(
        &fixture_dir("framework-plan-lockfile-untraceable/initial"),
        root,
    );
    setup_git_repo(root);

    std::fs::copy(
        fixture_dir("framework-plan-lockfile-untraceable/after-pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();

    let output_with_flag = Command::new(bin())
        .args([
            "tests",
            "plan",
            "playwright",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "pnpm-lock.yaml",
            "--base",
            "HEAD",
            "--global-config-fallback=true",
            "--json",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output_with_flag.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output_with_flag.stderr)
    );
    let plan_with_flag: serde_json::Value =
        serde_json::from_str(&stdout(&output_with_flag)).unwrap();
    assert!(
        plan_with_flag["fallback_triggered"].as_bool().unwrap(),
        "untraceable tooling dep + --global-config-fallback must trigger fallback: {plan_with_flag:?}"
    );

    // Without the flag: no fallback, zero selected (untraceable but not forced).
    let output_no_flag = Command::new(bin())
        .args([
            "tests",
            "plan",
            "playwright",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "pnpm-lock.yaml",
            "--base",
            "HEAD",
            "--json",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output_no_flag.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output_no_flag.stderr)
    );
    let plan_no_flag: serde_json::Value = serde_json::from_str(&stdout(&output_no_flag)).unwrap();
    assert!(
        !plan_no_flag["fallback_triggered"].as_bool().unwrap(),
        "untraceable tooling dep without flag must not force fallback: {plan_no_flag:?}"
    );
    let selected_no_flag = plan_no_flag["selected_tests"].as_array().unwrap();
    assert!(
        selected_no_flag.is_empty(),
        "no tests reachable from typescript dep — selected should be empty: {selected_no_flag:?}"
    );
}

fn run(root: &Path, args: &[&str]) -> Value {
    let output = Command::new(bin())
        .args(args)
        .arg("--root")
        .arg(root)
        .args(["--jobs", "1", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn selected(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

const APP_TESTS: [&str; 8] = [
    "packages/app/src/barrel.test.ts",
    "packages/app/src/direct.test.ts",
    "packages/app/src/dynamic.test.ts",
    "packages/app/src/exact.test.ts",
    "packages/app/src/required.test.ts",
    "packages/app/src/several.test.ts",
    "packages/app/src/subpath.test.ts",
    "packages/app/src/typed.test.ts",
];

/// Commit the saved workspace, then apply one saved dependency bump on top.
fn bumped_workspace(bump: &str) -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("package-subpaths/initial"), repo.path());
    setup_git_repo(repo.path());
    copy_dir_all(&fixture_dir("package-subpaths").join(bump), repo.path());
    repo
}

const SCHEMA_BUMP: [&str; 2] = ["pnpm-lock.yaml", "packages/app/package.json"];

#[test]
fn package_bump_selects_tests_that_import_a_subpath() {
    let repo = bumped_workspace("after-schema");
    let changed = [
        "--changed-file",
        SCHEMA_BUMP[0],
        "--changed-file",
        SCHEMA_BUMP[1],
        "--base",
        "HEAD",
    ];
    for command in [&["tests", "plan", "vitest", "--full-suite-threshold=off"][..], &["tests", "plan", "--full-suite-threshold=off"][..]] {
        let plan = run(repo.path(), &[command, &changed[..]].concat());
        assert_eq!(selected(&plan), APP_TESTS, "{command:?}: {plan:#}");
        assert_eq!(plan["warnings"], json!([]), "{command:?}");
        assert_eq!(plan["fallback_triggered"], false, "{command:?}");
        let subpath = &plan["selected_tests"][6]["reasons"][0];
        assert_eq!(
            subpath["path"],
            json!([
                "@fixture/schema/v4",
                "packages/app/src/subpath.ts",
                "packages/app/src/subpath.test.ts"
            ]),
            "{command:?}"
        );
    }

    let report = run(repo.path(), &[&["impacted-checks"][..], &changed].concat());
    assert_eq!(report["checks"][0]["files"], json!(APP_TESTS), "{report:#}");
}

#[test]
fn a_file_with_several_subpath_imports_is_traced_once_from_the_strongest() {
    let repo = bumped_workspace("after-schema");
    let changed = ["--changed-file", SCHEMA_BUMP[0], "--base", "HEAD"];
    for command in [&["tests", "plan", "vitest", "--full-suite-threshold=off"][..], &["tests", "plan", "--full-suite-threshold=off"][..]] {
        let plan = run(repo.path(), &[command, &changed[..]].concat());
        let several = &plan["selected_tests"][5];
        assert_eq!(several["test_file"], APP_TESTS[5], "{plan:#}");
        // `@fixture/schema/locales` sorts first, but it is a dynamic import.
        assert_eq!(several["confidence"], "high", "{command:?}");
        let reasons = several["reasons"].as_array().unwrap();
        assert_eq!(reasons.len(), 1, "{command:?}: {several:#}");
        assert_eq!(
            reasons[0]["path"],
            json!(["@fixture/schema/v4-mini", APP_TESTS[5]]),
            "{command:?}"
        );
    }
}

#[test]
fn a_node_builtin_subpath_is_not_the_npm_package_of_that_name() {
    let repo = bumped_workspace("after-assert");
    let plan = run(
        repo.path(),
        &[
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "pnpm-lock.yaml",
            "--base",
            "HEAD",
        ],
    );
    assert_eq!(
        selected(&plan),
        ["packages/app/src/npm-assert.test.ts"],
        "{plan:#}"
    );
}

#[test]
fn package_bump_narrows_subpath_importers_by_include_glob() {
    let repo = bumped_workspace("after-schema");
    let plan = run(
        repo.path(),
        &[
            "tests",
            "plan", "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            SCHEMA_BUMP[0],
            "--base",
            "HEAD",
            "--include-glob",
            "packages/app/src/su*.test.ts",
        ],
    );
    assert_eq!(selected(&plan), ["packages/app/src/subpath.test.ts"]);
}

#[test]
fn scoped_package_imported_only_by_subpath_in_setup_is_traced() {
    let changed = ["pnpm-lock.yaml", "package.json"];
    let repo = bumped_workspace("after-matchers");
    let plan = run(
        repo.path(),
        &[
            "tests",
            "plan", "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            changed[0],
            "--changed-file",
            changed[1],
            "--base",
            "HEAD",
        ],
    );
    let mut every_test = APP_TESTS.to_vec();
    every_test.extend([
        "packages/app/src/lookalike.test.ts",
        "packages/app/src/node-assert.test.ts",
        "packages/app/src/npm-assert.test.ts",
        "packages/legacy/src/exact.test.ts",
        "packages/legacy/src/subpath.test.ts",
    ]);
    every_test.sort_unstable();
    assert_eq!(selected(&plan), every_test, "{plan:#}");
    assert_eq!(plan["warnings"], json!([]));
}

/// Each test of the saved npm workspace, its confidence, and the path of each
/// of its reasons. The test that imports neither bumped package stays out.
fn npm_subpath_plan() -> Value {
    let test = |name: &str| format!("src/{name}.test.ts");
    let mini = "@fixture/schema/mini";
    let v4 = "@fixture/schema/v4";
    json!([
        [test("both"), "high", [[mini, "src/both.ts", test("both")]]],
        [
            test("deep"),
            "high",
            [[mini, "src/inner.ts", "src/middle.ts", "src/outer.ts", test("deep")]]
        ],
        [test("on-demand"), "medium", [[v4, "src/lazy.ts", test("on-demand")]]],
        [test("single"), "high", [["@fixture/is-number", test("single")]]],
        [test("typed"), "high", [["@fixture/schema", "src/typed.ts", test("typed")]]],
    ])
}

fn reason_paths(plan: &Value) -> Value {
    let tests = plan["selected_tests"].as_array().unwrap().iter();
    tests
        .map(|test| {
            let reasons = test["reasons"].as_array().unwrap().iter();
            let paths: Vec<&Value> = reasons.map(|reason| &reason["path"]).collect();
            json!([test["test_file"], test["confidence"], paths])
        })
        .collect()
}

#[test]
fn an_npm_package_with_subpath_imports_is_traced_once() {
    let repo = tempfile::tempdir().unwrap();
    let fixture = fixture_dir("package-subpaths-npm");
    copy_dir_all(&fixture.join("initial"), repo.path());
    setup_git_repo(repo.path());
    copy_dir_all(&fixture.join("after"), repo.path());
    let changed = ["--changed-file", "package-lock.json", "--base", "HEAD"];
    for command in [&["tests", "plan", "vitest", "--full-suite-threshold=off"][..], &["tests", "plan", "--full-suite-threshold=off"][..]] {
        let plan = run(repo.path(), &[command, &changed[..]].concat());
        assert_eq!(reason_paths(&plan), npm_subpath_plan(), "{command:?}: {plan:#}");
        assert_eq!(plan["warnings"], json!([]), "{command:?}");
    }
}

#[test]
fn a_yarn_package_with_subpath_imports_is_traced_once() {
    let repo = tempfile::tempdir().unwrap();
    let fixture = fixture_dir("package-subpaths-npm");
    copy_dir_all(&fixture.join("initial"), repo.path());
    std::fs::remove_file(repo.path().join("package-lock.json")).unwrap();
    copy_dir_all(&fixture.join("yarn"), repo.path());
    setup_git_repo(repo.path());
    copy_dir_all(&fixture.join("after-yarn"), repo.path());
    let changed = ["--changed-file", "yarn.lock", "--base", "HEAD"];
    let plan = run(
        repo.path(),
        &[&["tests", "plan", "vitest", "--full-suite-threshold=off"][..], &changed].concat(),
    );
    // Only `@fixture/schema` is bumped here, so the other package's test stays out.
    let mut expected = npm_subpath_plan();
    expected.as_array_mut().unwrap().remove(3);
    assert_eq!(reason_paths(&plan), expected, "{plan:#}");
}

/// With symbol nodes, the `mini` subpath first reaches each shared file through
/// its own symbol, past the `export *` barrels, and such a file passes on only
/// some dependents. The `v4` import, longer in one chain and lazy in the other,
/// is searched on its own and still reaches both tests.
#[test]
fn a_symbol_plan_searches_each_subpath_so_no_test_is_lost() {
    let repo = tempfile::tempdir().unwrap();
    let fixture = fixture_dir("package-subpaths-symbols");
    copy_dir_all(&fixture.join("initial"), repo.path());
    setup_git_repo(repo.path());
    copy_dir_all(&fixture.join("after"), repo.path());
    let changed = ["--changed-file", "package-lock.json", "--base", "HEAD"];
    let plan = run(
        repo.path(),
        &[&["tests", "plan", "--full-suite-threshold=off", "--symbols"][..], &changed].concat(),
    );
    let lazy = [
        "@fixture/schema/v4",
        "src/lazy-shared.ts",
        "src/lazy-consumer.ts",
        "src/lazy.test.ts",
    ];
    let short = [
        "@fixture/schema/v4",
        "src/short-farthest.ts",
        "src/short-farther.ts",
        "src/short-far.ts",
        "src/short-shared.ts",
        "src/short-consumer.ts",
        "src/short.test.ts",
    ];
    assert_eq!(
        reason_paths(&plan),
        json!([
            ["src/lazy.test.ts", "medium", [lazy]],
            ["src/short.test.ts", "high", [short]],
        ]),
        "{plan:#}"
    );
    assert_eq!(plan["warnings"], json!([]));
}
