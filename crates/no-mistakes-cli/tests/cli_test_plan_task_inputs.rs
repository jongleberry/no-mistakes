// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name)
}

fn run_json(args: &[&str]) -> serde_json::Value {
    let output = Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes binary should run");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("stdout must be valid JSON")
}

fn plan_vitest(root: &Path, config: Option<&str>, changed: &str) -> serde_json::Value {
    let root_str = root.to_str().unwrap();
    let mut args = vec![
        "tests", "plan", "vitest", "--full-suite-threshold=off", "--root", root_str, "--format", "json",
    ];
    let config_path;
    if let Some(cfg) = config {
        config_path = root.join(cfg).to_string_lossy().into_owned();
        args.extend(["--config", &config_path]);
    }
    args.extend(["--changed-file", changed]);
    run_json(&args)
}

fn impacted(root: &Path, config: Option<&str>, changed: &str) -> serde_json::Value {
    let root_str = root.to_str().unwrap();
    let mut args = vec!["impacted-checks", "--root", root_str, "--format", "json"];
    let config_path;
    if let Some(cfg) = config {
        config_path = root.join(cfg).to_string_lossy().into_owned();
        args.extend(["--config", &config_path]);
    }
    args.extend(["--changed-file", changed]);
    run_json(&args)
}

fn selected_tests(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

fn check_names(report: &serde_json::Value) -> Vec<&str> {
    report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap())
        .collect()
}

fn warning_messages(report: &serde_json::Value) -> Vec<(&str, &str, &str)> {
    report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["type"].as_str().unwrap(),
                w["file"].as_str().unwrap(),
                w["message"].as_str().unwrap(),
            )
        })
        .collect()
}

#[test]
fn turbo_task_inputs_plan_and_impacted_checks_handle_global_local_excluded_unrelated_and_disabled()
{
    let root = fixture_root("turbo-task-inputs");

    // Global dependency invalidates both test targets and the configured generic check.
    let global_plan = plan_vitest(&root, None, "shared/global.env");
    assert_eq!(global_plan["fallback_triggered"], false);
    assert_eq!(
        selected_tests(&global_plan),
        vec!["apps/alpha/src/alpha.test.ts", "apps/beta/src/beta.test.ts"]
    );
    assert_eq!(
        global_plan["selected_tests"][0]["reasons"][0]["via"],
        serde_json::json!(["configured-trigger"])
    );
    let global_checks = impacted(&root, None, "shared/global.env");
    assert_eq!(
        check_names(&global_checks),
        vec!["alpha-lint", "vitest", "vitest"]
    );

    // Excluded globalDependency selects nothing.
    let ignored_global = impacted(&root, None, "shared/ignored.env");
    assert!(check_names(&ignored_global).is_empty());

    // $TURBO_ROOT$ input targets only alpha test; shared lint policy targets only alpha-lint.
    let seed_plan = plan_vitest(&root, None, "shared/test-seed.json");
    assert_eq!(
        selected_tests(&seed_plan),
        vec!["apps/alpha/src/alpha.test.ts"]
    );
    let lint_policy = impacted(&root, None, "shared/lint-policy.json");
    assert_eq!(check_names(&lint_policy), vec!["alpha-lint"]);

    // Project-local $TURBO_DEFAULT$ selects alpha test and alpha-lint.
    let alpha_asset = impacted(&root, None, "apps/alpha/assets/schema.txt");
    assert_eq!(check_names(&alpha_asset), vec!["alpha-lint", "vitest"]);
    let alpha_plan = plan_vitest(&root, None, "apps/alpha/assets/schema.txt");
    assert_eq!(
        selected_tests(&alpha_plan),
        vec!["apps/alpha/src/alpha.test.ts"]
    );

    // Package-level turbo.json with $TURBO_EXTENDS$ adds extra-config.json to alpha-lint.
    let extra_cfg = impacted(&root, None, "apps/alpha/extra-config.json");
    assert!(check_names(&extra_cfg).contains(&"alpha-lint"));

    // Package-specific beta#test selects only beta.
    let beta_asset = plan_vitest(&root, None, "apps/beta/assets/data.txt");
    assert_eq!(
        selected_tests(&beta_asset),
        vec!["apps/beta/src/beta.test.ts"]
    );
    let beta_impacted = impacted(&root, None, "apps/beta/assets/data.txt");
    assert_eq!(check_names(&beta_impacted), vec!["vitest"]);

    // Excluded files do not trigger the excluded tasks.
    assert!(selected_tests(&plan_vitest(&root, None, "apps/alpha/README.md")).is_empty());
    assert!(selected_tests(&plan_vitest(&root, None, "apps/alpha/notes/todo.txt")).is_empty());
    assert!(selected_tests(&plan_vitest(&root, None, "apps/beta/assets/ignored.txt")).is_empty());
    let alpha_docs = impacted(&root, None, "apps/alpha/docs/guide.md");
    assert!(!check_names(&alpha_docs).contains(&"alpha-lint"));

    // Unrelated file selects nothing.
    assert!(check_names(&impacted(&root, None, "unrelated/readme.txt")).is_empty());

    // Disabled counter-fixture keeps existing behavior unchanged.
    assert!(check_names(&impacted(
        &root,
        Some("configs/disabled.yml"),
        "shared/global.env"
    ))
    .is_empty());
    assert!(selected_tests(&plan_vitest(
        &root,
        Some("configs/disabled.yml"),
        "apps/alpha/assets/schema.txt"
    ))
    .is_empty());
}

#[test]
fn turbo_task_inputs_report_unanalyzable_configs_and_tokens() {
    let root = fixture_root("turbo-task-inputs");
    let report = impacted(
        &root,
        Some("configs/unanalyzable.yml"),
        "apps/alpha/assets/schema.txt",
    );
    let warnings = warning_messages(&report);
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "turbo.json"
                && msg.contains("missing-task")),
        "expected missing-task warning, got: {warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "turbo-bad.json"
                && msg.contains("failed to parse JSONC")),
        "expected malformed JSONC warning, got: {warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "turbo-unknown-token.json"
                && msg.contains("$TURBO_UNKNOWN_TOKEN$")),
        "expected unknown token warning, got: {warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "does-not-exist.json"
                && msg.contains("failed to read")),
        "expected missing file warning, got: {warnings:?}"
    );
}

#[test]
fn nx_task_inputs_plan_and_impacted_checks_handle_named_defaults_project_excluded_unrelated_and_disabled(
) {
    let root = fixture_root("nx-task-inputs");

    // sharedGlobals via namedInputs invalidates alpha test, beta test, and alpha-lint.
    let global_plan = plan_vitest(&root, None, "shared/global-nx.json");
    assert_eq!(global_plan["fallback_triggered"], false);
    assert_eq!(
        selected_tests(&global_plan),
        vec!["apps/alpha/src/alpha.test.ts", "apps/beta/src/beta.test.ts"]
    );
    let global_checks = impacted(&root, None, "shared/global-nx.json");
    assert_eq!(
        check_names(&global_checks),
        vec!["alpha-lint", "vitest", "vitest"]
    );

    // targetDefaults.test.inputs { "fileset": "{workspaceRoot}/shared/test-defaults.json" }
    // applies to beta (inherits targetDefaults) but NOT alpha (overrides targets.test.inputs).
    let defaults_plan = plan_vitest(&root, None, "shared/test-defaults.json");
    assert_eq!(
        selected_tests(&defaults_plan),
        vec!["apps/beta/src/beta.test.ts"]
    );

    // Project-local namedInputs (alphaAssets) selects alpha test and alpha-lint, not beta.
    let alpha_asset = plan_vitest(&root, None, "apps/alpha/assets/banner.txt");
    assert_eq!(
        selected_tests(&alpha_asset),
        vec!["apps/alpha/src/alpha.test.ts"]
    );
    assert_eq!(
        check_names(&impacted(&root, None, "apps/alpha/assets/banner.txt")),
        vec!["alpha-lint", "vitest"]
    );

    // Beta infers projectRoot from project.json parent directory.
    let beta_cfg = plan_vitest(&root, None, "apps/beta/config.txt");
    assert_eq!(
        selected_tests(&beta_cfg),
        vec!["apps/beta/src/beta.test.ts"]
    );

    // Excluded files do not trigger excluded targets.
    assert!(selected_tests(&plan_vitest(&root, None, "apps/alpha/README.md")).is_empty());
    assert!(selected_tests(&plan_vitest(&root, None, "apps/alpha/ignored/skip.txt")).is_empty());
    assert!(selected_tests(&plan_vitest(&root, None, "apps/beta/README.md")).is_empty());
    let alpha_docs = impacted(&root, None, "apps/alpha/docs/page.md");
    assert!(!check_names(&alpha_docs).contains(&"alpha-lint"));

    // Unrelated file selects nothing.
    assert!(check_names(&impacted(&root, None, "unrelated/other.txt")).is_empty());

    // Disabled counter-fixture keeps existing behavior unchanged.
    assert!(check_names(&impacted(
        &root,
        Some("configs/disabled.yml"),
        "shared/global-nx.json"
    ))
    .is_empty());
    assert!(selected_tests(&plan_vitest(
        &root,
        Some("configs/disabled.yml"),
        "apps/alpha/assets/banner.txt"
    ))
    .is_empty());
}

#[test]
fn nx_task_inputs_report_unanalyzable_targets_cycles_and_unsupported_entries() {
    let root = fixture_root("nx-task-inputs");
    let report = impacted(
        &root,
        Some("configs/unanalyzable.yml"),
        "apps/alpha/assets/banner.txt",
    );
    // Valid fileset entry in edge target still matches even alongside unsupported entries.
    assert_eq!(check_names(&report), vec!["edge-nx-lint"]);
    let warnings = warning_messages(&report);
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "apps/beta/project.json"
                && msg.contains("missing-target")),
        "expected missing-target warning, got: {warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "nx-edge.json"
                && msg.contains("cyclic Nx namedInput")),
        "expected cyclic namedInput warning, got: {warnings:?}"
    );
    // `^production` is followed; alpha has no dependencies, so it says nothing.
    assert!(
        !warnings.iter().any(|(_, _, msg)| msg.contains("^production")),
        "unexpected cross-project warning: {warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "nx-edge.json"
                && msg.contains("env")),
        "expected unsupported env object warning, got: {warnings:?}"
    );
}

#[test]
fn nx_task_inputs_report_non_array_target_inputs_without_silent_fallback() {
    let root = fixture_root("nx-task-inputs");
    let report = impacted(
        &root,
        Some("configs/invalid-inputs.yml"),
        "apps/alpha/assets/banner.txt",
    );
    assert!(
        check_names(&report).is_empty(),
        "invalid inputs should not fall back to targetDefaults or default: {report:?}"
    );
    let warnings = warning_messages(&report);
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "apps/alpha/project-invalid-inputs.json"
                && msg.contains("expected array for `targets.test.inputs`")),
        "expected invalid project target inputs warning, got: {warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|(kind, file, msg)| *kind == "task-input-unanalyzable"
                && *file == "nx-invalid-inputs.json"
                && msg.contains("expected array for `targetDefaults.bad-default.inputs`")),
        "expected invalid targetDefaults inputs warning, got: {warnings:?}"
    );
}

#[test]
fn single_star_task_globs_match_only_one_path_segment_in_cli_plans_and_checks() {
    let turbo_root = fixture_root("turbo-task-inputs");
    let turbo_cfg = Some("configs/single-star.yml");
    assert_eq!(
        check_names(&impacted(&turbo_root, turbo_cfg, "apps/alpha/README.md")),
        vec!["alpha-only-root-md"]
    );
    assert!(
        selected_tests(&plan_vitest(&turbo_root, turbo_cfg, "apps/alpha/README.md")).is_empty()
    );
    assert_eq!(
        check_names(&impacted(
            &turbo_root,
            turbo_cfg,
            "apps/alpha/docs/guide.md"
        )),
        vec!["alpha-exclude-root-md", "vitest"]
    );
    assert_eq!(
        selected_tests(&plan_vitest(
            &turbo_root,
            turbo_cfg,
            "apps/alpha/docs/guide.md"
        )),
        vec!["apps/alpha/src/alpha.test.ts"]
    );

    let nx_root = fixture_root("nx-task-inputs");
    let nx_cfg = Some("configs/single-star.yml");
    assert_eq!(
        check_names(&impacted(&nx_root, nx_cfg, "apps/alpha/README.md")),
        vec!["alpha-only-root-md"]
    );
    assert!(selected_tests(&plan_vitest(&nx_root, nx_cfg, "apps/alpha/README.md")).is_empty());
    assert_eq!(
        check_names(&impacted(&nx_root, nx_cfg, "apps/alpha/docs/page.md")),
        vec!["alpha-exclude-root-md", "vitest"]
    );
    assert_eq!(
        selected_tests(&plan_vitest(&nx_root, nx_cfg, "apps/alpha/docs/page.md")),
        vec!["apps/alpha/src/alpha.test.ts"]
    );
}

#[test]
fn full_suite_trigger_follows_nx_dependency_inputs() {
    let root = fixture_root("nx-dependency-inputs");
    let config = Some("configs/full-suite.yml");

    let plan = plan_vitest(&root, config, "libs/core/src/a.ts");
    assert_eq!(selected_tests(&plan), ["apps/web/src/a.test.ts"]);

    for unhashed in ["libs/core/src/a.spec.ts", "libs/unrelated/src/a.ts"] {
        let plan = plan_vitest(&root, config, unhashed);
        assert!(selected_tests(&plan).is_empty(), "{unhashed}: {plan}");
    }
}
