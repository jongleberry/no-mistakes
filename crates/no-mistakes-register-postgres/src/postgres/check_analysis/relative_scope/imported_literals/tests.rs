use crate::postgres::EmbeddedSqlOptions;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{
    discover_visible_paths, FileIdMap, FileInventory, SourceStore,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Parses of each file under `fixture` while its facts are collected and joined.
fn parses(fixture: &str) -> HashMap<String, usize> {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres")
            .join(fixture),
    );
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![
            EmbeddedSqlOptions::configured("@example/db", &[]),
            EmbeddedSqlOptions::configured("@example/db", &["read".into(), "write".into()]),
        ],
        ..CheckFactPlan::default()
    };
    no_mistakes_core::ast::begin_parse_count(&root);
    collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        discover_visible_paths(&root),
        Vec::new(),
        plan,
        None,
        Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
            &discover_visible_paths(&root),
        )))),
    );
    no_mistakes_core::ast::finish_parse_count(&root)
        .into_iter()
        .map(|(path, count)| {
            let name = path.strip_prefix(&root).unwrap().display().to_string();
            (name, count)
        })
        .collect()
}

#[test]
fn every_file_is_parsed_once_across_profiles() {
    let parsed = parses("imported-element-type");
    assert!(parsed.values().all(|count| *count == 1), "{parsed:?}");
    for importer in ["imported-type.mts", "imported-filter.mts"] {
        assert_eq!(parsed.get(importer), Some(&1), "{importer}: {parsed:?}");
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

#[test]
fn a_run_without_pending_imports_has_nothing_to_join() {
    assert!(!super::has_candidates(&FileIdMap::default()));
}

#[test]
fn followup_files_are_parsed_once_across_profiles() {
    let parsed = parses("imported-element-type-followups");
    assert!(parsed.values().all(|count| *count == 1), "{parsed:?}");
    for importer in [
        "queries/find-string.mts",
        "queries/find-object.mts",
        "queries/scoped-type.mts",
        "queries/big-union.mts",
        "queries/indexed-read-filter.mts",
    ] {
        assert_eq!(parsed.get(importer), Some(&1), "{importer}: {parsed:?}");
    }
    for exporter in [
        "shared/providers.mts",
        "shared/barrel.mts",
        "shared/targets.mts",
        "shared/big-union.mts",
        "shared/indexed-read-tables.mts",
        "other/read-index.mts",
        "other/unrelated.mts",
    ] {
        assert_eq!(parsed.get(exporter), Some(&1), "{exporter}: {parsed:?}");
    }
}

#[test]
fn type_requests_share_the_declaring_parse_without_scanning_unrelated_files() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-catalog-counts/type-selection"),
    );
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![
            EmbeddedSqlOptions::configured("@example/db", &[]),
            EmbeddedSqlOptions::configured("@example/db", &["query".into()]),
        ],
        ..CheckFactPlan::default()
    };
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        &discover_visible_paths(&root),
    ))));
    no_mistakes_core::ast::begin_parse_count(&root);
    collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        vec![root.join("src/run.ts")],
        Vec::new(),
        plan,
        None,
        sources,
    );
    let parsed = no_mistakes_core::ast::finish_parse_count(&root);
    assert_eq!(parsed.get(&root.join("omitted/shelves.ts")), Some(&1));
    assert_eq!(parsed.get(&root.join("src/run.ts")), Some(&1));
    assert_eq!(parsed.len(), 2, "{parsed:?}");
}

#[test]
fn finite_recovery_preserves_row_pairs_and_tuple_order() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/finite-recovery"),
    );
    let paths = discover_visible_paths(&root);
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        &paths,
    ))));
    let options = EmbeddedSqlOptions::configured("db", &[]);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        paths,
        Vec::new(),
        CheckFactPlan {
            embedded_sql: true,
            embedded_sql_options: vec![options.clone()],
            ..CheckFactPlan::default()
        },
        None,
        sources,
    );
    let statements = |file: &str| {
        let embedded = facts.embedded_sql(&root.join(file), &options).unwrap();
        let [call] = embedded.calls.as_slice() else {
            panic!("{file}: {:?}", embedded.calls)
        };
        let mut sql = call
            .variants
            .iter()
            .map(|v| v.sql_text.clone())
            .collect::<Vec<_>>();
        sql.sort();
        sql
    };
    for file in ["simple.mts", "lookup.mts"] {
        assert_eq!(
            statements(file),
            [
                "SELECT id FROM blue WHERE id = $1",
                "SELECT id FROM red WHERE id = $1 AND active",
            ],
            "{file}"
        );
    }
    for file in ["pure-query.mts", "forwarded-query.mts"] {
        assert_eq!(statements(file), ["SELECT id FROM oak UNION ALL SELECT id FROM elm UNION ALL SELECT id FROM ash UNION ALL SELECT id FROM fir"], "{file}");
    }
}
