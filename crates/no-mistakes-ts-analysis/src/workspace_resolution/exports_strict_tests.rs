use super::*;

#[test]
fn strict_require_exports_do_not_fall_back_to_import_or_types() {
    let import_only = serde_json::json!({"import": "./esm.mjs"});
    let types_only = serde_json::json!({"types": "./types.d.ts"});
    let require_only = serde_json::json!({"require": "./cjs.cjs"});

    assert_eq!(
        exports_to_entry_path_strict_for_load(&import_only, WorkspaceLoadKind::Require),
        None
    );
    assert_eq!(
        exports_to_entry_path_strict_for_load(&types_only, WorkspaceLoadKind::Require),
        None
    );
    assert_eq!(
        exports_to_entry_path_strict_for_load(&require_only, WorkspaceLoadKind::Require),
        Some("./cjs.cjs".to_string())
    );
    assert_eq!(
        exports_to_entry_path_strict_for_load(&serde_json::Value::Null, WorkspaceLoadKind::Require),
        None
    );
}

#[test]
fn strict_require_subpaths_reject_import_only_targets() {
    let exports = serde_json::json!({
        "./import-only": {"import": "./import-only.mjs"},
        "./dual": {"import": "./dual.mjs", "require": "./dual.cjs"}
    });

    assert_eq!(
        resolve_export_subpath_strict_for_load(
            &exports,
            "./import-only",
            WorkspaceLoadKind::Require
        ),
        None
    );
    assert_eq!(
        resolve_export_subpath_strict_for_load(&exports, "./dual", WorkspaceLoadKind::Require),
        Some("./dual.cjs".to_string())
    );
    assert_eq!(
        resolve_export_subpath_strict_for_load(&exports, "./missing", WorkspaceLoadKind::Require),
        None
    );
}

#[test]
fn strict_require_root_uses_the_legacy_entry_instead_of_package_entry() {
    let package = WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from("/repo/packages/api"),
        entry: Some(PathBuf::from("/repo/packages/api/module.mts")),
        exports: None,
        imports: None,
    };
    let require_entry = PathBuf::from("/repo/packages/api/main.cts");

    assert_eq!(
        package.strict_require_root_base(Some(&require_entry)),
        Some(require_entry.clone())
    );

    let exported = WorkspacePackage {
        exports: Some(serde_json::json!({
            ".": {"require": "./main.cts", "import": "./module.mts"}
        })),
        ..package
    };
    assert_eq!(
        exported.strict_require_root_base(Some(&require_entry)),
        Some(PathBuf::from("/repo/packages/api/main.cts"))
    );

    let import_only = WorkspacePackage {
        exports: Some(serde_json::json!({".": {"import": "./module.mts"}})),
        ..exported
    };
    assert_eq!(
        import_only.strict_require_root_base(Some(&require_entry)),
        None
    );
}

#[test]
fn strict_require_subpaths_without_exports_use_legacy_file_resolution() {
    let package = WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from("/repo/packages/api"),
        entry: None,
        exports: None,
        imports: None,
    };

    assert_eq!(
        package.strict_require_subpath_base("./feature"),
        Some(PathBuf::from("/repo/packages/api/feature"))
    );
}

#[test]
fn created_require_redirects_reject_local_and_non_private_targets() {
    let map = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@x/app".to_string(),
        dir: PathBuf::from("/repo/packages/app"),
        entry: None,
        exports: None,
        imports: Some(serde_json::json!({
            "#local": "./local.cts",
            "#missing": "@x/missing"
        })),
    }]);
    let visible = std::collections::HashSet::new();
    let importer = Path::new("/repo/packages/app/src/loader.mts");

    for specifier in ["feature", "#local", "#missing"] {
        assert_eq!(
            map.resolve_created_require_redirect_from_file_visible(specifier, importer, &visible),
            None
        );
    }
}

#[test]
fn created_require_redirects_use_strict_imports_and_legacy_entries() {
    let main = PathBuf::from("/repo/packages/api/main.cts");
    let module = PathBuf::from("/repo/packages/api/module.mts");
    let map = IndexedWorkspaceMap::from_packages(vec![
        WorkspacePackage {
            name: "@x/app".to_string(),
            dir: PathBuf::from("/repo/packages/app"),
            entry: Some(PathBuf::from("/repo/packages/app/index.mts")),
            exports: None,
            imports: Some(serde_json::json!({
                "#feature": {
                    "node": "@x/api",
                    "default": "@x/api/missing"
                }
            })),
        },
        WorkspacePackage {
            name: "@x/api".to_string(),
            dir: PathBuf::from("/repo/packages/api"),
            entry: Some(module.clone()),
            exports: None,
            imports: None,
        },
    ])
    .with_require_entries(std::collections::BTreeMap::from([(
        PathBuf::from("/repo/packages/api"),
        main.clone(),
    )]));
    let visible = std::collections::HashSet::from([main.clone(), module]);

    assert_eq!(
        map.resolve_created_require_redirect_from_file_visible(
            "#feature",
            Path::new("/repo/packages/app/src/loader.mts"),
            &visible,
        ),
        Some(main)
    );
}
