use super::run_all_with_evidence;
use anyhow::Result;
use no_mistakes_core::check_runner::CheckResults;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type EvidenceRunner =
    fn(PathBuf, Option<PathBuf>, Option<PathBuf>, bool, bool) -> Result<CheckResults>;

pub(super) fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-require-query-annotation/fixture")
        .join(name)
        .canonicalize()
        .unwrap()
}

pub(super) fn observed_check_with(
    root: &Path,
    config: Option<PathBuf>,
    run: EvidenceRunner,
) -> (
    serde_json::Value,
    no_mistakes_core::diagnostics::DiagnosticsSnapshot,
) {
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let report = no_mistakes_core::ast::with_request_parse_cache(|| {
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        let results = run(root.to_path_buf(), config, None, false, false)
            .unwrap_or_else(|error| panic!("check {root:?}: {error:#}"));
        no_mistakes_core::check_runner::json_value(&results)
    });
    (report, observer.snapshot())
}

fn observed_check(
    root: &Path,
) -> (
    serde_json::Value,
    no_mistakes_core::diagnostics::DiagnosticsSnapshot,
) {
    observed_check_with(root, None, run_all_with_evidence)
}

fn annotation_finding(report: &serde_json::Value) -> &serde_json::Value {
    let findings = report["rules"].as_array().expect("rules");
    assert_eq!(findings.len(), 1, "{report}");
    let finding = &findings[0];
    assert_eq!(finding["rule"], "postgres-require-query-annotation");
    assert!(
        finding["message"]
            .as_str()
            .is_some_and(|message| message
                .ends_with("query execution must start with a /* name */ annotation")),
        "{finding}"
    );
    finding
}

#[test]
fn omitted_import_specifier_does_not_seed_every_non_type_import() {
    let root = fixture("helper-tracing-executor-names-without-module");
    let (report, diagnostics) = observed_check(&root);
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let finding = annotation_finding(&report);
    assert_eq!(finding["file"], "src/executor.mts");
    assert_eq!(finding["line"], 2);
    // Four parsed modules. Only the executor and the caller that reaches it
    // are roots; the unrelated value import is not a configured-module seed.
    assert_eq!(diagnostics.work["postgres.annotation.modules"], 4);
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 2);
}

#[test]
fn pnpm_workspace_package_imports_resolve_and_prune_dead_ends() {
    let root = fixture("helper-tracing-pnpm-workspace");
    let (report, diagnostics) = observed_check(&root);
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let finding = annotation_finding(&report);
    assert_eq!(finding["file"], "packages/executor/src/index.mts");
    assert_eq!(finding["line"], 2);
    // Five modules: executor, its caller, the constants package, the dead-end
    // importer, and the unresolved importer. The dead-end package import
    // resolves inside the catalog and is pruned. The missing package has no
    // evaluator target and is also pruned. A traced literal, rather than an
    // unanalyzable parameter, is what keeps the caller.
    assert_eq!(diagnostics.work["postgres.annotation.modules"], 5);
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 2);
}

#[test]
fn parse_failed_inventory_target_does_not_keep_its_importer() {
    let root = fixture("helper-tracing-parse-failed-target");
    let (report, diagnostics) = observed_check(&root);
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let finding = annotation_finding(&report);
    assert_eq!(finding["file"], "src/executor.mts");
    assert_eq!(finding["line"], 2);
    // The broken file is in the inventory but absent from the annotation
    // catalog. Its importer resolves and is not kept: a parse failure has no
    // query facts, so retaining that edge cannot yield SQL.
    assert_eq!(diagnostics.work["postgres.annotation.modules"], 2);
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 1);
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn source_join_skips_only_the_after_walk_when_the_before_slots_are_unannotated() {
    let (report, diagnostics) = observed_check(&fixture("empty-before-prefix-source"));
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
    let findings = report["rules"].as_array().expect("rule findings");
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding["line"].as_u64().expect("finding line"))
            .collect::<Vec<_>>(),
        [12, 13, 17],
        "dense and sparse callback findings plus the explicit unsafe query: {report}"
    );
    assert!(
        findings.iter().all(|finding| {
            finding["file"] == "src/query.mts"
                && finding["message"].as_str().is_some_and(|message| {
                    message.ends_with("query execution must start with a /* name */ annotation")
                })
        }),
        "all expected calls retain the annotation violation: {report}"
    );

    let work = diagnostics.work;
    assert!(
        work["postgres.annotation.prefix_after_empty_skips"] > 0,
        "{work:?}"
    );
    assert!(work["postgres.annotation.prefix_walks"] > 0, "{work:?}");
    assert_eq!(
        work["postgres.annotation.prefix_walks_completed"],
        work["postgres.annotation.prefix_walks"],
        "skipped after walks still count as completed comparisons: {work:?}"
    );
    assert!(
        work["postgres.annotation.prefix_after_empty_skips"]
            <= work["postgres.annotation.prefix_walks"],
        "at most one after walk can be skipped per comparison: {work:?}"
    );
}
