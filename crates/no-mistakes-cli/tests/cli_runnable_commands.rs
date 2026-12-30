// no-mistakes-disable-file test-correspondence: exercises the compiled CLI across runners
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn check(runner: &str, files: &[&str], command: &[&str]) -> Value {
    check_fixture(runner, runner, files, command)
}

fn check_fixture(folder: &str, runner: &str, files: &[&str], command: &[&str]) -> Value {
    let root = fixture("runnable-commands").join(folder);
    let mut args = vec![
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    args.extend_from_slice(files);
    let output = run(&args);
    assert!(output.status.success(), "{runner}: {output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        report["checks"],
        json!([{
            "name": runner, "kind": "test", "command": command, "files": files
        }]),
        "{runner}: {report}"
    );
    report["warnings"].clone()
}

#[test]
fn node_preserves_the_encoded_glob_when_batching() {
    check(
        "node",
        &["[id].test.js"],
        &["node", "--test", "[[]id[]].test.js"],
    );
    check(
        "node",
        &["$slug.test.js", "[id].test.js"],
        &["node", "--test", "$slug.test.js", "[[]id[]].test.js"],
    );
}

#[test]
fn unnamed_jest_uses_literal_paths_for_patterns_and_collisions() {
    for file in ["[id].test.js", "$slug.test.js", "auth.test.js"] {
        check(
            "jest",
            &[file],
            &[
                "jest",
                "--config",
                "jest.config.js",
                "--runTestsByPath",
                file,
            ],
        );
    }
}

#[test]
fn substring_filters_select_auth_without_oauth_or_explain_extra_coverage() {
    let files = ["auth.test.js"];
    check(
        "bun",
        &files,
        &["bun", "test", "--config=bunfig.toml", "./auth.test.js"],
    );
    check(
        "playwright",
        &files,
        &[
            "playwright",
            "test",
            "--config",
            "playwright.config.js",
            r"/auth\.test\.js$",
        ],
    );
    let warnings = check(
        "vitest",
        &files,
        &["vitest", "--config", "vitest.config.mjs", "auth.test.js"],
    );
    assert_eq!(warnings[0]["type"], "vitest-substring-filter", "{warnings}");
    assert_eq!(warnings[0]["file"], "auth.test.js");
    assert!(warnings[0]["message"]
        .as_str()
        .unwrap()
        .contains("oauth.test.js"));
}

#[test]
fn unambiguous_commands_are_unchanged() {
    let file = "oauth.test.js";
    for (runner, command) in [
        ("node", vec!["node", "--test", file]),
        ("jest", vec!["jest", "--config", "jest.config.js", file]),
        ("bun", vec!["bun", "test", "--config=bunfig.toml", file]),
        (
            "playwright",
            vec![
                "playwright",
                "test",
                "--config",
                "playwright.config.js",
                r"oauth\.test\.js",
            ],
        ),
        (
            "vitest",
            vec!["vitest", "--config", "vitest.config.mjs", file],
        ),
    ] {
        assert_eq!(check(runner, &[file], &command), json!([]));
    }
}

#[test]
fn dart_nested_package_runs_dart_test_from_the_package() {
    let file = "app/test/User_test.dart";
    let root = fixture("runnable-commands").join("dart");
    let output = run(&[
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        file,
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        report["checks"],
        json!([{
            "name": "dart",
            "kind": "test",
            "cwd": "app",
            "command": ["dart", "test", "test/User_test.dart"],
            "files": [file]
        }]),
        "{report}"
    );
}

#[test]
fn vitest_explains_extra_coverage_outside_the_shell_command() {
    let root = fixture("runnable-commands").join("vitest");
    for selection in [
        vec!["plan", "vitest", "--changed-file", "auth.test.js"],
        vec!["targets", "vitest", "auth.test.js"],
    ] {
        let mut args = vec!["tests"];
        args.extend(selection);
        args.extend(["--root", root.to_str().unwrap(), "--format", "commands"]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            stdout(&output),
            "vitest --config vitest.config.mjs auth.test.js\n"
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("oauth.test.js"), "{stderr}");
    }
}

#[test]
fn playwright_narrows_the_selector_before_the_project_flag() {
    check_fixture(
        "playwright-project",
        "playwright",
        &["auth.test.js"],
        &[
            "playwright",
            "test",
            "--config",
            "playwright.config.js",
            r"/auth\.test\.js$",
            "--project",
            "chrome",
        ],
    );
}

#[test]
fn bun_narrows_filters_across_projects_sharing_a_config() {
    let warnings = check_fixture(
        "bun-projects",
        "bun",
        &["auth.test.js"],
        &["bun", "test", "--config=bunfig.toml", "./auth.test.js"],
    );
    assert_eq!(warnings, json!([]));
}

#[test]
fn playwright_warns_when_an_anchored_filter_still_matches_a_nested_test() {
    let command = &[
        "playwright",
        "test",
        "--config",
        "playwright.config.js",
        r"/auth\.test\.js$",
    ];
    let warnings = check_fixture("playwright-depth", "playwright", &["auth.test.js"], command);
    assert_eq!(warnings[0]["type"], "playwright-suffix-filter");
    assert_eq!(warnings[0]["file"], "auth.test.js");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.contains("admin/auth.test.js"));

    let root = fixture("runnable-commands").join("playwright-depth");
    let output = run(&[
        "tests",
        "targets",
        "playwright",
        "auth.test.js",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "commands",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout(&output).contains(r"/auth\.test\.js$"));
    assert!(String::from_utf8_lossy(&output.stderr).contains(message));

    // The same anchor excludes oauth.test.js in the original fixture.
    let warnings = check("playwright", &["auth.test.js"], command);
    assert_eq!(warnings, json!([]));
}

#[test]
fn vitest_checks_the_shortened_working_directory_filter() {
    let root = fixture("runnable-commands").join("vitest-cwd");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "app/auth.test.js",
        "--format",
        "commands",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        stdout(&output).trim(),
        "(cd ./app && vitest --config vitest.config.mjs auth.test.js)"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("app/auth.test.js"), "{stderr}");
    assert!(stderr.contains("app/oauth.test.js"), "{stderr}");
}

#[test]
fn vitest_checks_collisions_outside_the_working_directory() {
    let root = fixture("runnable-commands").join("vitest-cwd-outside");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "shared/auth.test.ts",
        "--format",
        "commands",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        stdout(&output).trim(),
        "(cd ./app && vitest --config vitest.config.mjs ../shared/auth.test.ts)"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("shared/auth.test.ts"), "{stderr}");
    assert!(stderr.contains("shared/auth.test.tsx"), "{stderr}");
}
