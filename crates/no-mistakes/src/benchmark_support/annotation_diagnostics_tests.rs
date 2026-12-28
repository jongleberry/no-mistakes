use super::check_json_observed;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-require-query-annotation/fixture")
        .join(name)
}

#[test]
fn shared_project_does_not_double_annotation_profiles() {
    let one = fixture("project-scope-one");
    let two = fixture("project-scope-two");
    let (one_output, one_diagnostics) = check_json_observed(&one, true).unwrap();
    let (two_output, two_diagnostics) = check_json_observed(&two, true).unwrap();
    let one_report: serde_json::Value = serde_json::from_str(&one_output).unwrap();
    let two_report: serde_json::Value = serde_json::from_str(&two_output).unwrap();
    assert!(
        one_report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["rule"] == "postgres-require-query-annotation"),
        "{one_output}"
    );
    assert!(
        two_report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["rule"] == "postgres-require-query-annotation"),
        "{two_output}"
    );
    assert_eq!(
        one_diagnostics.work["postgres.annotation.roots"],
        two_diagnostics.work["postgres.annotation.roots"]
    );
    assert_eq!(
        one_diagnostics.work["postgres.annotation.modules"],
        two_diagnostics.work["postgres.annotation.modules"]
    );
    assert!(one_diagnostics.work["postgres.annotation.roots"] > 0);
    assert!(one_diagnostics.work["postgres.annotation.modules"] > 0);
}

#[test]
fn saved_reference_binding_index_retains_findings_and_reduces_comparisons() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-shared-record-dag/reference-binding-index");
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected-report.json")).unwrap())
            .unwrap();
    let (off, disabled) = check_json_observed(&root, false).unwrap();
    let (on, enabled) = check_json_observed(&root, true).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&off).unwrap(),
        expected
    );
    assert_eq!(off, on);
    assert!(disabled.work.is_empty());
    assert_eq!(
        enabled.work["postgres.annotation.prefix_unchanged_binding_skips"],
        5
    );
    assert_eq!(enabled.work["postgres.annotation.prefix_walks"], 0);
    assert_eq!(enabled.work["postgres.annotation.prefix_nodes"], 0);
    assert_eq!(
        enabled.work["postgres.annotation.prefix_walks_completed"],
        enabled.work["postgres.annotation.prefix_walks"]
    );
    assert_eq!(expected["rules"].as_array().unwrap().len(), 2);
    assert_eq!(expected["rules"][0]["line"], 42);
    assert_eq!(expected["rules"][1]["line"], 43);
}

#[test]
fn saved_shared_record_fixture_retains_report_and_omits_immutable_walks() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-shared-record-dag/shared-object-dag-12");
    let (off, disabled) = check_json_observed(&root, false).unwrap();
    let (on, enabled) = check_json_observed(&root, true).unwrap();
    assert_eq!(off, on);
    let report: serde_json::Value = serde_json::from_str(&on).unwrap();
    for key in ["rules", "advisories", "warnings"] {
        assert_eq!(report[key], serde_json::json!([]), "{report}");
    }
    assert!(disabled.work.is_empty());
    assert_eq!(enabled.work["postgres.annotation.root"], 1);
    assert_eq!(enabled.work["postgres.annotation.roots_completed"], 1);
    assert_eq!(
        enabled.work["postgres.annotation.module_initializations_completed"],
        1
    );
    assert!(enabled.work["postgres.annotation.prefix_unchanged_binding_skips"] > 1);
    assert_eq!(enabled.work["postgres.annotation.prefix_nodes"], 0);
    assert_eq!(enabled.work["postgres.annotation.prefix_containers"], 0);
    assert_eq!(enabled.work["postgres.annotation.prefix_walks"], 0);
    assert_eq!(
        enabled.work["postgres.annotation.prefix_walks"],
        enabled.work["postgres.annotation.prefix_walks_completed"],
    );
}

#[test]
fn reference_free_entry_scopes_skip_prefix_walks_without_changing_the_saved_report() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-shared-record-dag/reference-free-scopes");
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected-report.json")).unwrap())
            .unwrap();
    let (off, disabled) = check_json_observed(&root, false).unwrap();
    let (on, enabled) = check_json_observed(&root, true).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&off).unwrap(),
        expected
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&on).unwrap(),
        expected
    );
    assert!(disabled.work.is_empty());
    assert_eq!(
        enabled
            .work
            .get("postgres.annotation.prefix_walks")
            .copied()
            .unwrap_or_default(),
        0,
    );
    assert_eq!(enabled.work["postgres.annotation.root"], 1);
    assert!(!enabled
        .work
        .contains_key("postgres.annotation.prefix_compare_arm"));
    assert!(!enabled
        .work
        .contains_key("postgres.annotation.prefix_observer_batches"));
}

#[test]
#[cfg(feature = "test-instrumentation")]
fn readonly_alternatives_fixture_preserves_the_complete_public_report() {
    for fixture in [
        "annotation-scalar-alternatives",
        "annotation-readonly-garbage",
    ] {
        check_public_fixture(fixture);
    }
}

#[cfg(feature = "test-instrumentation")]
fn check_public_fixture(fixture: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance")
        .join(fixture);
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected-report.json")).unwrap())
            .unwrap();
    let (off, disabled) = crate::benchmark_support::check_json_observed(&root, false).unwrap();
    let (on, enabled) = crate::benchmark_support::check_json_observed(&root, true).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&off).unwrap(),
        expected
    );
    assert_eq!(off, on);
    assert!(disabled.work.is_empty());
    assert!(enabled.work["postgres.annotation.readonly_alternatives"] >= 2);
}

#[test]
fn shared_helper_arguments_retain_annotation_findings() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-shared-record-dag");
    for case in [
        "whole", "member", "array", "forward", "import", "local", "append", "execute",
    ] {
        let root = fixtures.join(format!("helper-{case}"));
        let output = super::check_json(&root).unwrap();
        let report: serde_json::Value = serde_json::from_str(&output).unwrap();
        let rules = report["rules"].as_array().unwrap();
        assert_eq!(report["warnings"], serde_json::json!([]), "{case}");
        if matches!(case, "append" | "execute") {
            assert!(rules.is_empty(), "{case}: {output}");
        } else {
            assert_eq!(rules.len(), 1, "{case}: {output}");
            assert_eq!(rules[0]["rule"], "postgres-require-query-annotation");
            assert_eq!(rules[0]["file"], "root.mts");
            assert_eq!(rules[0]["line"], 37);
        }
    }
}

#[test]
fn shared_pair_reports_match_the_released_annotation_check() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-shared-record-dag");
    for case in [
        "unused", "read", "nested", "assigned", "wrapped", "call", "array",
    ] {
        let output = super::check_json(&fixtures.join(format!("pair-{case}"))).unwrap();
        let report: serde_json::Value = serde_json::from_str(&output).unwrap();
        for key in ["rules", "advisories", "warnings"] {
            assert_eq!(report[key], serde_json::json!([]), "{case}: {output}");
        }
    }
}
