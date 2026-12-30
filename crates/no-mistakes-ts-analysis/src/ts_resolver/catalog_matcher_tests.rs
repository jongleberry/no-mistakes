use super::unit_tests::{
    absolute_glob_rules_fixture, bracket_config_directory_fixture, exact_include_files_fixture,
    include_config_directory_fixture, trailing_directory_include_tsconfig_fixture,
    workspace_tsconfig_fixture,
};
use super::*;

#[test]
fn catalog_matcher_respects_files_includes_excludes_and_out_dir() {
    let root = workspace_tsconfig_fixture();
    let explicit = root.join("explicit.ts");
    let outside_explicit = root.join("../outside-explicit.ts");
    let matcher = ConfigMatcher {
        dir: root.clone(),
        real_dir: root.clone(),
        files: Some(BTreeSet::from([explicit.clone(), outside_explicit.clone()])),
        includes: None,
        excludes: Vec::new(),
        out_dir: None,
        root_dir: None,
        allow_js: false,
        linked: None,
    };
    assert!(matcher.owns(&explicit));
    assert!(matcher.owns(&outside_explicit));
    assert!(!matcher.owns(&root.join("other.ts")));
    assert!(!matcher.owns(Path::new("/outside.ts")));

    let matcher = ConfigMatcher {
        dir: root.clone(),
        real_dir: root.clone(),
        files: None,
        includes: Some(vec![GlobRule::new(&root, "src/**/*.ts").unwrap()]),
        excludes: vec![GlobRule::new(&root, "src/excluded/**").unwrap()],
        out_dir: Some(root.join("dist")),
        root_dir: None,
        allow_js: false,
        linked: None,
    };
    assert!(matcher.owns(&root.join("src/ok.ts")));
    assert!(!matcher.owns(&root.join("src/excluded/no.ts")));
    assert!(!matcher.owns(&root.join("dist/output.ts")));
    assert!(!matcher.owns(&root.join("src/no.js")));
    assert!(!matcher.owns(&root.join("README.md")));
    let outside_include = GlobRule::new(&root, "../outside/**/*.ts").unwrap();
    assert!(outside_include.matches(&root.join("../outside/src/value.ts")));
    assert!(GlobRule::new(&root, "[").is_none());
    assert!(!GlobRule::new(&root, "")
        .unwrap()
        .matches(Path::new("/outside")));
}

#[test]
fn catalog_matcher_treats_exact_include_files_as_exact() {
    let root = exact_include_files_fixture();
    let config = root.join("tsconfig.json");
    let entry = root.join("src/entry.ts");
    let sibling = root.join("src/sibling.ts");
    let module = root.join("src/module.mts");
    let other_module = root.join("src/other.mts");
    let nested = root.join("directory/nested.ts");
    let visible = vec![
        config.clone(),
        entry.clone(),
        sibling.clone(),
        module.clone(),
        other_module.clone(),
        nested.clone(),
    ];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(matcher.owns(&module));
    assert!(matcher.owns(&nested));
    assert!(!matcher.owns(&sibling));
    assert!(!matcher.owns(&other_module));
}

#[test]
fn catalog_matcher_treats_dot_include_as_the_config_directory() {
    let root = include_config_directory_fixture();
    let config = root.join("tsconfig.json");
    let entry = root.join("src/entry.ts");
    let nested = root.join("src/nested/value.ts");
    let script = root.join("scripts/setup.mts");
    let visible = vec![
        config.clone(),
        entry.clone(),
        nested.clone(),
        script.clone(),
    ];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(matcher.owns(&nested));
    assert!(matcher.owns(&script));
}

#[test]
fn catalog_matcher_keeps_a_bracket_config_directory_literal() {
    let root = bracket_config_directory_fixture();
    let config = root.join("apps/[tenant]/tsconfig.json");
    let [entry, generated, setup, twin] = [
        "apps/[tenant]/src/entry.ts",
        "apps/[tenant]/src/generated/client.ts",
        "apps/[tenant]/scripts/setup.ts",
        "apps/t/src/entry.ts",
    ]
    .map(|file| root.join(file));
    let visible = [&config, &entry, &generated, &setup, &twin].map(Clone::clone);
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(matcher.owns(&setup));
    assert!(!matcher.owns(&generated));
    assert!(!matcher.owns(&twin));
}

#[test]
fn catalog_matcher_accepts_directory_includes_with_trailing_separators() {
    let root = trailing_directory_include_tsconfig_fixture();
    let config = root.join("tsconfig.json");
    let entry = root.join("src/entry.ts");
    let setup = root.join("scripts/setup.ts");
    let visible = [config.clone(), entry.clone(), setup.clone()];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(matcher.owns(&setup));
}

#[test]
fn catalog_matcher_matches_absolute_config_dir_include_and_exclude_globs() {
    let root = absolute_glob_rules_fixture();
    let config = root.join("tsconfig.json");
    let included = root.join("src/included.ts");
    let excluded = root.join("src/excluded/value.ts");
    let visible = [config.clone(), included.clone(), excluded.clone()];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    // `${configDir}` expands before glob matching, so both rules are absolute.
    assert!(matcher.owns(&included));
    assert!(!matcher.owns(&excluded));
    assert!(!matcher.owns(&root.join("outside.ts")));
}

#[test]
fn catalog_matcher_expands_directory_after_wildcard_parent() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/wildcard-parent"),
    );
    let config = root.join("tsconfig.json");
    let entry = root.join("modules/ui/src/a.ts");
    let visible = [config.clone(), entry.clone()];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&entry));
    assert!(!GlobRule::new(&root, "modules/*").unwrap().matches(&entry));
}

#[test]
fn catalog_matcher_bounds_parent_include_to_its_subtree() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/parent-boundary"),
    );
    let config = root.join("lib/tests/tsconfig.json");
    let index = root.join("lib/index.ts");
    let local = root.join("lib/tests/local.ts");
    let sibling = root.join("sibling/other.ts");
    let tool = root.join("tool.ts");
    let visible = [
        config.clone(),
        index.clone(),
        local.clone(),
        sibling.clone(),
        tool.clone(),
    ];
    let mut builder = CatalogBuilder::new(&root, std::slice::from_ref(&root), &visible, None, None);
    let matcher = builder.load_effective(&config).unwrap().matcher();

    assert!(matcher.owns(&index));
    assert!(!matcher.owns(&tool));
    assert!(!matcher.owns(&sibling));
    assert!(matcher.owns(&local));
}

#[test]
fn catalog_builder_skips_linked_alias_lookups_without_directory_links() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct CountingSources {
        aliases: AtomicUsize,
        walks: AtomicUsize,
    }
    impl crate::source_access::SourceAccess for CountingSources {
        fn read_path(&self, path: &Path) -> crate::source_access::SourceReadOutcome {
            crate::source_access::read_prepared_or_open(None, path)
        }
        fn read_source_path(&self, path: &Path) -> crate::source_access::SourceReadOutcome {
            crate::source_access::read_prepared_or_open(None, path)
        }
        fn parse_json_path(&self, path: &Path) -> crate::source_access::JsonParseOutcome {
            let text = crate::source_access::read_prepared_or_open(None, path)
                .map_err(crate::source_access::DocumentLoadError::Io)?;
            jsonc_parser::parse_to_serde_value(&text, &jsonc_parser::ParseOptions::default())
                .map(|value: Option<serde_json::Value>| {
                    std::sync::Arc::new(value.unwrap_or(serde_json::Value::Null))
                })
                .map_err(|error| {
                    crate::source_access::DocumentLoadError::Io(std::sync::Arc::new(
                        std::io::Error::new(std::io::ErrorKind::InvalidData, error),
                    ))
                })
        }
        fn has_directory_links(&self) -> bool {
            false
        }
        fn project_linked_walk(&self, _path: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
            self.walks.fetch_add(1, Ordering::Relaxed);
            (Vec::new(), Vec::new())
        }
        fn linked_visible_aliases(&self) -> &[crate::source_access::LinkedDirectoryAlias] {
            self.aliases.fetch_add(1, Ordering::Relaxed);
            &[]
        }
    }
    let root = include_config_directory_fixture();
    let visible = vec![
        root.join("tsconfig.json"),
        root.join("src/entry.ts"),
        root.join("src/nested/value.ts"),
    ];
    let sources = CountingSources {
        aliases: AtomicUsize::new(0),
        walks: AtomicUsize::new(0),
    };
    let _catalog = CatalogBuilder::new(
        &root,
        std::slice::from_ref(&root),
        &visible,
        Some(&sources),
        None,
    )
    .with_visible_covering_ownership()
    .build();
    assert_eq!(sources.aliases.load(Ordering::Relaxed), 0);
    assert_eq!(sources.walks.load(Ordering::Relaxed), 0);
}
