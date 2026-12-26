use super::{check, fixture, invoke};
use serde_json::json;
use std::{fs, path::PathBuf};

#[test]
fn baseline_ratchet_tracks_complete_sql_for_advisory_findings() {
    let initial = crate::saved_fixture::materialize_path(&fixture("advisory-initial"));
    let (status, report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let current = fixture("advisory-current");
    assert_eq!(
        fs::read(initial.path().join(".no-mistakes-baseline.json")).unwrap(),
        fs::read(current.join(".no-mistakes-baseline.json")).unwrap(),
    );
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_sql_advisories",
        &[("advisories", current, PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["advisories"]["report"];
    let baseline = &report["baselineRatchet"];
    assert_eq!(
        baseline["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"new": 4, "baselined": 3, "exempted": 0, "stale": 4}),
        "{report}",
    );
    assert_eq!(
        baseline["counts"]["advisory:postgres-no-offset"],
        json!({"new": 7, "baselined": 5, "exempted": 2, "stale": 3}),
        "{report}",
    );
    assert_eq!(
        baseline["counts"]["unanalyzable"],
        json!({"new": 5, "baselined": 4, "exempted": 0, "stale": 5}),
        "{report}",
    );
    let lines = |status: &str, file: &str| {
        let mut lines = baseline[status]
            .as_array()
            .unwrap()
            .iter()
            .filter(|site| site["file"] == file)
            .map(|site| site["line"].as_u64().unwrap())
            .collect::<Vec<_>>();
        lines.sort_unstable();
        lines
    };
    assert_eq!(lines("baselined", "db/suppressed.sql"), [2, 3]);
    assert_eq!(lines("baselined", "db/native-catalog.sql"), [1]);
    assert_eq!(lines("new", "src/offset-origin.ts"), [4, 7]);
    assert_eq!(lines("exempted", "src/offset-origin.ts"), [8, 10]);
    assert_eq!(lines("new", "src/cross.ts"), [3]);
    assert_eq!(lines("baselined", "src/opaque.py"), [4, 10]);
    assert_eq!(lines("new", "src/opaque.py"), [8, 9, 11]);
}

#[test]
fn baseline_ratchet_preserves_sql_advisories_when_sql_is_disabled() {
    let current = crate::saved_fixture::materialize_path(&fixture("advisory-current"));
    let path = current.path().join(".no-mistakes-baseline.json");
    let sql_entries = |entries: &serde_json::Value| {
        entries
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| {
                entry["kind"]
                    .as_str()
                    .unwrap()
                    .starts_with("advisory:postgres-")
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let read_document =
        || serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap();
    let original = sql_entries(&read_document()["entries"]);
    assert!(original
        .iter()
        .any(|entry| entry["file"] == "db/suppressed.sql"));
    assert!(original.iter().any(|entry| entry["file"] == "src/cross.ts"));
    let config = ["--config", "baseline-advisory-only.yml"];
    let (_, report) = check(current.path(), &config);
    assert!(
        sql_entries(&report["baselineRatchet"]["stale"]).is_empty(),
        "{report}"
    );
    let (status, refreshed) = check(current.path(), &[config[0], config[1], "--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    assert_eq!(sql_entries(&read_document()["entries"]), original);
}

#[test]
fn baseline_ratchet_preserves_advisories_outside_rule_scope() {
    let current = crate::saved_fixture::materialize_path(&fixture("advisory-current"));
    let path = current.path().join(".no-mistakes-baseline.json");
    let offset_origin = |entries: &serde_json::Value| {
        entries
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| entry["file"] == "src/offset-origin.ts")
            .cloned()
            .collect::<Vec<_>>()
    };
    let read_document =
        || serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap();
    let original = offset_origin(&read_document()["entries"]);
    assert!(!original.is_empty());
    let config = ["--config", "baseline-scope-excluded.yml"];
    let (_, report) = check(current.path(), &config);
    assert!(
        offset_origin(&report["baselineRatchet"]["stale"]).is_empty(),
        "{report}"
    );
    let (status, refreshed) = check(current.path(), &[config[0], config[1], "--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    assert_eq!(offset_origin(&read_document()["entries"]), original);
}

#[test]
fn baseline_ratchet_fingerprints_imported_offset_sql_at_origin() {
    let initial = crate::saved_fixture::materialize_path(&fixture("imported-offset-initial"));
    let (status, init_report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");
    let current = crate::saved_fixture::materialize_path(&fixture("imported-offset-current"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        current.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(current.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-no-offset"],
        json!({"new": 1, "baselined": 0, "exempted": 0, "stale": 1}),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_tracks_identifier_text_object_member_queries() {
    let initial = crate::saved_fixture::materialize_path(&fixture("object-text-initial"));
    let (status, init_report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");
    assert_eq!(
        init_report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 0, "baselined": 4, "exempted": 0, "stale": 0}),
        "{init_report}"
    );
    let current = crate::saved_fixture::materialize_path(&fixture("object-text-current"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        current.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(current.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 2, "baselined": 2, "exempted": 0, "stale": 2}),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_preserves_python_entries_on_syntax_error() {
    let initial = crate::saved_fixture::materialize_path(&fixture("python-parse-error-initial"));
    let (status, init_report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");
    let original = fs::read(initial.path().join(".no-mistakes-baseline.json")).unwrap();
    let broken = crate::saved_fixture::materialize_path(&fixture("python-parse-error-broken"));
    let baseline_path = broken.path().join(".no-mistakes-baseline.json");
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        &baseline_path,
    )
    .unwrap();
    let (status, report) = check(broken.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert!(
        !report["incomplete"].as_array().unwrap().is_empty(),
        "{report}"
    );
    assert_eq!(report["baselineRatchet"]["stale"], json!([]), "{report}");
    let output = invoke(broken.path(), "json", &["--write-baseline"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("cannot write the check baseline without enabled checks and a complete report"));
    assert_eq!(fs::read(&baseline_path).unwrap(), original);
}

#[test]
fn baseline_ratchet_tracks_conditional_const_member_queries_in_low_effort() {
    let initial = crate::saved_fixture::materialize_path(&fixture("low-conditional-initial"));
    let (status, init_report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");
    assert_eq!(
        init_report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 0, "baselined": 3, "exempted": 0, "stale": 0}),
        "{init_report}"
    );
    assert_eq!(
        init_report["baselineRatchet"]["counts"]["unanalyzable"],
        json!({"new": 0, "baselined": 1, "exempted": 0, "stale": 0}),
        "{init_report}"
    );
    let current = crate::saved_fixture::materialize_path(&fixture("low-conditional-current"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        current.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(current.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 1, "baselined": 2, "exempted": 0, "stale": 1}),
        "{report}"
    );
    assert_eq!(
        report["baselineRatchet"]["counts"]["unanalyzable"],
        json!({"new": 1, "baselined": 0, "exempted": 0, "stale": 1}),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_excludes_native_sql_gaps_outside_rule_scope() {
    let root = crate::saved_fixture::materialize_path(&fixture("native-sql-exclude"));
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let baselined = report["baselineRatchet"]["baselined"].as_array().unwrap();
    assert_eq!(baselined.len(), 1, "{report}");
    assert_eq!(baselined[0]["kind"], "unanalyzable", "{report}");
    assert_eq!(baselined[0]["file"], "db/active.sql", "{report}");
}

#[test]
fn baseline_ratchet_keeps_native_explicit_columns_digest_scoped_to_matching_statement() {
    let initial =
        crate::saved_fixture::materialize_path(&fixture("native-explicit-columns-initial"));
    let (status, init_report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");
    assert_eq!(
        init_report["baselineRatchet"]["counts"]["advisory:postgres-explicit-columns"],
        json!({"new": 0, "baselined": 1, "exempted": 0, "stale": 0}),
        "{init_report}"
    );
    let reordered =
        crate::saved_fixture::materialize_path(&fixture("native-explicit-columns-reordered"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        reordered.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(reordered.path(), &[]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-explicit-columns"],
        json!({"new": 0, "baselined": 1, "exempted": 0, "stale": 0}),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_tracks_unresolved_const_alias_initializers_in_low_effort() {
    let initial = crate::saved_fixture::materialize_path(&fixture("low-const-init-initial"));
    let (status, init_report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");
    assert_eq!(
        init_report["baselineRatchet"]["counts"]["unanalyzable"],
        json!({"new": 0, "baselined": 1, "exempted": 0, "stale": 0}),
        "{init_report}"
    );
    let formatted = crate::saved_fixture::materialize_path(&fixture("low-const-init-formatted"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        formatted.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, fmt_report) = check(formatted.path(), &[]);
    assert_eq!(status, 0, "{fmt_report}");

    let changed = crate::saved_fixture::materialize_path(&fixture("low-const-init-changed"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        changed.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(changed.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["unanalyzable"],
        json!({"new": 1, "baselined": 0, "exempted": 0, "stale": 1}),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_preserves_ts_sites_and_exemptions_when_recovering_syntax_errors() {
    let initial = crate::saved_fixture::materialize_path(&fixture("ts-parse-error-initial"));
    let (status, init_report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");
    assert_eq!(
        init_report["baselineRatchet"]["counts"]["unanalyzable"],
        json!({"new": 0, "baselined": 1, "exempted": 1, "stale": 0}),
        "{init_report}"
    );
    let broken = crate::saved_fixture::materialize_path(&fixture("ts-parse-error-broken"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        broken.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(broken.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert!(
        !report["incomplete"].as_array().unwrap().is_empty(),
        "{report}"
    );
    assert_eq!(
        report["baselineRatchet"]["counts"]["unanalyzable"],
        json!({"new": 0, "baselined": 1, "exempted": 1, "stale": 0}),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_gates_executor_only_member_queries_without_warning() {
    let initial = crate::saved_fixture::materialize_path(&fixture("executor-only-member-initial"));
    let init_out = invoke(initial.path(), "json", &["--write-baseline"]);
    assert!(
        init_out.status.success(),
        "{}",
        String::from_utf8_lossy(&init_out.stdout)
    );
    let init_err = String::from_utf8_lossy(&init_out.stderr);
    assert!(
        !init_err.contains("SQL-looking calls lack executor proof"),
        "{init_err}"
    );
    let init_report: serde_json::Value = serde_json::from_slice(&init_out.stdout).unwrap();
    assert!(
        init_report.get("unprovenMemberQuerySql").is_none(),
        "{init_report}"
    );
    assert_eq!(
        init_report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 0, "baselined": 2, "exempted": 0, "stale": 0}),
        "{init_report}"
    );

    let changed = crate::saved_fixture::materialize_path(&fixture("executor-only-member-changed"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        changed.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, report) = check(changed.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 1, "baselined": 1, "exempted": 0, "stale": 1}),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_refresh_preserves_both_profiles_for_one_shared_occurrence() {
    let root = crate::saved_fixture::materialize_path(&fixture("max-low-member-overlap"));
    let (status, init_report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");
    let baseline: serde_json::Value =
        serde_json::from_slice(&fs::read(root.path().join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    let entries = baseline["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{baseline}");
    assert_eq!(entries[0]["kind"], "unproven-query", "{baseline}");
    assert_eq!(
        entries[0]["analysisProfiles"].as_array().unwrap().len(),
        2,
        "{baseline}"
    );

    let (status, low_report) = check(
        root.path(),
        &["--config", "low-only.yml", "--write-baseline"],
    );
    assert_eq!(status, 0, "{low_report}");
    assert_eq!(
        low_report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 0, "baselined": 1, "exempted": 0, "stale": 0}),
        "{low_report}"
    );
    let refreshed: serde_json::Value =
        serde_json::from_slice(&fs::read(root.path().join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(refreshed, baseline);

    let (status, max_report) = check(root.path(), &["--config", "max-only.yml"]);
    assert_eq!(status, 0, "{max_report}");
    assert_eq!(
        max_report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 0, "baselined": 1, "exempted": 0, "stale": 0}),
        "{max_report}"
    );
}

#[test]
fn baseline_ratchet_refresh_preserves_python_debt_outside_the_active_language() {
    let root = crate::saved_fixture::materialize_path(&fixture("python-language-coverage"));
    let (status, initial) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    assert_eq!(
        initial["baselineRatchet"]["counts"]["unanalyzable"]["baselined"], 1,
        "{initial}"
    );

    let baseline = root.path().join(".no-mistakes-baseline.json");
    let before = fs::read(&baseline).unwrap();
    let (status, report) = check(root.path(), &["--config", "typescript-only.yml"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["stale"], json!([]));
    let (status, report) = check(
        root.path(),
        &["--config", "typescript-only.yml", "--write-baseline"],
    );
    assert_eq!(status, 0, "{report}");
    assert_eq!(fs::read(&baseline).unwrap(), before);

    let (status, restored) = check(root.path(), &[]);
    assert_eq!(status, 0, "{restored}");
    assert_eq!(
        restored["baselineRatchet"]["counts"]["unanalyzable"]["baselined"], 1,
        "{restored}"
    );
}

#[test]
fn baseline_ratchet_preserves_conditional_alternatives_and_declaration_order() {
    let initial = crate::saved_fixture::materialize_path(&fixture("low-conditional-order-initial"));
    let (status, init_report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{init_report}");

    let reordered =
        crate::saved_fixture::materialize_path(&fixture("low-conditional-order-reordered"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        reordered.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, reordered_report) = check(reordered.path(), &[]);
    assert_eq!(status, 0, "{reordered_report}");

    let changed = crate::saved_fixture::materialize_path(&fixture("low-conditional-order-changed"));
    fs::copy(
        initial.path().join(".no-mistakes-baseline.json"),
        changed.path().join(".no-mistakes-baseline.json"),
    )
    .unwrap();
    let (status, changed_report) = check(changed.path(), &[]);
    assert_eq!(status, 1, "{changed_report}");
    // The changed builder is new, but its unresolved output can still match the old allowance.
    assert_eq!(
        changed_report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 1, "baselined": 0, "exempted": 0, "stale": 0}),
        "{changed_report}"
    );
}

#[test]
fn baseline_ratchet_records_native_and_ts_shape_policy_advisories() {
    let root = crate::saved_fixture::materialize_path(&fixture("shape-policy-advisory"));
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"new": 0, "baselined": 2, "exempted": 0, "stale": 0}),
        "{report}"
    );
}

#[test]
fn baseline_ratchet_skips_only_proven_non_string_literals() {
    crate::check_json_snapshot::assert_saved_fixture(
        "baseline_ratchet_member_literals",
        &[("members", fixture("member-literals"), PathBuf::new())],
    );
}
