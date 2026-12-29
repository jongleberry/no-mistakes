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
        "packages/types-versions/types.ts",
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
