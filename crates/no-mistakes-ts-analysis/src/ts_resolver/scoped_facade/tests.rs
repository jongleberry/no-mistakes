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
        assert!(facade
            .mapped_prefix_paths("@widgets/", &clean_entry)
            .is_empty());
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
    assert!(default_wrapped
        .mapped_prefix_paths("@widgets/", &aliased_entry)
        .is_empty());
}

#[test]
fn facade_matches_only_catchall_paths_alias_across_implementations() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/tsconfig/catchall-paths-facade");
    let workspace = IndexedWorkspaceMap::from_packages(vec![]);
    let load = |name: &str| {
        let root = fixture.join(name);
        let cfg_path = root.join("tsconfig.json");
        let cfg = crate::ts_resolver::load_tsconfig(&cfg_path).unwrap();
        let catalog =
            crate::ts_resolver::TsConfigCatalog::forced(&root, cfg.clone(), Some(cfg_path));
        let entry = root.join("src/entry.ts");
        (cfg, catalog, entry)
    };
    let (catchall_cfg, catchall_cat, catchall_entry) = load("catchall");
    let (mixed_cfg, mixed_cat, mixed_entry) = load("explicit-and-catchall");
    let (clean_cfg, clean_cat, clean_entry) = load("clean");
    let visible: crate::fx::PathSet = [
        catchall_entry.clone(),
        mixed_entry.clone(),
        clean_entry.clone(),
    ]
    .into_iter()
    .collect();

    let check_all = |cfg: &crate::ts_resolver::TsConfig,
                     catalog: &crate::ts_resolver::TsConfigCatalog,
                     entry: &Path,
                     specifier: &str,
                     expected: bool| {
        let legacy = ImportResolver::new(cfg).with_visible(&visible);
        let scoped = ScopedImportResolver::unbounded(catalog);
        let fallback = WorkspaceFallbackResolver::new(&scoped, &workspace, &visible);
        let proj_scoped = crate::ts_resolver::ProjectImportResolver::Scoped(Box::new(
            ScopedImportResolver::unbounded(catalog),
        ));
        let proj_legacy = crate::ts_resolver::ProjectImportResolver::Legacy(
            ImportResolver::new(cfg).with_visible(&visible),
        );
        for facade in [
            &legacy as &dyn ImportResolverFacade,
            &scoped as &dyn ImportResolverFacade,
            &fallback as &dyn ImportResolverFacade,
            &proj_scoped as &dyn ImportResolverFacade,
            &proj_legacy as &dyn ImportResolverFacade,
        ] {
            assert_eq!(
                facade.matches_only_catchall_paths_alias(specifier, entry),
                expected,
                "specifier={specifier} entry={}",
                entry.display()
            );
        }
    };

    check_all(
        &catchall_cfg,
        &catchall_cat,
        &catchall_entry,
        "/plugins/x",
        true,
    );
    check_all(&mixed_cfg, &mixed_cat, &mixed_entry, "/plugins/x", true);
    check_all(&mixed_cfg, &mixed_cat, &mixed_entry, "/@/x", false);
    check_all(&clean_cfg, &clean_cat, &clean_entry, "/plugins/x", false);

    struct DefaultFacade<'a>(&'a ImportResolver<'a>);
    impl ImportResolverFacade for DefaultFacade<'_> {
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
    let catchall_legacy = ImportResolver::new(&catchall_cfg).with_visible(&visible);
    let default_inner = DefaultFacade(&catchall_legacy);
    let default_wrapped = WorkspaceFallbackResolver::new(&default_inner, &workspace, &visible);
    assert!(!default_inner.matches_only_catchall_paths_alias("/plugins/x", &catchall_entry));
    assert!(!default_wrapped.matches_only_catchall_paths_alias("/plugins/x", &catchall_entry));
}

#[test]
fn visit_unresolved_candidates_applies_nodenext_require_across_facades() {
    let root = crate::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/gitignore/generated-sources-node16-cjs"),
    );
    let cfg_path = root.join("tsconfig.json");
    let cfg = crate::ts_resolver::load_tsconfig(&cfg_path).unwrap();
    let catalog = crate::ts_resolver::TsConfigCatalog::forced(&root, cfg.clone(), Some(cfg_path));
    let cjs_file = root.join("src/cjs-reader.ts");
    let esm_file = root.join("src/esm-reader.mts");
    let visible: crate::fx::PathSet = [cjs_file.clone(), esm_file.clone()].into_iter().collect();
    let dual_dir = root.join("packages/dual");
    let dual_manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dual_dir.join("package.json")).unwrap())
            .unwrap();
    let workspace =
        IndexedWorkspaceMap::from_packages(vec![crate::workspace_resolution::WorkspacePackage {
            name: "@fixture/dual".to_owned(),
            dir: dual_dir,
            entry: None,
            exports: dual_manifest.get("exports").cloned(),
            imports: None,
        }]);

    let legacy = ImportResolver::new_with_mode(&cfg, Some("nodenext")).with_visible(&visible);
    let scoped = ScopedImportResolver::from_visible(&catalog, &visible);
    let proj_scoped = crate::ts_resolver::ProjectImportResolver::Scoped(Box::new(
        ScopedImportResolver::from_visible(&catalog, &visible),
    ));
    let proj_legacy = crate::ts_resolver::ProjectImportResolver::Legacy(
        ImportResolver::new_with_mode(&cfg, Some("nodenext")).with_visible(&visible),
    );
    let expected_cjs =
        crate::ts_resolver::normalize_path(&root.join("packages/dual/src/gql/cjs.cjs"));
    let expected_esm =
        crate::ts_resolver::normalize_path(&root.join("packages/dual/src/gql/esm.mjs"));

    for facade in [
        &legacy as &dyn ImportResolverFacade,
        &scoped as &dyn ImportResolverFacade,
        &proj_scoped as &dyn ImportResolverFacade,
        &proj_legacy as &dyn ImportResolverFacade,
    ] {
        let mut cjs_hits = Vec::new();
        facade.visit_unresolved_candidates(
            &cjs_file,
            &[("@fixture/dual", ImportKind::Static)],
            &workspace,
            &visible,
            &mut |path| cjs_hits.push(crate::ts_resolver::normalize_path(path)),
        );
        assert!(cjs_hits.contains(&expected_cjs), "{cjs_hits:?}");
        assert!(!cjs_hits.contains(&expected_esm), "{cjs_hits:?}");

        let mut esm_hits = Vec::new();
        facade.visit_unresolved_candidates(
            &esm_file,
            &[("@fixture/dual", ImportKind::Static)],
            &workspace,
            &visible,
            &mut |path| esm_hits.push(crate::ts_resolver::normalize_path(path)),
        );
        assert!(esm_hits.contains(&expected_esm), "{esm_hits:?}");
        assert!(!esm_hits.contains(&expected_cjs), "{esm_hits:?}");
    }
}
