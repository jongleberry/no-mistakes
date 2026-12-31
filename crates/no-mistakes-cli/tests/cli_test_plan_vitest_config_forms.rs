// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use no_mistakes::tests::TestPlan;
use std::{fmt::Write, path::PathBuf};

const FORMS: &str = "vitest-config-forms";
const ROOTS: &str = "vitest-config-roots";
const OWNERS: &str = "vitest-config-owners";
const ORDINARY: &str = "vitest-config-ordinary";
const PACKAGES: &str = "vitest-config-packages";
const UNREAD_PARTS: &str = "vitest-config-unread-parts";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name)
}

fn forms(fixture_name: &str) -> Vec<String> {
    let mut forms = std::fs::read_dir(fixture(fixture_name).join("forms"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| Some(name.strip_suffix(".yml")?.to_owned()))
        .collect::<Vec<_>>();
    forms.sort();
    forms
}

fn plan(
    runner: &str,
    fixture_name: &str,
    form: &str,
    changed: &str,
    options: &[&str],
) -> std::process::Output {
    let root = fixture(fixture_name);
    let config = format!("forms/{form}.yml");
    let mut args = vec!["--jobs", "1", "tests", "plan", "--full-suite-threshold=off", runner];
    args.extend(["--root", root.to_str().unwrap(), "--config", &config]);
    args.extend(["--changed-file", changed]);
    args.extend(options);
    run(&args)
}

fn describe(fixture_name: &str, form: &str, changed: &str) -> String {
    describe_runner("vitest", fixture_name, form, changed)
}

fn describe_runner(runner: &str, fixture_name: &str, form: &str, changed: &str) -> String {
    let output = plan(runner, fixture_name, form, changed, &["--format", "json"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{form}: {stderr}");
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    let mut text = format!("{changed}: fallback={}\n", report.fallback_triggered);
    for test in &report.selected_tests {
        for target in &test.targets {
            writeln!(text, "  {}", target.runner_args.join(" ")).unwrap();
        }
    }
    for warning in &report.warnings {
        let line = warning.line.unwrap_or_default();
        writeln!(text, "  {} {}:{line}", warning.r#type, warning.file).unwrap();
    }
    text
}

#[test]
fn every_vitest_config_form_is_read_or_reported() {
    let mut text = String::new();
    for form in forms(FORMS) {
        writeln!(text, "## {form}").unwrap();
        for changed in ["src/price.ts", "vitest.setup.ts"] {
            let output = describe(FORMS, &form, changed);
            assert!(!output.contains(" vitest.setup.ts\n"), "{form}: {output}");
            if matches!(form.as_str(), "function" | "function-changed" | "function-initializer" | "function-initializer-push") {
                assert!(!output.contains("vitest-setup-dynamic"), "{form}: {output}");
            }
            text.push_str(&output);
        }
    }
    insta::assert_snapshot!("vitest_config_forms_plan", text);
}

/// Every form runs `client/src/price.test.ts`, so no plan may lose it.
#[test]
fn every_vitest_config_root_keeps_its_tests() {
    let mut text = String::new();
    for form in forms(ROOTS) {
        let described = describe(ROOTS, &form, "client/src/price.ts");
        assert!(described.contains("client/src/price.test.ts"), "{form}");
        write!(text, "## {form}\n{described}").unwrap();
    }
    insta::assert_snapshot!("vitest_config_roots_plan", text);
}

/// A test that both the read and the default patterns match runs once.
#[test]
fn an_unread_vitest_config_plans_each_test_once() {
    let mut text = String::new();
    for form in forms(OWNERS) {
        writeln!(text, "## {form}").unwrap();
        for changed in [
            "src/heavy.ts",
            "client/src/cart.ts",
            "packages/ui/src/label.ts",
            "vitest.setup.ts",
        ] {
            text.push_str(&describe(OWNERS, &form, changed));
        }
    }
    insta::assert_snapshot!("vitest_config_owners_plan", text);
}

/// `main/<form>.txt` holds what 0.116.0 reported for the form. A test planned there
/// for one of the `kept` files stays planned, with its `--config` if it had one.
fn describe_against_saved(fixture_name: &str, kept: &[&str], other: &[&str]) -> String {
    let mut text = String::new();
    for form in forms(fixture_name) {
        writeln!(text, "## {form}").unwrap();
        let saved = fixture(fixture_name).join(format!("main/{form}.txt"));
        let saved = std::fs::read_to_string(saved).unwrap();
        for changed in kept {
            let described = describe(fixture_name, &form, changed);
            let (_, before) = saved.split_once(&format!("\n{changed}: ")).unwrap();
            let planned = before.lines().skip(1);
            for args in planned
                .take_while(|line| line.starts_with("  "))
                .filter(|line| line.ends_with(".test.ts"))
            {
                let kept = described.lines().any(|line| {
                    let line = line.split_whitespace().collect::<Vec<_>>();
                    args.split_whitespace().all(|arg| line.contains(&arg))
                });
                assert!(kept, "{form}: {changed}: {args}");
            }
            text.push_str(&described);
        }
        for changed in other {
            text.push_str(&describe(fixture_name, &form, changed));
        }
    }
    text
}

#[test]
fn an_ordinary_vitest_config_keeps_the_tests_planned_before() {
    let kept = [
        "src/price.ts",
        "lib/money.ts",
        "packages/web/src/cart.ts",
        "vitest.setup.ts",
    ];
    let text = describe_against_saved(ORDINARY, &kept, &[]);
    let asset = describe(ORDINARY, "env-dotenv", "theme.css");
    assert!(asset.contains("vitest-setup-dynamic") && asset.contains("lib/money.test.ts"), "{asset}");
    insta::assert_snapshot!("vitest_config_ordinary_plan", text);
}

/// `packages/web` is read, `packages/api` and `packages/jobs` are not. Most forms do
/// not list `tools/lint`, which 0.116.0 planned only because it read no project.
#[test]
fn an_unread_vitest_package_keeps_its_tests_next_to_a_read_one() {
    let kept = [
        "packages/web/src/cart.ts",
        "packages/api/src/order.ts",
        "packages/jobs/src/mail.ts",
    ];
    let text = describe_against_saved(PACKAGES, &kept, &["tools/lint/src/rule.ts"]);
    insta::assert_snapshot!("vitest_config_packages_plan", text);
}

/// A `root`, a merged base or a changed `exclude` list that was not read loses no test
/// that Vitest can run. The `-read` forms are the readable twins.
#[test]
fn an_unread_vitest_config_part_keeps_its_tests() {
    let mut text = String::new();
    for form in forms(UNREAD_PARTS) {
        writeln!(text, "## {form}").unwrap();
        for changed in ["client/src/cart.ts", "src/private/token.ts", "vitest.setup.ts"] {
            text.push_str(&describe(UNREAD_PARTS, &form, changed));
        }
    }
    insta::assert_snapshot!("vitest_config_unread_parts_plan", text);
}

/// The config is outside of every folder with tests, so only its unread `root` can hold
/// them. A source file does not lead to the config, but its setup file does.
#[test]
fn tests_impact_of_a_setup_file_selects_the_tests_in_any_folder() {
    let root = fixture(UNREAD_PARTS);
    let mut args = vec!["tests", "impact", "tools/vitest/outside.setup.ts"];
    args.extend(["--root", root.to_str().unwrap()]);
    args.extend(["--config", "forms/root-outside-setup.yml"]);
    args.extend(["--format", "paths"]);
    let output = run(&args);
    let tests = stdout(&output);
    assert!(output.status.success(), "{tests}");
    assert!(tests.contains("client/src/cart.test.ts"), "{tests}");
}

/// Playwright finds its tests by file name here, and leaves out the ones that Vitest
/// certainly owns: `playwright-root-read` does, `playwright-root` only possibly.
#[test]
fn a_playwright_plan_keeps_a_test_that_vitest_only_possibly_owns() {
    // A Playwright argument is a pattern, so its dots are escaped.
    let spec = r"tests/e2e/checkout\.spec\.ts";
    let plan = |form| describe_runner("playwright", UNREAD_PARTS, form, "client/src/cart.ts");
    assert!(plan("playwright-root").contains(spec));
    assert!(!plan("playwright-root-read").contains(spec));
}

#[test]
fn an_unread_vitest_config_fails_a_strict_plan() {
    let strict = ["--unresolved-config", "error"];
    assert!(plan("vitest", FORMS, "merge-imported", "src/price.ts", &strict)
        .status
        .success());
    let output = plan("vitest", FORMS, "merge-package", "src/price.ts", &strict);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains("vitest.merge-package.config.ts:5:"),
        "{stderr}"
    );
}

#[test]
fn vitest_working_directory_commands() {
    let root = crate::common::fixture("vitest-working-directory");
    let plan = |config: &str| {
        run(&[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--config",
            root.join(config).to_str().unwrap(),
            "--changed-file",
            "pkg/src/count.ts",
            "--format",
            "commands",
        ])
    };
    for (config, command) in [
        (
            "before.yml",
            "vitest --config pkg/vite.config.ts pkg/src/count.test.ts",
        ),
        (
            "root.yml",
            "vitest --config pkg/root.config.ts pkg/src/count.test.ts",
        ),
        (
            ".no-mistakes.yml",
            "(cd ./pkg && vitest --config vite.config.ts src/count.test.ts)",
        ),
    ] {
        let output = plan(config);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), command);
    }
    for config in ["invalid-missing.yml", "outside.yml"] {
        let output = plan(config);
        assert!(!output.status.success());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains("tests.vitest.workingDirectories")
                && message.contains("root-relative directory"),
            "{message}"
        );
    }
}

#[test]
fn vitest_working_directory_config_spellings() {
    let root = crate::common::fixture("vitest-working-directory");
    for config in ["dot.yml", "policy.yml", "glob.yml"] {
        let config_path = root.join(config);
        let common = [
            "--root",
            root.to_str().unwrap(),
            "--config",
            config_path.to_str().unwrap(),
            "--format",
            "commands",
        ];
        for mut args in [
            vec!["tests", "targets", "vitest", "pkg/src/count.test.ts"],
            vec![
                "tests",
                "plan",
                "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                "pkg/src/count.test.ts",
            ],
        ] {
            args.extend(common);
            let output = run(&args);
            if config == "glob.yml" {
                assert!(!output.status.success());
                assert!(
                    String::from_utf8_lossy(&output.stderr).contains("explicit config path"),
                    "{output:?}"
                );
            } else {
                assert!(output.status.success(), "{output:?}");
                let command = stdout(&output);
                assert!(!command.is_empty());
                for line in command.lines() {
                    assert!(
                        line.starts_with("(cd ./pkg && vitest --config vite.config.ts "),
                        "{command}"
                    );
                    assert!(line.ends_with("src/count.test.ts)"), "{command}");
                }
                if config == "policy.yml" {
                    assert!(command.contains("--project unit"), "{command}");
                }
            }
        }
    }
}

#[test]
fn vitest_working_directory_impacted_checks_match_plan() {
    let root = crate::common::fixture("vitest-twin-directories");
    let common = [
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "one/src/count.test.ts",
        "--changed-file",
        "two/src/count.test.ts",
    ];
    let mut args = vec![
        "tests",
        "plan",
        "vitest",
        "--full-suite-threshold=off",
        "--format",
        "commands",
    ];
    args.extend(common);
    let plan = run(&args);
    assert!(plan.status.success(), "{plan:?}");
    let expected = "(cd ./one && vitest --config vite.config.ts src/count.test.ts)\n(cd ./two && vitest --config vite.config.ts src/count.test.ts)";
    assert_eq!(stdout(&plan).trim(), expected);
    for format in ["paths", "human", "md"] {
        let mut args = vec!["impacted-checks", "--format", format];
        args.extend(common);
        let checks = run(&args);
        assert!(checks.status.success(), "{checks:?}");
        let rendered = stdout(&checks);
        let commands = rendered
            .lines()
            .filter(|line| line.contains("vitest --config"))
            .map(|line| line.trim_start_matches("- "))
            .collect::<Vec<_>>();
        assert_eq!(commands.join("\n"), expected, "{rendered}");
    }
}

#[test]
fn vitest_mapped_discovery_agrees_across_commands() {
    let root = crate::common::fixture("vitest-mapped-discovery");
    let root = root.to_str().unwrap();
    let file = "pkg/src/count.test.ts";
    let expected = "(cd ./pkg && vitest --config ../vite.config.ts src/count.test.ts)";
    for args in [
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            file,
            "--format",
            "commands",
        ][..],
        &["tests", "targets", "vitest", file, "--format", "commands"],
        &[
            "impacted-checks",
            "--changed-file",
            file,
            "--format",
            "paths",
        ],
    ] {
        let output = run(&[args, &["--root", root]].concat());
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), expected, "{args:?}");
    }
}

#[test]
fn vitest_mapped_discovery_scopes_roots_and_exclusions() {
    let root = crate::common::fixture("vitest-mapped-discovery");
    for (config, expected) in [
        (".no-mistakes.yml", "pkg/src/count.test.ts"),
        ("relative.yml", "pkg/sub/src/count.test.ts"),
        ("absolute.yml", "sub/src/count.test.ts"),
        ("unmapped.yml", "sub/src/count.test.ts"),
        (
            "workspace.yml",
            "pkg/src/count.test.ts\npkg/sub/src/count.test.ts",
        ),
    ] {
        let output = run(&[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--config",
            root.join(config).to_str().unwrap(),
            "--changed-file",
            "src/count.test.ts",
            "--changed-file",
            "sub/src/count.test.ts",
            "--changed-file",
            "pkg/src/count.test.ts",
            "--changed-file",
            "pkg/src/skip.test.ts",
            "--changed-file",
            "pkg/sub/src/count.test.ts",
            "--format",
            "paths",
        ]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), expected, "{config}");
    }
}

#[test]
fn vitest_string_cwd_selects_package_projects() {
    let root = crate::common::fixture("vitest-string-cwd");
    let both = "pkg/apps/a/count.test.ts\npkg/sub/count.test.ts";
    for (config, expected) in [
        ("ts.yml", both),
        ("js.yml", both),
        ("json.yml", both),
        ("rooted.yml", "pkg/apps/a/count.test.ts"),
        ("local.yml", "pkg/apps/a/count.test.ts"),
        ("brace.yml", "pkg/sub/count.test.ts"),
    ] {
        let output = run(&[
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--config",
            root.join(config).to_str().unwrap(),
            "--full-suite-threshold=off",
            "--format",
            "paths",
            "--changed-file",
            "sub/count.test.ts",
            "--changed-file",
            "apps/a/count.test.ts",
            "--changed-file",
            "pkg/sub/count.test.ts",
            "--changed-file",
            "pkg/apps/a/count.test.ts",
            "--changed-file",
            "pkg/apps/skip/count.test.ts",
        ]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), expected, "{config}");
    }
}

#[test]
fn vitest_string_cwd_root_check_matches_implicit_root() {
    let root = crate::common::fixture("vitest-string-cwd");
    let output = run(&[
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("root.yml").to_str().unwrap(),
        "--changed-file",
        "sub/count.test.ts",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let checks = report["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{report}");
    assert_eq!(checks[0]["cwd"], ".");
    assert_eq!(checks[0]["kind"], "test");
}

#[path = "vitest_root_precedence.rs"]
mod vitest_root_precedence;
