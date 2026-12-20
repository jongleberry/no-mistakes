#[test]
fn workspace_fallback_resolution_candidates_include_deleted_conditional_exports() {
    let importer = PathBuf::from("/repo/apps/web/src/entry.ts");
    let bun_target = PathBuf::from("/repo/packages/core/bun.ts");
    let default_target = PathBuf::from("/repo/packages/core/default.ts");
    let visible = visible(std::slice::from_ref(&importer));
    let core = package(serde_json::json!({
        ".": {
            "bun": "./bun.ts",
            "default": "./default.ts"
        }
    }));
    let workspace = IndexedWorkspaceMap::from_packages(vec![core]);
    let resolver_config = config();
    let inner = ImportResolver::new(&resolver_config).with_visible(&visible);
    let fallback = WorkspaceFallbackResolver::new(&inner, &workspace, &visible);
    let default_candidates = fallback.resolution_candidates("@fixture/core", &importer);
    assert!(
        default_candidates.contains(&default_target),
        "{default_candidates:?}"
    );
    assert!(
        !default_candidates.contains(&bun_target),
        "{default_candidates:?}"
    );

    struct ConditionedInner<'a>(&'a ImportResolver<'a>, &'a [String]);
    impl ImportResolverFacade for ConditionedInner<'_> {
        fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
            self.0.resolve(specifier, importing_file)
        }
        fn custom_conditions(&self, _importer: &Path) -> &[String] {
            self.1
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
    let conditions = vec!["bun".to_string()];
    let conditioned_inner = ConditionedInner(&inner, &conditions);
    let conditioned = WorkspaceFallbackResolver::new(&conditioned_inner, &workspace, &visible);
    let bun_candidates = conditioned.resolution_candidates("@fixture/core", &importer);
    assert!(bun_candidates.contains(&bun_target), "{bun_candidates:?}");
    assert!(
        !bun_candidates.contains(&default_target),
        "{bun_candidates:?}"
    );
}
