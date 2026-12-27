use super::*;

const MALFORMED_DIRS: &[&str] = &[
    "malformed/string-bundler",
    "malformed/string-node10",
    "malformed/list-bundler",
    "malformed/list-node10",
    "malformed/object-bundler",
    "malformed/object-node10",
    "malformed/extends-bundler",
    "malformed/extends-node10",
    "malformed/child-overrides-valid",
];

#[test]
fn malformed_custom_conditions_count_as_unset_and_preserve_paths_in_both_loaders() {
    let root = fixture_root();
    let mut visible = fixture_visible(&root);
    let mut candidate_roots = Vec::new();
    for base in [
        "malformed/base-bundler.json",
        "malformed/base-node10.json",
        "malformed/base-valid-paths.json",
    ] {
        visible.push(normalize_path(&fixture_path(&root, base)));
    }
    for dir in MALFORMED_DIRS {
        candidate_roots.push(normalize_path(&fixture_path(&root, dir)));
        for name in ["tsconfig.json", "entry.ts", "broken-alias.ts", "barrel.ts"] {
            visible.push(normalize_path(&fixture_path(
                &root,
                &format!("{dir}/{name}"),
            )));
        }
    }
    let visible_set: crate::fx::PathSet = visible.iter().cloned().collect();
    let expected_tide = normalize_path(&fixture_path(&root, "tide.ts"));

    let catalog = TsConfigCatalog::from_visible(&root, &candidate_roots, &visible);
    assert!(
        catalog.diagnostics().is_empty(),
        "{:?}",
        catalog.diagnostics()
    );
    let scoped = ScopedImportResolver::from_visible(&catalog, &visible_set);

    for dir in MALFORMED_DIRS {
        let config_path = fixture_path(&root, &format!("{dir}/tsconfig.json"));
        let entry = fixture_path(&root, &format!("{dir}/entry.ts"));

        let loaded = load_tsconfig_with_options(&config_path, None)
            .unwrap_or_else(|err| panic!("{dir}: {err:#}"));
        assert!(loaded.custom_conditions.is_empty(), "{dir}");
        let direct = ImportResolver::new(&loaded.config).with_visible(&visible_set);
        assert_eq!(
            direct.resolve("@alias/tide", &entry),
            Some(expected_tide.clone()),
            "lightweight {dir}"
        );

        let loaded_plain =
            load_tsconfig(&config_path).unwrap_or_else(|err| panic!("{dir}: {err:#}"));
        assert_eq!(loaded_plain.paths.len(), 1, "{dir}");

        assert!(scoped.custom_conditions(&entry).is_empty(), "scoped {dir}");
        assert_eq!(
            scoped.resolve("@alias/tide", &entry),
            Some(expected_tide.clone()),
            "scoped {dir}"
        );

        let forced = TsConfigCatalog::forced(&root, loaded_plain, Some(config_path));
        assert!(forced.diagnostics().is_empty(), "forced {dir}");
        let forced_scoped = ScopedImportResolver::from_visible(&forced, &visible_set);
        assert!(
            forced_scoped.custom_conditions(&entry).is_empty(),
            "forced conditions {dir}"
        );
        assert_eq!(
            forced_scoped.resolve("@alias/tide", &entry),
            Some(expected_tide.clone()),
            "forced resolve {dir}"
        );
    }
}
