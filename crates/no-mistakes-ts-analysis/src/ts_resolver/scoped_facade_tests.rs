use super::*;
use crate::workspace_resolution::IndexedWorkspaceMap;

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
    let aliased_catalog = crate::ts_resolver::TsConfigCatalog::forced(
        &aliased_root,
        aliased_cfg.clone(),
        Some(aliased_cfg_path),
    );
    let clean_catalog = crate::ts_resolver::TsConfigCatalog::forced(
        &clean_root,
        clean_cfg.clone(),
        Some(clean_cfg_path),
    );
    let aliased_entry = aliased_root.join("src/entry.ts");
    let clean_entry = clean_root.join("src/entry.ts");
    let visible: crate::fx::PathSet = [aliased_entry.clone(), clean_entry.clone()]
        .into_iter()
        .collect();
    let workspace = IndexedWorkspaceMap::from_packages(vec![]);

    let aliased_legacy = ImportResolver::new(&aliased_cfg).with_visible(&visible);
    let aliased_scoped = ScopedImportResolver::unbounded(&aliased_catalog);
    let aliased_fallback = WorkspaceFallbackResolver::new(&aliased_scoped, &workspace, &visible);

    let mut expected = vec![
        MappedPrefixEntry {
            exact: true,
            targets: vec![(
                crate::ts_resolver::normalize_path(&aliased_root.join("src/button.tsx")),
                false,
            )],
        },
        MappedPrefixEntry {
            exact: false,
            targets: vec![
                (
                    crate::ts_resolver::normalize_path(&aliased_root.join("src/icons")),
                    true,
                ),
                (
                    crate::ts_resolver::normalize_path(&aliased_root.join("fallback/icons")),
                    true,
                ),
            ],
        },
        MappedPrefixEntry {
            exact: true,
            targets: vec![(
                crate::ts_resolver::normalize_path(&aliased_root.join("src/badge-dir")),
                true,
            )],
        },
    ];
    expected.sort_by(|a, b| a.targets.cmp(&b.targets));

    for facade in [
        &aliased_legacy as &dyn ImportResolverFacade,
        &aliased_scoped as &dyn ImportResolverFacade,
        &aliased_fallback as &dyn ImportResolverFacade,
    ] {
        let mut actual = facade.mapped_prefix_paths("@widgets/", &aliased_entry);
        actual.sort_by(|a, b| a.targets.cmp(&b.targets));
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
        assert!(
            facade
                .mapped_prefix_paths("@widgets/", &clean_entry)
                .is_empty()
        );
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
