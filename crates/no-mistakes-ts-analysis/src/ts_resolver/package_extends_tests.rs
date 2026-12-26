//! An `extends` that names a package gives the aliases of the installed config.
use super::*;

fn saved(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/package-aliases")
            .join(name),
    )
}

fn unloaded(name: &str) -> Vec<(String, UnloadedBaseReason)> {
    let (_, _, unloaded) =
        load_tsconfig_with_path_locations(&saved(name).join("tsconfig.json")).unwrap();
    unloaded
        .into_iter()
        .map(|base| (base.specifier, base.reason))
        .collect()
}

struct CountingSources {
    json_reads: std::sync::Mutex<std::collections::BTreeMap<PathBuf, usize>>,
}

impl CountingSources {
    fn new() -> Self {
        Self {
            json_reads: std::sync::Mutex::new(std::collections::BTreeMap::new()),
        }
    }

    fn count(&self, path: &Path) -> usize {
        self.json_reads
            .lock()
            .unwrap()
            .get(&normalize_path(path))
            .copied()
            .unwrap_or(0)
    }
}

impl crate::source_access::SourceAccess for CountingSources {
    fn read_path(&self, path: &Path) -> crate::source_access::SourceReadOutcome {
        std::fs::read_to_string(path)
            .map(Arc::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> crate::source_access::SourceReadOutcome {
        self.read_path(path)
    }

    fn parse_json_path(&self, path: &Path) -> crate::source_access::JsonParseOutcome {
        *self
            .json_reads
            .lock()
            .unwrap()
            .entry(normalize_path(path))
            .or_default() += 1;
        let text = std::fs::read_to_string(path)
            .map_err(|error| crate::source_access::JsonLoadError::Io(Arc::new(error)))?;
        serde_json::from_str(&text)
            .map(Arc::new)
            .map_err(|error| crate::source_access::JsonLoadError::Syntax(Arc::new(error)))
    }
}

#[test]
fn manifest_is_read_once_through_source_store() {
    let field_root = saved("field");
    let field_sources = CountingSources::new();
    let tsconfig =
        load_tsconfig_from_source_store(&field_root.join("tsconfig.json"), &field_sources).unwrap();
    assert_eq!(
        resolve_import("@app/a", &field_root.join("main.ts"), &tsconfig),
        Some(field_root.join("src/a.ts"))
    );
    assert_eq!(
        field_sources.count(&field_root.join("node_modules/@acme/tsconfig/package.json")),
        1
    );

    let linked_root = saved("linked");
    let visible = [
        linked_root.join("tsconfig.json"),
        linked_root.join("packages/tsconfig/tsconfig.json"),
        linked_root.join("src/a.ts"),
    ];
    let linked_sources = CountingSources::new();
    let catalog = CatalogBuilder::new(
        &linked_root,
        std::slice::from_ref(&linked_root),
        &visible,
        Some(&linked_sources),
        None,
    )
    .build();
    let visible = visible.into_iter().collect::<crate::fx::PathSet>();
    let resolver = ScopedImportResolver::new(&catalog, &visible);
    assert_eq!(
        resolver.resolve("@app/a", &linked_root.join("main.ts")),
        Some(linked_root.join("src/a.ts"))
    );
    assert_eq!(
        linked_sources.count(&linked_root.join("node_modules/@acme/tsconfig/package.json")),
        1
    );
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
    let absent = (
        "@acme/absent".to_string(),
        UnloadedBaseReason::PackageNotInstalled,
    );
    assert_eq!(unloaded("missing-in-base"), [absent.clone(), absent]);
    assert_eq!(
        unloaded("missing-file"),
        [(
            "@acme/tsconfig/absent.json".to_string(),
            UnloadedBaseReason::PackageUnreadable,
        )]
    );
    // Neither the `exports` map nor the package's files give this config.
    assert_eq!(
        unloaded("exports-unlisted"),
        [(
            "@acme/tsconfig/other".to_string(),
            UnloadedBaseReason::PackageUnreadable,
        )]
    );
    // The chain leads back to the entry config, so the package cannot be used.
    assert_eq!(
        unloaded("cycle"),
        [(
            "@acme/tsconfig".to_string(),
            UnloadedBaseReason::PackageUnreadable,
        )]
    );
    assert!(unloaded("missing-own-paths").is_empty());
    assert_eq!(
        unloaded("config-dir-extends"),
        [(
            "${configDir}/base.json".to_string(),
            UnloadedBaseReason::ConfigDirExtends,
        )]
    );
    assert!(unloaded("config-dir-own-paths").is_empty());
}

#[test]
fn inherits_alias_from_bom_prefixed_package_manifest() {
    let root = saved("dapple");
    let (config, _, unloaded) =
        load_tsconfig_with_path_locations(&root.join("tsconfig.json")).unwrap();
    assert!(unloaded.is_empty(), "{unloaded:?}");
    assert_eq!(
        resolve_import("hue/ink", &root.join("main.ts"), &config),
        Some(root.join("src/ink.ts"))
    );
}
