use super::*;
use tempfile::TempDir;

pub(super) fn saved_resolver_fixture(name: &str) -> TempDir {
    let source = crate::test_support::fixture_root("ts-resolver").join(name);
    crate::test_support::materialize_saved_fixture(&source)
}

pub(super) fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/ts-resolver/fixture")
        .join(name)
}

pub(super) fn workspace_tsconfig_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/workspace-resolution"),
    )
}

pub(super) fn absolute_glob_rules_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/absolute-glob-rules"),
    )
}

pub(super) fn exact_include_files_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/exact-include-files"),
    )
}

pub(super) fn include_config_directory_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/include-config-directory"),
    )
}

pub(super) fn bracket_config_directory_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/bracket-config-directory"),
    )
}

pub(super) fn trailing_directory_include_tsconfig_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/trailing-directory-include"),
    )
}

pub(super) fn paths_precedence_tsconfig_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/paths-precedence"),
    )
}

#[test]
fn exact_scope_cache_binds_to_the_first_catalog_and_refuses_another() {
    let root = workspace_tsconfig_fixture();
    let first = TsConfigCatalog::forced(&root, empty_config(&root), None);
    let second = TsConfigCatalog::forced(&root, empty_config(&root), None);
    let attached = |catalog, cache| {
        ScopedImportResolver::unbounded(catalog)
            .with_shared_cache(cache)
            .shared_cache
            .is_some()
    };

    let exact = ImportResolutionCache::sharing_exact_scopes();
    assert!(attached(&first, &exact));
    assert!(attached(&first, &exact));
    assert!(!attached(&second, &exact));

    let ordinary = ImportResolutionCache::default();
    assert!(attached(&first, &ordinary));
    assert!(attached(&second, &ordinary));
}

#[test]
fn node_builtins_cover_supported_stream_internals_and_exact_subpaths() {
    for legacy_stream in [
        "_stream_duplex",
        "_stream_passthrough",
        "_stream_readable",
        "_stream_transform",
        "_stream_wrap",
        "_stream_writable",
    ] {
        assert!(is_bare_node_builtin(legacy_stream));
        assert_eq!(
            alternate_node_builtin_specifier(legacy_stream).as_deref(),
            Some(format!("node:{legacy_stream}")).as_deref()
        );
    }
    assert_eq!(
        alternate_node_builtin_specifier("node:fs/promises").as_deref(),
        Some("fs/promises")
    );
    assert!(is_bare_node_builtin("process/browser"));
    assert_eq!(alternate_node_builtin_specifier("process/browser"), None);
    assert!(!is_bare_node_builtin("punycode/"));
    assert_eq!(alternate_node_builtin_specifier("punycode/"), None);
    assert_eq!(
        alternate_node_builtin_specifier("node:test/reporters"),
        None
    );
}

#[test]
fn module_suffixes_follow_the_importers_config() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/module-suffixes"),
    );
    let importer = root.join("view.test.ts");
    let visible = [
        root.join("tsconfig.json"),
        root.join("base.json"),
        importer.clone(),
    ];
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
    let resolver = ScopedImportResolver::unbounded(&catalog);
    assert_eq!(
        resolver.resolve("./Button", &importer),
        Some(root.join("Button.ios.tsx"))
    );
    assert_eq!(
        resolver.resolve("./card", &importer),
        Some(root.join("card/index.native.ts"))
    );
    let path = root.join("android.json");
    let forced = TsConfigCatalog::forced(&root, load_tsconfig(&path).unwrap(), Some(path));
    let android = ScopedImportResolver::unbounded(&forced);
    assert_eq!(
        android.resolve("./Button", &importer),
        Some(root.join("Button.android.tsx"))
    );
    assert_eq!(android.resolve("./card", &importer), None);
}

#[test]
fn deleted_plain_file_without_module_suffixes_is_visited_once() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/module-suffixes"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&root);
    let root = fixture.path();
    let config = root.join("plain.json");
    let catalog = TsConfigCatalog::forced(root, load_tsconfig(&config).unwrap(), Some(config));
    let resolver = ScopedImportResolver::unbounded(&catalog);
    let deleted = root.join("src/Button.tsx");
    std::fs::remove_file(&deleted).unwrap();
    let mut visits = 0;
    resolver.visit_candidates_before_targets(
        &root.join("src/app.ts"),
        [("./Button", None, ImportKind::Static)],
        &Default::default(),
        &std::collections::HashSet::new(),
        |candidate| visits += usize::from(candidate == deleted),
    );
    assert_eq!(visits, 1);
}
