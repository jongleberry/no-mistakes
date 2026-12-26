use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(rule: &str, scenario: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules")
            .join(rule)
            .join("fixture")
            .join(scenario),
    )
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn check_json(root: &PathBuf) -> Output {
    Command::new(bin())
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap()
}

#[test]
fn postgres_required_predicates_json_has_rule_id() {
    let root = fixture("postgres-required-predicates", "fail");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(body.contains("postgres-required-predicates"), "{body}");
    assert!(!out.status.success());
}

#[test]
fn postgres_required_predicates_flags_missing_partition_key() {
    let root = fixture("postgres-required-predicates", "fail-partition");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(!out.status.success(), "{body}");
    assert!(body.contains("partition key column account_id"), "{body}");
}

#[test]
fn postgres_required_predicates_passes_constrained_partition_key() {
    let root = fixture("postgres-required-predicates", "pass-partition");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_required_predicates_passes_suppressed_sql() {
    let root = fixture("postgres-required-predicates", "pass-suppressed");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_required_predicates_flags_escaped_receiver_as_unanalyzable() {
    let root = fixture("postgres-required-predicates", "escaped-receiver");
    let out = check_json(&root);
    let body = stdout(&out);
    let err = stderr(&out);
    assert!(!out.status.success(), "{body}\n{err}");
    assert!(body.contains("unanalyzable"), "{body}");
    assert!(
        !body.contains("SQL-looking calls lack executor proof"),
        "the warning stays off JSON stdout: {body}"
    );
    assert!(
        err.contains(
            "warning: 1 SQL-looking calls lack executor proof (use --format json to list sites)"
        ),
        "{err}"
    );
}

#[test]
fn postgres_required_predicates_flags_stale_allow() {
    let root = fixture("postgres-required-predicates", "fail-stale-allow");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(!out.status.success(), "{body}");
    assert!(
        body.contains("stale postgres-required-predicates allow entry: table:missing"),
        "{body}"
    );
}

#[test]
fn postgres_sql_shape_policy_json_has_rule_id() {
    let root = fixture("postgres-sql-shape-policy", "fail");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(body.contains("postgres-sql-shape-policy"), "{body}");
    assert!(!out.status.success());
}

#[test]
fn postgres_sql_shape_policy_flags_opt_in_shapes() {
    let root = fixture("postgres-sql-shape-policy", "fail-shapes");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(!out.status.success(), "{body}");
    assert!(body.contains("NOT IN (SELECT"), "{body}");
    assert!(body.contains("COUNT(*) compared with 0/1"), "{body}");
}

#[test]
fn postgres_sql_shape_policy_passes_opt_in_shapes() {
    let root = fixture("postgres-sql-shape-policy", "pass-shapes");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_sql_shape_policy_passes_suppressed_shapes() {
    let root = fixture("postgres-sql-shape-policy", "pass-suppressed-shapes");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_explicit_columns_json_has_rule_id() {
    let root = fixture("postgres-explicit-columns", "fail");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(body.contains("postgres-explicit-columns"), "{body}");
    assert!(body.contains("40 columns of orders"), "{body}");
    assert!(!out.status.success());
}

#[test]
fn postgres_explicit_columns_passes_narrow_and_wrapped_stars() {
    let root = fixture("postgres-explicit-columns", "pass");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_explicit_columns_passes_suppressed_stars() {
    let root = fixture("postgres-explicit-columns", "pass-suppressed");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_explicit_columns_flags_embedded_sql() {
    let root = fixture("postgres-explicit-columns", "embedded");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(body.contains("40 columns of orders"), "{body}");
    assert!(!out.status.success());
}

#[test]
fn postgres_generated_column_predicates_json_has_rule_id() {
    let root = fixture("postgres-generated-column-predicates", "fail");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(
        body.contains("postgres-generated-column-predicates"),
        "{body}"
    );
    assert!(
        body.contains(
            "WHERE filters orders.created_at, which is generated from uuid_extract_timestamp(id)"
        ),
        "{body}"
    );
    assert!(
        body.contains("ORDER BY orders.created_at sorts by a column generated from id"),
        "{body}"
    );
    assert!(!out.status.success());
}

#[test]
fn postgres_generated_column_predicates_passes_primary_key_predicates() {
    let root = fixture("postgres-generated-column-predicates", "pass");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_generated_column_predicates_passes_suppressed_predicates() {
    let root = fixture("postgres-generated-column-predicates", "pass-suppressed");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_generated_column_predicates_flags_embedded_sql() {
    let root = fixture("postgres-generated-column-predicates", "embedded");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(
        body.contains(
            "WHERE filters orders.created_at, which is generated from uuid_extract_timestamp(id)"
        ),
        "{body}"
    );
    assert!(!out.status.success());
}

#[test]
fn postgres_idempotent_insert_json_has_rule_id() {
    let root = fixture("postgres-idempotent-insert", "fail");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(body.contains("postgres-idempotent-insert"), "{body}");
    assert!(!out.status.success());
}

#[test]
fn postgres_idempotent_insert_passes_do_nothing() {
    let root = fixture("postgres-idempotent-insert", "pass-do-nothing");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_idempotent_insert_passes_partial_where_noop() {
    let root = fixture("postgres-idempotent-insert", "pass-partial-where");
    let out = check_json(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_idempotent_insert_flags_volatile_where_proof() {
    let root = fixture("postgres-idempotent-insert", "fail-volatile-proof");
    let out = check_json(&root);
    let body = stdout(&out);
    assert!(!out.status.success(), "{body}");
    assert!(body.contains("re-fire"), "{body}");
}

#[test]
fn postgres_idempotent_insert_expression_arbiters_fail_closed() {
    let root = fixture("postgres-idempotent-insert", "expression-arbiters");
    let out = check_json(&root);
    assert!(!out.status.success(), "{}", stdout(&out));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let findings = report["rules"].as_array().unwrap();
    for file in [
        "coupled_partial.sql",
        "expression.sql",
        "mixed.sql",
        "parenthesized.sql",
        "quoted.sql",
        "plain_column_control.sql",
        "unsupported.sql",
    ] {
        assert!(
            findings.iter().any(|finding| finding["file"]
                .as_str()
                .is_some_and(|path| path.ends_with(file))),
            "missing {file}: {report}"
        );
    }
    assert!(
        findings.iter().any(|finding| finding["file"]
            .as_str()
            .is_some_and(|path| path.ends_with("unsupported.sql"))
            && finding["message"]
                .as_str()
                .is_some_and(|message| message.contains("cannot prove"))),
        "{report}"
    );
}

#[test]
fn postgres_idempotent_insert_expression_safe_updates_pass() {
    let root = fixture("postgres-idempotent-insert", "expression-arbiters-safe");
    let out = check_json(&root);
    assert!(out.status.success(), "{}", stdout(&out));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
}

#[test]
fn postgres_required_predicates_suppresses_the_unproven_member_query_warning() {
    let root = fixture("postgres-required-predicates", "unproven-suppressed");
    let out = check_json(&root);
    let body = stdout(&out);
    let err = stderr(&out);
    assert!(out.status.success(), "{body}\n{err}");
    assert!(
        !err.contains("SQL-looking calls lack executor proof"),
        "{err}"
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(report.get("unprovenMemberQuerySql").is_none(), "{report}");
    assert!(report.get("unprovenMemberQuerySites").is_none(), "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
}

#[test]
fn postgres_required_predicates_counts_one_unproven_member_across_profiles() {
    let root = fixture("postgres-required-predicates", "unproven-two-rules");
    let out = check_json(&root);
    let body = stdout(&out);
    let err = stderr(&out);
    assert!(out.status.success(), "{body}\n{err}");
    assert!(
        err.contains(
            "warning: 1 SQL-looking calls lack executor proof (use --format json to list sites)"
        ),
        "{err}"
    );
    assert!(
        !body.contains("SQL-looking calls lack executor proof"),
        "{body}"
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["unprovenMemberQuerySql"], 1, "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
}

#[test]
fn postgres_required_predicates_ignores_unproven_member_queries_in_excluded_files() {
    let root = fixture("postgres-required-predicates", "unproven-excluded");
    let out = check_json(&root);
    let body = stdout(&out);
    let err = stderr(&out);
    assert!(out.status.success(), "{body}\n{err}");
    assert!(
        !err.contains("SQL-looking calls lack executor proof"),
        "{err}"
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(report.get("unprovenMemberQuerySql").is_none(), "{report}");
    assert!(report.get("unprovenMemberQuerySites").is_none(), "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
}

#[test]
fn postgres_required_predicates_counts_unproven_member_queries_inside_include() {
    let root = fixture("postgres-required-predicates", "unproven-include");
    let out = check_json(&root);
    let body = stdout(&out);
    let err = stderr(&out);
    assert!(out.status.success(), "{body}\n{err}");
    assert!(
        err.contains(
            "warning: 1 SQL-looking calls lack executor proof (use --format json to list sites)"
        ),
        "{err}"
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["unprovenMemberQuerySql"], 1, "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert!(
        !body.contains("SQL-looking calls lack executor proof"),
        "{body}"
    );
}

#[test]
fn postgres_idempotent_insert_recovered_expression_still_fails() {
    let root = fixture("postgres-idempotent-insert", "expression-arbiter-recovered");
    let out = check_json(&root);
    assert!(!out.status.success(), "{}", stdout(&out));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let findings = report["rules"].as_array().unwrap();
    assert!(
        findings.iter().any(|finding| finding["file"]
            .as_str()
            .is_some_and(|path| path.ends_with("malformed-neighbor.sql"))
            && finding["message"]
                .as_str()
                .is_some_and(|message| message.contains("expression arbiter depends on email"))),
        "{report}"
    );
}

/// A replay that proves no table is reported once for the rule, not skipped.
#[test]
fn postgres_idempotent_insert_empty_replay_check_json_snapshot() {
    let root = super::check_json_snapshot::rules_path(
        "postgres-idempotent-insert",
        "fixture",
        "replay-empty",
    );
    let cases = [
        "unmatched",
        "no-create",
        "dropped",
        "unreadable",
        "conditional",
        "other-schema",
        "sql-only",
        "unknown-arbiter",
        "typescript-only",
        "project",
        "created",
        "selected-table",
        "no-setting",
        "saved-catalog",
        "check-generated-off",
        "no-upsert-include",
        "no-upsert-exclude",
        "project-no-upsert",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    let suppressed = super::check_json_snapshot::rules_path(
        "postgres-idempotent-insert",
        "fixture",
        "replay-empty-suppressed",
    );
    let config = suppressed.join(".no-mistakes.yml");
    let generated = suppressed.join("check-generated.yml");
    let mut cases = cases.to_vec();
    cases.push(("suppressed", suppressed.clone(), config));
    cases.push(("suppressed-check-generated", suppressed, generated));
    super::check_json_snapshot::assert_saved_fixture(
        "postgres_idempotent_insert_empty_replay",
        &cases,
    );
}

const EMPTY_REPLAY_CASES: &str = "unmatched no-create other-schema temporary-table typescript-only project created \
    selected-table no-setting saved-catalog no-statement check-off project-limit option-include option-exclude";

/// `forms` are the `form-*` configs: one statement form or SQL origin each.
fn assert_empty_replay(rule: &str, forms: &'static str) {
    let root = super::check_json_snapshot::rules_path(rule, "empty-replay", "fixture");
    let suppressed = super::check_json_snapshot::rules_path(rule, "empty-replay", "suppressed");
    let mut cases: Vec<_> = EMPTY_REPLAY_CASES
        .split_whitespace()
        .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))))
        .collect();
    cases.extend(forms.split_whitespace().map(|form| {
        let config = root.join(format!("form-{form}.yml"));
        (form, root.clone(), config)
    }));
    for case in ["with-options", "without-options"] {
        let config = suppressed.join(format!("{case}.yml"));
        cases.push((case, suppressed.clone(), config));
    }
    let name = format!("{}_empty_replay", rule.replace('-', "_"));
    super::check_json_snapshot::assert_saved_fixture(&name, &cases);
}

#[test]
fn postgres_bounded_statements_empty_replay_check_json_snapshot() {
    assert_empty_replay("postgres-bounded-statements", "declared-bound neighboring-lines delete quiet-relations update unreadable allowed-table allowed-other-table bounded-view unbounded-view");
}

#[test]
fn postgres_explicit_columns_empty_replay_check_json_snapshot() {
    assert_empty_replay("postgres-explicit-columns", "allowed-whole-row listed-relation qualified-star returning unreadable fragment-helper fragment-whole-row fragment-returning-off fragment-cte fragment-system");
}

#[test]
fn postgres_no_transformed_uuid_predicates_empty_replay_check_json_snapshot() {
    assert_empty_replay(
        "postgres-no-transformed-uuid-predicates",
        "low-bare low-literal unreadable system-catalog low-system-catalog low-other-extension",
    );
}

#[test]
fn postgres_required_predicates_empty_replay_check_json_snapshot() {
    assert_empty_replay(
        "postgres-required-predicates",
        "delete exempt-table update unreadable python",
    );
}

#[test]
fn postgres_sql_shape_policy_empty_replay_check_json_snapshot() {
    assert_empty_replay("postgres-sql-shape-policy", "count-boolean disjoint-or fragment table-free-shape upsert-overwrite vacuous-or unreadable upsert-do-nothing upsert-partial upsert-keys-only upsert-expression upsert-constraint-untouched upsert-constraint upsert-qualified-reason sweep sweep-column-aliases temporary-count python");
}
