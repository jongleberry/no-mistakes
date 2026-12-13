use super::*;
use crate::ts_resolver::{ImportResolver, TsConfig};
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
