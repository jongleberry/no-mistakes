use no_mistakes_core::tests::configured_plan::fallback::{fallback_plan, FallbackRequest};
use super::native_semantic_seeds::NativeSemanticSeedResult;
use super::{attach_targets, TestPlan, Warning};
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use std::path::{Path, PathBuf};

pub(super) struct NativeSemanticFallbackInputs<'a> {
    pub(super) root: &'a Path,
    pub(super) all_tests: &'a [PathBuf],
    pub(super) seeds: &'a NativeSemanticSeedResult,
    pub(super) enabled: bool,
    pub(super) limit: usize,
    pub(super) has_limit: bool,
    pub(super) warnings: &'a [Warning],
    pub(super) discovered_tests: &'a DiscoveredTests,
}

pub(super) fn native_semantic_fallback_plan(
    inputs: NativeSemanticFallbackInputs<'_>,
) -> Option<TestPlan> {
    let NativeSemanticFallbackInputs {
        root,
        all_tests,
        seeds,
        enabled,
        limit,
        has_limit,
        warnings,
        discovered_tests,
    } = inputs;
    if !enabled {
        return None;
    }
    let file = seeds.first_untraceable()?;
    let changed_file = no_mistakes_core::config::resolve(root, Path::new(file));
    let mut plan = fallback_plan(
        root,
        all_tests,
        FallbackRequest {
            group_type: "dependencies",
            via: "native dependency",
            changed_file: Some(&changed_file),
            limit,
            has_limit,
            reason: format!(
                "`{file}` changed a native dependency without a causal test path; falling back to full test suite"
            ),
        },
    );
    plan.warnings.extend(warnings.iter().cloned());
    attach_targets(&mut plan, root, discovered_tests);
    Some(plan)
}
