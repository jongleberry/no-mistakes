mod fragment_graph_facts;
mod fragment_graph_tests;
mod sibling_graph_tests;

use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes_core::config::v2::load_v2_config;
use std::path::PathBuf;

#[test]
fn standalone_explain_write_rule_reports_selected_sql_findings() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-explain-write-rollback/fixture/cases"),
    );
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let selected = root.join("benchmarks/transactions.sql");
    let outside = root.join("other/outside.sql");
    let files = [selected, outside];
    let snapshot = VisiblePathSnapshot::from_paths(&root, &files);
    let findings =
        no_mistakes_core::codebase::rules::run_filesystem_rules_with_config_and_snapshot(
            &root, &config, &files, &snapshot,
        )
        .unwrap();
    assert_eq!(findings.len(), 11);
    assert!(findings.iter().all(|finding| {
        finding.rule == no_mistakes_core::codebase::rules::POSTGRES_EXPLAIN_WRITE_ROLLBACK
    }));
}
