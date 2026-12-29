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

#[test]
fn local_target_resolves_module_declarations_and_disk_fallback() {
    let importer = PathBuf::from("/repo/apps/web/src/entry.ts");
    let esm_impl = PathBuf::from("/repo/apps/web/src/mod.mjs");
    let esm_decl = PathBuf::from("/repo/apps/web/src/mod.d.mts");
    let cjs_impl = PathBuf::from("/repo/apps/web/src/mod.cjs");
    let cjs_decl = PathBuf::from("/repo/apps/web/src/mod.d.cts");
    let visible = visible(&[
        importer.clone(),
        esm_impl.clone(),
        esm_decl.clone(),
        cjs_impl.clone(),
        cjs_decl.clone(),
    ]);
    let resolver_config = config();
    let resolver = ImportResolver::new(&resolver_config).with_visible(&visible);
    assert_eq!(
        resolver.resolve_for_load("./mod.mjs", &importer, ImportKind::Type),
        Some(esm_decl)
    );
    assert_eq!(
        resolver.resolve_for_load("./mod.cjs", &importer, ImportKind::Type),
        Some(cjs_decl)
    );

    let root =
        crate::ts_resolver::normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../test-cases/codebase-analysis/birch-ink/fixture",
        ));
    let disk_config = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let disk_resolver = ImportResolver::new(&disk_config);
    assert_eq!(
        disk_resolver.resolve_for_load("./ink.js", &root.join("ink.test.ts"), ImportKind::Type),
        Some(root.join("ink.d.ts"))
    );
}

#[test]
fn static_import_in_declaration_reads_the_adjacent_declaration() {
    let root =
        crate::ts_resolver::normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../test-cases/codebase-analysis/declared-box/fixture",
        ));
    let config = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let file = |name| no_mistakes_invocation::RepoPath::resolve_os_path(&root, name);
    let importer = file("box.d.ts");
    let target = file("unit.d.ts");
    let files = visible(&[importer.clone(), file("unit.js"), target.clone()]);
    let resolver = ImportResolver::new(&config);
    let workspace = IndexedWorkspaceMap::default();
    let result = resolver.classify_import(
        "./unit.js",
        &importer,
        &workspace,
        &files,
        ImportKind::Static,
    );
    assert_eq!(result.preferred_path(), Some(target.as_path()));
    assert_eq!(
        resolver.resolve_for_load("./unit.js", &importer, ImportKind::Static),
        Some(target)
    );
}

#[test]
fn commonjs_declaration_alias_keeps_local_types_and_workspace_require() {
    use crate::ts_resolver::CatalogBuilder;
    use no_mistakes_invocation::RepoPath;

    let root = crate::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/codebase-analysis/declared-box/fixture",
    ));
    let file = |name| RepoPath::resolve_os_path(&root, name);
    let importer = file("mixed.d.ts");
    let types = file("unit.d.ts");
    let runtime = file("unit.js");
    let paths = [
        importer.clone(),
        types.clone(),
        runtime.clone(),
        file("package.json"),
        file("tsconfig.json"),
    ];
    let files = visible(&paths);
    let mut core = package(serde_json::json!({
        ".": { "import": "./unit.d.ts", "require": "./unit.js" }
    }));
    core.dir = root.clone();
    core.entry = Some(types.clone());
    let workspace = IndexedWorkspaceMap::from_packages(vec![core]);
    for fixed in [true, false] {
        let builder = CatalogBuilder::new(&root, &[], &paths, None, Some(&workspace));
        let catalog = if fixed {
            builder.build()
        } else {
            builder.with_visible_covering_ownership().build()
        };
        assert_eq!(catalog.fixed_config().is_some(), fixed);
        let resolver = ScopedImportResolver::from_visible(&catalog, &files);
        let classify = |name| {
            resolver.classify_import(name, &importer, &workspace, &files, ImportKind::Static)
        };
        let explicit = resolver.classify_import(
            "@local/unit", &importer, &workspace, &files, ImportKind::Require,
        );
        assert_eq!(explicit.resolver_path(), Some(runtime.as_path()));
        assert_eq!(
            classify("@fixture/core").workspace_path(),
            Some(runtime.as_path())
        );
        assert_eq!(
            classify("@local/unit").resolver_path(),
            Some(types.as_path())
        );
    }
}

fn check_declaration_fallback(
    importer: &str,
    config: &str,
    specifiers: &[&str],
    conditions: &[&str],
) {
    use crate::ts_resolver::CatalogBuilder;
    use no_mistakes_invocation::RepoPath;
    let root = crate::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/codebase-analysis/declared-box/fixture",
    ));
    let importer = RepoPath::resolve_os_path(&root, importer);
    let target = RepoPath::resolve_os_path(&root, "missing.d.ts");
    let owner = RepoPath::resolve_os_path(&root, config);
    let paths = [
        importer.clone(),
        target.clone(),
        RepoPath::resolve_os_path(&owner, "tsconfig.json"),
        RepoPath::resolve_os_path(&root, "package.json"),
    ];
    let files = visible(&paths);
    let workspace = IndexedWorkspaceMap::default();
    let catalog = CatalogBuilder::new(&root, &[owner], &paths, None, Some(&workspace)).build();
    let resolver = ScopedImportResolver::from_visible(&catalog, &files);
    assert_eq!(resolver.custom_conditions(&importer), conditions);
    for specifier in specifiers {
        let result =
            resolver.classify_import(specifier, &importer, &workspace, &files, ImportKind::Static);
        assert_eq!(
            result.resolver_path(),
            Some(target.as_path()),
            "{specifier}"
        );
    }
}

#[test]
fn review_workspace_declaration_static_import_falls_back_for_ts_specifiers() {
    check_declaration_fallback(
        "fallback.d.ts",
        "",
        &["./missing.ts", "@local/missing.ts"],
        &[],
    );
}

#[test]
fn review_workspace_custom_condition_declaration_alias_fallback() {
    check_declaration_fallback(
        "custom/alias.d.ts",
        "custom",
        &["@local/missing.ts"],
        &["browser"],
    );
}
