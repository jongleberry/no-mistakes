use super::*;
use crate::workspace_resolution::{IndexedWorkspaceMap, WorkspaceMap, WorkspacePackage};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[path = "custom_conditions_tests/resolver_tests.rs"]
mod resolver_cases;

fn fixture_root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/resolve-custom-conditions/fixture"),
    )
}

fn reef_workspace(root: &Path) -> IndexedWorkspaceMap {
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("package.json")).unwrap()).unwrap();
    let root_pkg = WorkspacePackage {
        name: "reef".to_owned(),
        dir: root.to_path_buf(),
        entry: None,
        exports: manifest.get("exports").cloned(),
        imports: manifest.get("imports").cloned(),
    };
    IndexedWorkspaceMap::new(
        WorkspaceMap::from_packages(Vec::new()).with_root_package(Some(root_pkg)),
        HashSet::new(),
        BTreeMap::new(),
    )
}

fn fixture_visible(root: &Path) -> Vec<PathBuf> {
    [
        "package.json",
        "tsconfig.json",
        "tsconfig.no-conditions.json",
        "base-alpha.json",
        "clear-null.json",
        "clear-empty.json",
        "tide.ts",
        "alpha.ts",
        "beta.ts",
        "fallback.ts",
        "reader.cts",
        "barrel.ts",
        "inherited/tsconfig.json",
        "inherited/entry.ts",
        "replaced/tsconfig.json",
        "replaced/entry.ts",
        "cleared-null/tsconfig.json",
        "cleared-null/entry.ts",
        "cleared-empty/tsconfig.json",
        "cleared-empty/entry.ts",
        "extends-array-clear/tsconfig.json",
        "extends-array-clear/entry.ts",
        "order/tsconfig.json",
        "order/entry.ts",
        "mode-node16/tsconfig.json",
        "mode-node16/entry.ts",
        "mode-node10/tsconfig.json",
        "mode-node10/entry.ts",
        "mode-classic/tsconfig.json",
        "mode-classic/entry.ts",
        "mode-implicit-amd/tsconfig.json",
        "mode-implicit-amd/entry.ts",
        "mode-implicit-bundler/tsconfig.json",
        "mode-implicit-bundler/entry.ts",
        "mode-downgraded/tsconfig.json",
        "mode-downgraded/entry.ts",
    ]
    .into_iter()
    .map(|rel| normalize_path(&root.join(rel)))
    .collect()
}

#[test]
fn custom_conditions_enabled_matches_typescript_6_modes() {
    for (module, resolution, expected) in [
        (None, Some("bundler"), true),
        (None, Some("Bundler"), true),
        (None, Some("node16"), true),
        (None, Some("Node16"), true),
        (None, Some("nodenext"), true),
        (None, Some("NodeNext"), true),
        (Some("ESNext"), Some("node10"), false),
        (Some("CommonJS"), Some("node"), false),
        (Some("ESNext"), Some("classic"), false),
        (Some("NodeNext"), None, true),
        (Some("Node16"), None, true),
        (Some("Node18"), None, true),
        (Some("Node20"), None, true),
        (Some("ESNext"), None, true),
        (Some("CommonJS"), None, true),
        (Some("Preserve"), None, true),
        (None, None, true),
        (Some("None"), None, false),
        (Some("AMD"), None, false),
        (Some("UMD"), None, false),
        (Some("System"), None, false),
    ] {
        assert_eq!(
            custom_conditions_enabled(module, resolution),
            expected,
            "module={module:?} resolution={resolution:?}"
        );
    }
}

#[test]
fn load_tsconfig_with_options_tracks_inheritance_clearing_and_mode_gating() {
    let root = fixture_root();
    let cases: &[(&str, &[&str])] = &[
        ("tsconfig.json", &["development"]),
        ("tsconfig.no-conditions.json", &[]),
        ("inherited/tsconfig.json", &["alpha"]),
        ("replaced/tsconfig.json", &["beta"]),
        ("cleared-null/tsconfig.json", &[]),
        ("cleared-empty/tsconfig.json", &[]),
        ("extends-array-clear/tsconfig.json", &[]),
        ("order/tsconfig.json", &["beta", "alpha"]),
        ("mode-node16/tsconfig.json", &["alpha"]),
        ("mode-node10/tsconfig.json", &[]),
        ("mode-classic/tsconfig.json", &[]),
        ("mode-implicit-amd/tsconfig.json", &[]),
        ("mode-implicit-bundler/tsconfig.json", &["alpha"]),
        ("mode-downgraded/tsconfig.json", &[]),
        ("packages/kelp/tsconfig.json", &["@kelp/source"]),
    ];
    for (config, expected) in cases {
        let loaded = load_tsconfig_with_options(&root.join(config), None)
            .unwrap_or_else(|err| panic!("{config}: {err:#}"));
        let actual: Vec<&str> = loaded
            .custom_conditions
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(actual.as_slice(), *expected, "{config}");
    }
    let err = load_tsconfig_with_options(&root.join("tsconfig.invalid-conditions.json"), None)
        .expect_err("invalid customConditions must fail");
    assert!(err.to_string().contains("customConditions"), "{err:#}");
}

#[test]
fn condition_options_overlay_and_ignore_non_string_modes() {
    let mut base = ConditionOptions::default();
    base.read(
        &serde_json::json!({
            "compilerOptions": {
                "module": "NodeNext",
                "moduleResolution": "NodeNext",
                "customConditions": ["alpha"]
            }
        }),
        Path::new("/repo/base.json"),
    )
    .unwrap();
    assert_eq!(base.effective_conditions(), ["alpha"]);

    let mut invalid_mode = base.clone();
    invalid_mode
        .read(
            &serde_json::json!({
                "compilerOptions": { "module": 123, "moduleResolution": false }
            }),
            Path::new("/repo/child.json"),
        )
        .unwrap();
    assert_eq!(invalid_mode.effective_conditions(), ["alpha"]);

    let mut cleared_mode = base.clone();
    cleared_mode
        .read(
            &serde_json::json!({
                "compilerOptions": { "module": "amd", "moduleResolution": null }
            }),
            Path::new("/repo/child.json"),
        )
        .unwrap();
    assert!(cleared_mode.effective_conditions().is_empty());
}
