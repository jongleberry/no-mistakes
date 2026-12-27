use super::*;
use crate::workspace_resolution::{IndexedWorkspaceMap, WorkspaceMap, WorkspacePackage};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[path = "custom_conditions_tests/malformed_cases.rs"]
mod malformed_cases;
#[path = "custom_conditions_tests/resolver_cases.rs"]
mod resolver_cases;
#[path = "custom_conditions_tests/type_require_cases.rs"]
mod type_require_cases;

fn fixture_path(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}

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
        "tide-types.d.ts",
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
        let mode = no_mistakes_ts_facts::module_resolution::effective_mode(module, resolution);
        assert_eq!(
            resolution_supports_custom_conditions(Some(mode)),
            expected,
            "module={module:?} resolution={resolution:?}"
        );
    }
    assert!(!resolution_supports_custom_conditions(None));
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
    let invalid = load_tsconfig_with_options(
        &fixture_path(&root, "tsconfig.invalid-conditions.json"),
        None,
    )
    .expect("malformed customConditions must count as unset");
    assert!(invalid.custom_conditions.is_empty());
    assert_eq!(invalid.config.paths.len(), 1);
    assert_eq!(invalid.config.paths[0].0, "@alias/*");
}

#[test]
fn read_custom_conditions_handles_absent_null_empty_and_invalid_values() {
    assert_eq!(read_custom_conditions(&serde_json::json!({})), None);
    assert_eq!(
        read_custom_conditions(&serde_json::json!({ "compilerOptions": {} })),
        None
    );
    for unset in [
        serde_json::json!(null),
        serde_json::json!([]),
        serde_json::json!("alpha"),
        serde_json::json!(["alpha", 1]),
        serde_json::json!([123]),
        serde_json::json!({ "alpha": true }),
    ] {
        assert_eq!(
            read_custom_conditions(&serde_json::json!({
                "compilerOptions": { "customConditions": unset }
            })),
            Some(Vec::new()),
            "{unset}"
        );
    }
    assert_eq!(
        read_custom_conditions(&serde_json::json!({
            "compilerOptions": { "customConditions": ["alpha"] }
        })),
        Some(vec!["alpha".to_owned()])
    );

    let mut emit = EmitOptions::default();
    emit.read(&serde_json::json!({
        "compilerOptions": { "module": "ESNext", "moduleResolution": "node10" }
    }));
    assert!(!resolution_supports_custom_conditions(
        emit.resolution_mode()
    ));
    emit.read(&serde_json::json!({
        "compilerOptions": { "moduleResolution": null }
    }));
    assert!(resolution_supports_custom_conditions(
        emit.resolution_mode()
    ));
}
