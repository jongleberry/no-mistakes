use super::unit_tests::workspace_tsconfig_fixture;
use super::*;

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
            possible_targets: Vec::new(),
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
