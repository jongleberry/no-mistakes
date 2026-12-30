//! Tests for linking TypeScript sources to emitted JS outputs when tsconfig
//! explicitly declares or inherits both `rootDir` and `outDir`.

use std::path::Path;
use std::process::Command;

fn fixture(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/emitted-test-sources")
        .join(rel)
}

fn run_cli(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run no-mistakes")
}

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn unbuilt_workspace_selects_test_of_absent_emitted_output() {
    let root = fixture("unbuilt-workspace");
    assert!(!root.join("packages/lib/calc.js").exists());

    let plan = run_cli(
        &root,
        &[
            "tests",
            "plan",
            "node",
            "--root",
            ".",
            "--config",
            "no-mistakes.yml",
            "--changed-file",
            "packages/lib/src/calc.ts",
            "--full-suite-threshold",
            "off",
            "--json",
        ],
    );
    assert!(
        plan.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let plan_json: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    let selected: Vec<&str> = plan_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["test_file"].as_str())
        .collect();
    assert_eq!(selected, vec!["packages/app/calc.test.js"]);
    assert!(
        plan_json.get("unaccounted_changed_files").is_none(),
        "{plan_json}"
    );

    let deps = run_cli(
        &root,
        &[
            "dependents",
            "--root",
            ".",
            "packages/lib/src/calc.ts",
            "--format",
            "json",
        ],
    );
    assert!(
        deps.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&deps.stderr)
    );
    let deps_json: serde_json::Value = serde_json::from_slice(&deps.stdout).unwrap();
    let paths: Vec<&str> = deps_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect();
    assert!(paths.contains(&"packages/lib/calc.js"), "{deps_json}");
    assert!(paths.contains(&"packages/app/calc.test.js"), "{deps_json}");

    let importers = run_cli(
        &root,
        &[
            "importers",
            "--root",
            ".",
            "packages/lib/src/calc.ts",
            "--format",
            "json",
        ],
    );
    assert!(importers.status.success());
    let importers_json: serde_json::Value = serde_json::from_slice(&importers.stdout).unwrap();
    assert_eq!(importers_json["directImporters"], serde_json::json!([]));
}

#[test]
fn built_and_dist_follows_extends_transitive_sources_and_mts_extensions() {
    let root = fixture("built-and-dist");
    for changed in [
        "packages/base-ext/src/entry.ts",
        "packages/base-ext/src/helper.ts",
        "packages/base-ext/src/mod.mts",
    ] {
        let plan = run_cli(
            &root,
            &[
                "tests",
                "plan",
                "node",
                "--root",
                ".",
                "--config",
                "no-mistakes.yml",
                "--changed-file",
                changed,
                "--full-suite-threshold",
                "off",
                "--json",
            ],
        );
        assert!(
            plan.status.success(),
            "{changed} stderr: {}",
            String::from_utf8_lossy(&plan.stderr)
        );
        let json: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
        let selected: Vec<&str> = json["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["test_file"].as_str())
            .collect();
        assert_eq!(
            selected,
            vec!["packages/app/entry.test.js"],
            "{changed} -> {json}"
        );
    }
}

#[test]
fn self_import_unbuilt_selects_vitest_root_test() {
    let root = fixture("self-import-unbuilt");
    assert!(!root.join("dist/index.js").exists());

    let plan = run_cli(
        &root,
        &[
            "tests",
            "plan",
            "vitest",
            "--root",
            ".",
            "--changed-file",
            "src/pure.ts",
            "--full-suite-threshold",
            "off",
            "--json",
        ],
    );
    assert!(
        plan.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let plan_json: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    let selected: Vec<&str> = plan_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["test_file"].as_str())
        .collect();
    assert_eq!(selected, vec!["test/root.test.ts"], "{plan_json}");
    assert!(
        plan_json.get("unaccounted_changed_files").is_none(),
        "{plan_json}"
    );
    assert_eq!(plan_json["warnings"], serde_json::json!([]));

    let deps = run_cli(
        &root,
        &[
            "dependents",
            "--root",
            ".",
            "src/pure.ts",
            "--format",
            "json",
        ],
    );
    assert!(
        deps.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&deps.stderr)
    );
    let deps_json: serde_json::Value = serde_json::from_slice(&deps.stdout).unwrap();
    let paths: Vec<&str> = deps_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect();
    for expected in ["src/index.ts", "dist/index.js"] {
        assert!(
            paths.contains(&expected),
            "missing {expected} in {deps_json}"
        );
    }

    let importers = run_cli(
        &root,
        &[
            "importers",
            "--root",
            ".",
            "src/index.ts",
            "--format",
            "json",
        ],
    );
    assert!(importers.status.success());
    let importers_json: serde_json::Value = serde_json::from_slice(&importers.stdout).unwrap();
    assert_eq!(importers_json["directImporters"], serde_json::json!([]));
}

#[test]
fn self_import_built_selects_root_and_subpath_tests_and_warns_when_unfollowed() {
    let root = fixture("self-import-built");
    let root_str = root.to_str().unwrap();
    let ws_root = repo_root();
    let plan = run_cli(
        &ws_root,
        &[
            "tests",
            "plan",
            "vitest",
            "--root",
            root_str,
            "--changed-file",
            "src/pure.ts",
            "--full-suite-threshold",
            "off",
            "--json",
        ],
    );
    assert!(
        plan.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let plan_json: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    let selected: Vec<&str> = plan_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["test_file"].as_str())
        .collect();
    assert_eq!(
        selected,
        vec!["test/pure.test.ts", "test/root.test.ts"],
        "{plan_json}"
    );
    let warnings = plan_json["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w["type"].as_str() == Some("build-output-imports-skipped")),
        "expected build-output-imports-skipped warning, got: {plan_json}"
    );
}

#[test]
fn follow_build_output_parses_tracked_output_and_keeps_emitted_edge() {
    let root = fixture("follow-build-output");
    let root_str = root.to_str().unwrap();
    let ws_root = repo_root();
    let helper_plan = run_cli(
        &ws_root,
        &[
            "tests",
            "plan",
            "vitest",
            "--root",
            root_str,
            "--config",
            "no-mistakes.yml",
            "--changed-file",
            "dist/helper.js",
            "--full-suite-threshold",
            "off",
            "--json",
        ],
    );
    assert!(
        helper_plan.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&helper_plan.stderr)
    );
    let helper_json: serde_json::Value = serde_json::from_slice(&helper_plan.stdout).unwrap();
    let helper_selected: Vec<&str> = helper_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["test_file"].as_str())
        .collect();
    assert_eq!(helper_selected, vec!["test/root.test.ts"], "{helper_json}");
    assert_eq!(helper_json["warnings"], serde_json::json!([]));

    let src_plan = run_cli(
        &ws_root,
        &[
            "tests",
            "plan",
            "vitest",
            "--root",
            root_str,
            "--config",
            "no-mistakes.yml",
            "--changed-file",
            "src/pure.ts",
            "--full-suite-threshold",
            "off",
            "--json",
        ],
    );
    assert!(src_plan.status.success());
    let src_json: serde_json::Value = serde_json::from_slice(&src_plan.stdout).unwrap();
    let src_selected: Vec<&str> = src_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["test_file"].as_str())
        .collect();
    assert_eq!(src_selected, vec!["test/root.test.ts"], "{src_json}");
}

#[test]
fn skip_directories_excludes_emitted_output_links() {
    for case in ["skip-dist", "skip-custom-outdir"] {
        let root = fixture(case);
        let deps = run_cli(
            &root,
            &[
                "dependents",
                "--root",
                ".",
                "src/index.ts",
                "--format",
                "json",
            ],
        );
        assert!(deps.status.success(), "{case}");
        let deps_json: serde_json::Value = serde_json::from_slice(&deps.stdout).unwrap();
        assert_eq!(
            deps_json["files"],
            serde_json::json!([]),
            "{case}: {deps_json}"
        );
    }
}

#[test]
fn dual_emit_selects_tests_importing_both_emitted_outputs() {
    let root = fixture("dual-emit");
    let plan = run_cli(
        &root,
        &[
            "tests",
            "plan",
            "node",
            "--root",
            ".",
            "--config",
            "no-mistakes.yml",
            "--changed-file",
            "src/calc.ts",
            "--full-suite-threshold",
            "off",
            "--json",
        ],
    );
    assert!(
        plan.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let plan_json: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    let mut selected: Vec<&str> = plan_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["test_file"].as_str())
        .collect();
    selected.sort_unstable();
    assert_eq!(
        selected,
        vec!["test/cjs.test.js", "test/esm.test.js"],
        "{plan_json}"
    );
}

#[test]
fn unbuilt_workspace_relationship_emitted_output_only() {
    let root = fixture("unbuilt-workspace");
    let cases = [
        (
            "dependents",
            "packages/lib/src/calc.ts",
            "packages/lib/calc.js",
        ),
        (
            "dependencies",
            "packages/lib/calc.js",
            "packages/lib/src/calc.ts",
        ),
    ];
    for (cmd, entry, expected) in cases {
        let out = run_cli(
            &root,
            &[
                cmd,
                "--root",
                ".",
                entry,
                "--relationship",
                "emitted-output",
                "--format",
                "json",
            ],
        );
        assert!(
            out.status.success(),
            "{cmd}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let files = json["files"].as_array().unwrap();
        assert_eq!(files.len(), 1, "{cmd}: {json}");
        assert_eq!(files[0]["path"], expected, "{cmd}: {json}");
        assert_eq!(
            files[0]["via"],
            serde_json::json!(["emitted-output"]),
            "{cmd}: {json}"
        );
    }
}

#[test]
fn self_import_workspace_selects_package_own_test_without_src_index() {
    let root = fixture("self-import-workspace");
    let plan = run_cli(
        &root,
        &[
            "tests",
            "plan",
            "vitest",
            "--root",
            ".",
            "--changed-file",
            "packages/adapter/src/pure.ts",
            "--full-suite-threshold",
            "off",
            "--json",
        ],
    );
    assert!(
        plan.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let plan_json: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    let selected: Vec<&str> = plan_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["test_file"].as_str())
        .collect();
    assert_eq!(
        selected,
        vec!["packages/adapter/test/adapter.test.ts"],
        "{plan_json}"
    );
    assert!(
        plan_json.get("unaccounted_changed_files").is_none(),
        "{plan_json}"
    );
}
