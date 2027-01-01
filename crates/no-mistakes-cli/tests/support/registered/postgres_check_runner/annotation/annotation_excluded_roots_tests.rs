use super::annotation_demand_tests::{fixture, observed_check_with};
use super::run_all_with_evidence;
use std::path::{Path, PathBuf};

fn observed_check(
    root: &Path,
) -> (
    serde_json::Value,
    no_mistakes_core::diagnostics::DiagnosticsSnapshot,
) {
    observed_check_with(root, None, run_all_with_evidence)
}

fn observed_check_with_config(
    root: &Path,
    config: Option<PathBuf>,
) -> (
    serde_json::Value,
    no_mistakes_core::diagnostics::DiagnosticsSnapshot,
) {
    observed_check_with(root, config, run_all_with_evidence)
}

#[test]
fn scoped_executor_keeps_literal_context_from_excluded_callers() {
    let root = fixture("helper-tracing-reachability");
    let (report, diagnostics) = observed_check(&root);
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{report}");
    assert!(
        findings.iter().any(|finding| {
            finding["rule"] == "postgres-require-query-annotation"
                && finding["file"] == "src/helper.mts"
                && finding["line"] == 3
        }),
        "{report}"
    );
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 5);
}

#[test]
fn absent_scoped_seeds_skip_module_evaluation_and_target_resolution() {
    let root = fixture("helper-tracing-excluded-roots");
    let (report, diagnostics) =
        observed_check_with_config(&root, Some(root.join("include-none.yml")));
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    assert_eq!(
        diagnostics
            .work
            .get("postgres.annotation.roots")
            .copied()
            .unwrap_or(0),
        0
    );
    assert!(!diagnostics.work.contains_key("postgres.annotation.module"));
    assert!(!diagnostics
        .work
        .contains_key("postgres.annotation.target_resolutions"));
}

#[test]
fn scope_excluded_unimported_test_is_never_an_annotation_seed() {
    let root = fixture("helper-tracing-excluded-roots");
    let (report, diagnostics) = observed_check(&root);
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 1);
    assert_eq!(diagnostics.work["postgres.annotation.module"], 1);
}

#[test]
fn include_misses_and_other_rule_scopes_do_not_widen_annotation_seeds() {
    let root = fixture("helper-tracing-excluded-roots");
    let (expected, _) = observed_check(&root);
    for config in ["include-only.yml", "mixed-rules.yml"] {
        let (report, diagnostics) = observed_check_with_config(&root, Some(root.join(config)));
        assert_eq!(report, expected, "{config}");
        assert_eq!(diagnostics.work["postgres.annotation.roots"], 1, "{config}");
        assert_eq!(
            diagnostics.work["postgres.annotation.module"], 1,
            "{config}"
        );
    }
}

#[test]
fn configured_excluded_dependency_preserves_each_root_context() {
    let root = fixture("helper-tracing-shared-initials");
    let (report, diagnostics) = observed_check(&root);
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 2);
    assert_eq!(
        diagnostics.work["postgres.annotation.shared_init.builds"],
        1
    );
    assert_eq!(
        diagnostics.work["postgres.annotation.shared_init.cache_hits"],
        1
    );
    assert_eq!(diagnostics.work["postgres.annotation.module"], 3);
}

#[test]
fn excluded_scalar_preparation_preserves_many_root_contexts() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-excluded-shared-initials");
    let (report, diagnostics) = observed_check(&root);
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 32);
    assert_eq!(
        diagnostics.work["postgres.annotation.shared_init.builds"],
        1
    );
    assert_eq!(
        diagnostics.work["postgres.annotation.shared_init.cache_hits"],
        31
    );
    assert_eq!(diagnostics.work["postgres.annotation.module"], 33);
}

#[test]
fn saved_multi_root_walks_preserve_named_queries_and_prune_unrelated_roots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-multi-root-shared-walks");
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected.json")).unwrap())
            .unwrap();
    let mut previous = None;
    for effort in ["low", "max"] {
        let (report, diagnostics) =
            observed_check_with_config(&root, Some(root.join(format!("{effort}.yml"))));
        assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
        assert_eq!(report["advisories"], serde_json::json!([]), "{report}");
        let findings = report["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{report}");
        assert_eq!(findings[0]["rule"], "postgres-require-query-annotation");
        assert_eq!(findings[0]["file"], expected["finding"]["file"]);
        assert_eq!(findings[0]["line"], expected["finding"]["line"]);
        if effort == "max" {
            let roots = expected["roots"].as_u64().unwrap();
            let excluded = expected["excludedRoots"].as_u64().unwrap();
            #[cfg(feature = "test-instrumentation")]
            {
                let (off, disabled) =
                    no_mistakes_core::benchmark_support::check_json_observed(&root, false).unwrap();
                assert!(disabled.work.is_empty());
                assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&off).unwrap(),
                    report
                );
            }
            let work = diagnostics.work;
            let skipped = work["postgres.annotation.prefix_unchanged_binding_skips"];
            let walks = work["postgres.annotation.prefix_walks"];
            assert!(skipped > 0, "{work:?}");
            assert!(walks <= skipped, "{work:?}");
            assert_eq!(work["postgres.annotation.roots"], roots);
            assert_eq!(work["postgres.annotation.roots_after_scoping"], roots);
            assert_eq!(work["postgres.annotation.excluded_roots_pruned"], excluded);
            assert_eq!(work["postgres.annotation.excluded_roots_retained"], 0);
        }
        if let Some(previous) = previous.replace(report.clone()) {
            assert_eq!(report, previous);
        }
    }
}
