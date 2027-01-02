use super::check_query_groups;
use serde_json::Value;

#[test]
fn postgres_query_groups_retain_lock_advisory_spans_before_deduplication() {
    let report = |args: &[&str]| -> Value {
        serde_json::from_str(&check_query_groups("lock-advice", "json", args, 0)).unwrap()
    };
    let plain = report(&[]);
    let detailed = report(&["--include-sql-verdicts"]);
    assert_eq!(plain["advisories"], detailed["advisories"]);
    let rows = plain["advisories"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{plain}");
    let lock = "postgres-lock-written-rows-only";
    for (row, span) in rows.iter().zip([[64, 72], [74, 82]]) {
        assert_eq!(row["querySpan"], serde_json::json!(span));
        assert_eq!(row["queryCause"], "opaque-sql-tail");
        assert_eq!(
            row["affectedRules"],
            serde_json::json!([lock, "postgres-no-offset"])
        );
        assert!(detailed["sqlVerdicts"].as_array().unwrap().iter().any(|v| {
            v["rule"] == lock && v["span"] == row["querySpan"] && v["advisory"] == true
        }));
    }
}

#[test]
fn postgres_query_groups_separate_causes_and_omit_suppressed_rules() {
    let report: Value = serde_json::from_str(&check_query_groups(
        "causes",
        "json",
        &["--include-suppressed"],
        0,
    ))
    .unwrap();
    let rows = report["advisories"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{report}");
    assert_eq!(rows[0]["line"], rows[1]["line"]);
    assert_eq!(rows[0]["queryCause"], "opaque-sql-tail");
    assert_eq!(rows[1]["queryCause"], "invalid-sql");
    assert_ne!(rows[0]["querySpan"], rows[1]["querySpan"]);
    assert_eq!(
        rows[2]["affectedRules"],
        serde_json::json!([
            "postgres-explain-write-rollback",
            "postgres-lock-reason",
            "postgres-no-duplicate-keyed-lookups"
        ])
    );
    assert_eq!(report["suppressed"][0]["rule"], "postgres-no-offset");
}

#[test]
fn postgres_query_groups_preserve_baseline_per_rule() {
    let report: Value =
        serde_json::from_str(&check_query_groups("baseline", "json", &[], 1)).unwrap();
    assert_eq!(report["advisories"].as_array().unwrap().len(), 1);
    assert_eq!(
        report["advisories"][0]["affectedRules"],
        serde_json::json!([
            "postgres-explain-write-rollback",
            "postgres-json-relation-ids"
        ])
    );
    let baseline = &report["baselineRatchet"];
    assert_eq!(
        baseline["counts"]["advisory:postgres-explain-write-rollback"]["baselined"],
        1
    );
    assert_eq!(baseline["new"].as_array().unwrap().len(), 1);
    assert_eq!(
        baseline["new"][0]["kind"],
        "advisory:postgres-json-relation-ids"
    );
    assert_eq!(baseline["stale"], serde_json::json!([]));
}

#[test]
fn postgres_query_groups_keep_scoped_messages_and_invalid_calls_without_verdicts() {
    for case in ["scope", "invalid"] {
        let check = |args: &[&str]| -> Value {
            serde_json::from_str(&check_query_groups(case, "json", args, 1)).unwrap()
        };
        let report = check(&[]);
        let rules = &report["rules"];
        assert_eq!(*rules, check(&["--include-sql-verdicts"])["rules"]);
        let human = check_query_groups(case, "human", &[], 1);
        if case == "scope" {
            assert_eq!(rules.as_array().unwrap().len(), 1);
            for text in [rules[0]["message"].as_str().unwrap(), &human] {
                assert!(
                    text.contains("Only query: application \"query\" (#2): postgres-no-offset"),
                    "{text}"
                );
                assert!(!text.contains("Other file"), "{text}");
            }
        } else {
            assert_eq!(rules.as_array().unwrap().len(), 2);
            for (index, span) in [[37, 57], [59, 79]].into_iter().enumerate() {
                let row = &rules[index];
                assert_eq!(row["queryCause"], "invalid-sql");
                assert_eq!(row["querySpan"], serde_json::json!(span));
                assert_eq!(
                    row["affectedRules"],
                    serde_json::json!([
                        "postgres-no-duplicate-keyed-lookups",
                        "postgres-sql-statement-policy"
                    ])
                );
                assert!(human.contains(&format!("bytes {}..{}", span[0], span[1])));
            }
        }
    }
}
