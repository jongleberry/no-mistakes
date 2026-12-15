// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use serde_json::Value;
use std::path::PathBuf;
#[path = "cargo_reader_safety.rs"]
mod reader_safety;
fn cargo_workspace_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-workspace-plan/fixture"),
    )
}

fn includes_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-workspace-plan/includes-fixture"),
    )
}

fn plan_cargo_in(root: &std::path::Path, args: &[&str]) -> Value {
    let mut full = vec!["tests", "plan", "cargo", "--root", root.to_str().unwrap()];
    full.extend_from_slice(args);
    full.extend(["--format", "json"]);
    let output = run(&full);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn plan_cargo(args: &[&str]) -> Value {
    plan_cargo_in(&cargo_workspace_fixture(), args)
}

fn commands_cargo(args: &[&str]) -> Vec<String> {
    let root = cargo_workspace_fixture();
    let mut full = vec!["tests", "plan", "cargo", "--root", root.to_str().unwrap()];
    full.extend_from_slice(args);
    full.extend(["--format", "commands"]);
    let output = run(&full);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout(&output).lines().map(str::to_string).collect()
}

fn selected_files(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn alpha_edit_selects_inline_and_cross_crate_module_without_siblings() {
    let plan = plan_cargo(&["--changed-file", "crates/core/src/alpha.rs"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        vec!["crates/app/tests/sub_a.rs", "crates/core/src/alpha.rs"]
    );
    let commands = commands_cargo(&["--changed-file", "crates/core/src/alpha.rs"]);
    assert_eq!(
        commands,
        vec![
            "cargo nextest run --manifest-path crates/app/Cargo.toml -p app --test suite -E 'test(/^sub_a::/)'",
            "cargo nextest run --manifest-path crates/core/Cargo.toml -p core --lib -E 'test(/^alpha::tests::/)'",
        ]
    );
}

#[test]
fn beta_edit_selects_separate_test_module_and_dependent() {
    let plan = plan_cargo(&["--changed-file", "crates/core/src/beta.rs"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        vec!["crates/app/tests/sub_b.rs", "crates/core/src/beta/tests.rs"]
    );
}

#[test]
fn multi_module_edits_merge_filtersets_per_cargo_target() {
    let args = [
        "--changed-file",
        "crates/core/src/alpha.rs",
        "--changed-file",
        "crates/core/src/beta.rs",
    ];
    let plan = plan_cargo(&args);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(plan["execution_targets"].as_array().unwrap().len(), 2);
    let commands = commands_cargo(&args);
    assert_eq!(
        commands,
        vec![
            "cargo nextest run --manifest-path crates/app/Cargo.toml -p app --test suite -E 'test(/^(?:sub_a|sub_b)::/)'",
            "cargo nextest run --manifest-path crates/core/Cargo.toml -p core --lib -E 'test(/^(?:alpha::tests|beta::tests)::/)'",
        ]
    );
}

#[test]
fn cargo_test_runner_option_emits_cargo_test_module_filters() {
    let root = cargo_workspace_fixture();
    let cfg = root.join(".no-mistakes-cargo-test.yml");
    let commands = commands_cargo(&[
        "--config",
        cfg.to_str().unwrap(),
        "--changed-file",
        "crates/core/src/alpha.rs",
        "--changed-file",
        "crates/core/src/beta.rs",
    ]);
    assert_eq!(
        commands,
        vec![
            "cargo test --manifest-path crates/app/Cargo.toml -p app --test suite -- sub_a:: sub_b::",
            "cargo test --manifest-path crates/core/Cargo.toml -p core --lib -- alpha::tests:: beta::tests::",
        ]
    );
}

#[test]
fn common_test_helper_traces_to_using_modules_without_unresolved_warning() {
    let plan = plan_cargo(&["--changed-file", "crates/app/tests/common/mod.rs"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert!(plan["warnings"].as_array().unwrap().is_empty(), "{plan:#}");
    assert_eq!(selected_files(&plan), vec!["crates/app/tests/sub_a.rs"]);
}

#[test]
fn fixture_edits_select_referencing_test_and_fallback_when_unmatched() {
    let shared = plan_cargo(&["--changed-file", "fixtures/shared/example.txt"]);
    assert_eq!(shared["fallback_triggered"], false, "{shared:#}");
    assert_eq!(selected_files(&shared), ["crates/app/tests/shared_root.rs", "crates/app/tests/sub_fixture.rs"]);
    let matched = plan_cargo(&["--changed-file", "crates/app/fixtures/sample/input.txt"]);
    assert_eq!(matched["fallback_triggered"], false, "{matched:#}");
    assert_eq!(
        selected_files(&matched),
        vec!["crates/app/tests/sub_fixture.rs"]
    );

    let unmatched = plan_cargo(&["--changed-file", "crates/app/fixtures/unmatched/orphan.txt"]);
    assert_eq!(unmatched["fallback_triggered"], true, "{unmatched:#}");
    assert!(unmatched["fallback_reason"].as_str().is_some());
    let cmds = commands_cargo(&["--changed-file", "crates/app/fixtures/unmatched/orphan.txt"]);
    assert!(
        cmds.iter()
            .any(|c| c == "cargo nextest run --manifest-path crates/app/Cargo.toml -p app --test suite"),
        "{cmds:#?}"
    );
    assert!(
        !cmds.iter().any(|c| c.contains(" -E ")),
        "fallback must run unfiltered targets: {cmds:#?}"
    );
}

#[test]
fn fallbacks_handle_manifests_lockfile_build_macros_proc_macro_include_and_parse_errors() {
    for (changed, expect_core, expect_app) in [
        ("Cargo.toml", true, true),
        ("Cargo.lock", true, true),
        ("crates/core/Cargo.toml", true, true),
        ("crates/app/build.rs", false, true),
        ("crates/core/src/macros.rs", true, true),
        ("crates/core/src/exported_macros.rs", true, true),
        ("crates/proc_ext/src/lib.rs", false, true),
        ("crates/core/src/dyn_include.rs", true, true),
        ("crates/core/src/broken.rs", true, true),
    ] {
        let plan = plan_cargo(&["--changed-file", changed]);
        assert_eq!(plan["fallback_triggered"], true, "for {changed}: {plan:#}");
        assert!(
            plan["fallback_reason"].as_str().is_some_and(|s| !s.is_empty()),
            "missing fallback_reason for {changed}: {plan:#}"
        );
        let cmds = commands_cargo(&["--changed-file", changed]);
        assert!(
            !cmds.iter().any(|c| c.contains(" -E ")),
            "fallback for {changed} must not stay filtered: {cmds:#?}"
        );
        assert_eq!(
            cmds.iter().any(|c| c.contains(" -p core ")),
            expect_core,
            "core expectation for {changed}: {cmds:#?}"
        );
        assert_eq!(
            cmds.iter().any(|c| c.contains(" -p app ")),
            expect_app,
            "app expectation for {changed}: {cmds:#?}"
        );
    }
}

#[test]
fn impacted_checks_integrates_cargo_test_plan_commands() {
    let root = cargo_workspace_fixture();
    let output = run(&[
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "crates/core/src/alpha.rs",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let cargo_commands: Vec<Vec<&str>> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["kind"] == "test")
        .map(|entry| {
            entry["command"]
                .as_array()
                .unwrap()
                .iter()
                .map(|arg| arg.as_str().unwrap())
                .collect()
        })
        .collect();
    assert!(
        cargo_commands.iter().any(|c| c.as_slice()
            == [
                "cargo",
                "nextest",
                "run",
                "--manifest-path",
                "crates/core/Cargo.toml",
                "-p",
                "core",
                "--lib",
                "-E",
                "test(/^alpha::tests::/)",
            ]),
        "{cargo_commands:#?}"
    );
    assert!(
        cargo_commands.iter().any(|c| c.as_slice()
            == [
                "cargo",
                "nextest",
                "run",
                "--manifest-path",
                "crates/app/Cargo.toml",
                "-p",
                "app",
                "--test",
                "suite",
                "-E",
                "test(/^sub_a::/)",
            ]),
        "{cargo_commands:#?}"
    );
}

#[test]
fn included_files_trace_back_to_host_module() {
    let root = includes_fixture();
    for changed in ["src/included_part.rs", "src/manifest_inc.rs", "dep_pkg/src/lib.rs"] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        assert_eq!(plan["fallback_triggered"], false, "for {changed}: {plan:#}");
        assert!(!selected_files(&plan).contains(&"tests/root_reader.rs"), "{plan:#}");
        assert!(
            selected_files(&plan).contains(&"src/included_host.rs"),
            "for {changed}: {plan:#}"
        );
    }
}

#[test]
fn fixture_edits_select_helper_file_and_root_readers_without_fallback() {
    let root = includes_fixture();
    for changed in [
        "fixtures/cat/case/data.txt",
        "test-cases/codebase-analysis/demo/fixture/data.txt",
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        assert_eq!(plan["fallback_triggered"], false, "for {changed}: {plan:#}");
        let mut expected = vec!["src/helpers_host.rs", "tests/file_reader.rs", "tests/portable_reader.rs", "tests/root_reader.rs"];
        if changed.starts_with("fixtures/") { expected.insert(1, "tests/computed_reader.rs"); }
        assert_eq!(selected_files(&plan), expected);
    }
}

#[test]
fn unjudgeable_test_macro_triggers_fallback() {
    let root = cargo_workspace_fixture().with_file_name("opaque-item");
    let plan = plan_cargo_in(&root, &["--changed-file", "src/macro_host.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    let targets = plan["execution_targets"].as_array().unwrap();
    assert!(!targets.is_empty(), "{plan:#}");
    assert!(
        !targets[0]["runner_args"]
            .as_array()
            .unwrap()
            .iter()
            .any(|arg| arg == "-E"),
        "{plan:#}"
    );
}

#[test]
fn mixed_local_and_exported_macro_fallback_preserves_dependents_in_any_order() {
    for args in [
        [
            "--changed-file",
            "crates/core/src/macros.rs",
            "--changed-file",
            "crates/core/src/exported_macros.rs",
        ],
        [
            "--changed-file",
            "crates/core/src/exported_macros.rs",
            "--changed-file",
            "crates/core/src/macros.rs",
        ],
    ] {
        let plan = plan_cargo(&args);
        assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
        let cmds = commands_cargo(&args);
        assert!(cmds.iter().any(|c| c.contains(" -p core ")), "{cmds:#?}");
        assert!(cmds.iter().any(|c| c.contains(" -p app ")), "{cmds:#?}");
    }
}

#[test]
fn cargo_fallback_respects_include_glob_exclusions() {
    let plan = plan_cargo(&[
        "--changed-file",
        "Cargo.lock",
        "--include-glob",
        "crates/core/src/beta/tests.rs",
    ]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    let projects: Vec<&str> = plan["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["project"].as_str())
        .collect();
    assert_eq!(projects, vec!["core"]);
}

#[test]
fn flat_and_nested_main_test_targets_and_multi_attached_module_keep_exact_filters() {
    let root = includes_fixture();
    let flat = plan_cargo_in(&root, &["--changed-file", "tests/main.rs"]);
    assert_eq!(flat["fallback_triggered"], false, "{flat:#}");
    assert_eq!(
        flat["execution_targets"][0]["runner_args"],
        serde_json::json!(["--manifest-path", "Cargo.toml", "-p", "inc_pkg", "--test", "main"])
    );

    let nested = plan_cargo_in(&root, &["--changed-file", "tests/nested_suite/main.rs"]);
    assert_eq!(nested["fallback_triggered"], false, "{nested:#}");
    assert_eq!(
        nested["execution_targets"][0]["runner_args"],
        serde_json::json!([
            "--manifest-path",
            "Cargo.toml",
            "-p",
            "inc_pkg",
            "--test",
            "nested_suite"
        ])
    );

    let shared = plan_cargo_in(&root, &["--changed-file", "tests/common/shared_case.rs"]);
    assert_eq!(shared["fallback_triggered"], false, "{shared:#}");
    assert_eq!(
        shared["execution_targets"][0]["runner_args"],
        serde_json::json!([
            "--manifest-path",
            "Cargo.toml",
            "-p",
            "inc_pkg",
            "--test",
            "multi_attach",
            "--",
            "first::",
            "second::"
        ])
    );
}

fn member_plan(changed: &str) -> Value {
    let root = cargo_workspace_fixture().with_file_name("member-fixture");
    let plan = plan_cargo_in(&root, &["--changed-file", changed]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    plan
}

#[test]
fn repeated_includes_keep_each_enclosing_module_path() {
    let plan = member_plan("engine/src/shared.rs");
    let filters: Vec<_> = plan["selected_tests"][0]["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| target["runner_args"][6].as_str().unwrap())
        .collect();
    assert_eq!(
        filters,
        ["host::outer::inner::tests::", "host::sibling::tests::"]
    );
}

#[test]
fn explicit_feature_gates_suppress_inferred_test_and_bin_targets() {
    let plan = member_plan("engine/src/api.rs");
    let files = selected_files(&plan);
    assert!(files.contains(&"engine/src/api.rs"));
    assert!(files.contains(&"engine/tests/ordinary.rs"));
    assert!(files.contains(&"engine/src/bin/standard.rs"));
    assert!(!files.contains(&"engine/tests/optional.rs"), "{plan:#}");
    assert!(!files.contains(&"engine/src/bin/tool.rs"), "{plan:#}");
}

#[test]
fn fixture_named_directories_retain_workspace_dependents_except_exclusions() {
    let plan = member_plan("engine/src/api.rs");
    assert_eq!(
        selected_files(&plan),
        [
            "engine/src/api.rs",
            "engine/src/bin/standard.rs",
            "engine/tests/ordinary.rs",
            "fixtures/client/src/lib.rs",
            "test-cases/consumer/src/lib.rs"
        ]
    );
}

#[test]
fn excluded_fixture_test_does_not_suppress_fallback_without_package_list() {
    let root = cargo_workspace_fixture().with_file_name("member-fixture");
    let config = no_mistakes::config::resolve(&root, std::path::Path::new("automatic.yml"));
    let plan = plan_cargo_in(
        &root,
        &[
            "--config",
            config.to_str().unwrap(),
            "--changed-file",
            "fixtures/ignored/tests/smoke.rs",
        ],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(!selected_files(&plan).contains(&"fixtures/ignored/tests/smoke.rs"));
}

#[test]
fn implicit_workspace_member_selects_its_integration_test() {
    let root = cargo_workspace_fixture().with_file_name("member-fixture");
    let config = no_mistakes::config::resolve(&root, std::path::Path::new("automatic.yml"));
    for package in ["implicit", "indirect"] {
        let changed = format!("test-cases/{package}/tests/smoke.rs");
        let plan = plan_cargo_in(
            &root,
            &["--config", config.to_str().unwrap(), "--changed-file", &changed],
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
        assert_eq!(selected_files(&plan), [changed]);
        assert_eq!(plan["execution_targets"][0]["project"], package);
    }
}

#[test]
fn disabled_external_entries_do_not_force_workspace_fallback() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/cargo-external-targets"),
    );
    for file in ["shared/tests/disabled.rs", "shared/tests/feature.rs"] {
        let plan = plan_cargo_in(&root, &["--changed-file", file]);
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
        assert!(plan.get("execution_targets").is_none());
        assert_eq!(plan["warnings"][0]["type"], "cargo-target-unresolved");
    }
    let plan = plan_cargo_in(&root, &[
        "--changed-file", "shared/tests/disabled.rs", "--changed-file", "shared/tests/smoke.rs",
        "--limit-files", "1",
    ]);
    assert_eq!(selected_files(&plan), ["shared/tests/smoke.rs"]);
    assert_eq!(plan["execution_targets"].as_array().unwrap().len(), 2);
    assert_eq!(plan["warnings"][0]["file"], "shared/tests/disabled.rs");
}
