use super::*;

#[test]
fn export_pattern_sort_uses_pattern_name_as_tiebreaker() {
    let b_pattern = "./b/*".to_string();
    let a_pattern = "./a/*".to_string();
    let b_value = serde_json::json!("./b/*.mts");
    let a_value = serde_json::json!("./a/*.mts");
    let mut patterns = [(&b_pattern, &b_value, 4), (&a_pattern, &a_value, 4)];

    patterns.sort_by(compare_export_patterns);

    assert_eq!(patterns[0].0, "./a/*");
}

#[test]
fn package_indexes_preserve_first_match_and_nearest_directory_behavior() {
    let packages = vec![
        WorkspacePackage {
            name: "@x/shared".to_string(),
            dir: PathBuf::from("/repo/packages/outer"),
            entry: Some(PathBuf::from("/repo/packages/outer/index.mts")),
            exports: None,
            imports: None,
        },
        WorkspacePackage {
            name: "@x/shared".to_string(),
            dir: PathBuf::from("/repo/packages/outer/nested"),
            entry: Some(PathBuf::from("/repo/packages/outer/nested/index.mts")),
            exports: None,
            imports: None,
        },
    ];
    let map = WorkspaceMap::from_packages(packages);

    assert_eq!(
        map.resolve_package("@x/shared"),
        Some(&PathBuf::from("/repo/packages/outer/index.mts"))
    );
    assert_eq!(
        map.nearest_package(Path::new("/repo/packages/outer/nested/src/feature.mts"))
            .map(|package| package.dir.as_path()),
        Some(Path::new("/repo/packages/outer/nested"))
    );
    assert_eq!(
        map.package_by_dir(Path::new("/repo/packages/outer/ignored/../nested"))
            .map(|package| package.dir.as_path()),
        Some(Path::new("/repo/packages/outer/nested"))
    );
}

#[test]
fn resolve_specifier_rejects_unprefixed_subpath_without_exports() {
    let fixture = crate::test_support::fixture_root("workspaces").join("package-without-exports");
    let dir = crate::test_support::materialize_saved_fixture(&fixture);
    let map = WorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@x/api".to_string(),
        dir: dir.path().to_path_buf(),
        entry: None,
        exports: None,
        imports: None,
    }]);

    assert_eq!(map.resolve_specifier("@x/api"), None);
    assert_eq!(
        map.packages[0].resolve_subpath_for_load(
            "src/public",
            None,
            WorkspaceLoadKind::Import,
            &[]
        ),
        None
    );
}

#[test]
fn conditional_exports_select_the_runtime_load_condition() {
    let exports = serde_json::json!({
        ".": {
            "import": "./esm.mjs",
            "require": "./cjs.cjs"
        },
        "./dual": {
            "import": "./dual.mjs",
            "require": "./dual.cjs"
        }
    });

    assert_eq!(
        exports_to_entry_path_for_load(&exports, WorkspaceLoadKind::Import),
        Some("./esm.mjs".to_string())
    );
    assert_eq!(
        exports_to_entry_path_for_load(&exports, WorkspaceLoadKind::Require),
        Some("./cjs.cjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(&exports, "./dual", WorkspaceLoadKind::Import),
        Some("./dual.mjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(&exports, "./dual", WorkspaceLoadKind::Require),
        Some("./dual.cjs".to_string())
    );
}

#[test]
fn conditional_exports_follow_manifest_declaration_order() {
    let manifest_path = crate::test_support::fixture_root("workspaces")
        .join("conditional-default-order/package.json");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(manifest_path).expect("read saved manifest"))
            .expect("parse saved manifest");
    let exports = &manifest["exports"];

    assert_eq!(
        resolve_export_subpath_for_load(exports, ".", WorkspaceLoadKind::Require),
        Some("./shared.js".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./require-first", WorkspaceLoadKind::Require),
        Some("./require-first.cjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./require-first", WorkspaceLoadKind::Import),
        Some("./require-first-shared.js".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./nested", WorkspaceLoadKind::Require),
        Some("./nested-require.cjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./nested", WorkspaceLoadKind::Import),
        Some("./nested-shared.js".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./nested-outer", WorkspaceLoadKind::Require),
        Some("./nested-outer-default.js".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./features/star", WorkspaceLoadKind::Import),
        Some("./features/index.mjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./features/star", WorkspaceLoadKind::Require),
        Some("./features/index.mjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./type-conditional", WorkspaceLoadKind::Type),
        Some("./type-conditional.d.ts".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./type-conditional", WorkspaceLoadKind::Import),
        Some("./type-conditional-runtime.ts".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./type-conditional", WorkspaceLoadKind::Require),
        Some("./type-conditional-runtime.ts".to_string())
    );
}

#[test]
fn overlapping_export_patterns_prefer_the_more_specific_suffix() {
    let manifest_path = crate::test_support::fixture_root("workspaces")
        .join("conditional-default-order/package.json");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(manifest_path).expect("read saved manifest"))
            .expect("parse saved manifest");
    let exports = &manifest["exports"];

    assert_eq!(
        resolve_export_subpath_for_load(
            exports,
            "./features/cart.test.js",
            WorkspaceLoadKind::Import,
        ),
        Some("./special/cart.mjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(exports, "./empty/index.js", WorkspaceLoadKind::Import),
        Some("./empty-src/index.js".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(
            exports,
            "./empty/cart/index.js",
            WorkspaceLoadKind::Import,
        ),
        Some("./empty-special.mjs".to_string())
    );
}

#[test]
fn conditional_exports_keep_the_single_condition_fallback() {
    let require_only = serde_json::json!({"require": "./cjs.cjs"});
    let import_only = serde_json::json!({"import": "./esm.mjs"});
    let types_only = serde_json::json!({".": {"types": "./types.d.ts"}});

    assert_eq!(
        exports_to_entry_path_for_load(&require_only, WorkspaceLoadKind::Import),
        Some("./cjs.cjs".to_string())
    );
    assert_eq!(
        exports_to_entry_path_for_load(&import_only, WorkspaceLoadKind::Require),
        Some("./esm.mjs".to_string())
    );
    assert_eq!(
        exports_to_entry_path_for_load(&types_only, WorkspaceLoadKind::Require),
        Some("./types.d.ts".to_string())
    );
    assert_eq!(
        exports_to_entry_path_for_load(&require_only, WorkspaceLoadKind::Type),
        Some("./cjs.cjs".to_string())
    );
    assert_eq!(
        exports_to_entry_path_for_load(&serde_json::Value::Null, WorkspaceLoadKind::Import),
        None
    );
}

#[test]
fn export_subpath_patterns_resolve_through_the_legacy_import_wrapper() {
    let exports = serde_json::json!({
        "./*": {
            "import": "./esm/*.mjs",
            "require": "./cjs/*.cjs"
        }
    });

    assert_eq!(
        resolve_export_subpath(&exports, "./feature"),
        Some("./esm/feature.mjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_for_load(&exports, "./feature", WorkspaceLoadKind::Require),
        Some("./cjs/feature.cjs".to_string())
    );

    let multi_star_target = serde_json::json!({"./*": "./dist/*/*.mjs"});
    assert_eq!(
        resolve_export_subpath_for_load(&multi_star_target, "./feature", WorkspaceLoadKind::Import),
        None
    );
}

#[test]
fn import_kinds_map_to_their_module_load_condition() {
    assert_eq!(
        WorkspaceLoadKind::from(no_mistakes_ts_facts::extract::ImportKind::Require),
        WorkspaceLoadKind::Require
    );
    assert_eq!(
        WorkspaceLoadKind::from(no_mistakes_ts_facts::extract::ImportKind::RequireResolve),
        WorkspaceLoadKind::Require
    );
    assert_eq!(
        WorkspaceLoadKind::from(no_mistakes_ts_facts::extract::ImportKind::Type),
        WorkspaceLoadKind::Type
    );
    for kind in [
        no_mistakes_ts_facts::extract::ImportKind::Static,
        no_mistakes_ts_facts::extract::ImportKind::Dynamic,
    ] {
        assert_eq!(WorkspaceLoadKind::from(kind), WorkspaceLoadKind::Import);
    }
}

#[test]
fn require_root_reuses_shared_entry_fallback_for_an_unbuilt_export() {
    let source = PathBuf::from("/repo/packages/api/src/index.cjs");
    let map = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from("/repo/packages/api"),
        entry: Some(source.clone()),
        exports: Some(serde_json::json!("./dist/index.cjs")),
        imports: None,
    }]);
    let visible = std::collections::HashSet::from([source.clone()]);

    assert_eq!(
        map.resolve_specifier_from_visible_for_load(
            "@x/api",
            &visible,
            WorkspaceLoadKind::Require,
        ),
        Some(source)
    );
}

#[test]
fn root_entry_remains_a_fallback_when_exports_has_no_root_target() {
    let package = WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from("/repo/packages/api"),
        entry: Some(PathBuf::from("/repo/packages/api/index.mts")),
        exports: Some(serde_json::json!({"./feature": "./feature.mts"})),
        imports: None,
    };

    assert_eq!(
        package.root_base_for_load(WorkspaceLoadKind::Require, &[]),
        Some(PathBuf::from("/repo/packages/api/index.mts"))
    );
}

#[test]
fn import_root_entry_preserves_the_package_entry_fallback() {
    let package = WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from("/repo/packages/api"),
        entry: Some(PathBuf::from("/repo/packages/api/index.mts")),
        exports: Some(serde_json::json!({
            ".": {
                "import": "./missing.mjs",
                "require": "./missing.cjs"
            }
        })),
        imports: None,
    };

    assert_eq!(
        package.root_base_for_load(WorkspaceLoadKind::Import, &[]),
        Some(PathBuf::from("/repo/packages/api/index.mts"))
    );
    assert_eq!(
        package.root_base_for_load(WorkspaceLoadKind::Require, &[]),
        Some(PathBuf::from("/repo/packages/api/missing.cjs"))
    );
}

#[test]
fn deleted_workspace_candidates_scan_only_their_load_kind_export() {
    let import_target = PathBuf::from("/repo/packages/api/dual.mjs");
    let require_target = PathBuf::from("/repo/packages/api/dual.cjs");
    let map = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from("/repo/packages/api"),
        entry: None,
        exports: Some(serde_json::json!({
            "./dual": {
                "import": "./dual.mjs",
                "require": "./dual.cjs"
            }
        })),
        imports: None,
    }]);
    let importer = Path::new("/repo/src/consumer.ts");
    let visible = std::collections::HashSet::new();

    for (load, target) in [
        (WorkspaceLoadKind::Import, import_target),
        (WorkspaceLoadKind::Require, require_target),
    ] {
        let mut visited = Vec::new();
        map.visit_candidates_before_target(
            "@x/api/dual",
            (importer, &[]),
            Some(&target),
            &visible,
            load,
            |candidate| visited.push(candidate.to_path_buf()),
        );
        assert!(visited.is_empty(), "{load:?}: {visited:?}");
    }
}

#[test]
fn deleted_root_candidates_scan_the_manifest_export_before_entry_fallback() {
    let export_target = PathBuf::from("/repo/packages/api/lib/index.mjs");
    let fallback = PathBuf::from("/repo/packages/api/src/index.mjs");
    let map = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from("/repo/packages/api"),
        entry: Some(fallback.clone()),
        exports: Some(serde_json::json!("./lib/index.mjs")),
        imports: None,
    }]);
    let importer = Path::new("/repo/src/consumer.ts");
    let visible = std::collections::HashSet::from([fallback.clone()]);

    for load in [WorkspaceLoadKind::Import, WorkspaceLoadKind::Require] {
        let mut visited = Vec::new();
        map.visit_candidates_before_target(
            "@x/api",
            (importer, &[]),
            Some(&fallback),
            &visible,
            load,
            |candidate| visited.push(candidate.to_path_buf()),
        );
        assert_eq!(
            visited.first(),
            Some(&export_target),
            "{load:?}: {visited:?}"
        );
    }
}

#[test]
fn unresolved_workspace_candidates_scan_the_selected_load_export() {
    let import_target = PathBuf::from("/repo/packages/api/dual.mjs");
    let require_target = PathBuf::from("/repo/packages/api/dual.cjs");
    let map = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from("/repo/packages/api"),
        entry: None,
        exports: Some(serde_json::json!({
            "./dual": {
                "import": "./dual.mjs",
                "require": "./dual.cjs"
            }
        })),
        imports: None,
    }]);
    let importer = Path::new("/repo/src/consumer.ts");
    let visible = std::collections::HashSet::new();

    for (load, selected, other) in [
        (WorkspaceLoadKind::Import, &import_target, &require_target),
        (WorkspaceLoadKind::Require, &require_target, &import_target),
    ] {
        let mut visited = Vec::new();
        map.visit_candidates_before_target(
            "@x/api/dual",
            (importer, &[]),
            None,
            &visible,
            load,
            |candidate| visited.push(candidate.to_path_buf()),
        );
        assert_eq!(visited.first(), Some(selected), "{load:?}: {visited:?}");
        assert!(!visited.contains(other), "{load:?}: {visited:?}");
    }
}

#[test]
fn ordered_imports_keep_the_last_block_or_error_and_redirect_with_the_load_kind() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/json-asset-bindings/node-condition/catalog");
    let dir = normalize_path(&dir);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("ordered-manifest.txt")).unwrap()).unwrap();
    let imports = &manifest["imports"];
    let load = WorkspaceLoadKind::Require;
    assert!(matches!(
        package_target(&imports["#blocked"], load, true),
        PackageTarget::Blocked
    ));
    assert!(matches!(
        package_target(&imports["#invalid"], load, true),
        PackageTarget::Invalid
    ));
    let map = WorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@fixture/dual-catalog".to_string(),
        dir: dir.clone(),
        entry: Some(dir.join("normalize.ts")),
        exports: Some(manifest["exports"].clone()),
        imports: Some(imports.clone()),
    }]);
    for (specifier, expected) in [
        ("#raw", "unrelated.ts"),
        ("#local", "normalize.ts"),
        ("#unmatched", "normalize.ts"),
    ] {
        assert_eq!(
            map.resolve_specifier_from_for_load(specifier, &dir.join("normalize.ts"), load),
            Some(dir.join(expected)),
            "{specifier}"
        );
    }
}

#[test]
fn indexed_root_self_references_respect_ancestor_manifests() {
    let root = WorkspacePackage {
        name: "@x/root".into(),
        dir: "/repo".into(),
        entry: None,
        exports: Some(serde_json::json!("./index.mts")),
        imports: None,
    };
    let workspace = WorkspaceMap::default()
        .with_root_package(Some(root))
        .with_manifest_dirs([PathBuf::from("/repo/nested")]);
    let indexed = IndexedWorkspaceMap::new(workspace, Default::default(), Default::default());
    for (name, path, expected) in [
        ("@x/root", "/repo/src/app.mts", true),
        ("@x/root", "/repo/nested/app.mts", false),
        ("@x/root", "/outside/app.mts", false),
        ("@x/other", "/repo/src/app.mts", false),
    ] {
        let importer = Path::new(path);
        assert_eq!(indexed.recognizes_specifier_from(name, importer), expected);
        assert_eq!(
            indexed.workspace.recognizes_specifier_from(name, importer),
            expected
        );
    }
}
