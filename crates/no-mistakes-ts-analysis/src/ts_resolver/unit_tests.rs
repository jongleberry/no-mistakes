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
        paths_require_base_url_match: false,
        importing_file: Arc::from(importer),
        specifier: Arc::from("@runtime/value"),
    };
    cache.raw_entries.insert(key.clone(), Some(target.clone()));
    let classification_key = ClassificationKey {
        paths_require_base_url_match: false,
        importing_file: Arc::clone(&key.importing_file),
        specifier: Arc::clone(&key.specifier),
        policy: ClassificationPolicy::Standard,
        load: crate::workspace_resolution::WorkspaceLoadKind::Import,
        workspace: crate::workspace_resolution::IndexedWorkspaceMap::default().projection_key(),
    };
    cache.final_entries.insert(
        classification_key.clone(),
        ImportClassification {
            resolver_target: Some(target),
            workspace_target: None,
            workspace_recognized: false,
        },
    );

    let projected = ResolveKey {
        paths_require_base_url_match: true,
        ..key.clone()
    };
    let projected_classification = ClassificationKey {
        paths_require_base_url_match: true,
        ..classification_key.clone()
    };
    assert!(!cache.raw_entries.contains_key(&projected));
    assert!(!cache.final_entries.contains_key(&projected_classification));
    cache.clear();

    assert!(cache.raw_entries.get(&key).is_none());
    assert!(cache.final_entries.get(&classification_key).is_none());
}

#[test]
fn classification_keys_include_workspace_projection() {
    let workspace = crate::workspace_resolution::IndexedWorkspaceMap::default();
    let other_workspace = crate::workspace_resolution::IndexedWorkspaceMap::default();
    let key = ClassificationKey {
        paths_require_base_url_match: false,
        importing_file: Arc::from(Path::new("src/a.ts")),
        specifier: Arc::from("./b"),
        policy: ClassificationPolicy::Standard,
        load: crate::workspace_resolution::WorkspaceLoadKind::Import,
        workspace: workspace.projection_key(),
    };
    let other = ClassificationKey {
        workspace: other_workspace.projection_key(),
        ..key.clone()
    };

    assert_ne!(key, other);
}

#[test]
fn interned_resolve_keys_hit_shared_cache() {
    let interner = crate::path_interner::PathInterner::new();
    let first = ResolveKey {
        paths_require_base_url_match: false,
        importing_file: interner.intern_path("src/a.ts"),
        specifier: interner.intern_str("./b"),
    };
    let second = ResolveKey {
        paths_require_base_url_match: false,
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
        paths_require_base_url_match: false,
        importing_file: interner.intern_path("src/./a.ts"),
        specifier: interner.intern_str("./b"),
    };
    let local = ResolveKey {
        paths_require_base_url_match: false,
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
