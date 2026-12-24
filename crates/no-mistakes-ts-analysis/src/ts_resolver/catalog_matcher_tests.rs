use super::unit_tests::{
    absolute_glob_rules_fixture, bracket_config_directory_fixture, exact_include_files_fixture,
    include_config_directory_fixture, trailing_directory_include_tsconfig_fixture,
    workspace_tsconfig_fixture,
};
use super::*;

#[test]
fn catalog_matcher_respects_files_includes_excludes_and_out_dir() {
    let root = workspace_tsconfig_fixture();
    let explicit = root.join("explicit.ts");
    let outside_explicit = root.join("../outside-explicit.ts");
    let matcher = ConfigMatcher {
        dir: root.clone(),
        real_dir: root.clone(),
        files: Some(BTreeSet::from([explicit.clone(), outside_explicit.clone()])),
        includes: None,
        excludes: Vec::new(),
        out_dir: None,
        allow_js: false,
    };
    assert!(matcher.owns(&explicit));
    assert!(matcher.owns(&outside_explicit));
    assert!(!matcher.owns(&root.join("other.ts")));
    assert!(!matcher.owns(Path::new("/outside.ts")));

    let matcher = ConfigMatcher {
        dir: root.clone(),
        real_dir: root.clone(),
        files: None,
        includes: Some(vec![GlobRule::new(&root, "src/**/*.ts").unwrap()]),
        excludes: vec![GlobRule::new(&root, "src/excluded/**").unwrap()],
        out_dir: Some(root.join("dist")),
        allow_js: false,
    };
    assert!(matcher.owns(&root.join("src/ok.ts")));
    assert!(!matcher.owns(&root.join("src/excluded/no.ts")));
    assert!(!matcher.owns(&root.join("dist/output.ts")));
    assert!(!matcher.owns(&root.join("src/no.js")));
    assert!(!matcher.owns(&root.join("README.md")));
    let outside_include = GlobRule::new(&root, "../outside/**/*.ts").unwrap();
    assert!(outside_include.matches(&root.join("../outside/src/value.ts")));
    assert!(GlobRule::new(&root, "[").is_none());
    assert!(!GlobRule::new(&root, "")
        .unwrap()
        .matches(Path::new("/outside")));
}

#[test]
fn catalog_matcher_treats_exact_include_files_as_exact() {
    let root = exact_include_files_fixture();
    let config = root.join("tsconfig.json");
    let entry = root.join("src/entry.ts");
    let sibling = root.join("src/sibling.ts");
    let module = root.join("src/module.mts");
    let other_module = root.join("src/other.mts");
    let nested = root.join("directory/nested.ts");
    let visible = vec![
        config.clone(),
        entry.clone(),
        sibling.clone(),
        module.clone(),
        other_module.clone(),
        nested.clone(),
    ];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(matcher.owns(&module));
    assert!(matcher.owns(&nested));
    assert!(!matcher.owns(&sibling));
    assert!(!matcher.owns(&other_module));
}

#[test]
fn catalog_matcher_treats_dot_include_as_the_config_directory() {
    let root = include_config_directory_fixture();
    let config = root.join("tsconfig.json");
    let entry = root.join("src/entry.ts");
    let nested = root.join("src/nested/value.ts");
    let script = root.join("scripts/setup.mts");
    let visible = vec![
        config.clone(),
        entry.clone(),
        nested.clone(),
        script.clone(),
    ];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(matcher.owns(&nested));
    assert!(matcher.owns(&script));
}

#[test]
fn catalog_matcher_keeps_a_bracket_config_directory_literal() {
    let root = bracket_config_directory_fixture();
    let config = root.join("apps/[tenant]/tsconfig.json");
    let [entry, generated, setup, twin] = [
        "apps/[tenant]/src/entry.ts",
        "apps/[tenant]/src/generated/client.ts",
        "apps/[tenant]/scripts/setup.ts",
        "apps/t/src/entry.ts",
    ]
    .map(|file| root.join(file));
    let visible = [&config, &entry, &generated, &setup, &twin].map(Clone::clone);
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(matcher.owns(&setup));
    assert!(!matcher.owns(&generated));
    assert!(!matcher.owns(&twin));
}

#[test]
fn catalog_matcher_accepts_directory_includes_with_trailing_separators() {
    let root = trailing_directory_include_tsconfig_fixture();
    let config = root.join("tsconfig.json");
    let entry = root.join("src/entry.ts");
    let setup = root.join("scripts/setup.ts");
    let visible = [config.clone(), entry.clone(), setup.clone()];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(matcher.owns(&setup));
}

#[test]
fn catalog_matcher_matches_absolute_config_dir_include_and_exclude_globs() {
    let root = absolute_glob_rules_fixture();
    let config = root.join("tsconfig.json");
    let included = root.join("src/included.ts");
    let excluded = root.join("src/excluded/value.ts");
    let visible = [config.clone(), included.clone(), excluded.clone()];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    // `${configDir}` expands before glob matching, so both rules are absolute.
    assert!(matcher.owns(&included));
    assert!(!matcher.owns(&excluded));
    assert!(!matcher.owns(&root.join("outside.ts")));
}

#[test]
fn covering_catalog_indexes_scan_only_configs_by_owning_directory() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/nested-discovery/shadowed-alias"),
    );
    let root_config = root.join("tsconfig.json");
    let nested_dir = root.join("feature");
    let nested_config = nested_dir.join("tsconfig.json");
    let importer = nested_dir.join("importer.ts");
    let visible = vec![
        root_config.clone(),
        nested_config.clone(),
        importer.clone(),
        nested_dir.join("local.ts"),
        root.join("src/root.ts"),
    ];
    let catalog =
        TsConfigCatalog::from_visible_covering(&root, std::slice::from_ref(&root), &visible);

    assert_eq!(catalog.unrestricted_ownership.len(), 1);
    assert_eq!(
        catalog.configs[catalog.unrestricted_ownership[0]].path,
        root_config
    );
    assert_eq!(catalog.ownership_by_dir.len(), 1);
    assert!(catalog
        .ownership_by_dir
        .contains_key(&real_path(&nested_dir).unwrap()));
    assert!(catalog
        .fallback_by_dir
        .contains_key(&real_path(&root).unwrap()));
    assert!(catalog
        .fallback_by_dir
        .contains_key(&real_path(&nested_dir).unwrap()));
    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(nested_config)
    );
}

#[test]
fn catalog_builder_canonicalizes_the_inventory_only_for_an_existing_miss() {
    let root = trailing_directory_include_tsconfig_fixture();
    let config = root.join("tsconfig.json");
    let visible = [config.clone()];
    let builder = CatalogBuilder::new(&root, &[], &visible, None, None);

    assert!(builder.is_visible(&config));
    assert!(!builder.is_visible(&root.join("missing.json")));
    assert!(builder.visible_real.get().is_none());
    assert!(!builder.is_visible(&root.join("src/entry.ts")));
    assert!(builder.visible_real.get().is_some());
}

#[test]
fn catalog_builder_helpers_cover_fallback_resolution_shapes() {
    let root = workspace_tsconfig_fixture();
    let builder = CatalogBuilder::new(&root, &[], &[], None, None);
    assert!(builder.candidates().is_empty());
    assert_eq!(
        builder.resolve_config_value(&root, "./tsconfig").unwrap(),
        root.join("tsconfig.json")
    );
    assert_eq!(
        builder.resolve_config_value(&root, ".").unwrap(),
        root.join("tsconfig.json")
    );
    assert!(builder
        .resolve_package_extends(&root, "@missing/tsconfig")
        .is_err());

    let catalog = TsConfigCatalog::forced(&root, empty_config(&root), None);
    let resolver = ScopedImportResolver::unbounded(&catalog);
    assert!(resolver
        .resolve("./missing", &root.join("src/entry.ts"))
        .is_none());
}
