use super::*;

/// Parses of each file under `fixture` while its facts are collected and joined.
fn parses(fixture: &str) -> HashMap<String, usize> {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres")
            .join(fixture),
    );
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![EmbeddedSqlOptions::configured("@example/db", &[])],
        ..CheckFactPlan::default()
    };
    crate::ast::begin_parse_count(&root);
    collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        discover_visible_paths(&root),
        Vec::new(),
        plan,
        None,
        sources_for(&root),
    );
    crate::ast::finish_parse_count(&root)
        .into_iter()
        .map(|(path, count)| {
            let name = path.strip_prefix(&root).unwrap().display().to_string();
            (name, count)
        })
        .collect()
}

#[test]
fn only_importing_files_are_parsed_again() {
    let parsed = parses("imported-element-type");
    for importer in ["imported-type.mts", "imported-filter.mts"] {
        assert_eq!(parsed.get(importer), Some(&2), "{importer}: {parsed:?}");
    }
    for exporter in [
        "kinds.mts",
        "tables.mts",
        "written.mts",
        "own-written.mts",
        "widened.mts",
        "cast-origin.mts",
        "barrel.mts",
        "star.mts",
    ] {
        assert_eq!(parsed.get(exporter), Some(&1), "{exporter}: {parsed:?}");
    }
}
