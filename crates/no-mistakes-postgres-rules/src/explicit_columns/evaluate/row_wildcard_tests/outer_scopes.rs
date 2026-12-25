use super::super::evaluate_statement_file;
use super::super::tests::{compile, fixture, load_catalog, FsSources};
use crate::explicit_columns::verdict;
use no_mistakes_postgres_engine::{extract_sql_statement_facts, SqlVerdictStatus};

#[test]
fn parenthesized_ident_resolves_outer_scopes_in_evaluate_and_verdict() {
    let fixture_dir = fixture("parenthesized-row-wildcards");
    let catalog = load_catalog(&fixture_dir);
    let opts = compile(
        "schemaCatalogPath: schema.json\nmaxColumns: 0\ncheckReturning: true\nunanalyzableSql: fail\n",
    );
    let mut sql_path = fixture_dir.clone();
    sql_path.push("sql");
    sql_path.push("outer.sql");

    let eval_targets = |sql: &str| {
        let mut s = extract_sql_statement_facts(sql);
        s.path = sql_path.clone();
        evaluate_statement_file(&fixture_dir, &s, true, &opts, &catalog, &FsSources)
            .findings
            .into_iter()
            .filter_map(|f| f.finding.target)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        eval_targets(
            "SELECT l.* FROM envelopes AS e CROSS JOIN LATERAL (SELECT (payload).* FROM contacts AS payload) AS l;",
        ),
        vec!["widgets"]
    );
    assert!(eval_targets(
        "SELECT l.* FROM contacts AS c CROSS JOIN LATERAL (SELECT (address).* FROM widgets AS address) AS l;",
    )
    .is_empty());
    assert_eq!(
        eval_targets(
            "SELECT l.* FROM uncataloged AS u CROSS JOIN LATERAL (SELECT (w).* FROM widgets AS w) AS l;",
        ),
        vec!["unanalyzable"]
    );
    assert_eq!(
        eval_targets(
            "SELECT l.* FROM widgets AS w CROSS JOIN LATERAL (SELECT (w).* FROM contacts AS c) AS l;",
        ),
        vec!["widgets"]
    );
    assert_eq!(
        eval_targets(
            "SELECT l.* FROM envelopes AS e CROSS JOIN LATERAL (SELECT (missing).* FROM widgets AS w) AS l;",
        ),
        vec!["unanalyzable"]
    );
    assert_eq!(
        eval_targets(
            "UPDATE envelopes AS e SET id = e.id RETURNING (NULL::uuid, NULL::text) IN (SELECT (payload).* FROM contacts AS payload);",
        ),
        vec!["widgets"]
    );
    assert_eq!(
        eval_targets(
            "UPDATE contacts AS payload SET id = payload.id FROM envelopes AS e RETURNING (payload).*;",
        ),
        vec!["widgets"]
    );
    assert_eq!(
        eval_targets(
            "SELECT w.id FROM contacts AS c, widgets AS w JOIN widgets AS x ON (w.id, w.label) IN (SELECT (address).* FROM widgets AS address);",
        ),
        vec!["widgets"]
    );
    assert_eq!(
        eval_targets(
            "MERGE INTO contacts AS c USING widgets AS s ON c.id = s.id WHEN NOT MATCHED AND (s.id, s.label) IN (SELECT (address).* FROM widgets AS address) THEN INSERT (id) VALUES (s.id);",
        ),
        vec!["widgets"]
    );

    let lat_stmt = extract_sql_statement_facts(
        "SELECT l.* FROM envelopes AS e CROSS JOIN LATERAL (SELECT (payload).* FROM contacts AS payload) AS l;",
    );
    let lat_j = verdict::judge("select-star", &lat_stmt, &opts.policy, &catalog);
    assert_eq!(
        (lat_j.status, lat_j.survives_unknown, lat_j.reason),
        (SqlVerdictStatus::Violation, true, None)
    );
    let clean_stmt = extract_sql_statement_facts(
        "SELECT l.* FROM contacts AS c CROSS JOIN LATERAL (SELECT (address).* FROM widgets AS address) AS l;",
    );
    let clean_j = verdict::judge("select-star", &clean_stmt, &opts.policy, &catalog);
    assert_eq!(
        (clean_j.status, clean_j.survives_unknown, clean_j.reason),
        (SqlVerdictStatus::ProvenClear, false, None)
    );
    let unknown_stmt = extract_sql_statement_facts(
        "SELECT l.* FROM uncataloged AS u CROSS JOIN LATERAL (SELECT (w).* FROM widgets AS w) AS l;",
    );
    let unknown_j = verdict::judge("select-star", &unknown_stmt, &opts.policy, &catalog);
    assert_eq!(
        (
            unknown_j.status,
            unknown_j.survives_unknown,
            unknown_j.reason
        ),
        (
            SqlVerdictStatus::Abstain,
            false,
            Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRowWildcard)
        )
    );
}
