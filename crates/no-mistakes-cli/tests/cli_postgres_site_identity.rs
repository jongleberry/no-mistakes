use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn check(case: &str) -> Value {
    let root = rules_path("postgres-site-identity", "fixture", ".");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1", "check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(format!("{case}.yml")))
        .args(["--format", "json"])
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

fn snapshot(name: &str, cases: &[&str]) {
    let root = rules_path("postgres-site-identity", "fixture", ".");
    let cases: Vec<_> = cases
        .iter()
        .map(|&case| (case, root.clone(), root.join(format!("{case}.yml"))))
        .collect();
    assert_saved_fixture(name, &cases);
}

#[test]
fn bindings_site_identity_check_json_snapshot() {
    for case in ["bindings-low", "bindings-max"] {
        let report = check(case);
        let findings = report["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{report}");
        assert_eq!(findings[0]["target"], "accounts.id, accounts.token");
    }
    snapshot(
        "postgres_site_identity_bindings",
        &["bindings-low", "bindings-max", "control-low", "control-max"],
    );
}

#[test]
fn parameterized_cast_site_identity_check_json_snapshot() {
    for case in [
        "casts-low",
        "casts-max",
        "casts-multiword-low",
        "casts-multiword-max",
    ] {
        let report = check(case);
        assert_eq!(report["rules"].as_array().unwrap().len(), 4, "{report}");
    }
    snapshot(
        "postgres_site_identity_casts",
        &[
            "casts-low",
            "casts-max",
            "casts-multiword-low",
            "casts-multiword-max",
            "casts-control-low",
            "casts-control-max",
        ],
    );
}

#[test]
fn optional_invocation_site_identity_check_json_snapshot() {
    for case in [
        "optional-max",
        "optional-placeholders-max",
        "optional-nested-max",
        "optional-imported-max",
        "optional-parameter-max",
    ] {
        let report = check(case);
        let findings = report["rules"].as_array().unwrap();
        let targets: Vec<_> = findings
            .iter()
            .map(|finding| finding["target"].as_str().unwrap())
            .collect();
        assert_eq!(targets.len(), 2, "{report}");
        assert!(
            targets.contains(&"table:accounts, table:orders"),
            "{report}"
        );
        assert!(targets.contains(&"table:accounts, table:other"), "{report}");
    }
    let control = check("optional-alternatives-max");
    assert_eq!(control["rules"].as_array().unwrap().len(), 1, "{control}");
    assert_eq!(
        control["rules"][0]["target"],
        "table:accounts, table:orders, table:other"
    );
    snapshot(
        "postgres_site_identity_optional",
        &[
            "optional-max",
            "optional-placeholders-max",
            "optional-nested-max",
            "optional-imported-max",
            "optional-parameter-max",
            "optional-control-max",
            "optional-alternatives-max",
            "off",
        ],
    );
}

#[test]
fn repeated_expression_site_identity_check_json_snapshot() {
    for case in [
        "repeated-low",
        "repeated-max",
        "repeated-binding-max",
        "repeated-binds-max",
        "repeated-optional-low",
        "repeated-optional-max",
    ] {
        let report = check(case);
        let findings = report["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 2, "{report}");
        assert_ne!(findings[0]["message"], findings[1]["message"]);
        if case.starts_with("repeated-optional") {
            let targets: Vec<_> = findings
                .iter()
                .map(|finding| finding["target"].as_str().unwrap())
                .collect();
            assert!(targets.contains(&"accounts.id"), "{report}");
            assert!(targets.contains(&"accounts.token"), "{report}");
        }
    }
    for case in ["repeated-alternatives-low", "repeated-alternatives-max"] {
        let report = check(case);
        assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report}");
        assert_eq!(report["rules"][0]["target"], "accounts.id, accounts.token");
    }
    snapshot(
        "postgres_site_identity_repeated",
        &[
            "repeated-low",
            "repeated-max",
            "repeated-binding-low",
            "repeated-binding-max",
            "repeated-binds-low",
            "repeated-binds-max",
            "repeated-optional-low",
            "repeated-optional-max",
            "repeated-control-low",
            "repeated-control-max",
            "repeated-alternatives-low",
            "repeated-alternatives-max",
        ],
    );
}

#[test]
fn imported_suppression_site_identity_check_json_snapshot() {
    let report = check("imported-max");
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "imported.ts");
    assert_eq!(findings[0]["line"], 3);
    assert!(check("suppressed-import-max")["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    snapshot(
        "postgres_site_identity_suppression",
        &["imported-max", "suppressed-import-max", "off"],
    );
}

fn check_query_groups(case: &str, format: &str, args: &[&str], code: i32) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/postgres-query-groups")
        .join(case);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--timeout", "0", "--lock-timeout", "0", "--format", format])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn postgres_query_groups_keep_rule_rows_and_selectors() {
    let human = check_query_groups("example", "human", &[], 0);
    assert_eq!(human.matches("query.ts:4").count(), 1, "{human}");
    insta::assert_snapshot!("unreadable_query", human);
    let report: Value =
        serde_json::from_str(&check_query_groups("example", "json", &[], 0)).unwrap();
    assert_eq!(report["advisories"].as_array().unwrap().len(), 4);
    assert!(report["rules"].as_array().unwrap().is_empty());
    assert!(report.get("sqlVerdicts").is_none());

    let selected = check_query_groups(
        "example",
        "human",
        &[
            "--only",
            "postgres-lock-reason",
            "--only",
            "postgres-no-offset",
        ],
        0,
    );

    assert!(
        selected
            .lines()
            .any(|line| line.ends_with("Affected rules: postgres-lock-reason, postgres-no-offset")),
        "{selected}"
    );
}

#[test]
fn postgres_query_groups_keep_blockers_and_same_line_calls() {
    let human = check_query_groups("edges", "human", &[], 1);
    assert_eq!(human.matches("query.ts:5").count(), 2, "{human}");
    assert!(
        !human.contains("postgres-no-duplicate-keyed-lookups"),
        "{human}"
    );
    insta::assert_snapshot!("unreadable_query_edges", human);
    let blocked = check_query_groups(
        "edges",
        "human",
        &[
            "--only",
            "postgres-lock-reason",
            "--only",
            "postgres-explain-write-rollback",
        ],
        1,
    );
    assert!(
        blocked.contains(
            "Review locks: postgres-lock-reason, advisory postgres-explain-write-rollback"
        ),
        "{blocked}"
    );
    let report: Value = serde_json::from_str(&check_query_groups(
        "edges",
        "json",
        &["--include-suppressed"],
        1,
    ))
    .unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(rules
        .iter()
        .any(|f| f["line"] == 13 && f["rule"] == "postgres-no-offset"));
    assert!(rules
        .iter()
        .any(|f| f["line"] == 5 && f["rule"] == "postgres-lock-reason"));
    assert!(!rules.iter().any(|f| f["line"] == 12));
    assert!(report["suppressed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["line"] == 12 && f["rule"] == "postgres-lock-reason"));
}

#[test]
fn postgres_query_groups_match_direct_rule_applications_and_parse_failures() {
    let human = check_query_groups("applications", "human", &[], 1);
    assert_eq!(human.matches("query.ts:4").count(), 2, "{human}");
    assert_eq!(human.matches("query.ts:5").count(), 1, "{human}");
    assert!(!human.contains("Check reads: Check audits:"), "{human}");
    insta::assert_snapshot!("query_gap_applications", human);
}

#[test]
fn postgres_query_groups_default_reports_once_per_call() {
    let human = check_query_groups("report", "human", &[], 1);
    assert_eq!(human.matches("query.ts:4").count(), 1, "{human}");
    assert!(
        human.contains("1 blocking finding, 0 advisories"),
        "{human}"
    );
    insta::assert_snapshot!("unreadable_query_report", human);

    let report: Value =
        serde_json::from_str(&check_query_groups("report", "json", &[], 1)).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    for rule in ["postgres-no-duplicate-keyed-lookups", "postgres-no-offset"] {
        assert!(rules
            .iter()
            .any(|row| row["rule"] == rule && row["line"] == 4));
    }
}

#[test]
fn postgres_query_groups_blocking_policy_scans() {
    let human = check_query_groups("report", "human", &["--config", "policies.yml"], 1);
    assert!(
        human.contains("application \"transactions\": postgres-lock-ordering"),
        "{human}"
    );
    assert_eq!(human.matches("query.ts:4").count(), 1, "{human}");
    insta::assert_snapshot!("unreadable_query_policies", human);

    let human = check_query_groups("report", "human", &["--config", "low.yml"], 1);
    assert!(
        human.contains("application \"pagination\": postgres-no-offset"),
        "{human}"
    );
    assert_eq!(human.matches("query.ts:4").count(), 1, "{human}");
    insta::assert_snapshot!("unreadable_query_low", human);
}

#[test]
fn postgres_query_groups_detached_calls_and_overlapping_applications() {
    let human = check_query_groups("detached", "human", &[], 1);
    assert_eq!(human.matches("query.ts:4").count(), 1, "{human}");
    assert_eq!(human.matches("query.ts:5").count(), 2, "{human}");
    insta::assert_snapshot!("detached_query_applications", human);
}

#[test]
fn postgres_query_groups_preserve_unstamped_advisories_and_baselines() {
    let report: Value = serde_json::from_str(&check_query_groups(
        "advisories",
        "json",
        &["--config", "explicit-columns.yml"],
        0,
    ))
    .unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    assert!(report["rules"].as_array().unwrap().is_empty(), "{report}");
    assert!(report.get("sqlVerdicts").is_none(), "{report}");
    assert_eq!(advisories.len(), 1, "{report}");
    assert_eq!(
        advisories[0]["message"],
        "queries.ts:4: SELECT * on `pg_catalog.pg_class` spans 33 to 34 columns depending on PostgreSQL version"
    );

    let baseline: Value = serde_json::from_str(&check_query_groups(
        "advisories",
        "json",
        &["--config", "explicit-columns-baseline.yml"],
        0,
    ))
    .unwrap();
    assert_eq!(baseline["advisories"], report["advisories"]);

    let gap = check_query_groups(
        "advisories",
        "human",
        &["--config", "explicit-columns-gap.yml"],
        1,
    );
    assert_eq!(gap.matches("gap.ts:4").count(), 1, "{gap}");
    assert!(
        gap.contains("application \"primary\" (#1): postgres-explicit-columns"),
        "{gap}"
    );
    assert!(
        gap.contains("application \"secondary\" (#2): postgres-explicit-columns"),
        "{gap}"
    );

    let predicates: Value = serde_json::from_str(&check_query_groups(
        "advisories",
        "json",
        &["--config", "generated-predicates.yml"],
        0,
    ))
    .unwrap();
    let predicate_messages: Vec<_> = predicates["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["message"].as_str().unwrap())
        .collect();
    assert_eq!(
        predicate_messages,
        [
            "predicates.sql:2: application \"primary\" (#1): search_path leaves predicate target `orders` unresolved when checking `created_at`",
            "predicates.sql:2: application \"secondary\" (#2): search_path leaves predicate target `orders` unresolved when checking `created_at`",
        ]
    );
    let predicates_baseline: Value = serde_json::from_str(&check_query_groups(
        "advisories",
        "json",
        &["--config", "generated-predicates-baseline.yml"],
        0,
    ))
    .unwrap();
    assert!(predicates_baseline["advisories"]
        .as_array()
        .unwrap()
        .is_empty());

    let writes: Value = serde_json::from_str(&check_query_groups(
        "advisories",
        "json",
        &["--config", "generated-writes.yml"],
        0,
    ))
    .unwrap();
    let write_messages: Vec<_> = writes["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["message"].as_str().unwrap())
        .collect();
    assert_eq!(
        write_messages,
        [
            "writes.sql:7: application \"primary\" (#1): search_path leaves the schema of write target `orders` unresolved",
            "writes.sql:7: application \"secondary\" (#2): search_path leaves the schema of write target `orders` unresolved",
        ]
    );
    let writes_baseline: Value = serde_json::from_str(&check_query_groups(
        "advisories",
        "json",
        &["--config", "generated-writes-baseline.yml"],
        0,
    ))
    .unwrap();
    assert_eq!(writes_baseline["advisories"], writes["advisories"]);
}

#[test]
fn postgres_query_groups_preserve_the_test_input_per_application() {
    let human = check_query_groups("applications", "human", &["--config", "test-input.yml"], 0);
    let calls: Vec<_> = human
        .lines()
        .filter(|line| line.contains("query.ts:4"))
        .collect();
    assert_eq!(calls.len(), 2, "{human}");
    for (line, call, label, other) in [
        (calls[0], "query(text)", "Check reads", "Check audits"),
        (calls[1], "audit(text)", "Check audits", "Check reads"),
    ] {
        assert!(
            line.contains(call) && line.contains(label) && !line.contains(other),
            "{line}"
        );
        assert!(line.contains("postgres-no-offset"), "{line}");
        assert_eq!(line.matches("(bytes ").count(), 1, "{line}");
    }
    insta::assert_snapshot!("test_query_applications", human);
}
