use super::annotation_demand_tests::{fixture, observed_check_with};
use super::run_all_with_evidence;
use std::path::Path;

fn observed_check(
    root: &Path,
) -> (
    serde_json::Value,
    no_mistakes_core::diagnostics::DiagnosticsSnapshot,
) {
    observed_check_with(root, None, run_all_with_evidence)
}

#[test]
fn enabled_shared_init_with_statically_pure_dynamically_impure_module_matches_main() {
    let (report, diagnostics) =
        observed_check(&fixture("helper-tracing-shared-init-dynamic-impure"));
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    let work = diagnostics.work;
    assert_eq!(work["postgres.annotation.roots_after_scoping"], 2);
    assert_eq!(work["postgres.annotation.shared_init.disabled"], 0);
    assert_eq!(work["postgres.annotation.shared_init.builds"], 0);
    assert_eq!(work["postgres.annotation.shared_init.cache_hits"], 0);
    assert_eq!(work["postgres.annotation.shared_init.cache_misses"], 1);
    assert_eq!(
        work["postgres.annotation.module_initializations"], 4,
        "statically pure but dynamically impure candidate must initialize once per root (matching main), never +1: {work:?}"
    );
}

#[test]
fn shared_init_disabled_reasons_report_disabled_counter() {
    let (_, no_shared) = observed_check(&fixture("helper-tracing-shared-init-no-shared-imports"));
    assert_eq!(
        no_shared.work["postgres.annotation.shared_init.disabled"],
        1
    );
    let (_, failed_sources) =
        observed_check(&fixture("helper-tracing-shared-init-failed-sql-sources"));
    assert_eq!(
        failed_sources.work["postgres.annotation.shared_init.disabled"],
        1
    );
}

#[test]
fn unrelated_large_excluded_test_modules_are_pruned_before_evaluation() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-excluded-callers-unrelated");
    let (_, diagnostics) = observed_check(&root);
    let work = diagnostics.work;
    assert_eq!(work["postgres.annotation.roots_before_scoping"], 65);
    assert_eq!(work["postgres.annotation.roots_after_scoping"], 1);
    assert_eq!(work["postgres.annotation.excluded_roots_retained"], 0);
    assert_eq!(work["postgres.annotation.excluded_roots_pruned"], 64);
}

#[test]
fn lazy_transitive_shared_init_never_panics_and_matches_main() {
    let (report, diagnostics) =
        observed_check(&fixture("helper-tracing-shared-init-lazy-transitive"));
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    let work = diagnostics.work;
    assert_eq!(work["postgres.annotation.roots_after_scoping"], 3);
    assert_eq!(work["postgres.annotation.shared_init.disabled"], 0);
    assert_eq!(work["postgres.annotation.shared_init.builds"], 3);
    assert!(
        work["postgres.annotation.shared_init.cache_hits"] >= 3,
        "{work:?}"
    );
}

#[test]
fn local_promotion_preserves_untrusted_array_intrinsics_from_regexp_init() {
    let (report, diagnostics) = observed_check(&fixture("helper-tracing-entrypoint-reuse-regexp"));
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let mut lines: Vec<u64> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, vec![5, 9, 13, 17], "{report}");
    assert_eq!(
        diagnostics.work["postgres.annotation.module_initializations"],
        5
    );
}

#[test]
fn barrel_reexport_over_impure_leaf_preserves_effects_across_roots() {
    let (report, diagnostics) =
        observed_check(&fixture("helper-tracing-shared-init-reexport-impure"));
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let mut actual: Vec<(&str, u64)> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    actual.sort_unstable();
    assert_eq!(actual, vec![("src/roots/root-a.mts", 8)], "{report}");
    let work = diagnostics.work;
    assert_eq!(work["postgres.annotation.shared_init.disabled"], 0);
    assert_eq!(work["postgres.annotation.shared_init.builds"], 0);
    assert_eq!(work["postgres.annotation.shared_init.cache_hits"], 0);
    assert_eq!(work["postgres.annotation.module_initializations"], 8);
}

#[test]
fn lazy_import_is_not_preinstalled_when_root_never_calls_lazy_export() {
    let (report, diagnostics) =
        observed_check(&fixture("helper-tracing-shared-init-lazy-scalar-mutation"));
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    let work = diagnostics.work;
    assert_eq!(work["postgres.annotation.shared_init.disabled"], 0);
    assert_eq!(work["postgres.annotation.shared_init.builds"], 3);
    assert_eq!(
        work["postgres.annotation.shared_init.cache_hits"], 1,
        "root-b only touches middle.version and must not preinstall lazy or state: {work:?}"
    );
}

#[test]
fn mutable_module_export_matches_unshared_and_keeps_roots_isolated() {
    let (report, diagnostics) =
        observed_check(&fixture("helper-tracing-shared-init-mutable-export"));
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let mut actual: Vec<(&str, &str, u64)> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    actual.sort_unstable();
    assert_eq!(
        actual,
        vec![
            (
                "postgres-require-query-annotation",
                "src/roots/root-a.mts",
                6
            ),
            (
                "postgres-require-query-annotation",
                "src/roots/root-a.mts",
                7
            ),
            (
                "postgres-require-query-annotation",
                "src/roots/root-b.mts",
                6
            ),
        ],
        "{report}"
    );
    let work = diagnostics.work;
    assert_eq!(work["postgres.annotation.shared_init.disabled"], 0);
    assert_eq!(work["postgres.annotation.shared_init.builds"], 1);
    assert_eq!(work["postgres.annotation.shared_init.cache_hits"], 1);
    assert_eq!(work["postgres.annotation.module_initializations"], 3);
}
