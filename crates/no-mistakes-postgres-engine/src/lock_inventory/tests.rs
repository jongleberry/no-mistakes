use super::*;
use crate::embedded_dml::embedded_call_facts_with_policy;
use crate::statements::{extract_sql_statement_facts_with_policy, StatementPolicySources};
use crate::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
use no_mistakes_postgres_sql::statement_facts::SqlLocationDemand;

fn report(scenario: &str, file: &str) -> LockInventoryReport {
    let fixture = crate::test_support::fixture_root("postgres-lock-inventory-core");
    let sql = std::fs::read_to_string(fixture.join(scenario).join(file)).unwrap();
    let facts = extract_sql_statement_facts_with_policy(
        &sql,
        false,
        None,
        SqlLocationDemand::None,
        StatementPolicySources {
            collect_lock_inventory: true,
            ..Default::default()
        },
        false,
    );
    let mut row = FileInventory::default();
    let helpers = LockHelperNames::new(["reserveJob".into()].into());
    record_sql_statement(&mut row, &facts, &helpers, Some(&sql), None);
    build_report("baseline.json", false, None, vec![(file.to_owned(), row)])
}

fn baseline(report: &LockInventoryReport) -> LockInventoryBaseline {
    LockInventoryBaseline {
        sites: report
            .sites
            .iter()
            .map(|site| LockInventoryBaselineSite {
                file: site.file.clone(),
                category: site.category.clone(),
                key: site.key.clone(),
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn sql_helper_keys_fold_unquoted_names_and_retain_quoted_case() {
    let before = report("before", "helpers.sql");
    let after = report("moved", "helpers.sql");
    assert_eq!(before.sites.len(), 2);
    assert_ne!(before.sites[0].key, before.sites[1].key);
    assert_eq!(before.sites, after.sites);
}

#[test]
fn stored_routine_body_stays_unresolved_while_top_level_lock_is_counted() {
    let before = report("before", "locks.sql");
    let mut routine = report("stored-routine", "locks.sql");
    assert_eq!(routine.sites.len(), 1);
    assert_eq!(
        (routine.sites[0].category.as_str(), routine.sites[0].line),
        ("for-share", 1)
    );
    assert_eq!(routine.unanalyzed.len(), 1);
    assert_eq!(
        (
            routine.unanalyzed[0].file.as_str(),
            routine.unanalyzed[0].line,
            routine.unanalyzed[0].reason.as_str()
        ),
        ("locks.sql", 2, "stored routine body could not be resolved")
    );
    assert!(routine.unanalyzed[0].key.is_some());

    assert!(!before.sites.is_empty());
    compare_baseline(&mut routine, Some(&baseline(&before)));
    assert_eq!(routine.added, routine.sites);
    assert!(routine.removed.is_empty());
}

#[test]
fn inventories_complete_alternatives_and_reports_sampled_and_opaque_sql() {
    let file = "queries.ts";
    let path = crate::test_support::fixture_root("postgres-lock-inventory-core")
        .join("variants")
        .join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_exact_constant_origins();
    let embedded = extract_embedded_sql_from_source(&path, &source, &options);
    let statements = embedded_call_facts_with_policy(
        &embedded,
        false,
        false,
        SqlLocationDemand::None,
        StatementPolicySources {
            collect_lock_inventory: true,
            ..Default::default()
        },
    );
    let mut row = FileInventory::default();
    let helpers = LockHelperNames::new(Default::default());
    record_embedded_calls(
        &mut row,
        &embedded.calls,
        &statements,
        &helpers,
        None,
        Some(&source),
        None,
    );
    let report = build_report("baseline.json", false, None, vec![(file.into(), row)]);

    assert_eq!(
        report.counts,
        std::collections::BTreeMap::from([("for-share".into(), 1)])
    );
    assert_eq!(report.sites[0].line, 6);
    let gaps: Vec<_> = report
        .unanalyzed
        .iter()
        .map(|gap| (gap.file.as_str(), gap.line, gap.reason.as_str()))
        .collect();
    assert_eq!(
        gaps,
        [
            (file, 11, "executor SQL alternatives are incomplete"),
            (file, 15, "executor SQL could not be resolved"),
        ]
    );
}

#[test]
fn native_parse_failure_without_occurrences_uses_statement_origin() {
    let facts = crate::statements::SqlStatementFileFacts {
        parse_failed: true,
        no_complete_statements: true,
        origin_line: 4,
        ..Default::default()
    };
    let mut row = FileInventory::default();
    let helpers = LockHelperNames::new(Default::default());
    record_sql_statement(&mut row, &facts, &helpers, None, None);
    assert!(row.native_scan_failed);
    assert_eq!(row.parse_failure_lines.into_iter().collect::<Vec<_>>(), [4]);
    assert_eq!(
        row.gaps,
        [Gap {
            query: None,
            line: 4,
            reason: PARSE_GAP,
            fingerprint: String::new(),
        }]
    );
}

#[test]
fn wrapped_call_and_multiline_sql_gap_fingerprints_are_stable_and_distinct() {
    assert_eq!(
        normalize_whitespace("query(\n  sql,\n  params\n)"),
        normalize_whitespace("query(sql, params)")
    );
    let helpers = LockHelperNames::new(Default::default());
    let first_sql = "SELECT\n  FROM ???;\n";
    let second_sql = "SELECT\n  FROM !!!;\n";
    let collect_gap = |sql: &str| {
        let facts = extract_sql_statement_facts_with_policy(
            sql,
            false,
            None,
            SqlLocationDemand::None,
            StatementPolicySources {
                collect_lock_inventory: true,
                ..Default::default()
            },
            false,
        );
        let mut row = FileInventory::default();
        record_sql_statement(&mut row, &facts, &helpers, Some(sql), None);
        row.gaps[0].fingerprint.clone()
    };
    assert_ne!(collect_gap(first_sql), collect_gap(second_sql));
    let routine_lf = "CREATE FUNCTION f() RETURNS void AS $$\nBEGIN\nEND;\n$$ LANGUAGE plpgsql;\n";
    let routine_crlf = routine_lf.replace('\n', "\r\n");
    assert_eq!(collect_gap(routine_lf), collect_gap(&routine_crlf));

    let same_line_f =
        "SELECT 1; CREATE FUNCTION f() RETURNS void AS $$ BEGIN END; $$ LANGUAGE plpgsql;\n";
    let same_line_g =
        "SELECT 1; CREATE FUNCTION g() RETURNS void AS $$ BEGIN END; $$ LANGUAGE plpgsql;\n";
    let same_line_f_shifted = format!("\n\n{same_line_f}");
    assert_ne!(collect_gap(same_line_f), collect_gap(same_line_g));
    assert_eq!(collect_gap(same_line_f), collect_gap(&same_line_f_shifted));

    let collect_routine_gap = |sql: &str| {
        let facts = extract_sql_statement_facts_with_policy(
            sql,
            false,
            None,
            SqlLocationDemand::None,
            StatementPolicySources {
                collect_lock_inventory: true,
                ..Default::default()
            },
            false,
        );
        let mut row = FileInventory::default();
        record_sql_statement(&mut row, &facts, &helpers, Some(sql), None);
        row.gaps
            .into_iter()
            .find(|gap| gap.reason == ROUTINE_GAP)
            .unwrap()
            .fingerprint
    };
    let unlexed_create =
        "SELECT 1; CREATE FUNCTION f() RETURNS void AS $$ BEGIN END; $$ LANGUAGE plpgsql;\nSELECT 'unterminated";
    let unlexed_replace =
        "SELECT 1; CREATE OR REPLACE FUNCTION f() RETURNS void AS $$ BEGIN END; $$ LANGUAGE plpgsql;\nSELECT 'unterminated";
    assert_ne!(
        collect_routine_gap(unlexed_create),
        collect_routine_gap(unlexed_replace)
    );

    let quoted_semi_old = "SELECT 1;\nSELECT 'a;old";
    let quoted_semi_new = "SELECT 1;\nSELECT 'a;new";
    let quoted_semi_shifted = format!("\n\n{quoted_semi_old}");
    assert_ne!(collect_gap(quoted_semi_old), collect_gap(quoted_semi_new));
    assert_eq!(
        collect_gap(quoted_semi_old),
        collect_gap(&quoted_semi_shifted)
    );

    let comment_apostrophe_a =
        "CREATE FUNCTION f() -- don't fail\nRETURNS void AS $$ BEGIN END; $$ LANGUAGE plpgsql;\nSELECT 'a";
    let comment_apostrophe_b =
        "CREATE FUNCTION f() -- don't fail\nRETURNS void AS $$ BEGIN END; $$ LANGUAGE plpgsql;\nSELECT 'b";
    assert_eq!(
        collect_routine_gap(comment_apostrophe_a),
        collect_routine_gap(comment_apostrophe_b)
    );

    let proc_a = "CREATE PROCEDURE p() AS BEGIN SELECT CASE WHEN 1=1 THEN 1 END; SELECT 2; END;";
    let proc_b = "CREATE PROCEDURE p() AS BEGIN SELECT CASE WHEN 1=1 THEN 1 END; SELECT 3; END;";
    assert_ne!(collect_routine_gap(proc_a), collect_routine_gap(proc_b));

    assert_eq!(raw_sql_tail("SELECT 1", 9, 1), "");
    assert_eq!(raw_sql_tail("   ", 1, 1), "");
    assert_eq!(raw_sql_tail("SELECT 'a\nb", 1, 1), "sql:SELECT 'a b");

    let keyed: LockInventoryBaselineUnanalyzed = serde_json::from_str(
        r#"{"file":"src/repo.ts","key":"abc#1","reason":"executor SQL could not be resolved"}"#,
    )
    .unwrap();
    assert_eq!(keyed.count, 1);
}
