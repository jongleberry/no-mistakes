use super::fixture;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_register_postgres::postgres::{
    extract_sql_statement_facts, statements::SqlFactSite,
};
use no_mistakes_register_postgres::CheckFactMapPostgresExt as _;

#[test]
fn parse_failure_locations_match_direct_and_prepared_facts_without_rereading() {
    let path = fixture("failures.sql");
    let root = path.parent().unwrap();
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        root,
        vec![path.clone()],
        Vec::new(),
        CheckFactPlan {
            postgres_schema: true,
            postgres_dml: true,
            postgres_bounds: true,
            postgres_sql_include: vec!["failures.sql".into()],
            ..Default::default()
        },
        None,
        sources.clone(),
    );
    let prepared = &facts.postgres_statements(&path, None).unwrap()[0];
    let source = sources.read_path(&path).unwrap();
    let direct = extract_sql_statement_facts(&source);
    assert_eq!(prepared.parse_failures, direct.parse_failures);
    assert_eq!(
        prepared.parse_failure_sites().collect::<Vec<_>>(),
        [
            (SqlFactSite::ParseFailure(0), 3),
            (SqlFactSite::ParseFailure(1), 6)
        ]
    );
    assert!(prepared
        .parse_failures
        .iter()
        .all(|failure| failure.column == 1 && failure.insert_keyword_count == 0));
    assert_eq!(prepared.bounds, direct.bounds);
    assert_eq!(
        facts
            .postgres_schema_file(&path)
            .unwrap()
            .unanalyzable_statements,
        direct.parse_failures,
    );
    assert_eq!(sources.physical_read_count(), 1);
}
#[test]
fn parse_failure_locations_keep_insert_relevance_per_failed_chunk() {
    let facts = extract_sql_statement_facts(
        &std::fs::read_to_string(fixture("insert-failures.sql")).unwrap(),
    );
    assert_eq!(
        facts
            .parse_failures
            .iter()
            .map(|failure| (failure.line, failure.insert_keyword_count))
            .collect::<Vec<_>>(),
        [(3, 1), (4, 0), (6, 1)]
    );
    let facts = extract_sql_statement_facts(
        &std::fs::read_to_string(fixture("valid-siblings.sql")).unwrap(),
    );
    let stars: Vec<_> = facts
        .selects
        .iter()
        .flat_map(|select| &select.star_projections)
        .map(|star| star.line)
        .collect();
    assert_eq!(stars, [4, 6]);
}

#[test]
fn parse_failure_locations_retain_a_lexically_invalid_later_statement() {
    let source = std::fs::read_to_string(fixture("lexical-failure.sql")).unwrap();
    let facts = extract_sql_statement_facts(&source);
    assert_eq!(
        facts
            .parse_failure_sites()
            .map(|(_, line)| line)
            .collect::<Vec<_>>(),
        [3]
    );
    assert!(facts
        .parse_failures
        .iter()
        .all(|failure| failure.insert_keyword_count == 0));
}
