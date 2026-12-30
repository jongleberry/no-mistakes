use super::shape_tests::config_yaml;
use super::{check_with_files, RULE_ID};
use std::path::PathBuf;

// Output cases moved to cli_postgres_snapshot_sql_shape_policy.

fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-sql-shape-policy/fixture")
            .join(name),
    )
}

/// (line, target) for every finding.
fn found(name: &str, yaml: &str, file: &str) -> Vec<(usize, String)> {
    let root = fixture(name);
    let mut found: Vec<_> = check_with_files(&root, &config_yaml(yaml), &[root.join(file)])
        .unwrap()
        .into_iter()
        .map(|finding| {
            assert_eq!(finding.rule, RULE_ID);
            (finding.line, finding.target.unwrap())
        })
        .collect();
    found.sort();
    found
}

fn at(findings: &[(usize, &str)]) -> Vec<(usize, String)> {
    findings
        .iter()
        .map(|(line, target)| (*line, target.to_string()))
        .collect()
}

#[test]
fn an_implicit_fetch_is_reported_at_the_fetch_clause() {
    // `FETCH FIRST ROW ONLY` writes no count, so the finding points at the FETCH keyword (a
    // line-level suppression beside it applies), not at the start of the query.
    let none = "sqlInclude: ['sql/**/*.sql']\nbannedShapes: [literal-limit]\nshapeOptions:\n  \
                literalLimit:\n    allowedValues: []\n";
    assert_eq!(
        found("fail-bounded-iteration", none, "sql/002.sql"),
        at(&[(3, "literal-limit"), (6, "literal-limit")])
    );
}

#[test]
fn transparent_zero_counts_skip_keyset_sweeps_without_reclassifying_literals() {
    // This rule helper returns raw findings; request-level suppression is tested separately.
    assert_eq!(
        found(
            "semantic-zero",
            "sqlInclude: ['sql/**/*.sql']\nbannedShapes: [literal-limit, keyset-only-sweep]\n",
            "sql/pages.sql"
        ),
        at(&[
            (6, "literal-limit"),
            (23, "keyset-only-sweep"),
            (24, "keyset-only-sweep"),
            (25, "keyset-only-sweep"),
            (26, "keyset-only-sweep"),
            (28, "keyset-only-sweep"),
            (29, "literal-limit"),
            (31, "keyset-only-sweep")
        ])
    );
}
