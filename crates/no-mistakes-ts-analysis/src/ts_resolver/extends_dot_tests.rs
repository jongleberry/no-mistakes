use super::unit_tests::saved_resolver_fixture;
use super::*;

#[test]
fn extends_dot_and_dotdot_read_directory_tsconfig_over_sibling_json() {
    for case in [
        "extends-dot-with-sibling-json",
        "extends-dot-with-sibling-json-clean",
    ] {
        let dir = saved_resolver_fixture(case);
        let root = normalize_path(dir.path());
        for (config, expected_target) in [
            ("workspace/app/tsconfig.json", "workspace/shared/parent.ts"),
            (
                "workspace/app/tsconfig.app.json",
                "workspace/shared/parent.ts",
            ),
            (
                "workspace/self/tsconfig.app.json",
                "workspace/shared/self.ts",
            ),
        ] {
            let tc = load_tsconfig(&root.join(config)).unwrap();
            let importer = root.join(config).parent().unwrap().join("main.ts");
            let spec = if config.contains("/self/") {
                "@self"
            } else {
                "@parent"
            };
            assert_eq!(
                resolve_import(spec, &importer, &tc),
                Some(root.join(expected_target)),
                "{case}: {config}"
            );
        }
        assert_eq!(
            resolve_extended_config(&root.join("workspace/app"), "."),
            root.join("workspace/app/tsconfig.json")
        );
        assert_eq!(
            resolve_extended_config(&root.join("workspace/app"), ".."),
            root.join("workspace/tsconfig.json")
        );
        assert_eq!(
            resolve_extended_config(&root.join("workspace/app"), "../.."),
            root.join("tsconfig.json")
        );
        assert_eq!(
            resolve_extended_config(&root.join("workspace"), "./app/"),
            root.join("workspace/app.json")
        );
        let visible = [
            "tsconfig.json",
            "workspace.json",
            "workspace/tsconfig.json",
            "workspace/app.json",
            "workspace/app/tsconfig.json",
            "workspace/app/tsconfig.app.json",
            "workspace/app/main.ts",
            "workspace/self.json",
            "workspace/self/tsconfig.json",
            "workspace/self/tsconfig.app.json",
            "workspace/self/main.ts",
            "workspace/shared/parent.ts",
            "workspace/shared/self.ts",
            "workspace/other/parent.ts",
            "workspace/other/self.ts",
        ]
        .map(|rel| root.join(rel));
        let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
        let resolver = ScopedImportResolver::unbounded(&catalog);
        assert_eq!(
            resolver.resolve("@parent", &root.join("workspace/app/main.ts")),
            Some(root.join("workspace/shared/parent.ts")),
            "{case}: catalog app"
        );
        assert_eq!(
            resolver.resolve("@self", &root.join("workspace/self/main.ts")),
            Some(root.join("workspace/shared/self.ts")),
            "{case}: catalog self"
        );
    }
}

#[test]
fn base_file_before_directory_and_explicit_base_file_fixtures_resolve_shared_fruit() {
    for case in ["base-file-before-directory", "explicit-base-file"] {
        let dir = saved_resolver_fixture(case);
        let root = normalize_path(dir.path());
        let visible = [
            "tsconfig.json",
            "app/tsconfig.json",
            "app/main.ts",
            "app/main.test.ts",
            "settings/mid.json",
            "settings/base.json",
            "settings/base/tsconfig.json",
            "shared/fruit.ts",
            "other/fruit.ts",
        ]
        .map(|rel| root.join(rel));
        let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
        let resolver = ScopedImportResolver::unbounded(&catalog);
        assert_eq!(
            resolver.resolve("@fruit", &root.join("app/main.ts")),
            Some(root.join("shared/fruit.ts")),
            "{case}"
        );
    }
}
