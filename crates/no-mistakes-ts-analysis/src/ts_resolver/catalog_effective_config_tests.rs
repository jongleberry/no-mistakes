use super::unit_tests::workspace_tsconfig_fixture;
use super::*;

#[test]
fn catalog_config_helpers_cover_valid_and_invalid_shapes() {
    let root = workspace_tsconfig_fixture();
    let path = root.join("tsconfig.json");
    assert!(extends_values(&serde_json::json!({}), &path)
        .unwrap()
        .is_empty());
    assert_eq!(
        extends_values(&serde_json::json!({"extends": "./base"}), &path).unwrap(),
        ["./base"]
    );
    assert!(extends_values(&serde_json::json!({"extends": ["./a", 1]}), &path).is_err());
    assert!(extends_values(&serde_json::json!({"extends": true}), &path).is_err());

    assert!(parse_paths(&serde_json::json!([]), &root).is_err());
    assert!(parse_paths(&serde_json::json!({"@x/*": "src/*"}), &root).is_err());
    assert!(parse_paths(&serde_json::json!({"@x/*": [1]}), &root).is_err());
    assert_eq!(
        parse_paths(&serde_json::json!({"@x/*": ["${configDir}/src/*"]}), &root,).unwrap()[0].1[0],
        format!("{}/src/*", root.display())
    );
    assert!(config_relative_path(&serde_json::json!(1), &root, &root, "baseUrl").is_err());
    assert!(
        config_relative_path(&serde_json::json!("src"), &root, &root, "baseUrl")
            .unwrap()
            .ends_with("src")
    );
    assert!(string_list(&serde_json::json!("src"), &path, "include").is_err());
    assert!(string_list(&serde_json::json!([1]), &path, "include").is_err());
    assert_eq!(
        string_list(&serde_json::json!(["src"]), &path, "include").unwrap(),
        ["src"]
    );
    assert!(reference_values(&serde_json::json!({}), &path).is_err());
    assert!(reference_values(&serde_json::json!([{}]), &path).is_err());
    assert!(reference_values(&serde_json::json!([1]), &path).is_err());
    assert_eq!(
        reference_values(&serde_json::json!(["./a", {"path": "./b"}]), &path,).unwrap(),
        ["./a", "./b"]
    );
}

#[test]
fn catalog_extends_merge_preserves_independent_fields() {
    let root = workspace_tsconfig_fixture();
    let mut first = EffectiveConfig::new(root.join("first.json"), root.clone());
    first
        .apply_own(
            &serde_json::json!({
                "compilerOptions": {"module": "NodeNext", "paths": {"@x/*": ["src/*"]}},
                "include": ["src/**/*.ts"]
            }),
            &root.join("first.json"),
            &root,
            &|value| Ok(root.join(value)),
        )
        .unwrap();
    let mut second = EffectiveConfig::new(root.join("second.json"), root.clone());
    second
        .apply_own(
            &serde_json::json!({"compilerOptions": {"baseUrl": ".", "allowJs": true, "verbatimModuleSyntax": true}}),
            &root.join("second.json"),
            &root,
            &|value| Ok(root.join(value)),
        )
        .unwrap();
    let mut child = EffectiveConfig::new(root.join("child.json"), root.clone());
    child.inherit(first);
    child.inherit(second);
    let config = child.tsconfig();
    assert_eq!(config.paths[0].0, "@x/*");
    assert_eq!(config.base_url.as_deref(), Some(root.as_path()));
    assert!(child.matcher().allow_js);
    assert!(child.verbatim_module_syntax());
    assert_eq!(
        child.module.as_ref().and_then(|module| module.as_deref()),
        Some("nodenext")
    );
    child
        .apply_own(
            &serde_json::json!({"compilerOptions": {"verbatimModuleSyntax": false}}),
            &root.join("child.json"),
            &root,
            &|value| Ok(root.join(value)),
        )
        .unwrap();
    assert!(!child.verbatim_module_syntax());
}

#[test]
fn automatic_catalog_honors_verbatim_null_reset_without_losing_aliases() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/verbatim-module-syntax"),
    );
    let importer = root.join("null-reset/src/entry.ts");
    let target = root.join("src/value.ts");
    let visible = vec![
        root.join("tsconfig.json"),
        root.join("base.json"),
        root.join("null-reset/tsconfig.json"),
        importer.clone(),
        target.clone(),
    ];
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
    let resolver = ScopedImportResolver::unbounded(&catalog);

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("null-reset/tsconfig.json"))
    );
    assert!(!resolver.verbatim_module_syntax_for(&importer));
    assert_eq!(
        resolver.resolve("@app/value", &importer),
        Some(normalize_path(&target))
    );
    assert!(
        catalog.diagnostics().is_empty(),
        "{:?}",
        catalog.diagnostics()
    );
}

#[test]
fn automatic_catalog_honors_module_null_reset_across_multiple_bases() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/module-reset"),
    );
    let importer = root.join("child/src/entry.ts");
    let target = root.join("src/value.ts");
    let visible = vec![
        root.join("tsconfig.json"),
        root.join("base.json"),
        root.join("reset.json"),
        root.join("child/tsconfig.json"),
        importer.clone(),
        target.clone(),
    ];
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
    let resolver = ScopedImportResolver::unbounded(&catalog);

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("child/tsconfig.json"))
    );
    assert_eq!(resolver.compiler_module_for(&importer), None);
    assert_eq!(
        resolver.resolve("@app/value", &importer),
        Some(normalize_path(&target))
    );
    assert!(
        catalog.diagnostics().is_empty(),
        "{:?}",
        catalog.diagnostics()
    );
}

#[test]
fn catalog_effective_config_rejects_invalid_compiler_and_project_fields() {
    let root = workspace_tsconfig_fixture();
    let path = root.join("invalid.json");
    for value in [
        serde_json::json!({"compilerOptions": []}),
        serde_json::json!({"compilerOptions": {"allowJs": "yes"}}),
        serde_json::json!({"compilerOptions": {"moduleResolution": 1}}),
        serde_json::json!({"compilerOptions": {"module": 1}}),
        serde_json::json!({"compilerOptions": {"verbatimModuleSyntax": "yes"}}),
        serde_json::json!({"files": "src/a.ts"}),
        serde_json::json!({"include": [1]}),
        serde_json::json!({"exclude": [1]}),
        serde_json::json!({"references": {}}),
    ] {
        let mut config = EffectiveConfig::new(path.clone(), root.clone());
        assert!(config
            .apply_own(&value, &path, &root, &|value| Ok(root.join(value)))
            .is_err());
    }
    let mut config = EffectiveConfig::new(path.clone(), root.clone());
    assert!(config
        .apply_own(
            &serde_json::json!({"references": [{"path": "./child"}]}),
            &path,
            &root,
            &|_| Err("reference failure".to_string()),
        )
        .is_err());
}

#[test]
fn forced_catalog_preserves_verbatim_module_syntax_from_the_selected_config() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/verbatim-module-syntax"),
    );
    let path = root.join("tsconfig.json");
    let config = load_tsconfig(&path).unwrap();
    let catalog = TsConfigCatalog::forced(&root, config, Some(path));

    let importer = root.join("src/entry.ts");
    let resolver = ScopedImportResolver::unbounded(&catalog);
    assert!(resolver.verbatim_module_syntax_for(&importer));
    assert!(resolver.verbatim_module_syntax_for(&importer));
    assert_eq!(resolver.importer_selection_build_count(), 1);
}

fn lumora(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/lumora")
            .join(name),
    )
}

#[test]
fn lumora_json_defaults_follow_resolution_and_overrides() {
    let root = lumora("defaults");
    let mut builder = CatalogBuilder::new(&root, &[], &[], None, None);
    for (name, expected) in [
        ("empty", true),
        ("esnext", true),
        ("amd", false),
        ("node16", false),
        ("node18", false),
        ("node20", true),
        ("nodenext", true),
        ("disabled", false),
        ("on", true),
        ("reset", true),
    ] {
        let config = builder
            .load_effective(&root.join(format!("{name}.json")))
            .unwrap();
        assert_eq!(config.resolves_json(), expected, "{name}");
    }
}

#[test]
fn lumora_missing_base_leaves_mode_unknown_until_overridden() {
    let root = lumora("missing");
    let mut builder = CatalogBuilder::new(&root, &[], &[], None, None);
    for (file, expected) in [
        ("explicit.json", Some("bundler")),
        ("reset.json", Some("bundler")),
        ("tsconfig.json", None),
        ("last.json", None),
        ("module.json", None),
        ("partial.json", None),
    ] {
        let path = root.join(file);
        let (_, emit) = load_tsconfig_with_emit(&path, None).unwrap();
        let effective = builder.load_effective(&path).unwrap();
        let config = CatalogConfig::automatic(path, effective, false, true);
        assert_eq!(
            (emit.resolution_mode(), config.resolution_mode()),
            (expected, expected)
        );
    }
}
