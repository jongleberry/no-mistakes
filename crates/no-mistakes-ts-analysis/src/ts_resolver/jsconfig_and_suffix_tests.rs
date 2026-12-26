use super::*;

fn fixture_dir(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

#[test]
fn strip_specifier_query_fragment_preserves_hash_imports() {
    assert_eq!(
        strip_specifier_query_fragment("./styles.css?inline"),
        "./styles.css"
    );
    assert_eq!(
        strip_specifier_query_fragment("./doc.mdx#section"),
        "./doc.mdx"
    );
    assert_eq!(strip_specifier_query_fragment("./a.css?raw#top"), "./a.css");
    assert_eq!(strip_specifier_query_fragment("#local/util"), "#local/util");
    assert_eq!(
        strip_specifier_query_fragment("#local/util?raw"),
        "#local/util"
    );
    assert_eq!(
        strip_specifier_query_fragment("#local/util#frag"),
        "#local/util"
    );
    assert_eq!(strip_specifier_query_fragment("?only-query"), "");
}

#[test]
fn expanded_static_asset_extensions_are_non_source() {
    for ext in [
        "woff", "woff2", "ttf", "otf", "mp4", "webm", "pdf", "yaml", "yml", "mdx", "graphql", "sql",
    ] {
        let path = PathBuf::from(format!("asset.{ext}"));
        assert!(
            has_explicit_non_source_extension(&path),
            "expected {ext} to be non-source"
        );
        let suffixed = PathBuf::from(format!("asset.{ext}?raw"));
        assert!(
            has_explicit_non_source_extension(&suffixed),
            "expected {ext}?raw to be non-source"
        );
    }
    assert!(!has_explicit_non_source_extension(Path::new(
        "worker.ts?worker"
    )));
    assert!(!has_explicit_non_source_extension(Path::new(
        "src/index.ts"
    )));
}

#[test]
fn jsconfig_discovered_when_tsconfig_absent_and_shadowed_when_present() {
    let js_root = fixture_dir("ts-jsconfig-aliases");
    let js_visible = vec![
        js_root.join("jsconfig.json"),
        js_root.join("src/app.js"),
        js_root.join("src/util.js"),
        js_root.join("src/barrel.js"),
    ];
    let js_set: crate::fx::PathSet = js_visible.iter().map(|p| normalize_path(p)).collect();
    assert_eq!(
        find_tsconfig(&js_root.join("src/app.js")),
        Some(js_root.join("jsconfig.json"))
    );
    assert_eq!(
        find_tsconfig_from_visible(&js_root.join("src/app.js"), &js_visible),
        Some(js_root.join("jsconfig.json"))
    );
    assert_eq!(
        find_tsconfig_from_normalized_visible(&js_root.join("src/app.js"), &js_set),
        Some(js_root.join("jsconfig.json"))
    );
    let catalog =
        TsConfigCatalog::from_visible(&js_root, std::slice::from_ref(&js_root), &js_visible);
    assert!(catalog.fixed_config().is_some());
    assert_eq!(
        catalog.provenance_for(&js_root.join("src/app.js")).config,
        Some(real_path(&js_root.join("jsconfig.json")).unwrap())
    );

    let both_root = fixture_dir("ts-jsconfig-shadowed-by-tsconfig");
    let both_visible = vec![
        both_root.join("tsconfig.json"),
        both_root.join("jsconfig.json"),
        both_root.join("ts-src/entry.ts"),
        both_root.join("ts-src/util.ts"),
        both_root.join("js-src/util.js"),
    ];
    let both_catalog =
        TsConfigCatalog::from_visible(&both_root, std::slice::from_ref(&both_root), &both_visible);
    assert_eq!(
        both_catalog
            .provenance_for(&both_root.join("ts-src/entry.ts"))
            .config,
        Some(real_path(&both_root.join("tsconfig.json")).unwrap())
    );
    assert_eq!(
        find_tsconfig(&both_root.join("ts-src/entry.ts")),
        Some(both_root.join("tsconfig.json"))
    );
}

#[test]
fn query_suffix_and_static_asset_candidates_resolve_cleanly() {
    let root = fixture_dir("ts-query-suffix-imports");
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let visible: crate::fx::PathSet = [
        "src/entry.ts",
        "src/util.ts",
        "src/styles.css",
        "src/shader.glsl",
        "src/assets/font.woff2",
        "src/worker.ts",
        "src/schema.sql",
        "src/query.graphql",
        "src/config.yaml",
        "src/doc.mdx",
    ]
    .into_iter()
    .map(|rel| normalize_path(&root.join(rel)))
    .collect();
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    let importer = root.join("src/entry.ts");

    assert_eq!(
        resolver.resolve("./styles.css?inline", &importer),
        Some(root.join("src/styles.css"))
    );
    assert_eq!(
        resolver.resolve("./shader.glsl?raw", &importer),
        Some(root.join("src/shader.glsl"))
    );
    assert_eq!(
        resolver.resolve("@/assets/font.woff2?url", &importer),
        Some(root.join("src/assets/font.woff2"))
    );
    assert_eq!(
        resolver.resolve("./worker.ts?worker", &importer),
        Some(root.join("src/worker.ts"))
    );
    assert_eq!(
        resolver.resolve("./doc.mdx#section", &importer),
        Some(root.join("src/doc.mdx"))
    );
    assert_eq!(resolver.resolve("?empty", &importer), None);
    assert!(resolver.matches_alias("@/assets/font.woff2?url"));

    // `.woff2` is an explicit non-source extension so it never probes `.woff2.ts`.
    let candidates = resolver.resolution_candidates("@/assets/font.woff2?url", &importer);
    assert!(candidates.contains(&root.join("src/assets/font.woff2")));
    assert!(!candidates.contains(&root.join("src/assets/font.woff2.ts")));
    assert!(!candidates.contains(&root.join("src/assets/font.ts")));
    // Candidate enumeration also covers a directory with the same name.
    assert!(candidates.contains(&root.join("src/assets/font.woff2/index.ts")));
    assert!(!candidates
        .iter()
        .any(|p| p.to_string_lossy().contains("?url")));
}

#[test]
fn tsconfig_search_normalizes_only_config_files() {
    use super::catalog_membership_work::WORK;

    let visible = [
        "/r/a.ts",
        "/r/package.json",
        "/r/src/b.ts",
        "/r/tsconfig.json",
    ]
    .map(PathBuf::from);
    WORK.with(|work| work.set((0, 0)));
    let found = find_tsconfig_from_visible(Path::new("/r/src/b.ts"), &visible);
    assert_eq!(found, Some(PathBuf::from("/r/tsconfig.json")));
    assert_eq!(WORK.with(|work| work.get().0), 1);
}

#[test]
fn a_jsx_specifier_reaches_its_source_only_when_the_literal_file_is_missing() {
    let visible: crate::fx::PathSet = [
        "/fixture/view.tsx",
        "/fixture/render.ts",
        "/fixture/kept.jsx",
        "/fixture/kept.tsx",
        "/fixture/render.d.ts",
        "/fixture/badge.d.ts",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    let tsconfig = TsConfig::default();
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    for (specifier, expected) in [
        ("./view.jsx", Some("/fixture/view.tsx")),
        ("./render.jsx", Some("/fixture/render.ts")),
        ("./kept.jsx", Some("/fixture/kept.jsx")),
        ("./badge.jsx", Some("/fixture/badge.d.ts")),
        ("./missing.jsx", None),
    ] {
        assert_eq!(
            resolver.resolve(specifier, Path::new("/fixture/entry.ts")),
            expected.map(PathBuf::from),
            "{specifier}"
        );
    }
}
