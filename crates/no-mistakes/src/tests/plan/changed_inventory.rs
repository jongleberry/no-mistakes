use super::{generate_plan_with_prepared_inner, PlanArgs, Result, TestPlan};
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::tests::SelectedTest;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) fn generate_plan_with_prepared(
    args: &PlanArgs,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    timing: Option<&mut crate::impacted_checks::timing::TimingTracker>,
) -> Result<TestPlan> {
    let include_glob = if args.framework.is_none() || args.direct_test_owner {
        &args.include_glob[..]
    } else {
        &[]
    };
    let matcher = GlobMatcher::new(include_glob, "includeGlob")?;
    let mut plan = generate_plan_with_prepared_inner(args, prepared, &matcher, timing)?;
    crate::perf_trace::trace("tests_plan.assemble", || {
        plan.changed_files = prepared.changed_file_inventory();
    });
    if let (None, Some(input)) = (
        args.framework,
        prepared.changes_input().filter(|input| input.has_work()),
    ) {
        crate::perf_trace::trace("tests_plan.select", || {
            super::changes::apply_union(prepared, input, &mut plan)
        })?;
    }
    crate::perf_trace::trace("tests_plan.assemble", || -> Result<()> {
        // Configured framework plans apply this filter while discovering tests so
        // their groups, limits, fallback, and targets use the requested slice.
        // Keep the established post-selection behavior for generic and direct-owner
        // plans, which intentionally bypass configured framework policy.
        if !matcher.is_empty() {
            retain_include_glob(&mut plan, &matcher);
        }
        super::super::unresolved_config::apply(args, prepared, &mut plan)?;
        plan.finish(args.include_comment, &prepared.config.tests.swift.packages);
        Ok(())
    })?;
    Ok(plan)
}

/// Key `selected_map` with native OS path semantics so distinct Unix backslash filenames stay separate.
pub(crate) fn merge_selected_by_test_file(
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    candidate: &SelectedTest,
) {
    selected_map
        .entry(crate::config::resolve(
            root,
            Path::new(&candidate.test_file),
        ))
        .and_modify(|existing| {
            crate::tests::configured_plan_candidates::merge_selected(existing, candidate)
        })
        .or_insert_with(|| candidate.clone());
}

fn retain_include_glob(plan: &mut TestPlan, matcher: &GlobMatcher) {
    plan.selected_tests
        .retain(|test| matcher.is_match(&test.test_file));
    for group in &mut plan.groups {
        group.selected.retain(|file| matcher.is_match(file));
    }
}
