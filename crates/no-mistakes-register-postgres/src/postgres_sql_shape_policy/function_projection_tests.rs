use super::function_tests::fixture;
use super::shape_tests::config_yaml;
use super::{check_with_files_sources_and_facts, RULE_ID};
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use std::sync::Arc;

const LEGACY_PARITY_YAML: &str = r#"
sqlInclude: ["**/*.sql"]
bannedShapes: [banned-function-call, literal-limit]
shapeOptions:
  bannedFunctionCall:
    functions: [pg_sleep]
  literalLimit:
    allowedValues: []
"#;

#[test]
fn auxiliary_calls_preserve_legacy_selects_bounds_and_shared_source_identity() {
    let root = fixture();
    let path = root.join("legacy-parity.sql");
    let sql = std::fs::read_to_string(&path).unwrap();
    let direct = crate::postgres::extract_sql_statement_facts(&sql);
    assert_eq!(direct.selects.len(), 1);
    assert_eq!(direct.bounds.len(), 1);
    assert_eq!(direct.bounds[0].line, 7);
    assert_eq!(
        direct
            .function_calls
            .iter()
            .map(|call| call.line)
            .collect::<Vec<_>>(),
        vec![2, 3, 4]
    );
    let config = config_yaml(LEGACY_PARITY_YAML);
    for schema in [false, true] {
        let files = vec![path.clone()];
        let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
        let facts = collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            files.clone(),
            vec![],
            CheckFactPlan {
                postgres_schema: schema,
                postgres_dml: true,
                postgres_bounds: true,
                postgres_sql_include: vec!["**/*.sql".into()],
                ..Default::default()
            },
            None,
            Arc::clone(&sources),
        );
        let prepared = facts.postgres_statements(&path, None).unwrap();
        assert_eq!(prepared[0].selects, direct.selects);
        assert_eq!(prepared[0].bounds, direct.bounds);
        assert_eq!(prepared[0].function_calls, direct.function_calls);
        let findings =
            check_with_files_sources_and_facts(&root, &config, &files, &sources, &facts).unwrap();
        let reported = findings
            .iter()
            .map(|finding| {
                assert_eq!(finding.rule, RULE_ID);
                (finding.line, finding.target.as_deref())
            })
            .collect::<Vec<_>>();
        assert_eq!(
            reported,
            vec![
                (2, Some("banned-function-call")),
                (3, Some("banned-function-call")),
                (4, Some("banned-function-call")),
                (7, Some("literal-limit")),
            ],
            "{findings:#?}"
        );
        assert_eq!(sources.physical_read_count(), 1);
    }
}
