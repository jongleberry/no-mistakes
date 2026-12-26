use super::*;

fn solution_fixture(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/nested-discovery")
            .join(name),
    )
}

fn solution_catalog(root: &PathBuf) -> TsConfigCatalog {
    let visible = vec![
        root.join("tsconfig.json"),
        root.join("vitest.config.mts"),
        root.join("src/root.ts"),
        root.join("web/tsconfig.json"),
        root.join("web/tsconfig.app.json"),
        root.join("web/tsconfig.node.json"),
        root.join("web/src/a.ts"),
        root.join("web/src/a.test.ts"),
    ];
    TsConfigCatalog::from_visible_covering(root, std::slice::from_ref(root), &visible)
}

#[test]
fn solution_fallback_prefers_a_primary_declaring_aliases() {
    let root = solution_fixture("solution-aliases-in-primary");
    let catalog = solution_catalog(&root);
    let importer = root.join("web/src/a.test.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("web/tsconfig.json")),
        "the primary solution config declares the aliases, so it wins"
    );
}

#[test]
fn solution_fallback_uses_the_projection_every_referenced_sibling_shares() {
    let root = solution_fixture("solution-aliases-shared-siblings");
    let catalog = solution_catalog(&root);
    let importer = root.join("web/src/a.test.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("web/tsconfig.app.json")),
        "both siblings share one alias projection; the first in catalog order wins"
    );
}

#[test]
fn solution_fallback_continues_to_an_ancestor_when_siblings_disagree() {
    let root = solution_fixture("solution-aliases-different-siblings");
    let catalog = solution_catalog(&root);
    let importer = root.join("web/src/a.test.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("tsconfig.json")),
        "different aliases per sibling are ambiguous, so the ancestor config applies"
    );
}

#[test]
fn solution_fallback_continues_to_an_ancestor_without_directory_aliases() {
    let root = solution_fixture("solution-no-aliases-in-directory");
    let catalog = solution_catalog(&root);
    let importer = root.join("web/src/a.test.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("tsconfig.json")),
        "an empty shared projection keeps no aliases, so the ancestor config applies"
    );
}

#[test]
fn solution_covering_still_uses_the_covering_config() {
    let root = solution_fixture("solution-aliases-in-primary");
    let catalog = solution_catalog(&root);
    let importer = root.join("src/root.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("tsconfig.json")),
        "a covered importer keeps its covering config"
    );
}

#[test]
fn solution_fallback_counts_base_url_as_an_alias() {
    for (fixture, config) in [
        ("solution-base-url-in-primary", "web/tsconfig.json"),
        ("solution-base-url-shared-siblings", "web/tsconfig.app.json"),
    ] {
        let root = solution_fixture(fixture);
        let catalog = solution_catalog(&root);

        assert_eq!(
            catalog
                .provenance_for(&root.join("web/src/a.test.ts"))
                .config,
            Some(root.join(config)),
            "{fixture}"
        );
    }
}

#[test]
fn legacy_catalog_reports_a_solution_directory_instead_of_picking_a_config() {
    let root = solution_fixture("solution-root-legacy");
    let configs =
        ["tsconfig.app.json", "tsconfig.json", "tsconfig.node.json"].map(|name| root.join(name));
    let mut visible = configs.to_vec();
    visible.extend([root.join("src/a.ts"), root.join("src/a.test.ts")]);
    let uncovered = root.join("src/a.test.ts");

    let legacy = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
    assert_eq!(legacy.provenance_for(&uncovered).config, None);
    let [diagnostic] = &legacy.diagnostics()[..] else {
        panic!("one diagnostic expected: {:?}", legacy.diagnostics());
    };
    assert_eq!(diagnostic.kind, TsConfigDiagnosticKind::AmbiguousOwnership);
    assert_eq!(diagnostic.file.as_ref(), Some(&uncovered));
    assert_eq!(diagnostic.candidates, configs);

    let covering =
        TsConfigCatalog::from_visible_covering(&root, std::slice::from_ref(&root), &visible);
    assert_eq!(
        covering.provenance_for(&uncovered).config,
        Some(root.join("tsconfig.json"))
    );
    assert!(covering.diagnostics().is_empty());
}

#[test]
fn skipped_nested_config_is_reported_only_for_the_files_it_would_own() {
    for (fixture, kind) in [
        ("invalid-nested", TsConfigDiagnosticKind::InvalidConfig),
        (
            "invalid-nested-extends",
            TsConfigDiagnosticKind::InvalidExtends,
        ),
    ] {
        let root = solution_fixture(fixture);
        let [importer, outside] =
            ["feature/importer.ts", "src/root.ts"].map(|file| root.join(file));
        let broken = root.join("feature/tsconfig.json");
        let visible = [
            root.join("tsconfig.json"),
            broken.clone(),
            importer.clone(),
            outside.clone(),
        ];
        let catalog =
            TsConfigCatalog::from_visible_covering(&root, std::slice::from_ref(&root), &visible);

        assert_eq!(
            catalog.provenance_for(&importer).config,
            Some(root.join("tsconfig.json"))
        );
        catalog.record_held_configs([outside.as_path(), broken.as_path()]);
        assert!(catalog.diagnostics().is_empty(), "{fixture}");

        catalog.record_held_configs([importer.as_path()]);
        let [diagnostic] = &catalog.diagnostics()[..] else {
            panic!("{fixture}: {:?}", catalog.diagnostics());
        };
        assert_eq!(diagnostic.kind, kind, "{fixture}");
        assert_eq!(diagnostic.config.as_ref(), Some(&broken), "{fixture}");
    }
}

#[test]
fn bundler_suffix_is_shared_by_reexports_and_deleted_candidates() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/bundler-suffix"),
    );
    let importer = root.join("barrel.ts");
    let target = root.join("dew.css.js");
    let visible = vec![root.join("tsconfig.json"), importer.clone(), target.clone()];
    let paths = visible
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>();
    assert!(specifier_reads_config("./dew.css", &importer, &paths));
    assert!(!specifier_reads_config("./dew", &importer, &paths));
    assert!(!specifier_reads_config("./dew.css.js", &importer, &paths));
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
    let resolver = ScopedImportResolver::unbounded(&catalog);
    assert_eq!(
        resolver.resolve("./dew.css", &importer),
        Some(target.clone())
    );
    assert!(resolver
        .resolution_candidates("./dew.css", &importer)
        .contains(&target));
    let index = catalog.resolver_scope_index_for(&importer);
    let owned = catalog.owned_resolver_at(index);
    assert_eq!(owned.resolve("./dew.css", &importer), Some(target.clone()));
    let forced = TsConfigCatalog::forced(
        &root,
        catalog.resolver_scope_at(index).0.clone(),
        Some(root.join("tsconfig.json")),
    );
    let fixed = ScopedImportResolver::unbounded(&forced);
    assert_eq!(fixed.resolve("./dew.css", &importer), Some(target));
}
