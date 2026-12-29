use super::*;
use crate::ts_resolver::{ImportResolutionCache, ImportResolver, TsConfig};
use crate::workspace_resolution::{IndexedWorkspaceMap, WorkspacePackage};
use std::path::PathBuf;

fn config() -> TsConfig {
    TsConfig {
        dir: PathBuf::from("/repo/apps/web"),
        paths: vec![(
            "@alias/*".to_string(),
            vec!["src/aliased/*".to_string()],
        )],
        paths_dir: PathBuf::from("/repo/apps/web"),
        base_url: None,
    }
}

fn visible(paths: &[PathBuf]) -> crate::fx::PathSet {
    paths.iter().cloned().collect()
}

fn package(exports: serde_json::Value) -> WorkspacePackage {
    WorkspacePackage {
        name: "@fixture/core".to_string(),
        dir: PathBuf::from("/repo/packages/core"),
        entry: None,
        exports: Some(exports),
        imports: None,
    }
}

#[test]
fn workspace_fallback_selects_the_matching_conditional_export_for_each_load_kind() {
    let importer = PathBuf::from("/repo/apps/web/src/entry.ts");
    let import_entry = PathBuf::from("/repo/packages/core/esm.ts");
    let require_entry = PathBuf::from("/repo/packages/core/cjs.cjs");
    let feature_import = PathBuf::from("/repo/packages/core/feature.mts");
    let feature_require = PathBuf::from("/repo/packages/core/feature.cts");
    let visible = visible(&[
        importer.clone(),
        import_entry.clone(),
        require_entry.clone(),
        feature_import.clone(),
        feature_require.clone(),
    ]);
    let config = config();
    let inner = ImportResolver::new(&config).with_visible(&visible);
    let mut core = package(serde_json::json!({
        ".": {
            "import": "./esm.ts",
            "require": "./cjs.cjs"
        },
        "./feature": {
            "import": "./feature.mts",
            "require": "./feature.cts"
        }
    }));
    core.entry = Some(import_entry.clone());
    let workspace = IndexedWorkspaceMap::from_packages(vec![core]);
    let resolver = WorkspaceFallbackResolver::new(&inner, &workspace, &visible);

    assert_eq!(inner.resolve("@fixture/core", &importer), None);
    assert_eq!(
        resolver.resolve_for_load("@fixture/core", &importer, ImportKind::Static),
        Some(import_entry.clone())
    );
    assert_eq!(
        resolver.resolve("@fixture/core", &importer),
        Some(import_entry)
    );
    assert_eq!(
        resolver.resolve_for_load("@fixture/core", &importer, ImportKind::Require),
        Some(require_entry)
    );
    assert_eq!(
        resolver.resolve_for_load("@fixture/core/feature", &importer, ImportKind::Static),
        Some(feature_import)
    );
    assert_eq!(
        resolver.resolve_for_load("@fixture/core/feature", &importer, ImportKind::Require),
        Some(feature_require)
    );
}

#[test]
fn workspace_fallback_delegates_resolver_metadata_and_classification() {
    let importer = PathBuf::from("/repo/apps/web/src/entry.ts");
    let sibling = PathBuf::from("/repo/apps/web/src/sibling.ts");
    let visible = visible(&[importer.clone(), sibling.clone()]);
    let config = config();
    let inner = ImportResolver::new(&config).with_visible(&visible);
    let workspace = IndexedWorkspaceMap::from_packages(vec![]);
    let resolver = WorkspaceFallbackResolver::new(&inner, &workspace, &visible);

    assert_eq!(
        resolver.resolution_candidates("./sibling", &importer),
        inner.resolution_candidates("./sibling", &importer)
    );
    assert!(resolver.visible_files().is_some());
    assert!(
        resolver
            .workspace_visible_files()
            .is_some_and(|lookup| lookup.contains_visible(&sibling))
    );
    assert!(resolver.matches_paths_alias("@alias/module", &importer));

    let classified = resolver.classify_import(
        "./sibling",
        &importer,
        &workspace,
        &visible,
        ImportKind::Static,
    );
    assert_eq!(classified.resolver_path(), Some(sibling.as_path()));
}

#[test]
fn workspace_fallback_forwards_verbatim_module_syntax() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/tsconfig/verbatim-module-syntax");
    let path = root.join("tsconfig.json");
    let config = crate::ts_resolver::load_tsconfig(&path).unwrap();
    let catalog = crate::ts_resolver::TsConfigCatalog::forced(&root, config, Some(path));
    let inner = ScopedImportResolver::unbounded(&catalog);
    let visible = visible(&[]);
    let workspace = IndexedWorkspaceMap::from_packages(vec![]);
    let resolver = WorkspaceFallbackResolver::new(&inner, &workspace, &visible);

    assert!(resolver.verbatim_module_syntax(&root.join("src/entry.ts")));
}

#[test]
fn type_import_classification_is_cached_separately_and_uses_types_conditions() {
    let importer = PathBuf::from("/repo/apps/web/src/entry.ts");
    let runtime_entry = PathBuf::from("/repo/packages/core/runtime.ts");
    let types_entry = PathBuf::from("/repo/packages/core/types.d.ts");
    let visible = visible(&[importer.clone(), runtime_entry.clone(), types_entry.clone()]);
    let config = config();
    let inner = ImportResolver::new(&config).with_visible(&visible);
    let mut core = package(serde_json::json!({
        ".": {
            "import": {
                "types": "./types.d.ts"
            },
            "default": "./runtime.ts"
        }
    }));
    core.entry = Some(runtime_entry.clone());
    let workspace = IndexedWorkspaceMap::from_packages(vec![core]);
    let cache = ImportResolutionCache::default();

    let runtime = inner.classify_with_cache(
        "@fixture/core",
        &importer,
        &workspace,
        &visible,
        ImportKind::Static,
        Some(&cache),
    );
    let types = inner.classify_with_cache(
        "@fixture/core",
        &importer,
        &workspace,
        &visible,
        ImportKind::Type,
        Some(&cache),
    );
    let types_again = inner.classify_with_cache(
        "@fixture/core",
        &importer,
        &workspace,
        &visible,
        ImportKind::Type,
        Some(&cache),
    );

    assert_eq!(runtime.workspace_path(), Some(runtime_entry.as_path()));
    assert_eq!(types.workspace_path(), Some(types_entry.as_path()));
    assert_eq!(types_again.workspace_path(), Some(types_entry.as_path()));
    assert_eq!(cache.classification_count(), 2);
}

#[path = "workspace_fallback_tests/declaration_imports.rs"]
mod declaration_imports;

include!("workspace_fallback_tests/candidates.rs");
