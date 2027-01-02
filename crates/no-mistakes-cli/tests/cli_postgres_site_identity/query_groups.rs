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

#[test]
fn postgres_query_groups_isolate_failing_and_advising_applications_on_one_call() {
    let report = |args: &[&str], code: i32| -> Value {
        serde_json::from_str(&check_query_groups(
            "mixed-channel-same-call",
            "json",
            args,
            code,
        ))
        .unwrap()
    };
    let plain = report(&[], 1);
    let detailed = report(&["--include-sql-verdicts"], 1);
    assert_eq!(plain["rules"], detailed["rules"]);
    assert_eq!(plain["advisories"], detailed["advisories"]);
    let rules = plain["rules"].as_array().unwrap();
    let advisories = plain["advisories"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{plain}");
    assert_eq!(advisories.len(), 1, "{plain}");
    let blocking_msg = rules[0]["message"].as_str().unwrap();
    assert!(
        blocking_msg.contains("application \"strict\" (#1): postgres-lock-written-rows-only"),
        "{blocking_msg}"
    );
    assert!(!blocking_msg.contains("advisory"), "{blocking_msg}");
    let advisory_msg = advisories[0]["message"].as_str().unwrap();
    assert!(
        advisory_msg.contains("application \"advisory\" (#2): postgres-lock-written-rows-only"),
        "{advisory_msg}"
    );
    assert!(!advisory_msg.contains("strict"), "{advisory_msg}");
    assert!(!advisory_msg.contains("Strict only"), "{advisory_msg}");

    let demoted = report(&["--config", "advisory-severity.yml"], 0);
    assert!(demoted["rules"].as_array().unwrap().is_empty(), "{demoted}");
    let demoted_advisories = demoted["advisories"].as_array().unwrap();
    assert_eq!(demoted_advisories.len(), 1, "{demoted}");
    assert_eq!(
        demoted_advisories[0]["affectedRules"],
        serde_json::json!(["postgres-lock-written-rows-only", "postgres-no-offset"])
    );
}

#[test]
fn postgres_query_groups_isolate_failing_and_advising_applications_on_one_line() {
    let report = |args: &[&str]| -> Value {
        serde_json::from_str(&check_query_groups(
            "mixed-channel-same-line",
            "json",
            args,
            1,
        ))
        .unwrap()
    };
    let plain = report(&[]);
    let detailed = report(&["--include-sql-verdicts"]);
    assert_eq!(plain["rules"], detailed["rules"]);
    assert_eq!(plain["advisories"], detailed["advisories"]);
    let rules = plain["rules"].as_array().unwrap();
    let advisories = plain["advisories"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{plain}");
    assert_eq!(advisories.len(), 1, "{plain}");
    let b_span = rules[0]["querySpan"].as_array().unwrap();
    let a_span = advisories[0]["querySpan"].as_array().unwrap();
    assert!(b_span[0].as_u64() < b_span[1].as_u64(), "{rules:?}");
    assert!(a_span[0].as_u64() < a_span[1].as_u64(), "{advisories:?}");
    assert_ne!(b_span, a_span, "{plain}");
    let blocking_msg = rules[0]["message"].as_str().unwrap();
    let advisory_msg = advisories[0]["message"].as_str().unwrap();
    assert!(blocking_msg.contains("\"strict\""), "{blocking_msg}");
    assert!(!blocking_msg.contains("\"advisory\""), "{blocking_msg}");
    assert!(advisory_msg.contains("\"advisory\""), "{advisory_msg}");
    assert!(!advisory_msg.contains("\"strict\""), "{advisory_msg}");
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
    let report: Value = serde_json::from_str(&check_query_groups(
        "advisories",
        "json",
        &["--config", "explicit-columns-gap.yml"],
        1,
    ))
    .unwrap();
    assert_eq!(
        report["rules"][0]["affectedRules"],
        serde_json::json!(["postgres-explicit-columns"])
    );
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
