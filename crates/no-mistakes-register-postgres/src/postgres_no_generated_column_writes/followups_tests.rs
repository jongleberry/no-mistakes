use super::{
    check_with_files, check_with_files_sources_and_facts,
    tests::{config_with_options, unit_fixture, verified_schema_markers},
    RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

// Output cases moved to cli_postgres_snapshot_generated_column_writes.

fn scan(name: &str, files: &[&str]) -> (PathBuf, Vec<PathBuf>, Vec<RuleFinding>) {
    let root = unit_fixture(name);
    let paths: Vec<_> = files.iter().map(|file| root.join(file)).collect();
    let findings = check_with_files(
        &root,
        &config_with_options("triggerMaintainedColumns: [updated_at]"),
        &paths,
    )
    .unwrap();
    (root, paths, findings)
}

#[test]
fn dollar_sign_identifiers_do_not_absorb_later_writes_or_suppressions() {
    let (root, paths, findings) = scan("dollar-identifiers", &["schema.sql", "writes.sql"]);
    // The malformed placeholder remains a schema gap without absorbing later writes.
    let source = std::fs::read_to_string(root.join("writes.sql")).unwrap();
    let invalid = source.lines().nth(4).unwrap().trim_end_matches(';');
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding.target.as_deref() != Some("updated_at"))
            .map(|finding| (finding.line, finding.target.as_deref()))
            .collect::<Vec<_>>(),
        [(5, Some(invalid))],
    );
    let mut findings = verified_schema_markers(&root, "writes.sql", findings);
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [2, 4, 6, 7, 8]
    );
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&paths);
    no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
        &root,
        &mut findings,
        &sources,
    );
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [2, 6, 7, 8]
    );
}

#[test]
fn raw_sql_occurrences_keep_locations_and_suppress_independently() {
    let (root, paths, mut findings) = scan("write-occurrences", &["schema.sql", "writes.sql"]);
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [3, 6, 7, 8]
    );
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&paths);
    no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
        &root,
        &mut findings,
        &sources,
    );
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [3, 8]
    );
}

#[test]
fn invalid_schema_glob_preserves_rule_collection_context() {
    let root = unit_fixture("alter-trigger");
    let error = check_with_files(
        &root,
        &config_with_options("sqlInclude: ['[']"),
        &[root.join("schema.sql")],
    )
    .unwrap_err();
    assert!(error
        .to_string()
        .contains("postgres-no-generated-column-writes failed to collect PostgreSQL facts"));
}

#[test]
fn bare_legacy_catalog_obeys_write_uncertainty_policy() {
    let root = unit_fixture("legacy-search-path");
    let paths = [root.join("schema.json"), root.join("migration.sql")];
    for policy in ["fail", "advise", "ignore"] {
        let config = config_with_options(&format!("executorNames: []\nschemaCatalogPath: schema.json\nsqlInclude: [migration.sql]\nunanalyzableSql: {policy}\n"));
        let sources = no_mistakes_core::codebase::rules::source_store_for_files(&paths);
        let facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
            &root,
            &paths,
            sources.clone(),
            &config,
            &[RULE_ID],
        )
        .unwrap();
        let findings =
            check_with_files_sources_and_facts(&root, &config, &paths, &sources, &facts).unwrap();
        let lines: Vec<_> = findings.iter().map(|f| f.line).collect();
        let verdicts = facts.sql_verdicts();
        let advisory_lines: Vec<_> = verdicts.iter().map(|v| v.span).collect();
        if policy == "fail" {
            assert_eq!(lines, [2, 7, 11], "{findings:#?}");
            assert!(
                findings
                    .iter()
                    .all(|f| f.target.as_deref() == Some("unanalyzable")),
                "{findings:#?}"
            );
            assert!(advisory_lines.is_empty(), "{verdicts:#?}");
        } else {
            assert!(findings.is_empty(), "{findings:#?}");
            assert_eq!(
                advisory_lines.len(),
                if policy == "advise" { 3 } else { 0 },
                "{verdicts:#?}"
            );
        }
    }
}

#[test]
fn issue_5667_saved_fixture_covers_lifetimes_views_guards_incarnations_and_namespaces() {
    let root = unit_fixture("issue-5667-followups");
    let paths = [root.join("schema.json"), root.join("migration.sql")];
    let config = config_with_options(
        "executorNames: []\nschemaCatalogPath: schema.json\nsqlInclude: [migration.sql]\n",
    );
    let findings = check_with_files(&root, &config, &paths).unwrap();
    let summary: Vec<_> = findings
        .iter()
        .map(|f| {
            (
                f.line,
                f.target.as_deref().unwrap_or(""),
                f.import.as_deref().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (4, "g", "recreated_after_drop.g"),
            (9, "unanalyzable", ""),
            (15, "unanalyzable", ""),
            (22, "unanalyzable", ""),
            (28, "g", "cfg_tbl.g"),
            (33, "g", "public.incarnations.g"),
            (39, "g", "schema_tbl.g"),
            (42, "unanalyzable", ""),
            (47, "g", "do_exec_tbl.g"),
        ],
        "{findings:#?}"
    );
}
