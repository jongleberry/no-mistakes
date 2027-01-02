use super::check_json_batch::assert_saved_fixture_batched;
use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use std::path::Path;

#[test]
fn postgres_uuid_correlated_keys_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-transformed-uuid-predicates",
        "fixture",
        "correlated",
    );
    assert_saved_fixture(
        "postgres_uuid_correlated_keys",
        &[("max", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn postgres_uuid_predicates_on_declared_runtime_tables_snapshot() {
    let root = rules_path(
        "postgres-no-transformed-uuid-predicates",
        "fixture",
        "runtime-inventory",
    );
    let cases = [
        ("max", ".no-mistakes.yml"),
        ("low", "low.yml"),
        ("strict", "strict.yml"),
        ("strict-low", "strict-low.yml"),
        ("strict-max-embedded", "strict-max-embedded.yml"),
        ("strict-join", "strict-join.yml"),
    ]
    .map(|(mode, config)| (mode, root.clone(), root.join(config)));
    assert_saved_fixture(
        "postgres_uuid_predicates_on_declared_runtime_tables",
        &cases,
    );
}

#[test]
fn postgres_uuid_predicate_on_replayed_cte_view_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-transformed-uuid-predicates",
        "fixture",
        "replayed-view-uuid",
    );
    assert_saved_fixture(
        "postgres_uuid_predicate_on_replayed_cte_view",
        &[(
            "migration_replay",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn postgres_uuid_predicate_on_runtime_table_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-transformed-uuid-predicates",
        "fixture",
        "runtime-tables",
    );
    assert_saved_fixture(
        "postgres_uuid_predicate_on_runtime_table",
        &[
            ("max", root.clone(), root.join(".no-mistakes.yml")),
            ("sibling", root.clone(), root.join("sibling.yml")),
            ("low", root.clone(), root.join("low.yml")),
            (
                "index_evidence",
                root.clone(),
                root.join("index-evidence.yml"),
            ),
            (
                "non_indexable",
                root.clone(),
                root.join("non-indexable.yml"),
            ),
        ],
    );
}

include!("cli_postgres_snapshot_transformed_uuid_predicates/access_paths.rs");

#[test]
fn postgres_no_transformed_uuid_predicates_check_json_snapshot() {
    let rule = "postgres-no-transformed-uuid-predicates";
    // These low/max pairs match: embedded_literals, custom_message, suppressed,
    // operand_pass, operand_positive, operand_ts, aggregate_pass,
    // aggregate_positive, aggregate_ts, and crlf. Policy fail/ignore pairs
    // match across effort, as do ambiguous and invalid advise pairs, also in
    // TypeScript. `verdict_inputs_advise` rules match; low also
    // reports unresolved advisories on lines 5 and 6. SqlVerdictStatus stays
    // in the unit test. Advise keeps `rules` empty. Ignore is empty rules and
    // empty advisories.
    let rows = [
        include!("cli_postgres_snapshot_transformed_uuid_predicates/view_and_argument_cases.rs")
            .as_slice(),
        include!("cli_postgres_snapshot_transformed_uuid_predicates/predicate_cases.rs").as_slice(),
    ];
    let root = rules_path(rule, "fixture", ".");
    let cases: Vec<_> = rows
        .into_iter()
        .flatten()
        .map(|&(label, config)| (label, root.clone(), rules_path(rule, "configs", config)))
        .collect();
    assert_saved_fixture_batched("postgres_no_transformed_uuid_predicates", &cases);
}

#[test]
fn postgres_anchored_transformed_uuid_predicates_check_json_snapshot() {
    let rule = "postgres-no-transformed-uuid-predicates";
    let root = rules_path(rule, "fixture", ".");
    for shape in [
        "residual",
        "left-join",
        "range",
        "indexes",
        "embedded",
        "volatile",
        "operators",
    ] {
        let cases = ["", "-low"].map(|effort| {
            (
                if effort.is_empty() { "max" } else { "low" },
                root.clone(),
                rules_path(rule, "configs", &format!("anchored-{shape}{effort}.yml")),
            )
        });
        assert_saved_fixture(
            &format!("postgres_uuid_anchored_{}", shape.replace('-', "_")),
            &cases,
        );
    }
    assert_saved_fixture(
        "postgres_uuid_anchored_off",
        &[("off", root, rules_path(rule, "configs", "anchored-off.yml"))],
    );
}

/// Each rule says "could not be parsed" only for SQL that was read in full. SQL that was
/// read in part, or not at all, keeps the advice to pass SQL that can be read.
#[test]
fn postgres_unparsed_and_partly_read_sql_check_json_snapshot() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/unparsed-and-partly-read-sql");
    let cases =
        ["max", "low"].map(|effort| (effort, root.clone(), root.join(format!("{effort}.yml"))));
    let reports =
        assert_saved_fixture_report("postgres_unparsed_and_partly_read_sql", &cases, &[], &[]);
    let partial_line = std::fs::read_to_string(root.join("queries.test.ts"))
        .unwrap()
        .lines()
        .position(|line| line.contains("SELECT id FROM accounts WHERE` : filter"))
        .unwrap()
        + 1;
    let low_uuid_partial: Vec<_> = reports["low"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| {
            row["affectedRules"]
                .as_array()
                .map_or_else(|| std::slice::from_ref(&row["rule"]), Vec::as_slice)
                .iter()
                .any(|rule| rule == "postgres-no-transformed-uuid-predicates")
                && row["file"] == "queries.test.ts"
                && row["line"] == partial_line
        })
        .collect();
    assert_eq!(low_uuid_partial.len(), 1, "{low_uuid_partial:#?}");
}

#[test]
fn postgres_unparsed_and_partly_read_sql_all_rules_snapshot() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/unparsed-and-partly-read-sql");
    let cases = [
        (
            "all_rules",
            root.clone(),
            root.join("all-postgres-rules.yml"),
        ),
        (
            "lock_ordering_baseline",
            root.clone(),
            root.join("lock-ordering-baseline.yml"),
        ),
    ];
    let reports = assert_saved_fixture_report(
        "postgres_unparsed_and_partly_read_sql_all_rules",
        &cases,
        &[],
        &[],
    );
    let all_report = &reports["all_rules"]["report"];
    assert!(
        all_report["warnings"].as_array().unwrap().is_empty(),
        "{all_report:#?}"
    );
    let rules = all_report["rules"].as_array().unwrap();
    let lock_ordering: Vec<_> = rules
        .iter()
        .filter(|row| {
            row["rule"] == "postgres-lock-ordering"
                && row["file"] == "for-update-ternary.test.ts"
                && row["line"] == 9
        })
        .collect();
    assert_eq!(lock_ordering.len(), 1, "{lock_ordering:#?}");
    assert_eq!(lock_ordering[0]["target"], "unparseable");

    let advisories = all_report["advisories"].as_array().unwrap();
    assert!(
        advisories.iter().any(|row| row["rule"] == "postgres-lock-reason"
            && row["file"] == "for-update-ternary.test.ts"
            && row["line"] == 9
            && row["queryCause"] == "sql-variants-truncated"),
        "expected postgres-lock-reason advisory on for-update-ternary.test.ts:9, got {advisories:#?}"
    );
    for rule in [
        "postgres-lock-ordering",
        "postgres-lock-inventory",
        "postgres-lock-written-rows-only",
        "postgres-catalog-counts",
        "postgres-no-duplicate-keyed-lookups",
        "postgres-no-test-state-mutation",
        "postgres-no-transformed-uuid-predicates",
        "postgres-sql-statement-policy",
        "postgres-bounded-statements",
        "postgres-required-predicates",
        "postgres-explicit-columns",
        "postgres-sql-shape-policy",
        "postgres-generated-column-predicates",
        "postgres-no-generated-column-writes",
        "postgres-idempotent-insert",
        "postgres-no-offset",
        "postgres-require-query-annotation",
    ] {
        assert!(
            rules.iter().any(|row| (row["rule"] == rule
                || row["affectedRules"]
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|id| id == rule)))
                && row["file"] == "for-update-ternary.test.ts"
                && row["line"] == 9),
            "expected {rule} to report for-update-ternary.test.ts:9, got {rules:#?}"
        );
    }
    let baseline_report = &reports["lock_ordering_baseline"]["report"];
    assert!(
        baseline_report["warnings"].as_array().unwrap().is_empty(),
        "{baseline_report:#?}"
    );
    assert!(
        baseline_report["baselineRatchet"]["new"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["file"] == "for-update-ternary.test.ts"
                && row["line"] == 9
                && row["kind"] == "unanalyzable"),
        "expected baseline SQL gap on for-update-ternary.test.ts:9, got {baseline_report:#?}"
    );
    let baseline_new = baseline_report["baselineRatchet"]["new"]
        .as_array()
        .unwrap();
    let case_source = std::fs::read_to_string(root.join("lock-ordering-cases.test.ts")).unwrap();
    let case_line = |needle: &str| {
        case_source
            .lines()
            .position(|line| line.contains(needle))
            .unwrap()
            + 1
    };
    let quiet_lock_line = case_line("WHERE id = 'x' FOR UPDATE");
    let unordered_lock_line = case_line("WHERE id IN ('a', 'b') FOR UPDATE");
    let string_line = case_line("waiting for update'");
    let comment_line = case_line("/* waiting for update */");
    assert!(
        rules.iter().any(|row| row["rule"] == "postgres-lock-ordering"
            && row["file"] == "lock-ordering-cases.test.ts"
            && row["line"] == quiet_lock_line
            && row["target"] == "unparseable"),
        "expected unparseable on twoStatementsQuietLockAndUnread ({quiet_lock_line}), got {rules:#?}"
    );
    assert!(
        baseline_new
            .iter()
            .any(|row| row["file"] == "lock-ordering-cases.test.ts"
                && row["line"] == quiet_lock_line - 3
                && row["kind"] == "unanalyzable"),
        "expected baseline SQL gap on twoStatementsQuietLockAndUnread ({}), got {baseline_new:#?}",
        quiet_lock_line - 3
    );
    for target in ["unparseable", "lock-ordering"] {
        assert!(
            rules.iter().any(|row| row["rule"] == "postgres-lock-ordering"
                && row["file"] == "lock-ordering-cases.test.ts"
                && row["line"] == unordered_lock_line
                && row["target"] == target),
            "expected {target} on twoStatementsUnorderedLockAndUnread ({unordered_lock_line}), got {rules:#?}"
        );
    }
    assert!(
        baseline_new.iter().any(|row| row["file"] == "lock-ordering-cases.test.ts"
            && row["line"] == unordered_lock_line - 3
            && row["kind"] == "unanalyzable"),
        "expected baseline SQL gap on twoStatementsUnorderedLockAndUnread ({}), got {baseline_new:#?}",
        unordered_lock_line - 3
    );
    assert!(
        baseline_report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["rule"] == "postgres-lock-ordering"
                && row["file"] == "lock-ordering-cases.test.ts"
                && row["line"] == unordered_lock_line
                && row["target"] == "lock-ordering"),
        "expected lock-ordering to remain in baseline report rules ({unordered_lock_line})"
    );
    for line in [string_line, comment_line] {
        assert!(
            !rules
                .iter()
                .any(|row| row["file"] == "lock-ordering-cases.test.ts" && row["line"] == line),
            "expected no finding on lockFreeForUpdateText ({line}), got {rules:#?}"
        );
        assert!(
            !baseline_report["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["file"] == "lock-ordering-cases.test.ts" && row["line"] == line),
            "expected no finding in baseline report on lockFreeForUpdateText ({line})"
        );
    }
}
