use clap::ValueEnum;
use no_mistakes_core::changes::ChangesReport;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::tests::configured_plan_candidates::merge_selected;
pub use no_mistakes_core::tests::plan::changes::ChangesInput;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::plan_config::{framework_plan, test_runner};
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{
    Confidence, ImpactReason, SelectedTest, TestFramework, TestPlan, TestPlanGroupResult, Warning,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod fallback;
mod matching;
mod selection;
#[cfg(test)]
mod tests;
use fallback::unplanned_changed_file_reason;
use matching::CategoryMatches;
pub use selection::apply;

pub fn apply_union(
    prepared: &PreparedTestPlanRequest,
    input: &ChangesInput,
    plan: &mut TestPlan,
) -> anyhow::Result<()> {
    let discovered =
        no_mistakes_core::perf_trace::trace("tests_plan.discovery", || -> anyhow::Result<_> {
            let mut all_tests: BTreeSet<PathBuf> =
                super::global_config::discover_all_tests_from_prepared(prepared)
                    .into_iter()
                    .collect();
            let mut command_warnings = BTreeMap::new();
            let mut targets_by_path: BTreeMap<_, Vec<_>> = BTreeMap::new();
            for &framework in TestFramework::value_variants() {
                let discovered = prepared.discover_tests(framework)?;
                all_tests.extend(discovered.tests);
                command_warnings.extend(discovered.command_warnings);
                for (path, targets) in discovered.targets_by_path {
                    targets_by_path.entry(path).or_default().extend(targets);
                }
            }
            let mut result = DiscoveredTests::default();
            result.tests = all_tests.into_iter().collect();
            result.targets_by_path = targets_by_path;
            result.command_warnings = command_warnings;
            Ok(result)
        })?;
    apply(prepared, input, None, discovered, plan);
    Ok(())
}
