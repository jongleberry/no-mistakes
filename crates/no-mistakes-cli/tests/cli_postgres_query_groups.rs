// no-mistakes-disable-file test-correspondence -- CLI subprocess tests exercise grouped PostgreSQL query findings across the compiled no-mistakes binary
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn run_check(fixture: &str, config: &str, args: &[&str], expected_code: i32) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/postgres-query-groups")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1", "check", "--root"])
        .arg(&root)
        .args(["--config", config])
        .args(["--timeout", "0", "--lock-timeout", "0", "--format", "json"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected_code),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn rule_ids(row: &Value) -> Vec<&str> {
    row["affectedRules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap())
        .collect()
}

#[test]
fn all_executor_rules_group_single_unparseable_call_by_severity() {
    let fail = run_check("all-invalid", "fail.yml", &[], 1);
    let rules = fail["rules"].as_array().unwrap();
    let advisories = fail["advisories"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{fail}");
    assert!(advisories.is_empty(), "{fail}");
    assert!(fail["warnings"].as_array().unwrap().is_empty(), "{fail}");
    assert_eq!(rules[0]["queryCause"], "invalid-sql", "{fail}");
    assert_eq!(
        rule_ids(&rules[0]),
        vec![
            "postgres-bounded-statements",
            "postgres-catalog-counts",
            "postgres-conflict-ordering",
            "postgres-explain-write-rollback",
            "postgres-explicit-columns",
            "postgres-generated-column-predicates",
            "postgres-idempotent-insert",
            "postgres-indexed-predicates",
            "postgres-lock-inventory",
            "postgres-lock-ordering",
            "postgres-lock-reason",
            "postgres-lock-written-rows-only",
            "postgres-no-duplicate-keyed-lookups",
            "postgres-no-test-state-mutation",
            "postgres-no-transformed-uuid-predicates",
            "postgres-required-predicates",
            "postgres-sql-shape-policy",
            "postgres-sql-statement-policy",
        ],
        "{fail}"
    );

    let mixed = run_check("all-invalid", "mixed.yml", &[], 1);
    let mixed_rules = mixed["rules"].as_array().unwrap();
    let mixed_advisories = mixed["advisories"].as_array().unwrap();
    assert_eq!(mixed_rules.len(), 1, "{mixed}");
    assert_eq!(mixed_advisories.len(), 1, "{mixed}");
    assert_eq!(mixed_rules[0]["queryCause"], "invalid-sql", "{mixed}");
    assert_eq!(mixed_advisories[0]["queryCause"], "invalid-sql", "{mixed}");
    let blocking_ids = rule_ids(&mixed_rules[0]);
    let advisory_ids = rule_ids(&mixed_advisories[0]);
    assert!(blocking_ids.contains(&"postgres-conflict-ordering"));
    assert!(blocking_ids.contains(&"postgres-lock-ordering"));
    assert!(blocking_ids.contains(&"postgres-generated-column-predicates"));
    assert!(blocking_ids.contains(&"postgres-idempotent-insert"));
    assert!(advisory_ids.contains(&"postgres-no-offset"));
    assert!(advisory_ids.contains(&"postgres-no-generated-column-writes"));
    assert!(advisory_ids.iter().all(|id| !blocking_ids.contains(id)));

    let variant = run_check("all-invalid", "variant.yml", &[], 1);
    let variant_rules = variant["rules"].as_array().unwrap();
    assert_eq!(variant_rules.len(), 1, "{variant}");
    assert_eq!(variant_rules[0]["queryCause"], "invalid-sql", "{variant}");
    assert_eq!(
        rule_ids(&variant_rules[0]),
        vec![
            "postgres-bounded-statements",
            "postgres-conflict-ordering",
            "postgres-generated-column-predicates",
            "postgres-idempotent-insert",
            "postgres-lock-ordering",
        ],
        "{variant}"
    );

    let suppressed = run_check(
        "all-invalid",
        "suppressed.yml",
        &["--include-suppressed"],
        1,
    );
    let suppressed_rules = suppressed["rules"].as_array().unwrap();
    assert_eq!(suppressed_rules.len(), 1, "{suppressed}");
    assert_eq!(suppressed_rules[0]["rule"], "postgres-bounded-statements");
    assert!(suppressed_rules[0].get("affectedRules").is_none());
    let suppressed_ids: Vec<_> = suppressed["suppressed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["rule"].as_str().unwrap())
        .collect();
    for rule in [
        "postgres-conflict-ordering",
        "postgres-generated-column-predicates",
        "postgres-idempotent-insert",
        "postgres-lock-ordering",
    ] {
        assert!(suppressed_ids.contains(&rule), "{suppressed}");
    }

    let baseline = run_check("all-invalid", "baseline.yml", &[], 0);
    assert!(
        baseline["rules"].as_array().unwrap().is_empty(),
        "{baseline}"
    );
    assert_eq!(
        baseline["baselineRatchet"]["counts"]["unanalyzable"]["baselined"], 1,
        "{baseline}"
    );
    assert_eq!(
        baseline["baselineRatchet"]["counts"]["unanalyzable"]["new"], 0,
        "{baseline}"
    );
    assert_eq!(
        baseline["baselineRatchet"]["counts"]["unanalyzable"]["stale"], 0,
        "{baseline}"
    );

    let low = run_check("all-invalid", "low.yml", &[], 1);
    let low_rules = low["rules"].as_array().unwrap();
    assert_eq!(low_rules.len(), 1, "{low}");
    assert_eq!(low_rules[0]["queryCause"], "invalid-sql", "{low}");
    assert_eq!(
        rule_ids(&low_rules[0]),
        vec![
            "postgres-no-offset",
            "postgres-no-transformed-uuid-predicates",
        ],
        "{low}"
    );
}

#[test]
fn grouped_query_rows_preserve_embedded_disable_line_hint() {
    for (config, channel, exit_code) in [
        (".no-mistakes.yml", "rules", 1),
        ("advise.yml", "advisories", 0),
    ] {
        let report = run_check("template-hint", config, &[], exit_code);
        let rows = report[channel].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{report}");
        assert_eq!(rows[0]["queryCause"], "invalid-sql", "{report}");
        assert_eq!(
            rule_ids(&rows[0]),
            vec![
                "postgres-no-duplicate-keyed-lookups",
                "postgres-sql-statement-policy",
            ],
            "{report}"
        );
        let message = rows[0]["message"].as_str().unwrap();
        assert!(
            message.contains("Trailing -- no-mistakes-disable-line is ignored in embedded SQL."),
            "{message}"
        );
        assert!(
            message.contains("-- no-mistakes-disable-next-line postgres-sql-statement-policy"),
            "{message}"
        );
        assert!(
            message.contains("// no-mistakes-disable-next-line postgres-sql-statement-policy"),
            "{message}"
        );
    }
}
