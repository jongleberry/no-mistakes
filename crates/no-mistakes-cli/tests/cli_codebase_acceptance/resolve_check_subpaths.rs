//! Acceptance tests for symlinked `@types` (pnpm), inherited `types` via
//! `extends`, and `.json`/`.node`/`moduleSuffixes` installed-subpath probes.

use super::common::{fixture, run};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn check_in(project: &str, file: &str, tsconfig: Option<&str>) -> (Option<i32>, Value) {
    let root = fixture(project);
    let mut args = vec![
        "resolve-check",
        file,
        "--root",
        root.to_str().expect("utf8 root"),
        "--format",
        "json",
    ];
    if let Some(cfg) = tsconfig {
        args.extend(["--tsconfig", cfg]);
    }
    let output = run(&args);
    let report: Value = serde_json::from_slice(&output.stdout).expect("resolve-check JSON");
    (output.status.code(), report)
}

#[test]
fn symlinked_pnpm_types_roots_and_declarations_are_followed() {
    for cfg in [None, Some("tsconfig.star-types.json")] {
        let (code, report) = check_in("resolve-check-ambient-symlinks", "src/index.ts", cfg);
        assert_eq!(code, Some(1), "{cfg:?}: {report}");
        assert_eq!(
            report["unresolved"],
            json!(["canvas-kit/missing"]),
            "{cfg:?}: {report}"
        );
        assert!(report.get("warnings").is_none(), "{cfg:?}: {report}");
    }

    let (code, root_report) = check_in(
        "resolve-check-ambient-symlinks",
        "src/root-index.ts",
        Some("tsconfig.linked-root.json"),
    );
    assert_eq!(code, Some(1), "{root_report}");
    assert_eq!(
        root_report["unresolved"],
        json!(["canvas-kit/missing"]),
        "{root_report}"
    );
    assert!(root_report.get("warnings").is_none(), "{root_report}");
}

#[test]
fn inherited_types_resolve_from_child_dir_and_type_roots_from_declaring_dir() {
    let (code, report) = check_in(
        "resolve-check-ambient-extends-types",
        "packages/app/src/index.ts",
        Some("packages/app/tsconfig.json"),
    );
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(
        report["unresolved"],
        json!(["canvas-kit/missing"]),
        "{report}"
    );
    assert!(report.get("warnings").is_none(), "{report}");

    let (code, roots) = check_in(
        "resolve-check-ambient-extends-types",
        "packages/app/src/roots.ts",
        Some("packages/app/tsconfig.roots.json"),
    );
    assert_eq!(code, Some(1), "{roots}");
    assert_eq!(
        roots["unresolved"],
        json!(["canvas-kit/missing"]),
        "{roots}"
    );
    assert!(roots.get("warnings").is_none(), "{roots}");
}

#[test]
fn disk_probes_handle_json_node_module_suffixes_and_null_exports() {
    let (code, valid) = check_in("resolve-check-subpath-disk-probes", "src/valid.ts", None);
    assert_eq!(code, Some(0), "{valid}");
    assert_eq!(valid["allResolve"], true, "{valid}");

    let (code, broken) = check_in("resolve-check-subpath-disk-probes", "src/broken.ts", None);
    assert_eq!(code, Some(1), "{broken}");
    let unresolved: BTreeSet<&str> = broken["unresolved"]
        .as_array()
        .expect("unresolved array")
        .iter()
        .map(|value| value.as_str().expect("string specifier"))
        .collect();
    assert_eq!(
        unresolved,
        BTreeSet::from([
            "addon-pkg/addon",
            "addon-pkg/missing",
            "json-pkg/missing",
            "suffix-pkg/Missing",
        ]),
        "{broken}"
    );

    let (code, esm) = check_in(
        "resolve-check-subpath-disk-probes",
        "src/esm.mts",
        Some("tsconfig.nodenext.json"),
    );
    assert_eq!(code, Some(1), "{esm}");
    assert_eq!(esm["unresolved"], json!(["json-pkg/data"]), "{esm}");
}

#[test]
fn broken_nested_type_manifest_warns_and_stays_external() {
    let (code, report) = check_in(
        "resolve-check-ambient-edges",
        "bad-nested/index.ts",
        Some("tsconfig.bad-nested-manifest.json"),
    );
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["allResolve"], true, "{report}");
    assert_eq!(
        report["warnings"][0]["file"],
        json!("node_modules/subpath-pkg/bad-nested/package.json"),
        "{report}"
    );
}

#[test]
fn dangling_project_and_type_root_links_do_not_hide_a_missing_subpath() {
    let (code, report) = check_in("resolve-check-dangling", "src/index.ts", None);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["unresolved"], json!(["ink/missing"]), "{report}");
    assert!(report.get("warnings").is_none(), "{report}");
}
