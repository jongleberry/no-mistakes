use super::common::{file_paths, fixture, run_json};

fn dependency_paths(mode: &str) -> Vec<String> {
    let root = fixture("workspace-main-field").join(mode);
    let report = run_json(&root, &["dependencies", "main.ts"]);
    file_paths(&report)
}

fn assert_common_typescript_entries(paths: &[String]) {
    for expected in [
        "packages/main-only/index.js",
        "packages/both/index.js",
        "packages/types/types.d.ts",
        "packages/types-only/index.d.ts",
        "packages/main-fallback/index.js",
        "packages/types-versions/selected.d.ts",
        "packages/typings/typings.d.ts",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "missing {expected} in {paths:?}"
        );
    }
    for rejected in [
        "packages/both/other.js",
        "packages/module-only/other.js",
        "packages/types/other.js",
        "packages/main-fallback/other.js",
        "packages/exact-extensionless/exact",
        "packages/exact-extensionless/other.js",
        "packages/types-versions/types.d.ts",
        "packages/types-versions/other.js",
        "packages/typings/types.d.ts",
        "packages/typings/other.js",
    ] {
        assert!(
            !paths.iter().any(|path| path == rejected),
            "unexpected runtime module entry {rejected} in {paths:?}"
        );
    }
}

#[test]
fn workspace_package_entries_follow_typescript_bundler_resolution() {
    for mode in ["bundler", "node16", "nodenext"] {
        let paths = dependency_paths(mode);
        assert_common_typescript_entries(&paths);
        for expected in [
            "packages/exports-both/exported.js",
            "packages/exports-conditional/types.d.ts",
        ] {
            assert!(
                paths.iter().any(|path| path == expected),
                "{mode}: missing {expected} in {paths:?}"
            );
        }
        let (mode_types, other_types) = if mode == "bundler" {
            (
                "packages/exports-mode/import-types.d.ts",
                "packages/exports-mode/require-types.d.ts",
            )
        } else {
            (
                "packages/exports-mode/require-types.d.ts",
                "packages/exports-mode/import-types.d.ts",
            )
        };
        assert!(
            paths.iter().any(|path| path == mode_types),
            "{mode}: missing {mode_types} in {paths:?}"
        );
        for rejected in [
            "packages/exports-both/index.js",
            "packages/exports-conditional/esm.js",
            "packages/exports-conditional/cjs.js",
            "packages/exports-mode/esm.js",
            "packages/exports-mode/cjs.js",
            other_types,
        ] {
            assert!(
                !paths.iter().any(|path| path == rejected),
                "{mode}: unexpected non-TypeScript entry {rejected} in {paths:?}"
            );
        }
    }
}

#[test]
fn workspace_package_entries_follow_typescript_node10_resolution() {
    let paths = dependency_paths("node10");
    assert_common_typescript_entries(&paths);
    for expected in [
        "packages/exports-both/index.js",
        "packages/exports-conditional/index.js",
        "packages/exports-mode/index.js",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "missing {expected} in {paths:?}"
        );
    }
    for rejected in [
        "packages/exports-both/exported.js",
        "packages/exports-conditional/types.d.ts",
        "packages/exports-conditional/esm.js",
        "packages/exports-mode/import-types.d.ts",
        "packages/exports-mode/require-types.d.ts",
    ] {
        assert!(
            !paths.iter().any(|path| path == rejected),
            "unexpected exports-selected entry {rejected} in {paths:?}"
        );
    }
}

#[test]
fn bundler_uses_main_and_ignores_implicit_module_sync() {
    assert_eq!(
        dependency_paths("conditions"),
        ["packages/cedar/index.js", "plain.ts"]
    );
}

#[test]
fn require_keeps_the_node_module_sync_condition() {
    let root = fixture("workspace-main-field").join("conditions");
    let report = run_json(&root, &["resolve-check", "runtime.cts"]);
    assert_eq!(report["imports"][0]["resolved"], "sync.ts");
}

#[test]
fn later_null_preserves_an_existing_types_export() {
    let root = fixture("workspace-main-field").join("review");
    let report = run_json(&root, &["dependencies", "guarded.ts"]);
    assert_eq!(file_paths(&report), ["packages/guarded/index.d.ts"]);
}

#[test]
fn legacy_indexes_precede_javascript_files() {
    let root = fixture("workspace-main-field").join("review");
    let report = run_json(&root, &["dependencies", "legacy.ts"]);
    assert_eq!(
        file_paths(&report),
        [
            "packages/legacy/index.d.ts",
            "packages/legacy/lib/index.d.ts"
        ]
    );
}

fn findings(config: &str, rule: &str) -> Vec<serde_json::Value> {
    let root = fixture("workspace-main-field").join("review");
    let output = super::common::run_in(&root, &["check", "--config", config, "--json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["rule"] == rule)
        .cloned()
        .collect()
}

#[test]
fn flow_keeps_source_aliases_and_loads_runtime_registrars() {
    let results = findings("flow.yml", "playwright-test-flow");
    for file in [
        "tests/alias.spec.ts",
        "tests/dual.spec.ts",
        "tests/declared.spec.ts",
    ] {
        assert!(
            results.iter().any(|item| item["file"] == file),
            "{file}: {results:?}"
        );
    }
}

#[test]
fn flow_preserves_forbidden_workspace_dependencies() {
    let expected = findings("base.yml", "forbidden-dependencies");
    assert_eq!(expected.len(), 1, "{expected:?}");
    assert_eq!(expected[0]["target"], "packages/dual/main.js");
    assert_eq!(findings("flow.yml", "forbidden-dependencies"), expected);
}

#[test]
fn module_only_package_has_no_typescript_importers() {
    let root = fixture("workspace-main-field").join("bundler");
    let report = run_json(&root, &["importers", "packages/module-only/other.js"]);
    assert_eq!(report["directImporters"], serde_json::json!([]), "{report}");
}

#[test]
fn unbuilt_workspace_declarations_do_not_create_runner_alias_uncertainty() {
    for case in [
        "digest",
        "digest-declared",
        "digest-projects",
        "digest-projects-source",
    ] {
        let root = fixture("workspace-main-field").join(case);
        let report = run_json(&root, &["check"]);
        assert_eq!(report["rules"], serde_json::json!([]), "{case}: {report}");
        assert!(report.get("incomplete").is_none(), "{case}: {report}");
    }
}
