use crate::configured_plan::CargoPlanView;
use crate::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::plan::threshold::INSTRUCTION;
pub use no_mistakes_core::tests::plan::threshold::{FullSuiteThreshold, PlanOutput};
use no_mistakes_core::tests::TestPlan;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Include runnable Cargo fallbacks missing from the sorted projection.
pub fn total(
    output: &PlanOutput,
    prepared: &PreparedTestPlanRequest,
    plan: &TestPlan,
    cargo: Option<&CargoPlanView>,
) -> usize {
    let total = output.suite_count();
    let Some(view) = cargo.filter(|_| output.limit() != usize::MAX) else {
        return total;
    };
    let files = &view.unfiltered_discovered.tests;
    total
        + plan
            .selected_tests
            .iter()
            .filter(|test| {
                let path =
                    no_mistakes_core::config::resolve(&prepared.root, Path::new(&test.test_file));
                files.binary_search(&path).is_err()
            })
            .count()
}

pub fn compact(output: &PlanOutput, plan: &mut TestPlan, total: usize) {
    let selected = plan.selected_tests.len();
    if !output.exceeded(selected, total) {
        return;
    }
    let threshold = match output.threshold {
        Some(FullSuiteThreshold::Percent(p)) => format!("{p}%"),
        Some(FullSuiteThreshold::Count(1)) => "1 test".into(),
        Some(FullSuiteThreshold::Count(n)) => format!("{n} tests"),
        _ => unreachable!("only finite thresholds compact plans"),
    };
    let noun = if total == 1 { "test" } else { "tests" };
    let reason = format!(
        "{INSTRUCTION}{selected} of {total} {noun}, exceeding the threshold of {threshold}."
    );
    // finish() sees an empty selection after compaction.
    plan.warn_unresolved_cargo_targets();
    plan.compact(reason);
}

pub fn discover_union(
    prepared: &PreparedTestPlanRequest,
    matcher: &GlobMatcher,
    tests: &HashSet<PathBuf>,
) {
    prepared.output.discover(if matcher.is_empty() {
        tests.len()
    } else {
        tests
            .iter()
            .filter(|path| matcher.is_match(&relative_path(&prepared.root, path)))
            .count()
    });
}

pub fn discover_fallback(
    prepared: &PreparedTestPlanRequest,
    matcher: &GlobMatcher,
    plan: &TestPlan,
) {
    prepared.output.discover(
        plan.selected_tests
            .iter()
            .filter(|test| matcher.is_empty() || matcher.is_match(&test.test_file))
            .count(),
    );
}

pub fn discover_slice(
    prepared: &PreparedTestPlanRequest,
    args: &no_mistakes_core::tests::PlanArgs,
    tests: &[PathBuf],
) -> anyhow::Result<()> {
    let matcher = GlobMatcher::new(&args.include_glob, "includeGlob")?;
    prepared.output.discover(if matcher.is_empty() {
        tests.len()
    } else {
        tests
            .iter()
            .filter(|path| matcher.is_match(&relative_path(&prepared.root, path)))
            .count()
    });
    Ok(())
}
