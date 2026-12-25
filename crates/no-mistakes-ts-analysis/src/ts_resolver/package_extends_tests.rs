//! An `extends` that names a package gives the aliases of the installed config.
use super::*;

fn saved(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/package-aliases")
            .join(name),
    )
}

fn unloaded(name: &str) -> Vec<(String, bool)> {
    let (_, _, unloaded) =
        load_tsconfig_with_path_locations(&saved(name).join("tsconfig.json")).unwrap();
    unloaded
        .into_iter()
        .map(|package| (package.specifier, package.installed))
        .collect()
}

#[test]
fn installed_packages_give_their_aliases() {
    // `(fixture, specifier, expected file)`
    let cases = [
        // `tsconfig` in package.json, with `baseUrl`
        ("field", "@app/a", "src/a.ts"),
        // a link into the repository: values start where the package really is
        ("linked", "@app/a", "src/a.ts"),
        // the package's own dependency sits next to where it really is
        ("pnpm", "@app/a", "src/a.ts"),
        // a dot in the name is not a file extension
        ("dotted", "@app/a", "src/a.ts"),
        ("relative-dotted", "@app/a", "src/a.ts"),
        // the `exports` map, with the conditions of `require`
        ("exports-subpath", "@app/a", "src/a.ts"),
        ("exports-root", "@app/a", "src/a.ts"),
        // the later entry of an `extends` array wins
        (
            "order",
            "@package/a",
            "node_modules/@acme/tsconfig/package/a.ts",
        ),
    ];
    for (name, specifier, expected) in cases {
        let root = saved(name);
        let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
        assert_eq!(
            resolve_import(specifier, &root.join("main.ts"), &tsconfig),
            Some(root.join(expected)),
            "{name}"
        );
        assert!(unloaded(name).is_empty(), "{name}");
    }
}

#[test]
fn automatic_configs_read_a_linked_package_where_it_is() {
    let root = saved("linked");
    let visible = [
        root.join("tsconfig.json"),
        root.join("packages/tsconfig/tsconfig.json"),
        root.join("src/a.ts"),
    ];
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
    let visible = visible.into_iter().collect::<crate::fx::PathSet>();
    let resolver = ScopedImportResolver::new(&catalog, &visible);
    assert_eq!(
        resolver.resolve("@app/a", &root.join("main.ts")),
        Some(root.join("src/a.ts"))
    );
}

#[test]
fn a_package_that_is_not_read_is_named_only_without_other_paths() {
    let absent = ("@acme/absent".to_string(), false);
    assert_eq!(unloaded("missing-in-base"), [absent.clone(), absent]);
    assert_eq!(
        unloaded("missing-file"),
        [("@acme/tsconfig/absent.json".to_string(), true)]
    );
    // Neither the `exports` map nor the package's files give this config.
    assert_eq!(
        unloaded("exports-unlisted"),
        [("@acme/tsconfig/other".to_string(), true)]
    );
    // The chain leads back to the entry config, so the package cannot be used.
    assert_eq!(unloaded("cycle"), [("@acme/tsconfig".to_string(), true)]);
    assert!(unloaded("missing-own-paths").is_empty());
}
