// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{
    run, stdout,
    test_plan_matrix::{json_case, run_json_cases},
};
use no_mistakes::tests::TestPlan;
use std::{collections::BTreeMap, fmt::Write, path::PathBuf};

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
    describe_report(&report, changed)
}

fn describe_report(report: &TestPlan, changed: &str) -> String {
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

fn batch_label(form: &str, changed: &str) -> String {
    format!("{form}|{changed}")
}

fn plan_batch(
    runner: &str,
    fixture_name: &str,
    cases: &[(String, String)],
) -> BTreeMap<String, TestPlan> {
    let batch_cases = cases
        .iter()
        .map(|(form, changed)| {
            json_case(
                batch_label(form, changed),
                &fixture(fixture_name),
                runner,
                Some(PathBuf::from(format!("forms/{form}.yml"))),
                changed,
            )
        })
        .collect::<Vec<_>>();
    run_json_cases(&batch_cases)
        .into_iter()
        .map(|(label, value)| {
            let plan = serde_json::from_value(value)
                .unwrap_or_else(|error| panic!("{label}: test plan shape: {error}"));
            (label, plan)
        })
        .collect()
}

fn describe_batched(
    plans: &BTreeMap<String, TestPlan>,
    form: &str,
    changed: &str,
) -> String {
    let label = batch_label(form, changed);
    let report = plans
        .get(&label)
        .unwrap_or_else(|| panic!("missing batched test plan {label}"));
    describe_report(report, changed)
}

fn matrix_cases(forms: &[String], changed_files: &[&str]) -> Vec<(String, String)> {
    forms
        .iter()
        .flat_map(|form| {
            changed_files
                .iter()
                .map(|changed| (form.clone(), (*changed).to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn every_vitest_config_form_is_read_or_reported() {
    let forms = forms(FORMS);
    let changed_files = ["src/price.ts", "vitest.setup.ts"];
    let plans = plan_batch("vitest", FORMS, &matrix_cases(&forms, &changed_files));
    let mut text = String::new();
    for form in forms {
        writeln!(text, "## {form}").unwrap();
        for changed in changed_files {
            let output = describe_batched(&plans, &form, changed);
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
    let forms = forms(ROOTS);
    let changed_files = ["client/src/price.ts"];
    let plans = plan_batch("vitest", ROOTS, &matrix_cases(&forms, &changed_files));
    let mut text = String::new();
    for form in forms {
        let described = describe_batched(&plans, &form, "client/src/price.ts");
        assert!(described.contains("client/src/price.test.ts"), "{form}");
        write!(text, "## {form}\n{described}").unwrap();
    }
    insta::assert_snapshot!("vitest_config_roots_plan", text);
}

/// A test that both the read and the default patterns match runs once.
#[test]
fn an_unread_vitest_config_plans_each_test_once() {
    let forms = forms(OWNERS);
    let changed_files = [
        "src/heavy.ts",
        "client/src/cart.ts",
        "packages/ui/src/label.ts",
        "vitest.setup.ts",
    ];
    let plans = plan_batch("vitest", OWNERS, &matrix_cases(&forms, &changed_files));
    let mut text = String::new();
    for form in forms {
        writeln!(text, "## {form}").unwrap();
        for changed in changed_files {
            text.push_str(&describe_batched(&plans, &form, changed));
        }
    }
    insta::assert_snapshot!("vitest_config_owners_plan", text);
}

/// `main/<form>.txt` holds what 0.116.0 reported for the form. A test planned there
/// for one of the `kept` files stays planned, with its `--config` if it had one.
fn describe_against_saved(fixture_name: &str, kept: &[&str], other: &[&str]) -> String {
    let forms = forms(fixture_name);
    let changed_files = kept.iter().chain(other).copied().collect::<Vec<_>>();
    let plans = plan_batch("vitest", fixture_name, &matrix_cases(&forms, &changed_files));
    let mut text = String::new();
    for form in forms {
        writeln!(text, "## {form}").unwrap();
        let saved = fixture(fixture_name).join(format!("main/{form}.txt"));
        let saved = std::fs::read_to_string(saved).unwrap();
        for changed in kept {
            let described = describe_batched(&plans, &form, changed);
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
            text.push_str(&describe_batched(&plans, &form, changed));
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
    let forms = forms(UNREAD_PARTS);
    let changed_files = ["client/src/cart.ts", "src/private/token.ts", "vitest.setup.ts"];
    let plans = plan_batch(
        "vitest",
        UNREAD_PARTS,
        &matrix_cases(&forms, &changed_files),
    );
    let mut text = String::new();
    for form in forms {
        writeln!(text, "## {form}").unwrap();
        for changed in changed_files {
            text.push_str(&describe_batched(&plans, &form, changed));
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

include!("cli_test_plan_vitest_config_forms_working_directory.rs");
