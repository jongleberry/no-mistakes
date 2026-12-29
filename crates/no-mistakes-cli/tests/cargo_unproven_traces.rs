// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use crate::common::{run, stdout};
use serde_json::Value;
use std::path::PathBuf;

pub(crate) fn plan(fixture: &str, changed: &str) -> (Vec<String>, Option<String>) {
    plan_with(fixture, changed, &[])
}

fn plan_with(fixture: &str, changed: &str, narrowing: &[&str]) -> (Vec<String>, Option<String>) {
    let plan = report(fixture, changed, narrowing);
    let tests = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect();
    let reason = plan["fallback_reason"].as_str().map(str::to_string);
    (tests, reason)
}

/// What each command runs, after the package.
fn commands(fixture: &str, changed: &str) -> Vec<String> {
    let plan = report(fixture, changed, &[]);
    let targets = plan["execution_targets"].as_array().unwrap().iter();
    targets
        .map(|target| {
            let args = target["runner_args"].as_array().unwrap();
            let args: Vec<_> = args.iter().skip(4).filter_map(Value::as_str).collect();
            args.join(" ")
        })
        .collect()
}

fn report(fixture: &str, changed: &str, narrowing: &[&str]) -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan")
        .join(fixture);
    let mut args = vec![
        "tests", "plan", "cargo",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "json",
    ];
    args.extend_from_slice(narrowing);
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

const UNTRACED: &str = "did not trace to any specific Cargo test";
const OWN_TESTS: &str = "did not trace to a Cargo test outside its own inline tests";
const UNIT_ONLY: &str = "is reached only by unit tests, in a package with integration tests";
const BINARY: &str = "is used by a binary, and no integration test of its package was traced";

#[test]
fn inline_tests_alone_do_not_prove_the_users_of_a_source_file() {
    for (fixture, changed, test, why) in [
        ("inline-binary", "src/config.rs", "tests/cli.rs", OWN_TESTS),
        ("inline-binary-main-tests", "src/config.rs", "tests/cli.rs", UNIT_ONLY),
        ("inline-impl", "src/client/requests.rs", "tests/url.rs", OWN_TESTS),
        ("inline-impl", "src/top.rs", "tests/url.rs", OWN_TESTS),
    ] {
        let (tests, reason) = plan(fixture, changed);
        assert!(tests.iter().any(|t| t == changed), "{fixture}: {tests:?}");
        assert!(tests.iter().any(|t| t == test), "{fixture}: {tests:?}");
        assert_eq!(reason, Some(format!("`{changed}` {why}")), "{fixture}");
    }
}

#[test]
fn a_source_file_that_a_test_mounts_is_still_source() {
    let (tests, reason) = plan("mounted-source", "src/config.rs");
    assert!(tests.iter().any(|t| t == "tests/cli.rs"), "{tests:?}");
    assert_eq!(reason, Some(format!("`src/config.rs` {UNIT_ONLY}")));
}

#[test]
fn a_mounted_file_needs_no_tests_of_its_own_to_be_source() {
    let (tests, reason) = plan("mounted-plain", "src/config.rs");
    assert!(tests.iter().any(|t| t == "tests/cli.rs"), "{tests:?}");
    assert!(reason.is_some());
}

#[test]
fn a_test_helper_that_no_product_builds_stays_narrow() {
    let (tests, reason) = plan("mounted-plain", "tests/common/mod.rs");
    assert_eq!(tests, ["tests/unit.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn another_packages_custom_harness_is_selected() {
    let (tests, reason) = plan("custom-harness", "engine/src/lib.rs");
    assert!(tests.iter().any(|t| t == "cli/tests/e2e.rs"), "{tests:?}");
    assert!(reason.is_some());
}

#[test]
fn conditional_imports_that_name_themselves_are_expanded_once() {
    for fixture in ["rival-imports", "renamed-rival-imports"] {
        let (tests, _) = plan(fixture, "src/lib.rs");
        assert_eq!(tests, ["tests/report.rs"], "{fixture}");
    }
}

#[test]
fn a_conditional_module_alias_keeps_the_files_behind_it() {
    let (tests, _) = plan("aliased-modules", "src/unix/raw.rs");
    assert_eq!(tests, ["tests/alias.rs", "tests/direct.rs"]);
}

#[test]
fn a_helper_that_only_unit_tests_compile_stays_narrow() {
    for (fixture, changed, expected) in [
        (
            "test-mounted-helper",
            "tests/common/mod.rs",
            &["tests/common/mod.rs", "tests/expected.rs"][..],
        ),
        (
            "test-included-helper",
            "tests/support/limits.rs",
            &["tests/limit.rs"],
        ),
    ] {
        let (tests, reason) = plan(fixture, changed);
        assert_eq!(tests, expected, "{changed}");
        assert_eq!(reason, None, "{changed}");
    }
}

#[test]
fn a_mounted_file_behind_a_conditional_path_is_still_source() {
    for (fixture, changed) in [
        ("twin-path-modules", "src/unix.rs"),
        ("cfg-attr-path-modules", "src/sys/unix.rs"),
    ] {
        let (tests, reason) = plan(fixture, changed);
        assert_eq!(tests, ["tests/cli.rs", "tests/unit.rs"], "{fixture}");
        assert!(reason.is_some(), "{fixture}");
    }
}

#[test]
fn every_file_of_a_conditional_module_keeps_its_users_in_other_packages() {
    for (module, test, binary) in [
        ("clock", "app/tests/clock.rs", false),
        ("files", "tool/tests/run.rs", true),
    ] {
        for file in [module.to_string(), format!("{module}_windows")] {
            let changed = format!("engine/src/{file}.rs");
            let (tests, reason) = plan("conditional-module-users", &changed);
            assert!(tests.iter().any(|t| t == test), "{changed}: {tests:?}");
            let expected = "is used by a binary of another package";
            let named = reason.as_ref().is_some_and(|r| r.contains(expected));
            assert_eq!(named, binary, "{changed}: {reason:?}");
        }
    }
    // The default file is what other packages build: they prove its change.
    let (tests, reason) = plan("conditional-module-users", "engine/src/clock.rs");
    assert_eq!(tests, ["app/tests/clock.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn a_glob_brings_out_every_file_of_a_conditional_module() {
    for changed in ["engine/src/width.rs", "engine/src/width_windows.rs"] {
        let (tests, _) = plan("conditional-module-users", changed);
        assert!(tests.iter().any(|t| t == "app/tests/width.rs"), "{changed}: {tests:?}");
    }
}

#[test]
fn a_file_that_replaces_a_module_in_tests_proves_nothing() {
    // Neither file of the module holds a test, so a filter on it runs none.
    for (fixture, changed) in [
        ("stand-in-cfg-attr", "src/clock_fixed.rs"),
        ("stand-in-cfg-attr", "src/lib.rs"),
        ("stand-in-twins", "src/clock_fixed.rs"),
        ("stand-in-twins", "src/lib.rs"),
        ("testless-module", "src/clock_fixed.rs"),
        ("testless-module", "src/lib.rs"),
    ] {
        let (_, reason) = plan(fixture, changed);
        assert_eq!(commands(fixture, changed), ["--lib"], "{fixture} {changed}");
        assert_eq!(reason, Some(format!("`{changed}` {UNTRACED}")), "{fixture}");
    }
}

#[test]
fn a_file_that_replaces_a_module_in_tests_widens_to_its_package() {
    let (tests, reason) = plan("conditional-module-users", "engine/src/random.rs");
    assert_eq!(tests, ["app/tests/random.rs"]);
    assert_eq!(reason, None);

    let changed = "engine/src/random_fixed.rs";
    let (tests, reason) = plan("conditional-module-users", changed);
    assert_eq!(tests, ["app/tests/random.rs", changed, "engine/tests/other.rs"]);
    assert_eq!(reason, Some(format!("`{changed}` {UNTRACED}")));
    let commands = commands("conditional-module-users", changed);
    assert_eq!(commands, ["--test random", "--lib", "--test other"]);
}

#[test]
fn a_replacing_file_with_a_test_of_its_own_proves_nothing() {
    // `report.rs` has a test of the module that the file replaces.
    let changed = "src/clock_fixed.rs";
    for (fixture, all) in [
        ("mounted-stand-in", &["--lib", "--test fixed", "--test other"][..]),
        ("included-stand-in", &["--lib"]),
    ] {
        assert_eq!(commands(fixture, changed), all, "{fixture}");
        let reason = plan(fixture, changed).1;
        assert_eq!(reason, Some(format!("`{changed}` {UNTRACED}")), "{fixture}");
    }
}

#[test]
fn an_attribute_that_cannot_make_a_test_is_no_test() {
    for (fixture, changed) in [
        ("conditional-attributes", "src/linted.rs"),
        ("conditional-attributes", "src/skipped.rs"),
        ("compiler-attributes", "src/samples.rs"),
        ("compiler-attributes", "src/exported.rs"),
    ] {
        assert_eq!(commands(fixture, changed), ["--lib"], "{changed}");
        let reason = plan(fixture, changed).1;
        assert_eq!(reason, Some(format!("`{changed}` {UNTRACED}")));
    }
    let (fixture, changed) = ("conditional-attributes", "src/platform.rs");
    assert_eq!(commands(fixture, changed), ["--lib -- platform::"]);
    assert_eq!(plan(fixture, changed).1, None);
}

#[test]
fn a_module_declared_again_in_an_included_file_keeps_its_users() {
    let fixture = "included-module-twin";
    for file in ["clock", "files", "width"] {
        let (tests, reason) = plan(fixture, &format!("engine/src/{file}.rs"));
        assert_eq!(tests, [format!("app/tests/{file}.rs")]);
        assert_eq!(reason, None, "{file}");
    }
    // The other source of each module has the same users.
    for (file, users) in [
        ("clock_windows", &["clock"][..]),
        ("windows", &["files", "paths"]),
        ("wide", &["width"]),
    ] {
        let changed = format!("engine/src/{file}.rs");
        let (mut tests, reason) = plan(fixture, &changed);
        assert_eq!(tests.pop().unwrap(), "engine/tests/other.rs", "{file}");
        let users: Vec<_> = users.iter().map(|u| format!("app/tests/{u}.rs")).collect();
        assert_eq!(tests, users, "{file}");
        assert_eq!(reason, Some(format!("`{changed}` {UNTRACED}")));
    }
    // An import can take the name too, and is still followed.
    let [files, paths] = ["app/tests/files.rs", "app/tests/paths.rs"];
    let posix = "engine/src/posix.rs";
    assert_eq!(plan(fixture, posix).0, [files, paths]);
    // So are two imports that rival each other.
    let (users, other) = (|c| plan("included-import-twins", c).0, "engine/tests/other.rs");
    assert_eq!(users(posix), [files, paths, other]);
    assert_eq!(users("engine/src/posix/names.rs"), [files, other]);
}

#[test]
fn a_test_module_whose_tests_a_macro_makes_stays_narrow() {
    let changed = "src/cases.rs";
    assert_eq!(commands("attribute-macro-tests", changed), ["--lib -- cases::"]);
    assert_eq!(plan("attribute-macro-tests", changed).1, None);
}

#[test]
fn a_module_written_inline_beside_a_file_keeps_its_users() {
    let (tests, _) = plan("inline-twin-module", "src/lib.rs");
    assert_eq!(tests, ["tests/limit.rs", "tests/version.rs"]);
    let (tests, _) = plan("inline-twin-module", "src/files.rs");
    assert_eq!(tests, ["tests/limit.rs"]);
}

#[test]
fn an_include_in_a_test_only_method_stays_narrow() {
    for (changed, test) in [
        ("tests/support/limits.rs", "tests/limit.rs"),
        ("tests/support/bounds.rs", "tests/bound.rs"),
    ] {
        let (tests, reason) = plan("test-method-includes", changed);
        assert_eq!(tests, [test], "{changed}");
        assert_eq!(reason, None, "{changed}");
    }
}

#[test]
fn test_only_items_leave_a_file_its_own_proof() {
    let (tests, reason) = plan("test-only-items", "src/helpers.rs");
    assert_eq!(tests, ["src/helpers.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn another_packages_filtered_tests_are_not_announced() {
    let narrowing = ["--include-glob", "engine/**"];
    let (tests, reason) = plan_with("other-binary", "engine/src/code.rs", &narrowing);
    assert_eq!(tests, ["engine/tests/code.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn a_plan_for_every_framework_follows_re_exports_from_the_changed_file_only() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan/reexport");
    let output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "parser/src/shapes/square.rs",
        "--format",
        "json",
    ]);
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(tests, ["parser/tests/area.rs", "parser/tests/version.rs"]);
}

#[test]
fn a_binary_needs_its_integration_tests_even_when_none_can_run() {
    let narrowing = ["--environment", "ci"];
    let (tests, reason) = plan_with("inline-binary-main-tests", "src/config.rs", &narrowing);
    assert!(!tests.iter().any(|t| t == "tests/cli.rs"), "{tests:?}");
    assert_eq!(reason, Some(format!("`src/config.rs` {BINARY}")));
}

#[test]
fn a_reached_integration_test_keeps_the_plan_narrow() {
    let (tests, reason) = plan("inline-reached", "src/config.rs");
    assert_eq!(tests, ["src/config.rs", "tests/code.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn a_binary_without_integration_tests_stays_narrow() {
    let (tests, reason) = plan("inline-binary-only", "src/config.rs");
    assert_eq!(tests, ["src/main.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn a_file_nothing_re_exports_does_not_reach_users_of_the_re_exporting_file() {
    let (tests, reason) = plan("reexport", "parser/src/unexported.rs");
    assert!(tests.iter().any(|t| t == "parser/tests/parse.rs"), "{tests:?}");
    assert!(tests.iter().all(|t| t.starts_with("parser/")), "{tests:?}");
    assert!(reason.is_some_and(|r| r.ends_with("did not trace to any specific Cargo test")));
}

#[test]
fn unit_tests_prove_nothing_in_a_package_with_integration_tests() {
    for (fixture, changed) in [
        ("inline-impl", "src/leaf.rs"),
        ("unit-only", "src/client/requests.rs"),
    ] {
        let (tests, reason) = plan(fixture, changed);
        assert!(tests.iter().any(|t| t == "tests/url.rs"), "{tests:?}");
        assert_eq!(reason, Some(format!("`{changed}` {UNIT_ONLY}")));
    }
}

#[test]
fn unit_tests_are_proof_in_a_package_without_integration_tests() {
    let (tests, reason) = plan("unit-only-library", "src/client/requests.rs");
    assert_eq!(tests, ["src/client/requests/tests.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn a_re_export_does_not_prove_the_rest_of_the_file_is_unused() {
    for (fixture, other) in [
        ("reexport-partial", "tests/url.rs"),
        ("reexport-platform", "tests/platform.rs"),
    ] {
        let (tests, reason) = plan(fixture, "src/lib.rs");
        let mut expected = [other, "tests/trim.rs"];
        expected.sort_unstable();
        assert_eq!(tests, expected, "{fixture}");
        assert_eq!(
            reason,
            Some("`src/lib.rs` did not trace to any specific Cargo test".to_string())
        );
    }
}

#[test]
fn another_packages_binary_brings_that_packages_integration_tests() {
    let (tests, reason) = plan("other-binary", "engine/src/code.rs");
    assert_eq!(tests, ["app/tests/cli.rs", "engine/tests/code.rs"]);
    assert_eq!(
        reason,
        Some(
            "`engine/src/code.rs` is used by a binary of another package, \
             so that package's integration tests are selected"
                .to_string()
        )
    );
}

#[test]
fn a_changed_test_file_is_its_own_proof() {
    let (tests, reason) = plan("inline-reached", "tests/name.rs");
    assert_eq!(tests, ["tests/name.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn every_file_with_a_re_export_on_the_way_is_used() {
    for (changed, expected) in [
        (
            "parser/src/lib.rs",
            &[
                "area",
                "group",
                "module_alias",
                "parse",
                "reexport",
                "report",
                "separator",
                "version",
            ][..],
        ),
        // `lib.rs` imports each of these, so its own users come along.
        ("parser/src/shapes.rs", &["area", "version"]),
        ("parser/src/shapes/square.rs", &["area", "version"]),
        (
            "parser/src/v2.rs",
            &[
                "area",
                "module_alias",
                "parse",
                "reexport",
                "report",
                "separator",
                "version",
            ],
        ),
        ("parser/src/v3.rs", &["area", "group", "version"]),
        ("report/src/lib.rs", &["reexport", "report"]),
    ] {
        let (tests, reason) = plan("reexport", changed);
        let mut names: Vec<_> = tests
            .iter()
            .filter_map(|t| t.rsplit_once("tests/")?.1.strip_suffix(".rs"))
            .collect();
        names.sort_unstable();
        let mut expected = expected.to_vec();
        expected.sort_unstable();
        assert_eq!(names, expected, "{changed}");
        assert_eq!(reason, None, "{changed}");
    }
}

#[test]
fn widening_stays_inside_what_narrows_the_plan() {
    for narrowing in [
        ["--environment", "ci"],
        ["--include-glob", "src/**"],
        ["--limit-files", "1"],
    ] {
        let (tests, reason) = plan_with("inline-binary", "src/config.rs", &narrowing);
        assert_eq!(tests, ["src/config.rs"], "{narrowing:?}");
        assert_eq!(reason, Some(format!("`src/config.rs` {OWN_TESTS}")));
    }
}

#[test]
fn re_export_links_stay_inside_what_narrows_the_plan() {
    let config = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan/reexport/parser-only.yml");
    // With `tests/version.rs` out of reach, only added links are left.
    let untraced = "`parser/src/lib.rs` did not trace to any specific Cargo test";
    for (narrowing, package, count, why) in [
        (["--config", config.to_str().unwrap()], "parser/", 6, None),
        (["--include-glob", "report/**"], "report/", 2, Some(untraced)),
    ] {
        let (tests, reason) = plan_with("reexport", "parser/src/lib.rs", &narrowing);
        assert_eq!(tests.len(), count, "{narrowing:?}: {tests:?}");
        assert!(tests.iter().all(|t| t.starts_with(package)), "{tests:?}");
        assert_eq!(reason.as_deref(), why);
    }
}
