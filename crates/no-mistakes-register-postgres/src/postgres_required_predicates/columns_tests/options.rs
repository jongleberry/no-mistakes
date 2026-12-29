// Output cases moved to cli_postgres_snapshot_required_predicates.
use super::super::*;
use super::{config_yaml, fixture, COLUMNS};

#[test]
fn repeated_scans_are_identical() {
    let root = fixture("columns");
    let sql = no_mistakes_invocation::RepoPath::resolve_os_path(&root, "sql/fail-ambiguous.sql");
    let config = config_yaml(COLUMNS);
    let first = check_with_files(&root, &config, std::slice::from_ref(&sql)).unwrap();
    let second = check_with_files(&root, &config, std::slice::from_ref(&sql)).unwrap();
    assert_eq!(first, second);
}

#[test]
fn suppression_directives_hide_sql_findings() {
    let root = fixture("suppress");
    let config = config_yaml(&COLUMNS.replace(
        "partitionKeyExemptions: [{table: bare, reason: legacy incomplete snapshot fixture}]\n",
        "",
    ));
    for name in ["sql/next-line.sql", "sql/line.sql", "sql/file.sql"] {
        let file = no_mistakes_invocation::RepoPath::resolve_os_path(&root, name);
        let mut findings = check_with_files(&root, &config, std::slice::from_ref(&file)).unwrap();
        assert!(!findings.is_empty(), "{name} {findings:?}");
        let sources = super::super::super::source_store_for_files(std::slice::from_ref(&file));
        no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
            &root,
            &mut findings,
            &sources,
        );
        assert!(findings.is_empty(), "{name} {findings:?}");
    }
}
