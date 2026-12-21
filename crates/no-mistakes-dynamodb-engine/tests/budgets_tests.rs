use no_mistakes_dynamodb_engine::budgets::evaluate_metrics_report;
use no_mistakes_dynamodb_engine::budgets::model::{
    DynamoCapacityTotal, DynamoFaultKind, DynamoMetricSource, DynamodbAccessBudgetsOptions,
};
use no_mistakes_dynamodb_engine::budgets::sanitize::parse_sanitized_metrics;
use std::path::PathBuf;

fn fixture_file(sub: &str, file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture")
        .join(sub)
        .join(file)
}

#[test]
fn history_scan_amplification_and_sort_key_range_behave_as_expected() {
    let path = fixture_file("cost-amplification", "metrics/cost.json");
    let raw = std::fs::read_to_string(&path).unwrap();
    let input = parse_sanitized_metrics(&path, &raw).unwrap();
    let opts: DynamodbAccessBudgetsOptions = serde_yaml::from_str(
        "defaultBudget:\n  maxRequests: 5\n  maxPages: 5\n  maxEvaluatedItems: 500\n  maxScanToVisibleRatio: 5.0\n  maxReadCapacityUnits: 100.0\n",
    )
    .unwrap();

    let report = evaluate_metrics_report(&[("metrics/cost.json".into(), input)], &opts).unwrap();
    assert_eq!(report.scenarios.len(), 4);

    let sort_key = report
        .scenarios
        .iter()
        .find(|s| s.scenario == "history-sortkey-range")
        .unwrap();
    assert_eq!(sort_key.source, DynamoMetricSource::Measured);
    assert_eq!(sort_key.cardinality, Some(10000));
    assert!(!report
        .violations
        .iter()
        .any(|v| v.scenario == "history-sortkey-range"));

    for bad in [
        "history-scan-10k",
        "history-scan-100k",
        "app-level-filter-same-count",
    ] {
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.scenario == bad && v.target == "budget-amplification"),
            "missing amplification violation for {bad}: {report:#?}"
        );
    }

    let app_filter = report
        .scenarios
        .iter()
        .find(|s| s.scenario == "app-level-filter-same-count")
        .unwrap();
    assert_eq!(
        app_filter.totals.returned_items,
        app_filter.totals.evaluated_items
    );
    assert_eq!(
        Option::<u64>::from(app_filter.totals.visible_rows),
        Some(12)
    );
}

#[test]
fn empty_and_omitted_capacity_stay_unknown_and_source_is_preserved() {
    let path = fixture_file("capacity-and-source", "metrics/unknown-capacity.json");
    let raw = std::fs::read_to_string(&path).unwrap();
    let input = parse_sanitized_metrics(&path, &raw).unwrap();
    let opts: DynamodbAccessBudgetsOptions =
        serde_yaml::from_str("defaultBudget:\n  requireCapacityKnown: true\n").unwrap();

    let report =
        evaluate_metrics_report(&[("metrics/unknown-capacity.json".into(), input)], &opts).unwrap();
    let empty = report
        .scenarios
        .iter()
        .find(|s| s.scenario == "empty-events")
        .unwrap();
    assert_eq!(empty.source, DynamoMetricSource::Simulated);
    assert_eq!(empty.read_capacity_units, DynamoCapacityTotal::Unknown);
    assert_eq!(empty.write_capacity_units, DynamoCapacityTotal::Unknown);

    let omitted = report
        .scenarios
        .iter()
        .find(|s| s.scenario == "omitted-capacity")
        .unwrap();
    assert_eq!(omitted.source, DynamoMetricSource::Measured);
    assert_eq!(omitted.read_capacity_units, DynamoCapacityTotal::Unknown);
    assert!(report
        .violations
        .iter()
        .any(|v| v.scenario == "omitted-capacity" && v.target == "unknown-capacity"));
}

#[test]
fn sanitization_rejects_raw_items_and_tenant_keys() {
    let path = fixture_file("sanitization-reject", "metrics/raw.json");
    let raw = std::fs::read_to_string(&path).unwrap();
    let err = parse_sanitized_metrics(&path, &raw).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("unsanitized field"), "{msg}");
}

#[test]
fn injected_fault_and_contention_scenarios_verify_invariants() {
    let pass_path = fixture_file("faults-pass", "metrics/faults.json");
    let pass_raw = std::fs::read_to_string(&pass_path).unwrap();
    let pass_input = parse_sanitized_metrics(&pass_path, &pass_raw).unwrap();
    let opts: DynamodbAccessBudgetsOptions = serde_yaml::from_str(
        "defaultBudget:\n  maxRetries: 10\n  requiredFaults:\n    - transaction_conflict\n    - throttling\n    - partial_batch\n    - stale_index_read\n    - duplicate_delivery\n",
    )
    .unwrap();
    let pass_report =
        evaluate_metrics_report(&[("faults.json".into(), pass_input)], &opts).unwrap();
    assert!(pass_report.violations.is_empty(), "{pass_report:#?}");
    assert_eq!(
        pass_report.scenarios[0].observed_faults,
        vec![
            DynamoFaultKind::TransactionConflict,
            DynamoFaultKind::Throttling,
            DynamoFaultKind::PartialBatch,
            DynamoFaultKind::StaleIndexRead,
            DynamoFaultKind::DuplicateDelivery,
        ]
    );

    let fail_path = fixture_file("faults-fail", "metrics/faults.json");
    let fail_raw = std::fs::read_to_string(&fail_path).unwrap();
    let fail_input = parse_sanitized_metrics(&fail_path, &fail_raw).unwrap();
    let fail_report =
        evaluate_metrics_report(&[("faults.json".into(), fail_input)], &opts).unwrap();
    for target in [
        "lost-updates",
        "unbounded-fault-retry",
        "duplicate-effects",
        "missing-fault-scenario",
    ] {
        assert!(
            fail_report.violations.iter().any(|v| v.target == target),
            "missing violation `{target}` in {fail_report:#?}"
        );
    }
}

#[test]
fn yaml_metrics_and_invalid_budget_thresholds_are_handled() {
    let yaml_path = PathBuf::from("synthetic.yml");
    let parsed = parse_sanitized_metrics(
        &yaml_path,
        "scenarios:\n  - scenario: zero-visible\n    source: simulated\n    events:\n      - operation: scan\n        requests: 1\n        scannedCount: 50\n        visibleRows: 0\n        writeCapacityUnits: 2.0\n",
    )
    .unwrap();
    let opts: DynamodbAccessBudgetsOptions = serde_yaml::from_str(
        "defaultBudget:\n  maxScanToVisibleRatio: 2.0\n  maxWriteCapacityUnits: 1.0\n",
    )
    .unwrap();
    let rep = evaluate_metrics_report(&[("synthetic.yml".into(), parsed)], &opts).unwrap();
    assert!(rep
        .violations
        .iter()
        .any(|v| v.target == "budget-amplification"));
    assert!(rep
        .violations
        .iter()
        .any(|v| v.target == "budget-write-capacity"));

    let bad_ratio: DynamodbAccessBudgetsOptions =
        serde_yaml::from_str("defaultBudget:\n  maxScanToVisibleRatio: 0.0\n").unwrap();
    assert!(bad_ratio.validate().is_err());
    let bad_rcu: DynamodbAccessBudgetsOptions =
        serde_yaml::from_str("defaultBudget:\n  maxReadCapacityUnits: -1.0\n").unwrap();
    assert!(bad_rcu.validate().is_err());
    let invalid_write_budget: DynamodbAccessBudgetsOptions =
        serde_yaml::from_str("defaultBudget:\n  maxWriteCapacityUnits: -1.0\n").unwrap();
    assert!(invalid_write_budget.validate().is_err());
}

#[test]
fn partial_capacity_empty_faults_and_omitted_visible_rows_are_handled() {
    let partial_input = parse_sanitized_metrics(
        &PathBuf::from("partial.json"),
        r#"{"scenarios":[
            {"scenario":"partial-rcu","source":"measured","events":[
                {"operation":"query","requests":1,"scannedCount":10,"count":5,"visibleRows":5,"readCapacityUnits":12.0},
                {"operation":"putItem","requests":1,"scannedCount":0,"count":0,"visibleRows":0}
            ]},
            {"scenario":"missing-visible","source":"measured","events":[
                {"operation":"query","requests":1,"scannedCount":12,"count":12}
            ]},
            {"scenario":"bounded-omitted-visible","source":"measured","events":[
                {"operation":"query","requests":1,"scannedCount":10,"count":5,"visibleRows":5},
                {"operation":"query","requests":1,"scannedCount":5,"count":2}
            ]}
        ]}"#,
    )
    .unwrap();
    let opts: DynamodbAccessBudgetsOptions = serde_yaml::from_str(
        "defaultBudget:\n  maxReadCapacityUnits: 10.0\n  maxScanToVisibleRatio: 5.0\n",
    )
    .unwrap();
    let report = evaluate_metrics_report(&[("partial.json".into(), partial_input)], &opts).unwrap();
    let partial = report
        .scenarios
        .iter()
        .find(|s| s.scenario == "partial-rcu")
        .unwrap();
    assert_eq!(partial.read_capacity_units, DynamoCapacityTotal::Unknown);
    assert!(report
        .violations
        .iter()
        .any(|v| v.scenario == "partial-rcu" && v.target == "budget-read-capacity"));
    assert!(report
        .violations
        .iter()
        .any(|v| v.scenario == "missing-visible" && v.target == "unknown-visible-rows"));
    assert!(!report
        .violations
        .iter()
        .any(|v| v.scenario == "missing-visible" && v.target == "budget-amplification"));
    assert!(!report
        .violations
        .iter()
        .any(|v| v.scenario == "bounded-omitted-visible"));

    let empty =
        parse_sanitized_metrics(&PathBuf::from("empty.json"), r#"{"scenarios":[]}"#).unwrap();
    let fault_opts: DynamodbAccessBudgetsOptions =
        serde_yaml::from_str("defaultBudget:\n  requiredFaults: [throttling]\n").unwrap();
    let empty_fail =
        evaluate_metrics_report(&[("empty.json".into(), empty.clone())], &fault_opts).unwrap();
    assert!(empty_fail
        .violations
        .iter()
        .any(|v| v.target == "missing-fault-scenario"));

    let noop_opts: DynamodbAccessBudgetsOptions =
        serde_yaml::from_str("defaultBudget:\n  maxRequests: 5\n").unwrap();
    let empty_cost = evaluate_metrics_report(&[("empty.json".into(), empty)], &noop_opts).unwrap();
    assert_eq!(empty_cost.violations[0].target, "missing-cost-scenario");

    let no_inputs = evaluate_metrics_report(&[], &fault_opts);
    assert!(no_inputs.is_err());
}

#[test]
fn unrelated_metrics_do_not_satisfy_named_fault_requirements() {
    let path = fixture_file("absent-scenario", ".no-mistakes.yml");
    let config: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let options = serde_yaml::from_value(config["rules"][0]["options"].clone()).unwrap();
    let report = evaluate_metrics_report(&[], &options).unwrap();
    assert_eq!(report.violations.len(), 1);
    assert_eq!(report.violations[0].scenario, "retry");
    assert_eq!(report.violations[0].target, "missing-fault-scenario");
}

#[test]
fn duplicate_named_budgets_are_rejected_for_present_absent_and_empty_metrics() {
    let config: serde_yaml::Value = serde_yaml::from_str(
        &std::fs::read_to_string(fixture_file("duplicate", ".no-mistakes.yml")).unwrap(),
    )
    .unwrap();
    let mut options: DynamodbAccessBudgetsOptions =
        serde_yaml::from_value(config["rules"][0]["options"].clone()).unwrap();
    for (dir, file) in [
        ("duplicate", "read.json"),
        ("duplicate", "retry.json"),
        ("empty-report", "first.json"),
    ] {
        let path = fixture_file(dir, file);
        let metrics =
            parse_sanitized_metrics(&path, &std::fs::read_to_string(&path).unwrap()).unwrap();
        let inputs = [(file.to_owned(), metrics)];
        for _ in 0..2 {
            let error = evaluate_metrics_report(&inputs, &options).unwrap_err();
            assert!(error
                .to_string()
                .contains("Duplicate DynamoDB budget for scenario `retry`"));
            options.budgets.reverse();
        }
    }
}

#[test]
fn empty_rule_inputs_keep_aggregate_provenance_only_when_complete() {
    use no_mistakes_dynamodb_engine::budgets::evaluate_loaded_metrics;

    let path = fixture_file("empty-report", "first.json");
    let input = parse_sanitized_metrics(&path, &std::fs::read_to_string(&path).unwrap()).unwrap();
    let inputs = [("first.json".to_owned(), input)];
    let options = serde_yaml::from_str(
        &std::fs::read_to_string(fixture_file("empty-report", "budget.yml")).unwrap(),
    )
    .unwrap();
    let complete = evaluate_loaded_metrics(&inputs, &options, 1).unwrap();
    assert_eq!(complete.violations[0].file, "<discovery>");
    let partial = evaluate_loaded_metrics(&inputs, &options, 2).unwrap();
    assert!(partial.violations.is_empty());
}

fn saved_metrics(name: &str) -> no_mistakes_dynamodb_engine::budgets::model::DynamoMetricsInput {
    let path = fixture_file("followups", name);
    parse_sanitized_metrics(&path, &std::fs::read_to_string(&path).unwrap()).unwrap()
}

#[test]
fn missing_measurements_are_not_evidence_of_safe_cost_or_recovery() {
    let options: DynamodbAccessBudgetsOptions = serde_yaml::from_str(
        &std::fs::read_to_string(fixture_file("followups", "limits.yml")).unwrap(),
    )
    .unwrap();
    let report = evaluate_metrics_report(
        &[("incomplete.json".into(), saved_metrics("incomplete.json"))],
        &options,
    )
    .unwrap();
    let summary = serde_json::to_value(&report.scenarios).unwrap();
    for key in [
        "evaluatedItems",
        "scanToVisibleRatio",
        "returnedItems",
        "requests",
        "pages",
        "retries",
    ] {
        assert_eq!(summary[0].get(key), Some(&serde_json::Value::Null), "{key}");
    }
    for key in ["unboundedRetryFaults", "lostUpdates", "duplicateEffects"] {
        assert_eq!(summary[1].get(key), Some(&serde_json::Value::Null), "{key}");
    }
    for target in [
        "unknown-evaluated-items",
        "unknown-requests",
        "unknown-pages",
        "unknown-retries",
        "unknown-retry-bound",
        "unknown-lost-updates",
        "unknown-duplicate-effects",
    ] {
        assert!(
            report.violations.iter().any(|v| v.target == target),
            "{target}"
        );
    }
    assert_eq!(report.violations.len(), 7);
}

#[test]
fn partial_counts_preserve_proven_breaches_and_allow_explicit_fault_exceptions() {
    let metrics = [("partial.json".into(), saved_metrics("partial.json"))];
    let mut options: DynamodbAccessBudgetsOptions = serde_yaml::from_str(
        &std::fs::read_to_string(fixture_file("followups", "partial.yml")).unwrap(),
    )
    .unwrap();
    let report = evaluate_metrics_report(&metrics, &options).unwrap();
    for target in [
        "budget-requests",
        "budget-evaluated-items",
        "budget-amplification",
        "lost-updates",
        "duplicate-effects",
        "unbounded-fault-retry",
        "unknown-retry-bound",
    ] {
        assert!(
            report.violations.iter().any(|v| v.target == target),
            "{target}"
        );
    }
    let budget = options.default_budget.as_mut().unwrap();
    budget.allow_duplicate_effects = true;
    budget.allow_unbounded_fault_retries = true;
    budget.allow_lost_updates = true;
    let report = evaluate_metrics_report(&metrics, &options).unwrap();
    assert!(!report.violations.iter().any(|v| v.target.contains("fault")
        || v.target.contains("lost")
        || v.target.contains("duplicate")
        || v.target == "unknown-retry-bound"));
}

#[test]
fn access_patterns_are_sorted_and_counted_separately() {
    let report = evaluate_metrics_report(
        &[("patterns.json".into(), saved_metrics("patterns.json"))],
        &Default::default(),
    )
    .unwrap();
    let summary = serde_json::to_value(&report.scenarios[0]).unwrap();
    assert_eq!(summary["requests"], 4);
    let groups = summary["accessPatterns"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0]["operation"], "getItem");
    assert_eq!(groups[0]["table"], "users");
    assert_eq!(groups[0]["evaluatedItems"], 0);
    assert_eq!(groups[1]["index"], "byDate");
    assert_eq!(groups[1]["requests"], 3);
    assert_eq!(groups[1]["evaluatedItems"], 7);
}

#[test]
fn a_nonempty_file_cannot_hide_an_empty_inline_cost_payload() {
    let config: serde_yaml::Value = serde_yaml::from_str(
        &std::fs::read_to_string(fixture_file("followups", "empty.yml")).unwrap(),
    )
    .unwrap();
    let options: DynamodbAccessBudgetsOptions =
        serde_yaml::from_value(config["rules"][0]["options"].clone()).unwrap();
    let report = evaluate_metrics_report(
        &[("patterns.json".into(), saved_metrics("patterns.json"))],
        &options,
    )
    .unwrap();
    assert_eq!(report.violations.len(), 1);
    assert_eq!(report.violations[0].file, "<inline-options>");
    assert_eq!(report.violations[0].target, "missing-cost-scenario");
}
