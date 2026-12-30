use super::*;
use std::sync::Arc;
use tempfile::TempDir;

#[test]
fn import_resolution_cache_clear_removes_raw_and_classified_entries() {
    let root = workspace_tsconfig_fixture();
    let importer = root.join("apps/web/src/entry.ts");
    let target = root.join("apps/web/src/runtime/value.ts");
    let cache = ImportResolutionCache::default();
    let key = ResolveKey {
        module_suffixes: None,
        importing_file: Arc::from(importer),
        specifier: Arc::from("@runtime/value"),
    };
    cache.raw_entries.insert(key.clone(), Some(target.clone()));
    let classification_key = ClassificationKey {
        local_types: false,
        module_suffixes: None,
        importing_file: Arc::clone(&key.importing_file),
        specifier: Arc::clone(&key.specifier),
        policy: ClassificationPolicy::Standard,
        load: crate::workspace_resolution::WorkspaceLoadKind::Import,
        conditions: None,
        workspace: crate::workspace_resolution::IndexedWorkspaceMap::default().projection_key(),
    };
    cache.final_entries.insert(
        classification_key.clone(),
        ImportClassification {
            possible_target: None,
            resolver_target: Some(target),
            workspace_target: None,
            workspace_recognized: false,
            typescript_workspace_checked: false,
        },
    );

    cache.clear();

    assert!(cache.raw_entries.get(&key).is_none());
    assert!(cache.final_entries.get(&classification_key).is_none());
}

#[test]
fn classification_keys_include_workspace_projection() {
    let workspace = crate::workspace_resolution::IndexedWorkspaceMap::default();
    let other_workspace = crate::workspace_resolution::IndexedWorkspaceMap::default();
    let key = ClassificationKey {
        local_types: false,
        module_suffixes: None,
        importing_file: Arc::from(Path::new("src/a.ts")),
        specifier: Arc::from("./b"),
        policy: ClassificationPolicy::Standard,
        load: crate::workspace_resolution::WorkspaceLoadKind::Import,
        conditions: None,
        workspace: workspace.projection_key(),
    };
    let other = ClassificationKey {
        workspace: other_workspace.projection_key(),
        ..key.clone()
    };

    assert_ne!(key, other);
    assert_ne!(
        key,
        ClassificationKey {
            local_types: true,
            ..key.clone()
        }
    );
}

#[test]
fn interned_resolve_keys_hit_shared_cache() {
    let interner = crate::path_interner::PathInterner::new();
    let first = ResolveKey {
        module_suffixes: None,
        importing_file: interner.intern_path("src/a.ts"),
        specifier: interner.intern_str("./b"),
    };
    let second = ResolveKey {
        module_suffixes: None,
        importing_file: interner.intern_path("src/./a.ts"),
        specifier: interner.intern_str("./b"),
    };
    assert!(Arc::ptr_eq(&first.importing_file, &second.importing_file));
    assert_eq!(first, second);

    let cache = ImportResolutionCache::default();
    cache.raw_entries.insert(first.clone(), None);
    assert!(cache.raw_entries.get(&second).is_some());
}

#[test]
fn local_arc_resolve_keys_match_interned_keys_by_path_bytes() {
    let interner = crate::path_interner::PathInterner::new();
    let lookup_key = ResolveKey {
        module_suffixes: None,
        importing_file: interner.intern_path("src/./a.ts"),
        specifier: interner.intern_str("./b"),
    };
    let local = ResolveKey {
        module_suffixes: None,
        importing_file: Arc::from(normalize_path(Path::new("src/a.ts"))),
        specifier: Arc::from("./b"),
    };
    assert!(!Arc::ptr_eq(
        &lookup_key.importing_file,
        &local.importing_file
    ));
    assert_eq!(lookup_key, local);

    let cache = ImportResolutionCache::default();
    cache.raw_entries.insert(lookup_key, None);
    assert!(cache.raw_entries.get(&local).is_some());
}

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
