use super::*;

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

#[test]
fn strict_require_exports_resolution_does_not_probe_extensions() {
    let feature_ts = PathBuf::from("/repo/packages/api/feature.ts");
    let visible = std::collections::HashSet::from([feature_ts]);
    let map = IndexedWorkspaceMap::from_packages(vec![
        WorkspacePackage {
            name: "@x/app".to_string(),
            dir: PathBuf::from("/repo/packages/app"),
            entry: None,
            exports: None,
            imports: Some(serde_json::json!({"#feature": "@x/api/feature"})),
        },
        WorkspacePackage {
            name: "@x/api".to_string(),
            dir: PathBuf::from("/repo/packages/api"),
            entry: None,
            exports: Some(serde_json::json!({"./feature": "./feature"})),
            imports: None,
        },
    ]);

    assert_eq!(
        map.resolve_created_require_redirect_from_file_visible(
            "#feature",
            Path::new("/repo/packages/app/src/loader.mts"),
            &visible,
        ),
        None
    );
}

#[test]
fn created_require_redirects_do_not_probe_legacy_subpath_extensions() {
    let settings_json = PathBuf::from("/repo/packages/api/settings.json");
    let explicit_json = PathBuf::from("/repo/packages/api/explicit.json");
    let visible = std::collections::HashSet::from([settings_json.clone(), explicit_json.clone()]);
    let map = IndexedWorkspaceMap::from_packages(vec![
        WorkspacePackage {
            name: "@x/app".to_string(),
            dir: PathBuf::from("/repo/packages/app"),
            entry: None,
            exports: None,
            imports: Some(serde_json::json!({
                "#settings": "@x/api/settings",
                "#explicit": "@x/api/explicit.json"
            })),
        },
        WorkspacePackage {
            name: "@x/api".to_string(),
            dir: PathBuf::from("/repo/packages/api"),
            entry: None,
            exports: None,
            imports: None,
        },
    ]);
    let importer = Path::new("/repo/packages/app/src/loader.mts");

    assert_eq!(
        map.resolve_created_require_redirect_from_file_visible("#settings", importer, &visible),
        None
    );
    assert_eq!(
        map.resolve_created_require_redirect_from_file_visible("#explicit", importer, &visible),
        Some(explicit_json)
    );
}
