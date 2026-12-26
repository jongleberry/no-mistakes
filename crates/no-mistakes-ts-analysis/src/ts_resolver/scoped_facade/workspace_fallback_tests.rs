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

#[test]
fn facade_mapped_prefix_paths_delegates_grouped_entries_and_clean_twin_is_empty() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/tsconfig/prefix-alias-facade");
    let aliased_root = fixture.join("aliased");
    let clean_root = fixture.join("clean");
    let aliased_cfg_path = aliased_root.join("tsconfig.json");
    let clean_cfg_path = clean_root.join("tsconfig.json");
    let aliased_cfg = crate::ts_resolver::load_tsconfig(&aliased_cfg_path).unwrap();
    let clean_cfg = crate::ts_resolver::load_tsconfig(&clean_cfg_path).unwrap();
    let aliased_catalog =
        crate::ts_resolver::TsConfigCatalog::forced(&aliased_root, aliased_cfg.clone(), Some(aliased_cfg_path));
    let clean_catalog =
        crate::ts_resolver::TsConfigCatalog::forced(&clean_root, clean_cfg.clone(), Some(clean_cfg_path));
    let aliased_entry = aliased_root.join("src/entry.ts");
    let clean_entry = clean_root.join("src/entry.ts");
    let visible = visible(&[aliased_entry.clone(), clean_entry.clone()]);
    let workspace = IndexedWorkspaceMap::from_packages(vec![]);

    let aliased_legacy = ImportResolver::new(&aliased_cfg).with_visible(&visible);
    let aliased_scoped = ScopedImportResolver::unbounded(&aliased_catalog);
    let aliased_fallback = WorkspaceFallbackResolver::new(&aliased_scoped, &workspace, &visible);

    let mut expected = vec![
        vec![(
            crate::ts_resolver::normalize_path(&aliased_root.join("src/button.tsx")),
            false,
        )],
        vec![
            (
                crate::ts_resolver::normalize_path(&aliased_root.join("src/icons")),
                true,
            ),
            (
                crate::ts_resolver::normalize_path(&aliased_root.join("fallback/icons")),
                true,
            ),
        ],
        vec![(
            crate::ts_resolver::normalize_path(&aliased_root.join("src/badge-dir")),
            true,
        )],
    ];
    expected.sort();

    for facade in [
        &aliased_legacy as &dyn ImportResolverFacade,
        &aliased_scoped as &dyn ImportResolverFacade,
        &aliased_fallback as &dyn ImportResolverFacade,
    ] {
        let mut actual = facade.mapped_prefix_paths("@widgets/", &aliased_entry);
        actual.sort();
        assert_eq!(actual, expected);
    }

    let clean_legacy = ImportResolver::new(&clean_cfg).with_visible(&visible);
    let clean_scoped = ScopedImportResolver::unbounded(&clean_catalog);
    let clean_fallback = WorkspaceFallbackResolver::new(&clean_scoped, &workspace, &visible);
    for facade in [
        &clean_legacy as &dyn ImportResolverFacade,
        &clean_scoped as &dyn ImportResolverFacade,
        &clean_fallback as &dyn ImportResolverFacade,
    ] {
        assert!(facade.mapped_prefix_paths("@widgets/", &clean_entry).is_empty());
    }

    struct DefaultPrefixFacade<'a>(&'a ImportResolver<'a>);
    impl ImportResolverFacade for DefaultPrefixFacade<'_> {
        fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
            self.0.resolve(specifier, importing_file)
        }
        fn resolution_candidates(
            &self,
            specifier: &str,
            importing_file: &Path,
        ) -> BTreeSet<PathBuf> {
            self.0.resolution_candidates(specifier, importing_file)
        }
        fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
            self.0.visible_files()
        }
        fn classify_import(
            &self,
            specifier: &str,
            importing_file: &Path,
            workspace: &IndexedWorkspaceMap,
            visible_files: &dyn VisiblePathLookup,
            kind: ImportKind,
        ) -> ImportClassification {
            self.0
                .classify_import(specifier, importing_file, workspace, visible_files, kind)
        }
        fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
            self.0.matches_paths_alias(specifier, importing_file)
        }
    }
    let default_inner = DefaultPrefixFacade(&aliased_legacy);
    let default_wrapped = WorkspaceFallbackResolver::new(&default_inner, &workspace, &visible);
    assert!(
        default_wrapped
            .mapped_prefix_paths("@widgets/", &aliased_entry)
            .is_empty()
    );
}

include!("workspace_fallback_tests/candidates.rs");
