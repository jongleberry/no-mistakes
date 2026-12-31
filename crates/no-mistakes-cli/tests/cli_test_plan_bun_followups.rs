// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};

fn selected_files(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

fn plan(framework: Option<&str>, root: &std::path::Path, changed: &str) -> serde_json::Value {
    let mut args = vec!["tests", "plan", "--full-suite-threshold=off"];
    if let Some(framework) = framework {
        args.push(framework);
    }
    args.extend([
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--json",
    ]);
    let output = run(&args);
    assert!(
        output.status.success(),
        "args={args:?} stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn plan_diff(
    framework: Option<&str>,
    root: &std::path::Path,
    diff_file: &str,
) -> serde_json::Value {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.args([
        "--lock-timeout",
        "0",
        "tests",
        "plan",
        "--full-suite-threshold=off",
    ]);
    if let Some(framework) = framework {
        command.arg(framework);
    }
    let output = command
        .args(["--root"])
        .arg(root)
        .args(["--diff-stdin", "--json"])
        .stdin(std::fs::File::open(root.join(diff_file)).unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "diff={diff_file} stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn dependent_files(root: &std::path::Path, target: &str) -> Vec<String> {
    let output = run(&[
        "dependents",
        target,
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "target={target} stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        report["diagnostics"].as_array().unwrap(),
        &Vec::<serde_json::Value>::new(),
        "{report}"
    );
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn bun_preload_resolves_extensionless_workspace_and_deleted_paths() {
    let root = fixture("bun-preload-resolution");
    for changed in ["bootstrap.ts", "packages/preload/src/bun.ts"] {
        let report = plan(Some("bun"), &root, changed);
        assert_eq!(report["fallback_triggered"], false, "{changed}: {report}");
        assert_eq!(
            selected_files(&report),
            ["unit/sample.test.ts"],
            "{changed}: {report}"
        );
    }
    let deleted = plan_diff(Some("bun"), &root, "deleted-preload.diff");
    assert_eq!(deleted["fallback_triggered"], false, "{deleted}");
    assert_eq!(
        selected_files(&deleted),
        ["unit/sample.test.ts"],
        "{deleted}"
    );
    assert_eq!(
        dependent_files(&root, root.join("deleted-preload.ts").to_str().unwrap()),
        ["unit/sample.test.ts"]
    );
    for unchanged in ["packages/preload/src/default.ts", "unrelated.ts"] {
        let report = plan(Some("bun"), &root, unchanged);
        assert!(selected_files(&report).is_empty(), "{unchanged}: {report}");
    }
    let unrelated_deleted = plan_diff(Some("bun"), &root, "deleted-unrelated.diff");
    assert!(
        selected_files(&unrelated_deleted).is_empty(),
        "{unrelated_deleted}"
    );
}

#[test]
fn bun_preload_preserves_deleted_workspace_package_candidate() {
    let root = fixture("bun-preload-deleted-workspace");
    let report = plan_diff(Some("bun"), &root, "deleted-entry.diff");
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected_files(&report), ["unit/sample.test.ts"], "{report}");
    assert_eq!(
        dependent_files(
            &root,
            root.join("packages/missing-preload/src/entry.ts")
                .to_str()
                .unwrap()
        ),
        ["unit/sample.test.ts"]
    );
}

#[test]
fn mixed_runner_setup_scopes_isolate_both_nesting_orders() {
    let bun_outer = fixture("runtime-mixed-setup");
    assert_eq!(
        dependent_files(&bun_outer, "bootstrap.ts"),
        ["unit/shared.test.ts"]
    );
    assert_eq!(
        dependent_files(&bun_outer, "unit/setup.ts"),
        ["unit/shared.test.ts"]
    );
    assert_eq!(
        selected_files(&plan(None, &bun_outer, "bootstrap.ts")),
        ["unit/shared.test.ts"]
    );

    let vitest_outer = fixture("runtime-mixed-setup-vitest-outer");
    assert_eq!(
        dependent_files(&vitest_outer, "vitest-setup.ts"),
        ["unit/shared.test.ts"]
    );
    assert_eq!(
        dependent_files(&vitest_outer, "bun-preload.ts"),
        ["unit/shared.test.ts"]
    );
    assert_eq!(
        selected_files(&plan(None, &vitest_outer, "vitest-setup.ts")),
        ["unit/shared.test.ts"]
    );
}

#[test]
fn same_runner_nested_bun_config_dominates_root_bun_config() {
    let root = fixture("runtime-nested-bun-dominance");
    assert_eq!(dependent_files(&root, "root-preload.ts"), ["root.test.ts"]);
    assert_eq!(
        dependent_files(&root, "unit-preload.ts"),
        ["unit/nested.test.ts"]
    );
}

#[test]
fn custom_conditions_null_clears_inherited_conditions_and_keeps_paths() {
    let root = fixture("conditional-runtime-null-reset");
    assert_eq!(
        dependent_files(&root, "kit/standard.ts"),
        ["cleared/main.ts"]
    );
    assert_eq!(
        dependent_files(&root, "kit/source.ts"),
        ["inherited/main.ts"]
    );
    assert_eq!(
        dependent_files(&root, "cleared/helper.ts"),
        ["cleared/main.ts"]
    );
}

#[test]
fn bun_resources_include_native_file_reads_and_exclude_unrelated_tests() {
    let root = fixture("bun-file-resource");
    let report = plan(Some("bun"), &root, "data.txt");
    assert_eq!(
        selected_files(&report),
        ["control.test.ts", "native.test.ts"]
    );
    for test in report["selected_tests"].as_array().unwrap() {
        assert_eq!(test["reasons"][0]["via"], serde_json::json!(["resource"]));
    }
    assert_eq!(report["fallback_triggered"], false);
}

#[test]
fn bun_resources_track_html_scripts_only_for_bundled_routes() {
    let root = fixture("bun-html-resource");
    assert!(selected_files(&plan(Some("bun"), &root, "ignored.ts")).is_empty());
    let report = plan(Some("bun"), &root, "client.ts");
    assert_eq!(selected_files(&report), ["site.test.ts"]);
    assert_eq!(
        report["selected_tests"][0]["reasons"][0]["via"][0],
        "resource"
    );
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(
        selected_files(&plan(Some("bun"), &root, "index.html")),
        ["raw.test.ts", "site.test.ts"]
    );
}

#[test]
fn bun_resources_use_imported_apis_and_local_script_url_paths() {
    let root = fixture("bun-resource-forms");
    for (changed, expected) in [
        ("data.txt", "file.test.ts"),
        ("client.ts", "imported.test.ts"),
        ("query.ts", "urls.test.ts"),
        ("fragment.ts", "urls.test.ts"),
    ] {
        let report = plan(Some("bun"), &root, changed);
        assert_eq!(selected_files(&report), [expected], "{changed}");
        assert_eq!(
            report["selected_tests"][0]["reasons"][0]["via"][0],
            "resource"
        );
        assert_eq!(report["warnings"], serde_json::json!([]));
    }
    assert!(selected_files(&plan(Some("bun"), &root, "remote.ts")).is_empty());
    for file in ["dynamic.test.ts", "node.test.ts"] {
        let report = plan(Some("bun"), &root, file);
        assert_eq!(report["warnings"][0]["type"], "dynamic-resource-path");
        assert_eq!(report["warnings"][0]["file"], file);
    }
}

#[test]
fn bun_resources_report_unavailable_html_in_plans_and_queries() {
    let root = fixture("bun-unavailable-page");
    let report = plan(Some("bun"), &root, "query.ts");
    assert_eq!(report["warnings"][0]["type"], "unreadable-html-bundle");
    assert_eq!(report["warnings"][0]["file"], "urls.test.ts");
    for (query, file) in [("dependencies", "urls.test.ts"), ("dependents", "query.ts")] {
        let output = run(&[
            query,
            "--root",
            root.to_str().unwrap(),
            file,
            "--relationship",
            "resource",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let graph: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(graph["diagnostics"][0]["kind"], "unreadable-source");
        assert_eq!(graph["diagnostics"][0]["file"], "urls.test.ts");
    }
}

#[test]
fn bun_path_ignore_patterns_prune_browser_specs() {
    let root = fixture("runtime-bun-ignore");
    let report = plan(Some("bun"), &root, "specs/size.ts");
    assert_eq!(selected_files(&report), ["specs/size.test.ts"]);
    let output = run(&[
        "impacted-checks",
        "specs/size.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let checks: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        checks["checks"][0]["files"],
        serde_json::json!(["specs/size.test.ts"])
    );
}

#[test]
fn bun_path_ignore_patterns_accepts_a_single_string() {
    let root = fixture("runtime-bun-ignore-single");
    let report = plan(Some("bun"), &root, "specs/size.ts");
    assert_eq!(selected_files(&report), ["specs/size.test.ts"]);
}
