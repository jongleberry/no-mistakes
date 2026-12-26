use super::*;
use crate::workspace_resolution::{
    IndexedWorkspaceMap, WorkspaceLoadKind, WorkspaceMap, WorkspacePackage,
};
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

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

#[test]
fn import_resolver_custom_conditions_keep_raw_cache_and_separate_classifications() {
    let root = fixture_root();
    let workspace = reef_workspace(&root);
    let visible: crate::fx::PathSet = fixture_visible(&root).into_iter().collect();
    let loaded = load_tsconfig_with_options(&root.join("tsconfig.json"), None).unwrap();
    let importer = root.join("reader.cts");
    let shared_cache = ImportResolutionCache::default();

    let with_dev = ImportResolver::new(&loaded.config)
        .with_visible(&visible)
        .with_custom_conditions(&loaded.custom_conditions);
    assert_eq!(
        with_dev.resolve("./tide.ts", &importer),
        Some(root.join("tide.ts"))
    );
    let cached_len = with_dev.cache_len();
    let with_same = with_dev.with_custom_conditions(&["development".to_owned()]);
    assert_eq!(with_same.cache_len(), cached_len);
    assert_eq!(
        ImportResolverFacade::custom_conditions(&with_same, &importer),
        ["development"]
    );

    let without_conditions = ImportResolver::new(&loaded.config).with_visible(&visible);
    let dev_class = with_same.classify_with_cache(
        "reef/tide",
        &importer,
        &workspace,
        &visible,
        ImportKind::Static,
        Some(&shared_cache),
    );
    let plain_class = without_conditions.classify_with_cache(
        "reef/tide",
        &importer,
        &workspace,
        &visible,
        ImportKind::Static,
        Some(&shared_cache),
    );
    assert_eq!(
        dev_class.workspace_path(),
        Some(root.join("tide.ts").as_path())
    );
    assert_eq!(plain_class.workspace_path(), None);
    assert_eq!(shared_cache.classification_count(), 2);

    let mut visible_without_alpha = visible.clone();
    visible_without_alpha.remove(&root.join("alpha.ts"));
    let mut visited_without = Vec::new();
    without_conditions.visit_unresolved_candidates(
        "reef/only-alpha",
        &importer,
        &workspace,
        &visible_without_alpha,
        ImportKind::Static,
        |path| visited_without.push(normalize_path(path)),
    );
    assert!(visited_without.is_empty(), "{visited_without:?}");

    let mut visited_with_alpha = Vec::new();
    let with_alpha = ImportResolver::new(&loaded.config)
        .with_visible(&visible_without_alpha)
        .with_custom_conditions(&["alpha".to_owned()]);
    with_alpha.visit_unresolved_candidates(
        "reef/only-alpha",
        &importer,
        &workspace,
        &visible_without_alpha,
        ImportKind::Static,
        |path| visited_with_alpha.push(normalize_path(path)),
    );
    assert!(
        visited_with_alpha.contains(&root.join("alpha.ts")),
        "{visited_with_alpha:?}"
    );

    assert!(workspace.imports_external_package_with_conditions(
        "#beacon",
        &importer,
        WorkspaceLoadKind::Require,
        &["development".to_owned()],
    ));
    assert!(!workspace.imports_external_package_with_conditions(
        "#beacon",
        &importer,
        WorkspaceLoadKind::Require,
        &[],
    ));
}

#[test]
fn catalog_and_owned_resolver_gate_custom_conditions_by_resolution_mode() {
    let root = fixture_root();
    let workspace = reef_workspace(&root);
    let visible = fixture_visible(&root);
    let visible_set: crate::fx::PathSet = visible.iter().cloned().collect();
    let candidate_roots: Vec<PathBuf> = [
        ".",
        "inherited",
        "replaced",
        "cleared-null",
        "cleared-empty",
        "extends-array-clear",
        "order",
        "mode-node16",
        "mode-node10",
        "mode-classic",
        "mode-implicit-amd",
        "mode-implicit-bundler",
        "mode-downgraded",
    ]
    .into_iter()
    .map(|rel| normalize_path(&root.join(rel)))
    .collect();
    let catalog = TsConfigCatalog::from_visible(&root, &candidate_roots, &visible);
    let scoped = ScopedImportResolver::from_visible(&catalog, &visible_set);

    for (file, expected) in [
        ("inherited/entry.ts", &["alpha"][..]),
        ("replaced/entry.ts", &["beta"][..]),
        ("cleared-null/entry.ts", &[][..]),
        ("cleared-empty/entry.ts", &[][..]),
        ("extends-array-clear/entry.ts", &[][..]),
        ("order/entry.ts", &["beta", "alpha"][..]),
        ("mode-node16/entry.ts", &["alpha"][..]),
        ("mode-node10/entry.ts", &[][..]),
        ("mode-classic/entry.ts", &[][..]),
        ("mode-implicit-amd/entry.ts", &[][..]),
        ("mode-implicit-bundler/entry.ts", &["alpha"][..]),
        ("mode-downgraded/entry.ts", &[][..]),
    ] {
        let importer = root.join(file);
        let actual: Vec<&str> = scoped
            .custom_conditions(&importer)
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(actual.as_slice(), expected, "{file}");
        let index = catalog.resolver_scope_index_for(&importer);
        let owned = catalog.owned_resolver_at(index);
        let owned_actual: Vec<&str> = owned
            .custom_conditions()
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(owned_actual.as_slice(), expected, "owned {file}");
    }

    let forced_alpha = TsConfigCatalog::forced(
        &root,
        load_tsconfig(&root.join("base-alpha.json")).unwrap(),
        Some(root.join("base-alpha.json")),
    );
    let forced_node10 = TsConfigCatalog::forced(
        &root,
        load_tsconfig(&root.join("mode-node10/tsconfig.json")).unwrap(),
        Some(root.join("mode-node10/tsconfig.json")),
    );
    let legacy_alpha = ProjectImportResolver::Legacy(
        ImportResolver::new(forced_alpha.fixed_config().unwrap())
            .with_custom_conditions(&["alpha".to_owned()]),
    );
    assert_eq!(
        legacy_alpha.custom_conditions(&root.join("mode-node10/entry.ts")),
        ["alpha"]
    );
    assert_eq!(
        ScopedImportResolver::unbounded(&forced_alpha)
            .custom_conditions(&root.join("mode-node10/entry.ts")),
        ["alpha"]
    );
    assert!(ScopedImportResolver::unbounded(&forced_node10)
        .custom_conditions(&root.join("mode-node10/entry.ts"))
        .is_empty());

    let resolved = scoped.classify_import(
        "reef/only-alpha",
        &root.join("mode-node10/entry.ts"),
        &workspace,
        &visible_set,
        ImportKind::Static,
    );
    assert_eq!(resolved.workspace_path(), None);

    let fallback = scoped.classify_import(
        "reef/order-ab",
        &root.join("mode-node10/entry.ts"),
        &workspace,
        &visible_set,
        ImportKind::Static,
    );
    assert_eq!(
        fallback.workspace_path(),
        Some(root.join("fallback.ts").as_path())
    );
}
